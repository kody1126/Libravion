//! Read-only local installation inventory. Display-only detections (PATH,
//! NVM, app bundles) can never authorize a process or return configuration.
use serde_json::{json, Value};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

const GH_PATHS: [&str; 2] = ["/opt/homebrew/bin/gh", "/usr/local/bin/gh"];

fn executable(file: &Path) -> bool {
    file.metadata()
        .is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
}

pub(crate) fn github_cli() -> Option<PathBuf> {
    GH_PATHS.iter().find_map(|s| {
        let link = Path::new(s);
        let target = link.canonicalize().ok()?;
        // A Homebrew link must resolve inside that prefix's gh formula.
        let cellar = link.parent()?.parent()?.join("Cellar/gh");
        if !(target == link || target.starts_with(cellar))
            || target.file_name()? != "gh"
            || !executable(&target)
        {
            return None;
        }
        for part in target.ancestors() {
            let m = part.symlink_metadata().ok()?;
            if m.file_type().is_symlink()
                || m.mode() & 0o002 != 0
                || !(m.uid() == 0 || m.uid() == unsafe { libc::geteuid() })
            {
                return None;
            }
        }
        Some(target)
    })
}

fn app_version(path: &Path) -> Option<String> {
    let file = path.join("Contents/Info.plist");
    let meta = file.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return None;
    }
    let info = plist::Value::from_file(file).ok()?;
    let version = info
        .as_dictionary()?
        .get("CFBundleShortVersionString")?
        .as_string()?;
    (!version.is_empty()
        && version.len() <= 40
        && version
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'+')))
    .then(|| version.to_owned())
}

