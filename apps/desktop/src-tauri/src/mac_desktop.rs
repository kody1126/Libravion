//! Finder entry point. The private directory and explicit B1 choice belong
//! to one local installation. Launching a development binary never adopts it.
use crate::{native, project_folder, provider_stats, Result};
use objc2_app_kit::NSAlert;
use objc2_foundation::{MainThreadMarker, NSString};
use std::{
    env,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    sync::OnceLock,
};
use tauri::{
    menu::{Menu, MenuItem},
    Manager,
};

const PROFILE: &str = "com.libravion.desktop.personal";
const MARKER: &str = ".libravion-personal";
const PREFERENCE: &str = ".codex-b1-opt-in";
const NO_FOLLOW_ANY: i32 = 0x20000000;
const B1: &str = "LIBRAVION_PERSONAL_MVP_MAC_CHAT_B1";
static SESSION: OnceLock<Profile> = OnceLock::new();

struct Profile {
    root: PathBuf,
    identity: String,
    _lock: File,
}

fn owned_dir(dir: &Path) -> Result<()> {
    // Reuse the same local-volume, ACL and owner checks as the isolated runtime.
    native::chat::private_dir(dir)?;
    let info = dir.symlink_metadata()?;
    if !info.is_dir()
        || info.uid() != unsafe { libc::geteuid() }
        || info.mode() & 0o777 != 0o700
        || dir.canonicalize()?.as_os_str() != dir.as_os_str()
    {
        return Err("数据目录须为当前用户独占的本地目录，不能是链接。".into());
    }
    Ok(())
}

fn create_record(path: &Path, value: &str) -> Result<File> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(NO_FOLLOW_ANY)
        .open(path)?;
    f.write_all(value.as_bytes())?;
    f.sync_all()?;
    File::open(path.parent().ok_or("无效目录")?)?.sync_all()?;
    Ok(f)
}

fn read_record(path: &Path, value: &str) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(NO_FOLLOW_ANY | libc::O_NONBLOCK)
        .open(path)?;
    let m = file.metadata()?;
    if !m.is_file()
        || m.uid() != unsafe { libc::geteuid() }
        || m.nlink() != 1
        || m.mode() & 0o777 != 0o600
        || m.len() != value.len() as u64
    {
        return Err("专属数据目录标识异常。".into());
    }
    let mut bytes = Vec::new();
    (&file)
        .take(value.len() as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes != value.as_bytes() {
        return Err("数据目录身份不匹配。".into());
    }
    Ok(file)
}

