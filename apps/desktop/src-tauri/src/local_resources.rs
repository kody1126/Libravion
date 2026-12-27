//! Fixed, read-only local inventory. No file contents, paths, commands or server
//! endpoints enter the webview. This module never loads a skill or starts MCP.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    ffi::CStr,
    fs::{File, OpenOptions},
    io::{self, ErrorKind},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::Path,
};
use tauri::Manager;

const SKILL_DIRS: [(&str, &str); 5] = [
    ("shared", ".agents/skills"),
    ("codex", ".codex/skills"),
    ("cursor", ".cursor/skills"),
    ("antigravity", ".gemini/antigravity/skills"),
    ("claude", ".claude/skills"),
];
// Only dedicated MCP files. A general preferences file (e.g. config.toml)
// cannot establish that any MCP configuration exists without reading it.
const MCP_CONFIGS: [(&str, &str, &CStr); 3] = [
    ("cursor", ".cursor", c"mcp.json"),
    ("claude", ".config/claude", c"mcp.json"),
    ("antigravity", ".gemini/antigravity", c"mcp_config.json"),
];
const MAX_ROWS: usize = 512;
const MAX_ENTRIES: usize = 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LocalResource {
    id: String,
    revision: String,
    kind: &'static str,
    source: &'static str,
    name: String,
    bytes: i64,
    modified_at: Option<i64>,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct Inventory {
    items: Vec<LocalResource>,
    partial: bool,
}

fn directory(path: &Path) -> io::Result<File> {
    // Darwin rejects links in *any* path component, including a swapped
    // parent. Open only directories. Configuration and SKILL.md stay closed.
    let dir = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
        .open(path)?;
    let metadata = dir.metadata()?;
    if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o002 != 0 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(dir)
}

fn file_info(dir: &File, leaf: &CStr) -> io::Result<libc::stat> {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    // leaf is a single, fixed file name. The parent descriptor is pinned.
    if unsafe {
        libc::fstatat(
            dir.as_raw_fd(),
            leaf.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    let s = unsafe { stat.assume_init() };
    if s.st_mode & libc::S_IFMT != libc::S_IFREG
        || s.st_uid != unsafe { libc::geteuid() }
        || s.st_nlink != 1
        || s.st_mode & 0o002 != 0
        || !(0..=9_007_199_254_740_991).contains(&s.st_size)
    {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(s)
}

pub(crate) fn has_mcp_config(home: &Path) -> bool {
    MCP_CONFIGS.iter().any(|(_, relative, file)| {
        directory(&home.join(relative))
            .and_then(|dir| file_info(&dir, file))
            .is_ok()
    })
}

// Limit names to ordinary, short slugs. Don't reproduce paths, invisible
// characters, token-shaped strings or arbitrary config keys as UI labels.
fn valid_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    (1..=48).contains(&name.chars().count())
        && !name.starts_with(['.', '-', '_'])
        && !name.contains("..")
        && name.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '\u{4e00}'..='\u{9fff}')
        })
        && name
            .split(['.', '-', '_'])
            .all(|part| part.chars().count() <= 24)
        && ![
            "sk-",
            "ghp_",
            "github_pat_",
            "xox",
            "eyj",
            "akia",
            "bearer",
            "token",
            "secret",
            "password",
            "credential",
            "api-key",
            "api_key",
        ]
        .iter()
        .any(|s| lower.contains(s))
}

fn skill_names(folder: File) -> io::Result<(Vec<String>, bool)> {
    let mut names = Vec::new();
    let mut partial = false;
    let complete = crate::mac_directory::scan(folder, MAX_ENTRIES, |name, kind| {
        if matches!(kind, libc::DT_DIR | libc::DT_UNKNOWN) {
            match name.to_str() {
                Ok(value) if value.starts_with('.') => {}
                Ok(value) if valid_name(value) => names.push(value.to_owned()),
                _ => partial = true,
            }
        }
        true
    })?;
    Ok((names, partial || !complete))
}

