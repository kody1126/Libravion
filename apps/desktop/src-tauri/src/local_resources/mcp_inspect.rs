//! One explicit, project-scoped tools/list on a local, standalone MCP server.
//! Bookmarking a resource is never execution consent. No arbitrary arguments,
//! inherited environment, server writes or generic tools/call IPC.
#[cfg(test)]
mod tests;
mod transport;

use super::{preview, resolve_selection, valid_name, Binding};
use crate::{mac_desktop, provider_stats, Core, Ipc, Store};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::OpenOptions,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::{Manager, WebviewWindow};

const TIMEOUT: Duration = Duration::from_secs(12);
const MAX_TOOLS: usize = 64;
const MAX_EXE: u64 = 128 * 1024 * 1024;
static PROBE: Mutex<()> = Mutex::new(());

type Check<T> = Result<T, &'static str>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Probe {
    project_id: i64,
    item: Binding,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Receipt {
    project_id: i64,
    item: Binding,
    server: String,
    protocol: String,
    tools: Vec<String>,
    partial: bool,
}

#[derive(PartialEq, Eq)]
struct Target {
    name: String,
    exe: PathBuf,
    args: Vec<String>,
    hash: String,
    allowed: Option<Vec<String>>,
    excluded: Vec<String>,
}

impl Probe {
    fn check(&self, db: &Store) -> Check<()> {
        if !(1..=9_007_199_254_740_991).contains(&self.project_id)
            || !super::digest(&self.item.id)
            || !super::digest(&self.item.revision)
            || !self.item.server_id.as_deref().is_some_and(super::digest)
        {
            return Err("changed");
        }
        let bound =
            db.0.query_row(
                "SELECT EXISTS (SELECT 1 FROM project_local_resources r
             JOIN projects p ON p.id=r.project_id JOIN selection s ON s.id=1 AND s.project=p.id
             WHERE r.project_id=?1 AND r.resource_id=?2 AND r.revision=?3 AND r.server_id=?4)",
                rusqlite::params![
                    self.project_id,
                    self.item.id,
                    self.item.revision,
                    self.item.server_id
                ],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| "busy")?;
        if bound {
            Ok(())
        } else {
            Err("project")
        }
    }

    fn resolve(&self, home: &Path) -> Check<Target> {
        let selected =
            resolve_selection(home, &self.item.id, &self.item.revision).ok_or("changed")?;
        let (name, record) = preview::selected_command(&selected, &self.item)?;
        target(home, name, record)
    }
}

fn list(record: &toml::Table, key: &str) -> Check<Option<Vec<String>>> {
    let Some(value) = record.get(key) else {
        return Ok(None);
    };
    let items = value
        .as_array()
        .filter(|a| a.len() <= MAX_TOOLS)
        .ok_or("unsupported")?;
    let names = items
        .iter()
        .map(|t| {
            t.as_str()
                .filter(|v| valid_name(v))
                .map(str::to_owned)
                .ok_or("unsupported")
        })
        .collect::<Check<Vec<_>>>()?;
    Ok(Some(names))
}

fn target(home: &Path, name: String, record: toml::Table) -> Check<Target> {
    // Accept only a standalone command. No shells, scripts, package launchers,
    // environment, working directory, endpoints, or config-provided secrets.
    if !valid_name(&name)
        || record.keys().any(|key| {
            !matches!(
                key.as_str(),
                "command"
                    | "args"
                    | "enabled"
                    | "disabled"
                    | "enabled_tools"
                    | "disabled_tools"
                    | "startup_timeout_sec"
                    | "tool_timeout_sec"
                    | "required"
            )
        })
        || record
            .get("disabled")
            .is_some_and(|v| v.as_bool() != Some(false))
        || record
            .get("enabled")
            .is_some_and(|v| v.as_bool() != Some(true))
    {
        return Err("unsupported");
    }
    let args = if let Some(raw) = record.get("args") {
        let args = raw.as_array().ok_or("unsupported")?;
        match args.as_slice() {
            [] => vec![],
            [v] if matches!(v.as_str(), Some("stdio" | "--stdio")) => {
                vec![v.as_str().unwrap().to_owned()]
            }
            _ => return Err("unsupported"),
        }
    } else {
        vec![]
    };
    let raw = record
        .get("command")
        .and_then(toml::Value::as_str)
        .ok_or("unsupported")?;
    let exe = PathBuf::from(raw);
    let file = exe
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or("unsupported")?;
    if !valid_name(file)
        || !file.split(['.', '-', '_']).any(|s| s == "mcp")
        || ![
            home.join(".local/bin"),
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ]
        .iter()
        .any(|bin| bin.join(file).as_os_str() == exe.as_os_str())
    {
        return Err("unsupported");
    }
    let hash = executable_hash(&exe)?;
    Ok(Target {
        name,
        exe,
        args,
        hash,
        allowed: list(&record, "enabled_tools")?,
        excluded: list(&record, "disabled_tools")?.unwrap_or_default(),
    })
}