impl Profile {
    fn attach(parent: &Path) -> Result<Self> {
        let owner = unsafe { libc::geteuid() };
        if owner == 0
            || owner != unsafe { libc::getuid() }
            || !parent.is_absolute()
            || parent.canonicalize()?.as_os_str() != parent.as_os_str()
            || parent.metadata()?.uid() != owner
            || parent.metadata()?.mode() & 0o022 != 0
        {
            return Err("无法确认 Application Support 的本地用户身份。".into());
        }
        let root = parent.join(PROFILE);
        let created = match DirBuilder::new().mode(0o700).create(&root) {
            Ok(_) => true,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => false,
            Err(e) => return Err(e.into()),
        };
        owned_dir(&root)?;
        let id = project_folder::darwin_directory_identity(&root)?;
        let identity = format!("personal-v1 {owner} {} {}\n", id.volume_uuid, id.inode);
        let marker = root.join(MARKER);
        let lock = if created {
            create_record(&marker, &identity)?
        } else {
            read_record(&marker, &identity).map_err(|_| "拒绝接管无有效标识的既有数据目录。")?
        };
        // Kept open for the process lifetime. A second launch cannot race recovery.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("此数据目录已在使用，请切换到已打开的 Libravion。".into());
        }
        for name in [
            "workspace-v1",
            "webview2-data",
            "providers",
            "providers/codex",
            "providers/codex/personal-b1-chat",
            "updater",
            "workspace-v1/native-preview",
        ] {
            let dir = root.join(name);
            match dir.symlink_metadata() {
                Ok(m) if !m.is_dir() || m.uid() != owner => {
                    return Err("工作台目录异常，请保留现场并核对权限。".into())
                }
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let db = root.join(format!("workspace-v1/workspace.sqlite3{suffix}"));
            match db.symlink_metadata() {
                Ok(m) if !m.is_file() || m.uid() != owner || m.nlink() != 1 => {
                    return Err("数据库路径异常，已停止打开。".into())
                }
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        Ok(Self {
            root,
            identity,
            _lock: lock,
        })
    }

    fn approved(&self) -> bool {
        read_record(
            &self.root.join(PREFERENCE),
            &format!("b1-only {}", self.identity),
        )
        .is_ok()
    }

    fn save(&self, enabled: bool) -> Result<()> {
        owned_dir(&self.root)?;
        read_record(&self.root.join(MARKER), &self.identity)?;
        let path = self.root.join(PREFERENCE);
        if enabled {
            create_record(&path, &format!("b1-only {}", self.identity))?;
        } else {
            read_record(&path, &format!("b1-only {}", self.identity))?;
            fs::remove_file(path)?;
            File::open(&self.root)?.sync_all()?;
        }
        Ok(())
    }
}

pub(crate) fn root() -> Option<&'static Path> {
    SESSION.get().map(|profile| profile.root.as_path())
}

pub(crate) fn next_launch() -> bool {
    SESSION.get().is_some_and(Profile::approved)
}

fn startup_consent(approved: bool, offline: bool, operator: Option<&std::ffi::OsStr>) -> bool {
    // Finder never inherits an opt-in from a launch environment. An operator
    // may still veto the saved preference. NO_PROVIDER always wins.
    approved && !offline && operator.is_none_or(|v| v == "1")
}

pub(crate) fn prepare() -> Result<()> {
    let exe = env::current_exe()?;
    if !exe.ends_with("Contents/MacOS/Libravion") {
        return Ok(());
    }
    // Explicit test roots stay isolated and offline. Never import a portable
    // database beside the executable or a Windows profile.
    let parent = match env::var_os("LIBRAVION_DATA_ROOT").filter(|v| !v.is_empty()) {
        Some(path) => {
            let path = PathBuf::from(path);
            let parent = path.parent().ok_or("无效的临时目录。")?;
            if !provider_stats::no_provider_mode()
                || parent.parent() != Some(Path::new("/private/tmp"))
                || path.file_name() != Some(std::ffi::OsStr::new(PROFILE))
            {
                return Err("安装版不接受外部工作区，请移除数据路径覆盖后重开。".into());
            }
            owned_dir(parent)?;
            parent.to_path_buf()
        }
        None => env::home_dir()
            .ok_or("无法确定用户主目录。")?
            .join("Library/Application Support"),
    };
    let profile = Profile::attach(&parent)?;
    let enable = startup_consent(
        profile.approved(),
        provider_stats::no_provider_mode(),
        env::var_os(B1).as_deref(),
    );
    SESSION.set(profile).map_err(|_| "工作台已经初始化。")?;
    // Called once from main, before Tauri or any worker is started. Only the
    // native menu below can save this choice. The chat gate and all package,
    // account, quota and process checks still run in the native registry.
    if enable {
        env::set_var(B1, "1");
    } else {
        env::remove_var(B1);
    }
    Ok(())
}

fn dialog(title: &str, detail: &str, action: Option<&str>) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(detail));
    let _ = alert.addButtonWithTitle(&NSString::from_str(if action.is_some() {
        "取消"
    } else {
        "好"
    }));
    if let Some(label) = action {
        let _ = alert.addButtonWithTitle(&NSString::from_str(label));
    }
    alert.runModal() == 1001
}

pub(crate) fn close_refused() {
    dialog(
        "暂时无法退出",
        "工作台仍在处理任务或确认连接关闭。请先检查活动状态，稍后再试。",
        None,
    );
}

pub(crate) fn startup_error(detail: &str) {
    dialog("无法安全打开 Libravion", detail, None);
}

