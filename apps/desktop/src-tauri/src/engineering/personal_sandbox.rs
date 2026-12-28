//! Narrow-scope personal engineering sandbox safeguards (`AUTH-B4-T1A` prep).
//!
//! Technical preparation only: `engineering::admit()` and `AUTH-B4-T1A` remain
//! strictly CLOSED / HOLD until explicit Human approval is recorded. These
//! helpers implement the path containment, diff-size cap, SHA-256 digest
//! binding, pre-change recovery snapshot/restore, and JSONL audit trail
//! specified in `docs/delivery/CODEX-CONTROLLED-ENGINEERING-TEST-PLAN.md`.

use crate::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[allow(dead_code)]
pub(crate) const MAX_PATCH_DIFF_BYTES: usize = 32 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PatchReceipt {
    pub relative_path: String,
    pub diff_sha256: String,
    pub diff_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SnapshotEntry {
    pub relative_path: String,
    pub existed: bool,
    pub sha256: Option<String>,
    pub backup_file: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecoverySnapshot {
    pub snapshot_dir: PathBuf,
    pub entries: Vec<SnapshotEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AuditRecord {
    pub timestamp_secs: u64,
    pub worktree_root: String,
    pub base_sha: String,
    pub relative_path: String,
    pub diff_sha256: String,
    pub decision: String,
    pub exit_confirmed: bool,
    pub rolled_back: bool,
}

#[allow(dead_code)]
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[allow(dead_code)]
fn is_forbidden_segment(segment: &str) -> bool {
    let lower = segment.to_ascii_lowercase();
    lower == ".git"
        || lower == ".env"
        || lower.starts_with(".env.")
        || lower.ends_with(".pem")
        || lower.ends_with(".key")
        || lower == "id_rsa"
        || lower == "id_ed25519"
        || lower == "auth.json"
        || (lower.starts_with("credentials") && lower.ends_with(".json"))
}

#[allow(dead_code)]
fn normalize_relative(relative_path: &Path) -> Result<(PathBuf, String)> {
    if relative_path.as_os_str().is_empty() || relative_path.is_absolute() {
        return Err("工程路径必须为非空相对路径".into());
    }
    let mut parts = Vec::new();
    for component in relative_path.components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_str().ok_or("工程路径包含无效 UTF-8")?;
                if text.is_empty() || is_forbidden_segment(text) {
                    return Err("工程路径命中禁止修改的敏感文件或目录".into());
                }
                parts.push(text);
            }
            _ => return Err("工程路径越界（拒绝 .. 或前缀组件）".into()),
        }
    }
    if parts.is_empty() {
        return Err("工程路径为空".into());
    }
    // Block CI workflow files regardless of case.
    if parts.len() >= 2
        && parts[0].eq_ignore_ascii_case(".github")
        && parts[1].eq_ignore_ascii_case("workflows")
    {
        return Err("禁止通过个人工程通道修改 CI 工作流文件".into());
    }
    let normalized = parts.iter().collect::<PathBuf>();
    let display = parts.join("/");
    Ok((normalized, display))
}

#[allow(dead_code)]
fn ensure_no_symlink_escape(root: &Path, relative: &Path) -> Result<PathBuf> {
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err("工程路径包含符号链接，已拒绝".into());
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => break,
            Err(err) => return Err(err.into()),
        }
    }
    let joined = root.join(relative);
    if let Ok(canon) = joined.canonicalize() {
        if !canon.starts_with(root) {
            return Err("工程路径规范化后超出测试工作树范围".into());
        }
        return Ok(canon);
    }
    Ok(joined)
}