fn nvm_node(home: &Path) -> Option<(semver::Version, PathBuf)> {
    home.join(".nvm/versions/node")
        .read_dir()
        .ok()?
        .flatten()
        .take(128)
        .filter_map(|entry| {
            let ver =
                semver::Version::parse(entry.file_name().to_str()?.strip_prefix('v')?).ok()?;
            let path = entry.path().join("bin");
            (entry.file_type().ok()?.is_dir() && executable(&path.join("node")))
                .then_some((ver, path))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
}

fn skill_count(root: &Path) -> Option<usize> {
    if !root.symlink_metadata().ok()?.is_dir() {
        return None;
    }
    let mut n = 0;
    for (index, item) in root.read_dir().ok()?.enumerate() {
        if index >= 1024 {
            return None;
        }
        let item = item.ok()?;
        if item.file_type().ok()?.is_dir()
            && item
                .path()
                .join("SKILL.md")
                .symlink_metadata()
                .is_ok_and(|m| m.is_file())
        {
            n += 1;
        }
    }
    Some(n)
}

fn inventory(home: &Path, applications: &Path, mut bins: Vec<PathBuf>) -> Value {
    let app = |names: &[&str]| {
        names
            .iter()
            .flat_map(|name| {
                [
                    applications.join(name),
                    home.join("Applications").join(name),
                ]
            })
            .find(|p| p.is_dir())
    };
    for name in [
        ".local/bin",
        ".cargo/bin",
        ".antigravity/bin",
        ".cursor/bin",
        ".dsh/bin",
    ] {
        bins.push(home.join(name));
    }
    let nvm = nvm_node(home);
    if let Some((_, p)) = &nvm {
        bins.push(p.clone());
    }
    let cli = |names: &[&str]| {
        bins.iter()
            .any(|dir| names.iter().any(|file| executable(&dir.join(file))))
    };
    let agent = |id: &str, names: &[&str], commands: &[&str]| {
        let bundle = app(names);
        let embedded = id == "codex"
            && bundle.as_ref().is_some_and(|p| {
                executable(
                    &p.join("Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex"),
                )
            });
        json!({"id":id,"app":bundle.is_some(),"version":bundle.as_deref().and_then(app_version),
               "cli":cli(commands),"embedded":embedded})
    };
    let agents = [
        agent("codex", &["Codex.app", "ChatGPT.app"], &["codex"]),
        agent("antigravity", &["Antigravity.app"], &["agy", "antigravity"]),
        agent(
            "deepseek-harness",
            &["DeepSeek Harness.app", "DeepSeek.app"],
            &["dsh", "deepseek-harness"],
        ),
        agent(
            "minimax-code",
            &["MiniMax Code.app", "MiniMax.app"],
            &["minimax", "minimax-code", "mcode"],
        ),
        agent(
            "cursor",
            &["Cursor.app", "Grok Build.app"],
            &["cursor-agent", "agent", "grok", "grok-build"],
        ),
    ];
    let config_exists = [
        ".cursor/mcp.json",
        ".config/claude/mcp.json",
        ".gemini/antigravity/mcp_config.json",
    ]
    .iter()
    .any(|name| {
        home.join(name)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    });
    json!({
        "agents":agents,
        "git":cli(&["git"]), "node":cli(&["node"]),
        "nvmVersion":nvm.map(|(v,_)|v.to_string()),"npm":cli(&["npm"]),
        "python":cli(&["python3"]), "rust":cli(&["cargo"]) && cli(&["rustc"]),
        "localSkills":skill_count(&home.join(".codex/skills")),
        "sharedSkills":skill_count(&home.join(".agents/skills")),
        "mcpConfig":config_exists
    })
}

fn system_proxy() -> Option<bool> {
    use system_configuration::{
        core_foundation::number::CFNumber,
        dynamic_store::SCDynamicStoreBuilder,
        sys::schema_definitions::{
            kSCPropNetProxiesHTTPEnable, kSCPropNetProxiesHTTPSEnable,
            kSCPropNetProxiesProxyAutoConfigEnable, kSCPropNetProxiesProxyAutoDiscoveryEnable,
        },
    };
    let flags = SCDynamicStoreBuilder::new("Libravion")
        .build()?
        .get_proxies()?;
    // Only enable bits, never hostnames, PAC contents, URLs or credentials.
    let keys = unsafe {
        [
            kSCPropNetProxiesHTTPEnable,
            kSCPropNetProxiesHTTPSEnable,
            kSCPropNetProxiesProxyAutoConfigEnable,
            kSCPropNetProxiesProxyAutoDiscoveryEnable,
        ]
    };
    for key in keys {
        if let Some(flag) = flags.find(key) {
            if flag.downcast::<CFNumber>()?.to_i32()? == 1 {
                return Some(true);
            }
        }
    }
    Some(false)
}

pub(crate) fn snapshot() -> Value {
    let blocked = crate::provider_stats::no_provider_mode();
    let personal = crate::mac_desktop::root().is_some();
    if blocked {
        return json!({"offline":true,"personal":personal});
    }
    let package = if !Path::new(crate::native::mac_package_root()).exists() {
        "missing"
    } else if crate::native::inspect_mac_package().is_ok() {
        "verified"
    } else {
        "rejected"
    };
    let mut tools = std::env::home_dir()
        .filter(|p| p.is_absolute())
        .map(|home| {
            inventory(
                &home,
                Path::new("/Applications"),
                ["/usr/bin", "/opt/homebrew/bin", "/usr/local/bin"]
                    .iter()
                    .map(PathBuf::from)
                    .collect(),
            )
        });
    if let Some(data) = &mut tools {
        data["gh"] = json!(github_cli().is_some());
        data["systemProxy"] = json!(system_proxy());
    }
    json!({"offline":false,"personal":personal,"package":package,
        "enabled":crate::native::personal_mac_b1_chat_enabled(),
        "permitted":crate::mac_desktop::permits_chat(),
        "approved":crate::mac_desktop::next_launch(),"tools":tools})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires local installation metadata, never launches any agent"]
    fn mac_local_inventory_read_only() {
        let before = crate::provider_stats::start_counts();
        let data = snapshot();
        assert_eq!(before, crate::provider_stats::start_counts());
        assert_eq!(data["offline"], false);
        assert_eq!(data["tools"]["agents"].as_array().unwrap().len(), 5);
        assert!(!data.to_string().contains("/Users/"));
        println!("LOCAL_INVENTORY={data}");
    }

    #[test]
    fn mac_inventory_display_only_no_scripts_no_content_no_paths() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = std::env::temp_dir().join(format!("mac-tools-{}", std::process::id()));
        let apps = root.join("Applications");
        fs::create_dir_all(apps.join("Antigravity.app/Contents")).unwrap();
        fs::write(apps.join("Antigravity.app/Contents/Info.plist"),
            "<plist version=\"1.0\"><dict><key>CFBundleShortVersionString</key><string>2.43.1</string></dict></plist>").unwrap();
        for v in ["v9.0.0", "v25.10.1", "vX"] {
            let bin = root.join(".nvm/versions/node").join(v).join("bin");
            fs::create_dir_all(&bin).unwrap();
            fs::write(
                bin.join("node"),
                format!("#!/bin/sh\ntouch '{}/ran'", root.display()),
            )
            .unwrap();
            fs::set_permissions(bin.join("node"), fs::Permissions::from_mode(0o700)).unwrap();
        }
        fs::create_dir_all(root.join(".cursor")).unwrap();
        fs::write(root.join(".cursor/mcp.json"), "private-config-never-read").unwrap();
        fs::create_dir_all(root.join(".agents/skills/guide")).unwrap();
        fs::write(
            root.join(".agents/skills/guide/SKILL.md"),
            "never displayed",
        )
        .unwrap();
        symlink(
            root.join(".agents/skills/guide"),
            root.join(".agents/skills/link"),
        )
        .unwrap();
        let info = inventory(&root, &apps, vec![]);
        assert_eq!(info["agents"][1]["version"], "2.43.1");
        assert_eq!(info["agents"][1]["cli"], false);
        assert_eq!(info["node"], true);
        assert_eq!(info["nvmVersion"], "25.10.1");
        assert_eq!(info["mcpConfig"], true);
        assert_eq!(info["sharedSkills"], 1);
        assert!(info["localSkills"].is_null());
        assert!(!root.join("ran").exists());
        let out = info.to_string();
        assert!(
            !out.contains("private-config")
                && !out.contains("never displayed")
                && !out.contains(root.to_str().unwrap())
        );
        fs::remove_dir_all(root).unwrap();
    }
}