fn preference() -> Result<()> {
    let profile = SESSION.get().ok_or("此操作仅适用于安装版的独立工作区。")?;
    let enabled = profile.approved();
    if !enabled {
        if provider_stats::no_provider_mode() {
            return Err("本机离线限制已生效。".into());
        }
        native::verify_mac_package()
            .map_err(|_| "未通过官方 Codex 0.179.0 固定包检查。请先安装或修复受保护的独立包。")?;
    }
    let (title, detail, button) = if enabled {
        (
            "下次启动时关闭 Codex 隔离聊天？",
            "当前连接不会被中断。下次启动只查看本地记录，保留独立登录和历史。",
            "下次关闭",
        )
    } else {
        ("在这台 Mac 上启用 Codex 隔离聊天？", "下次打开时将连接已校验的官方 Codex，使用独立登录。不会读取已有 Codex 客户端的凭据，不自动发送消息。发送前仍需核对账号和额度。工具执行和终端继续关闭。", "下次启用")
    };
    if dialog(title, detail, Some(button)) {
        profile.save(!enabled)?;
        dialog(
            "偏好已保存",
            "请先结束当前任务，然后退出并重新打开 Libravion。",
            None,
        );
    }
    Ok(())
}

pub(crate) fn install_menu(app: &tauri::App) -> tauri::Result<()> {
    let menu = Menu::default(app.handle())?;
    if let Some(first) = menu.items()?.first().and_then(|i| i.as_submenu()) {
        // Tauri's default macOS menu ends with NSApp.terminate:, bypassing
        // CloseRequested. Route Cmd-Q through the same host interlocks as Cmd-W.
        if let Some(last) = first.items()?.len().checked_sub(1) {
            first.remove_at(last)?;
            first.append(&MenuItem::with_id(
                app,
                "libra.quit",
                "退出 Libravion",
                true,
                Some("CmdOrCtrl+Q"),
            )?)?;
        }
        first.insert(
            &MenuItem::with_id(
                app,
                "libra.agents",
                "Agent 与账户…",
                true,
                Some("CmdOrCtrl+,"),
            )?,
            1,
        )?;
        if root().is_some() {
            first.insert(
                &MenuItem::with_id(app, "libra.b1", "Codex 隔离聊天偏好…", true, None::<&str>)?,
                2,
            )?;
        }
    }
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "libra.quit" => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.close();
            }
        }
        "libra.agents" => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
                let _ = w.eval("window.dispatchEvent(new Event('libravion:open-agent-settings'))");
            }
        }
        "libra.b1" => {
            let _ = app.run_on_main_thread(|| {
                if let Err(e) = preference() {
                    dialog("无法更改 Codex 隔离聊天偏好", &e.to_string(), None);
                }
            });
        }
        _ => {}
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    #[test]
    fn finder_requires_private_consent_and_defers_to_operator_veto() {
        use std::ffi::OsStr;
        assert!(!startup_consent(false, false, Some(OsStr::new("1"))));
        assert!(!startup_consent(true, false, Some(OsStr::new("0"))));
        assert!(!startup_consent(true, true, Some(OsStr::new("1"))));
        assert!(!startup_consent(true, true, None));
        assert!(startup_consent(true, false, None));
        assert!(startup_consent(true, false, Some(OsStr::new("1"))));
    }

    #[test]
    fn mac_profile_lock_consent_reopen_and_redirect_guards() {
        let parent = env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("libra-profile-{}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&parent).unwrap();
        let first = Profile::attach(&parent).unwrap();
        let root = first.root.clone();
        assert!(!first.approved());
        assert!(Profile::attach(&parent).is_err());
        first.save(true).unwrap();
        drop(first);
        let second = Profile::attach(&parent).unwrap();
        assert!(second.approved());
        second.save(false).unwrap();
        symlink(root.join(MARKER), root.join(PREFERENCE)).unwrap();
        assert!(!second.approved());
        assert!(second.save(true).is_err());
        drop(second);
        symlink(&parent, root.join("workspace-v1")).unwrap();
        assert!(Profile::attach(&parent).is_err());
        fs::remove_file(root.join("workspace-v1")).unwrap();
        fs::remove_file(root.join(MARKER)).unwrap();
        assert!(Profile::attach(&parent).is_err());
        assert!(!root.join(MARKER).exists());
        fs::remove_dir_all(parent).unwrap();
    }
}