#[allow(dead_code)]
pub(crate) fn validate_patch_target(
    worktree_root: &Path,
    relative_path: &Path,
    diff_bytes: &[u8],
) -> Result<PatchReceipt> {
    if diff_bytes.is_empty() {
        return Err("补丁 diff 为空，已拒绝".into());
    }
    if diff_bytes.len() > MAX_PATCH_DIFF_BYTES {
        return Err("补丁 diff 超过 32 KiB 上限，已拒绝".into());
    }
    let canon_root = worktree_root.canonicalize()?;
    if !canon_root.is_dir() {
        return Err("测试工作树根目录无效".into());
    }
    let (normalized, display) = normalize_relative(relative_path)?;
    let _ = ensure_no_symlink_escape(&canon_root, &normalized)?;
    Ok(PatchReceipt {
        relative_path: display,
        diff_sha256: sha256_hex(diff_bytes),
        diff_bytes: diff_bytes.len(),
    })
}

#[allow(dead_code)]
fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

#[allow(dead_code)]
pub(crate) fn capture_recovery_snapshot(
    worktree_root: &Path,
    targets: &[PathBuf],
    snapshot_dir: &Path,
) -> Result<RecoverySnapshot> {
    let canon_root = worktree_root.canonicalize()?;
    fs::create_dir_all(snapshot_dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(snapshot_dir, fs::Permissions::from_mode(0o700))?;
    }
    let mut entries = Vec::with_capacity(targets.len());
    for (idx, rel) in targets.iter().enumerate() {
        let (normalized, display) = normalize_relative(rel)?;
        let full = ensure_no_symlink_escape(&canon_root, &normalized)?;
        match fs::symlink_metadata(&full) {
            Ok(meta) => {
                if !meta.is_file() {
                    return Err("仅允许为普通文件创建恢复快照".into());
                }
                let mut bytes = Vec::new();
                File::open(&full)?.read_to_end(&mut bytes)?;
                let digest = sha256_hex(&bytes);
                let backup_name = format!("entry-{idx}.bak");
                write_private_file(&snapshot_dir.join(&backup_name), &bytes)?;
                entries.push(SnapshotEntry {
                    relative_path: display,
                    existed: true,
                    sha256: Some(digest),
                    backup_file: Some(backup_name),
                });
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                entries.push(SnapshotEntry {
                    relative_path: display,
                    existed: false,
                    sha256: None,
                    backup_file: None,
                });
            }
            Err(err) => return Err(err.into()),
        }
    }
    let snapshot = RecoverySnapshot {
        snapshot_dir: snapshot_dir.to_path_buf(),
        entries,
    };
    let manifest = serde_json::to_vec_pretty(&snapshot)?;
    write_private_file(&snapshot_dir.join("manifest.json"), &manifest)?;
    Ok(snapshot)
}

#[allow(dead_code)]
pub(crate) fn restore_recovery_snapshot(
    worktree_root: &Path,
    snapshot: &RecoverySnapshot,
) -> Result<()> {
    let canon_root = worktree_root.canonicalize()?;
    for entry in &snapshot.entries {
        let (normalized, _) = normalize_relative(Path::new(&entry.relative_path))?;
        let full = ensure_no_symlink_escape(&canon_root, &normalized)?;
        if entry.existed {
            let backup_name = entry.backup_file.as_deref().ok_or("快照备份文件名缺失")?;
            let expected = entry.sha256.as_deref().ok_or("快照摘要缺失")?;
            let mut bytes = Vec::new();
            File::open(snapshot.snapshot_dir.join(backup_name))?.read_to_end(&mut bytes)?;
            if sha256_hex(&bytes) != expected {
                return Err("快照备份文件摘要不匹配，已停止恢复".into());
            }
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent)?;
            }
            write_private_file(&full, &bytes)?;
            let mut check = Vec::new();
            File::open(&full)?.read_to_end(&mut check)?;
            if sha256_hex(&check) != expected {
                return Err("恢复后文件摘要核验失败".into());
            }
        } else if full.exists() {
            fs::remove_file(&full)?;
        }
    }
    Ok(())
}

#[allow(dead_code)]
pub(crate) fn append_audit_record(audit_path: &Path, record: &AuditRecord) -> Result<()> {
    if let Some(parent) = audit_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut line = serde_json::to_string(record)?;
    line.push('\n');
    let mut opts = OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(audit_path)?;
    file.write_all(line.as_bytes())?;
    file.sync_all()?;
    Ok(())
}