/// Keep the startup count subject to the same metadata-only policy as the
/// catalog. Incomplete scans must not be presented as an exact count.
pub(crate) fn skill_count(root: &Path) -> Option<usize> {
    let (names, partial) = skill_names(directory(root).ok()?).ok()?;
    if partial {
        return None;
    }
    let mut count = 0;
    for name in names {
        match directory(&root.join(name)).and_then(|dir| file_info(&dir, c"SKILL.md")) {
            Ok(_) => count += 1,
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(count)
}

// A bookmark (id) survives ordinary edits, a reveal request (revision) must
// refer to the exact metadata seen by the user. Neither contains a pathname.
fn file_revision(id: &str, info: &libc::stat) -> String {
    let mut hash = Sha256::new();
    hash.update(id.as_bytes());
    hash.update(info.st_dev.to_le_bytes());
    hash.update(info.st_ino.to_le_bytes());
    hash.update(info.st_size.to_le_bytes());
    hash.update(info.st_ctime.to_le_bytes());
    hash.update(info.st_ctime_nsec.to_le_bytes());
    hash.update(info.st_mtime.to_le_bytes());
    hash.update(info.st_mtime_nsec.to_le_bytes());
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Inventory {
    fn checked<T>(&mut self, result: io::Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(e) => {
                self.partial |= e.kind() != ErrorKind::NotFound;
                None
            }
        }
    }

    fn add(&mut self, kind: &'static str, source: &'static str, name: &str, info: libc::stat) {
        let digest =
            Sha256::digest(format!("libravion-local-v1:{kind}:{source}:{name}").as_bytes());
        let id = digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        self.items.push(LocalResource {
            revision: file_revision(&id, &info),
            id,
            kind,
            source,
            name: name.to_owned(),
            bytes: info.st_size,
            modified_at: (1..=253_402_300_799)
                .contains(&info.st_mtime)
                .then_some(info.st_mtime),
        });
    }
}

fn discover(home: &Path) -> Inventory {
    let mut report = Inventory::default();
    for (source, relative, file) in MCP_CONFIGS {
        if let Some(info) =
            report.checked(directory(&home.join(relative)).and_then(|dir| file_info(&dir, file)))
        {
            report.add(
                "mcp",
                source,
                file.to_str().expect("fixed ASCII name"),
                info,
            );
        }
    }
    for (source, relative) in SKILL_DIRS {
        let root = home.join(relative);
        let Some((mut names, partial)) = report.checked(directory(&root).and_then(skill_names))
        else {
            continue;
        };
        report.partial |= partial;
        names.sort_unstable();
        for name in names {
            if report.items.len() >= MAX_ROWS {
                report.partial = true;
                return report;
            }
            if let Some(info) = report
                .checked(directory(&root.join(&name)).and_then(|dir| file_info(&dir, c"SKILL.md")))
            {
                report.add("skill", source, &name, info);
            }
        }
    }
    report
}

struct Selection {
    folder: std::path::PathBuf,
    leaf: &'static CStr,
    item: LocalResource,
}

impl Selection {
    // Recheck just this item on the main thread. A stale list, a changed
    // symlink or an inaccessible directory must never choose a substitute.
    fn path(&self) -> Option<std::path::PathBuf> {
        let dir = directory(&self.folder).ok()?;
        let info = file_info(&dir, self.leaf).ok()?;
        let path = self.folder.join(self.leaf.to_str().ok()?);
        (file_revision(&self.item.id, &info) == self.item.revision).then_some(path)
    }
}

fn resolve_selection(home: &Path, id: &str, revision: &str) -> Option<Selection> {
    if ![id, revision]
        .into_iter()
        .all(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return None;
    }
    let item = discover(home)
        .items
        .into_iter()
        .find(|v| v.id == id && v.revision == revision)?;
    let (folder, leaf) = match item.kind {
        "skill" if valid_name(&item.name) => {
            let (_, base) = SKILL_DIRS
                .into_iter()
                .find(|(key, _)| *key == item.source)?;
            (home.join(base).join(&item.name), c"SKILL.md")
        }
        "mcp" => {
            let (_, base, file) = MCP_CONFIGS.into_iter().find(|(key, _, file)| {
                *key == item.source && file.to_bytes() == item.name.as_bytes()
            })?;
            (home.join(base), file)
        }
        _ => return None,
    };
    Some(Selection { folder, leaf, item })
}

#[tauri::command]
pub(crate) async fn reveal_local_resource(
    window: tauri::WebviewWindow,
    id: String,
    revision: String,
) -> crate::Ipc<bool> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSString;
    crate::only_main_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let core = window.state::<crate::Core>();
        let _guard = core.updates.begin_agent_operation().map_err(|_| "busy")?;
        if crate::provider_stats::no_provider_mode()
            || crate::mac_desktop::root().is_none()
            || core.control.requested().unwrap_or(true)
        {
            return Err("restricted".into());
        }
        let home = std::env::home_dir()
            .filter(|p| p.is_absolute())
            .ok_or("missing")?;
        let selected = resolve_selection(&home, &id, &revision).ok_or("changed")?;
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        window
            .run_on_main_thread(move || {
                let revealed = !crate::provider_stats::no_provider_mode()
                    && selected
                        .path()
                        .and_then(|file| file.to_str().map(NSString::from_str))
                        .is_some_and(|file| {
                            NSWorkspace::sharedWorkspace().selectFile_inFileViewerRootedAtPath(
                                Some(&file),
                                &NSString::from_str(""),
                            )
                        });
                let _ = sender.send(revealed);
            })
            .map_err(|_| "unavailable")?;
        receiver.recv().map_err(|_| "unavailable".into())
    })
    .await
    .map_err(|_| "failed")?
}