fn executable_hash(path: &Path) -> Check<String> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_CLOEXEC | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
        .map_err(|_| "unsafe")?;
    let meta = file.metadata().map_err(|_| "unsafe")?;
    if !meta.is_file()
        || meta.nlink() != 1
        || meta.len() > MAX_EXE
        || meta.mode() & 0o6022 != 0
        || meta.mode() & 0o111 == 0
        || (meta.uid() != 0 && meta.uid() != unsafe { libc::geteuid() })
    {
        return Err("unsafe");
    }
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).map_err(|_| "unsafe")?;
    // Mach-O 64 or a universal app binary. The OS remains responsible for
    // executable validity and code-signing policy.
    if !matches!(
        u32::from_be_bytes(magic),
        0xcffaedfe | 0xcafebabe | 0xcafebabf
    ) {
        return Err("unsupported");
    }
    let mut digest = Sha256::new();
    digest.update(magic);
    let mut size = 0;
    let mut block = [0u8; 32768];
    loop {
        let n = file.read(&mut block).map_err(|_| "unsafe")?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > MAX_EXE {
            return Err("changed");
        }
        digest.update(&block[..n]);
    }
    let after = file.metadata().map_err(|_| "unsafe")?;
    if size + 4 != meta.len()
        || after.len() != meta.len()
        || meta.ctime() != after.ctime()
        || meta.ctime_nsec() != after.ctime_nsec()
        || meta.mode() != after.mode()
    {
        return Err("changed");
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

const ACTIVE: &str = ".mcp-inspection-active";

pub(crate) fn blocks_update(root: &Path) -> bool {
    !matches!(root.join(ACTIVE).symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

// An interrupted confirmation is harmless. Once launch is possible, persist
// a content-free marker until the same owner observes process group exit.
fn with_marker<T>(root: &Path, run: impl FnOnce() -> Check<T>) -> Check<T> {
    let path = root.join(ACTIVE);
    let marker = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
        .open(&path)
        .map_err(|_| "unsettled")?;
    marker
        .sync_all()
        .and_then(|_| crate::native_preview::sync_parent_dir(&path))
        .map_err(|_| "unsettled")?;
    let original = marker.metadata().map_err(|_| "unsettled")?;
    let result = run();
    if matches!(result, Err("unsettled")) {
        return result;
    }
    let now = path.symlink_metadata().map_err(|_| "unsettled")?;
    if !now.is_file()
        || now.nlink() != 1
        || original.dev() != now.dev()
        || original.ino() != now.ino()
        || now.len() != 0
        || now.ctime() != original.ctime()
        || now.ctime_nsec() != original.ctime_nsec()
    {
        return Err("unsettled");
    }
    std::fs::remove_file(&path)
        .and_then(|_| crate::native_preview::sync_parent_dir(&path))
        .map_err(|_| "unsettled")?;
    result
}

#[tauri::command]
pub(crate) async fn inspect_local_mcp(window: WebviewWindow, request: Probe) -> Ipc<Receipt> {
    crate::only_main_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Ipc<Receipt> {
        let _one = PROBE.try_lock().map_err(|_| "busy")?;
        let core = window.state::<Core>();
        if blocks_update(&core.data_root) {return Err("unsettled".into())}
        let _hold = core.updates.begin_agent_operation().map_err(|_| "busy")?;
        let check = || -> Check<()> {
            if provider_stats::no_provider_mode() || mac_desktop::root().is_none()
                || core.control.requested().unwrap_or(true) {
                return Err("restricted");
            }
            core.updates.check_workspace().map_err(|_| "busy")?;
            let db = core.db.try_lock().map_err(|_| "busy")?;
            request.check(&db)
        };
        check()?;
        let home = std::env::home_dir().filter(|p| p.is_absolute()).ok_or("restricted")?;
        let plan = request.resolve(&home)?;
        let label = format!(
            "项目 #{} · {}\n程序　{}\n参数　{}\nSHA-256　{}\n\n只在临时目录核对工具列表，限制联网、文件访问和子进程。程序仍会执行，请仅允许可信来源。本次不会调用工具或发送聊天内容。",
            request.project_id, plan.name, plan.exe.display(),
            plan.args.first().map(String::as_str).unwrap_or("无"), plan.hash
        );
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        window.run_on_main_thread(move || {
            let _ = tx.send(mac_desktop::dialog("允许启动一次本地 MCP 程序？", &label, Some("核对一次")));
        }).map_err(|_| "busy")?;
        if !rx.recv_timeout(Duration::from_secs(120)).unwrap_or(false) {return Err("cancelled".into())}
        check()?;
        if request.resolve(&home)? != plan { return Err("changed".into()) }
        let found = with_marker(&core.data_root, || transport::discover(&plan, TIMEOUT, check))?;
        check()?;
        if request.resolve(&home)? != plan { return Err("changed".into()) }
        Ok(Receipt { project_id: request.project_id, item: request.item, server: plan.name,
            protocol: found.protocol, tools: found.tools, partial: found.partial })
    }).await.map_err(|_| "failed".to_owned())?
}