#[allow(dead_code)]
pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestDir(PathBuf);
    impl TestDir {
        fn new(label: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(1);
            let path = std::env::temp_dir().join(format!(
                "lv-personal-sandbox-{}-{label}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn auth_b4_t1a_gate_remains_closed() {
        assert!(crate::engineering::admit().is_err());
    }

    #[test]
    fn validate_patch_target_rejects_escapes_sensitive_paths_and_oversized_diffs() {
        let dir = TestDir::new("validate");
        let root = dir.path().canonicalize().unwrap();
        let ok = validate_patch_target(&root, Path::new("sandbox/hello.txt"), b"+hi\n").unwrap();
        assert_eq!(ok.relative_path, "sandbox/hello.txt");
        assert_eq!(ok.diff_bytes, 4);
        assert_eq!(ok.diff_sha256.len(), 64);

        for bad in [
            "../escape.txt",
            "/etc/passwd",
            ".git/config",
            ".env",
            ".env.local",
            "keys/secret.pem",
            "keys/private.key",
            ".github/workflows/ci.yml",
            "auth.json",
            "credentials.local.json",
        ] {
            assert!(
                validate_patch_target(&root, Path::new(bad), b"+x\n").is_err(),
                "expected rejection for {bad}"
            );
        }
        assert!(validate_patch_target(&root, Path::new("a.txt"), b"").is_err());
        let big = vec![b'a'; MAX_PATCH_DIFF_BYTES + 1];
        assert!(validate_patch_target(&root, Path::new("a.txt"), &big).is_err());

        #[cfg(unix)]
        {
            let outside = TestDir::new("outside");
            let link = root.join("escape-link");
            std::os::unix::fs::symlink(outside.path(), &link).unwrap();
            assert!(validate_patch_target(&root, Path::new("escape-link/pwn.txt"), b"+x\n").is_err());
        }
    }

    #[test]
    fn recovery_snapshot_restore_and_audit_trail_roundtrip() {
        let dir = TestDir::new("snapshot");
        let root = dir.path().join("worktree");
        let snap_dir = dir.path().join("snapshot");
        let audit_path = dir.path().join("audit.jsonl");
        fs::create_dir_all(root.join("sandbox")).unwrap();
        let existing = root.join("sandbox/existing.txt");
        let created = root.join("sandbox/new.txt");
        fs::write(&existing, b"original-content\n").unwrap();
        let original_sha = sha256_hex(b"original-content\n");

        let targets = vec![
            PathBuf::from("sandbox/existing.txt"),
            PathBuf::from("sandbox/new.txt"),
        ];
        let snap = capture_recovery_snapshot(&root, &targets, &snap_dir).unwrap();
        assert_eq!(snap.entries.len(), 2);
        assert!(snap.entries[0].existed);
        assert_eq!(snap.entries[0].sha256.as_deref(), Some(original_sha.as_str()));
        assert!(!snap.entries[1].existed);

        fs::write(&existing, b"patched-content\n").unwrap();
        fs::write(&created, b"temporary-file\n").unwrap();
        let receipt = validate_patch_target(&root, Path::new("sandbox/existing.txt"), b"+patched\n").unwrap();

        restore_recovery_snapshot(&root, &snap).unwrap();
        assert_eq!(fs::read(&existing).unwrap(), b"original-content\n");
        assert!(!created.exists());

        append_audit_record(
            &audit_path,
            &AuditRecord {
                timestamp_secs: now_secs(),
                worktree_root: root.display().to_string(),
                base_sha: "0".repeat(40),
                relative_path: receipt.relative_path,
                diff_sha256: receipt.diff_sha256,
                decision: "approved-once".into(),
                exit_confirmed: true,
                rolled_back: true,
            },
        )
        .unwrap();
        let raw = fs::read_to_string(&audit_path).unwrap();
        let parsed: AuditRecord = serde_json::from_str(raw.trim()).unwrap();
        assert!(parsed.rolled_back && parsed.exit_confirmed);
    }
}