#[tauri::command]
pub(crate) async fn local_resources_snapshot(
    window: tauri::WebviewWindow,
) -> crate::Ipc<Inventory> {
    crate::only_main_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let core = window.state::<crate::Core>();
        let _guard = core.updates.begin_agent_operation().map_err(|_| "busy")?;
        if crate::provider_stats::no_provider_mode() {
            return Err("restricted".into());
        }
        let home = std::env::home_dir()
            .filter(|p| p.is_absolute())
            .ok_or("missing")?;
        Ok(discover(&home))
    })
    .await
    .map_err(|_| "failed")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};

    struct Fixture(std::path::PathBuf);

    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir()
                .canonicalize()
                .unwrap()
                .join(format!("resources-{:016x}", rand::random::<u64>()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn file(&self, relative: &str) -> std::path::PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "private-config-do-not-open").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0)).unwrap();
            path
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn finder_selection_is_fixed_metadata_only_and_rechecks_replacements() {
        let home = Fixture::new();
        let skill = home.file(".agents/skills/example/SKILL.md");
        let mcp = home.file(".cursor/mcp.json");
        let report = discover(&home.0);
        let find = |kind| report.items.iter().find(|v| v.kind == kind).unwrap();
        let item = find("skill");
        let settings = find("mcp");
        let select = |item: &LocalResource| resolve_selection(&home.0, &item.id, &item.revision);
        assert_eq!(select(settings).unwrap().path().unwrap(), mcp);
        let before = select(item).unwrap();
        assert_eq!(before.path().unwrap(), skill);
        assert!(resolve_selection(&home.0, &item.id, &settings.revision).is_none());
        assert!(resolve_selection(&home.0, "../unrelated", &settings.revision).is_none());
        let saved = skill.with_extension("old");
        fs::rename(&skill, &saved).unwrap();
        home.file(".agents/skills/example/SKILL.md");
        assert!(select(item).is_none());
        assert!(before.path().is_none());
        let fresh = discover(&home.0)
            .items
            .into_iter()
            .find(|v| v.id == item.id)
            .unwrap();
        let live = select(&fresh).unwrap();
        assert_eq!(live.path().unwrap(), skill);
        fs::remove_file(&skill).unwrap();
        symlink(&saved, &skill).unwrap();
        assert!(live.path().is_none());
        assert!(select(&fresh).is_none());
    }

    #[test]
    fn metadata_works_without_content_read_access_or_an_agent_process() {
        let home = Fixture::new();
        home.file(".cursor/mcp.json");
        home.file(".gemini/antigravity/mcp_config.json");
        home.file(".codex/skills/review/SKILL.md");
        home.file(".agents/skills/review/SKILL.md");
        home.file(".agents/skills/代码整理/SKILL.md");
        home.file(".codex/config.toml");
        assert!(has_mcp_config(&home.0));
        let report = discover(&home.0);
        assert!(!report.partial);
        assert_eq!(report.items.len(), 5);
        assert_eq!(
            report
                .items
                .iter()
                .filter(|item| item.kind == "mcp")
                .count(),
            2
        );
        assert!(report
            .items
            .iter()
            .all(|item| item.bytes > 0 && item.id.len() == 64));
        let ids: std::collections::BTreeSet<_> = report.items.iter().map(|item| &item.id).collect();
        assert_eq!(ids.len(), 5);
        let projection = serde_json::to_string(&report).unwrap();
        assert!(!projection.contains("private-config"));
        assert!(!projection.contains(home.0.to_str().unwrap()));
        assert!(!projection.contains('/'));
        assert_eq!(
            projection,
            serde_json::to_string(&discover(&home.0)).unwrap()
        );
    }

    #[test]
    fn linked_roots_children_and_files_do_not_leak_metadata() {
        let home = Fixture::new();
        let outside = Fixture::new();
        let private = outside.file("skills/other/SKILL.md");
        symlink(&outside.0, home.0.join(".codex")).unwrap();
        fs::create_dir_all(home.0.join(".agents/skills/linked")).unwrap();
        symlink(
            private.parent().unwrap(),
            home.0.join(".agents/skills/other"),
        )
        .unwrap();
        symlink(&private, home.0.join(".agents/skills/linked/SKILL.md")).unwrap();
        fs::create_dir_all(home.0.join(".cursor")).unwrap();
        symlink(&private, home.0.join(".cursor/mcp.json")).unwrap();
        fs::create_dir_all(home.0.join(".config/claude")).unwrap();
        fs::hard_link(&private, home.0.join(".config/claude/mcp.json")).unwrap();
        let report = discover(&home.0);
        assert!(report.items.is_empty());
        assert!(report.partial);
        assert!(!has_mcp_config(&home.0));
    }

    #[test]
    fn sensitive_ambiguous_and_unbounded_labels_are_omitted() {
        let home = Fixture::new();
        for name in [
            "sk-fake",
            "ghp_fake",
            "AKIA123",
            "token-abc",
            "abc@example.com",
            "bad\nname",
            "abc\u{202e}name",
            "longunbrokenlabel1234567890",
        ] {
            assert!(!valid_name(name));
            home.file(&format!(".agents/skills/{name}/SKILL.md"));
        }
        home.file(".agents/skills/make-docs/SKILL.md");
        let report = discover(&home.0);
        assert!(report.partial);
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].name, "make-docs");
    }

    #[test]
    fn resource_budget_reports_incomplete_instead_of_overclaiming_a_count() {
        let home = Fixture::new();
        for i in 0..=MAX_ROWS {
            home.file(&format!(".agents/skills/test-{i}/SKILL.md"));
        }
        let report = discover(&home.0);
        assert_eq!(report.items.len(), MAX_ROWS);
        assert!(report.partial);
    }
}
