use super::*;

fn with_later_session(data: &AppData) -> PathBuf {
    let path = data.workspace_dir.join("workspace.sqlite3");
    Connection::open(&path)
        .unwrap()
        .execute(
            "INSERT INTO sessions(project,name) VALUES(1,'after snapshot')",
            [],
        )
        .unwrap();
    path
}

#[test]
fn busy_during_install_does_not_replace_or_archive_the_live_database() {
    let root = temp_root("busy-owner");
    let (data, _, _) = seed_install(&root);
    let db = with_later_session(&data);
    let first = Store::open(&db).unwrap();
    let next = Service::load(&data, "2.0.0").unwrap();
    let state = state_path(&next.updater_dir);
    let pending = fs::read(&state).unwrap();
    let result = open_workspace_with_recovery(&next, &db);
    assert!(result.is_err(), "a second owner was admitted");
    assert!(!next.recovery_marker_path().exists());
    assert!(
        !next.recovery_dir().exists(),
        "lock contention created a recovery archive"
    );
    assert_eq!(fs::read(&state).unwrap(), pending);
    first
        .0
        .execute("UPDATE sessions SET name='still live' WHERE id=3", [])
        .unwrap();
    drop(first);
    let (live, outcome) = open_workspace_with_recovery(&next, &db).unwrap();
    assert_eq!(outcome.unwrap().kind, "updated");
    assert_eq!(snapshot_names(&live).1[0], "still live");
    drop(live);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ordinary_startup_errors_and_future_schemas_are_not_corruption() {
    for cause in ["record", "disk", "future"] {
        let root = temp_root(cause);
        let (data, _, _) = seed_install(&root);
        let db = with_later_session(&data);
        let service = Service::load(&data, "2.0.0").unwrap();
        if cause == "future" {
            Connection::open(&db)
                .unwrap()
                .execute_batch("PRAGMA user_version=999")
                .unwrap();
        }
        let original = fs::read(&db).unwrap();
        let state = state_path(&service.updater_dir);
        let pending = fs::read(&state).unwrap();
        let failed = open_workspace_with_recovery_inner(&service, &db, None, |path| match cause {
            "record" => Err("malformed workflow".into()),
            "disk" => Err(std::io::Error::other("unavailable").into()),
            _ => Store::open(path),
        });
        assert!(failed.is_err(), "unexpected replacement on {cause}");
        assert_eq!(fs::read(&db).unwrap(), original);
        assert_eq!(fs::read(&state).unwrap(), pending);
        assert!(!service.recovery_dir().exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn opening_one_root_does_not_reconcile_a_different_database() {
    let root = temp_root("different-path");
    let (data, _, _) = seed_install(&root);
    let service = Service::load(&data, "2.0.0").unwrap();
    let other = root.join("unrelated.sqlite3");
    assert!(open_workspace_with_recovery(&service, &other).is_err());
    assert!(!other.exists());
    assert!(service.pending_install().unwrap().is_some());
    assert!(!service.recovery_dir().exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_established_workspace_must_not_reopen_empty() {
    for broken in ["missing", "empty", "unreadable-state"] {
        let root = temp_root(broken);
        let (data, _, _) = seed_install(&root);
        let db = with_later_session(&data);
        let service = Service::load(&data, "2.0.0").unwrap();
        drop(open_workspace_with_recovery(&service, &db).unwrap());
        let state = state_path(&service.updater_dir);
        match broken {
            "missing" => fs::remove_file(&db).unwrap(),
            "empty" => fs::write(&db, []).unwrap(),
            _ => fs::write(&state, b"{damaged").unwrap(),
        }
        let before = (fs::read(&db).ok(), fs::read(&state).unwrap());
        let next = Service::load(&data, "2.0.0").unwrap();
        assert!(
            open_workspace_with_recovery(&next, &db).is_err(),
            "{broken}"
        );
        assert_eq!(before, (fs::read(&db).ok(), fs::read(&state).unwrap()));
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn stale_startup_cannot_repeat_a_settled_transition() {
    let root = temp_root("two-launches");
    let (data, _, _) = seed_install(&root);
    let db = with_later_session(&data);
    let a = Service::load(&data, "2.0.0").unwrap();
    let stale = Service::load(&data, "2.0.0").unwrap();
    let (owner, _) = open_workspace_with_recovery(&a, &db).unwrap();
    let state = state_path(&a.updater_dir);
    let settled = fs::read(&state).unwrap();
    assert!(open_workspace_with_recovery(&stale, &db).is_err());
    assert_eq!(fs::read(&state).unwrap(), settled);
    drop(owner);
    assert!(open_workspace_with_recovery(&stale, &db).is_err());
    assert_eq!(fs::read(&state).unwrap(), settled);
    let current = Service::load(&data, "2.0.0").unwrap();
    let (live, outcome) = open_workspace_with_recovery(&current, &db).unwrap();
    assert!(outcome.is_none());
    assert_eq!(snapshot_names(&live).1[0], "after snapshot");
    drop(live);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn sqlite_writer_is_excluded_across_processes_until_store_drop() {
    // Use a separate process: a second SQLite connection in this process can
    // be blocked by SQLite's bookkeeping even when the OS lock was lost.
    const ROLE: &str = "LIBRAVION_TEST_WORKSPACE_LOCK_PROBE";
    if let Ok(expected) = std::env::var(ROLE) {
        let db = Connection::open_with_flags(
            "workspace.sqlite3",
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .unwrap();
        db.busy_timeout(Duration::ZERO).unwrap();
        let begin = db.execute_batch("BEGIN EXCLUSIVE; ROLLBACK;");
        if expected == "held" {
            assert_eq!(
                begin.unwrap_err().sqlite_error_code(),
                Some(rusqlite::ErrorCode::DatabaseBusy)
            );
        } else {
            begin.unwrap();
        }
        return;
    }
    let root = temp_root("external-lock");
    let (data, _, _) = seed_install(&root);
    let service = Service::load(&data, "2.0.0").unwrap();
    let (store, _) =
        open_workspace_with_recovery(&service, &data.workspace_dir.join("workspace.sqlite3"))
            .unwrap();
    let test = std::thread::current().name().unwrap().to_owned();
    let probe = |expected: &str| {
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .current_dir(&data.workspace_dir)
            .env(ROLE, expected)
            .args(["--exact", &test, "--test-threads=1"])
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&run.stdout);
        assert!(
            run.status.success() && log.contains("1 passed"),
            "{expected}: {log}"
        );
    };
    probe("held");
    drop(store);
    probe("released");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn prepared_restore_cannot_overwrite_an_unrelated_healthy_workspace() {
    let root = temp_root("changed-before-swap");
    let (data, _, _) = seed_install(&root);
    let db = with_later_session(&data);
    let service = Service::load(&data, "2.0.0").unwrap();
    let pending = service.pending_install().unwrap().unwrap();
    let evidence = service.verify_snapshot_evidence(&pending).unwrap();
    service.create_restore_marker(&pending, &evidence).unwrap();
    let before = fs::read(&db).unwrap();
    let marker = fs::read(service.recovery_marker_path()).unwrap();
    assert!(open_workspace_with_recovery(&service, &db).is_err());
    assert_eq!(fs::read(&db).unwrap(), before);
    assert_eq!(fs::read(service.recovery_marker_path()).unwrap(), marker);
    assert!(service.pending_install().unwrap().is_some());
    fs::remove_dir_all(root).unwrap();
}
