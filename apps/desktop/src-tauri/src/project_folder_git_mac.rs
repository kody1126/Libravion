//! Read only the selected directory's own metadata. Never run git, load
//! config includes, follow gitfiles or walk up to an unrelated repository.
use super::*;
use std::{
    ffi::CString,
    fs::OpenOptions,
    io::{self, ErrorKind},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
};

fn denied() -> io::Error {
    io::Error::new(ErrorKind::PermissionDenied, "untrusted Git metadata")
}

// Each open is relative to an already pinned directory. O_NONBLOCK avoids
// hanging on a substituted FIFO. Reject cross-volume or multiply linked files.
fn entry(parent: &File, name: &str, dir: bool) -> io::Result<Option<File>> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err(denied());
    }
    let name = CString::new(name).map_err(|_| denied())?;
    let flags = libc::O_RDONLY
        | libc::O_CLOEXEC
        | libc::O_NOFOLLOW
        | libc::O_NONBLOCK
        | if dir { libc::O_DIRECTORY } else { 0 };
    // SAFETY: both borrowed arguments live for the call. We own a successful fd.
    let fd = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags) };
    if fd < 0 {
        let err = io::Error::last_os_error();
        return if err.kind() == ErrorKind::NotFound {
            Ok(None)
        } else {
            Err(err)
        };
    }
    let file = unsafe { File::from_raw_fd(fd) };
    let meta = file.metadata()?;
    if meta.dev() != parent.metadata()?.dev()
        || if dir {
            !meta.is_dir()
        } else {
            !meta.is_file() || meta.nlink() != 1
        }
    {
        return Err(denied());
    }
    Ok(Some(file))
}

fn read(parent: &File, name: &str, limit: u64) -> io::Result<Option<String>> {
    let Some(file) = entry(parent, name, false)? else {
        return Ok(None);
    };
    if file.metadata()?.len() > limit {
        return Err(denied());
    }
    let mut value = String::new();
    file.take(limit + 1).read_to_string(&mut value)?;
    if value.len() as u64 > limit {
        return Err(denied());
    }
    Ok(Some(value))
}

fn lookup(git: &File, reference: &str) -> io::Result<Option<String>> {
    let (path, leaf) = reference.rsplit_once('/').ok_or_else(denied)?;
    let mut parent = git.try_clone()?;
    for part in path.split('/') {
        let Some(next) = entry(&parent, part, true)? else {
            return Ok(None);
        };
        parent = next;
    }
    read(&parent, leaf, 1024)?
        .map(|s| {
            let oid = s.trim_end_matches(['\r', '\n']);
            is_oid(oid)
                .then(|| oid.to_ascii_lowercase())
                .ok_or_else(denied)
        })
        .transpose()
}

pub(super) fn inspect(path: &Path) -> io::Result<GitMetadata> {
    if !path.is_absolute()
        || path
            .components()
            .any(|p| matches!(p, std::path::Component::ParentDir))
    {
        return Err(denied());
    }
    // O_NOFOLLOW_ANY on Darwin rejects symlinks in every component.
    let root = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NONBLOCK | 0x20000000)
        .open(path)?;
    let git = match entry(&root, ".git", true) {
        Ok(Some(file)) => file,
        Ok(None) => return Ok(GitMetadata::new("not_git")),
        Err(e)
            if e.raw_os_error() == Some(libc::ENOTDIR)
                && path
                    .join(".git")
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file()) =>
        {
            return Ok(GitMetadata::new("unsupported_gitdir"))
        }
        Err(e) => return Err(e),
    };
    let head = read(&git, "HEAD", 1024)?
        .and_then(|h| parse_head(&h))
        .ok_or_else(denied)?;
    let remote = read(&git, "config", 64 * 1024)
        .ok()
        .flatten()
        .and_then(|s| find_origin(&s));
    if is_oid(&head) {
        return Ok(GitMetadata {
            state: "detached",
            branch: None,
            head: Some(head),
            remote,
        });
    }
    let oid = match lookup(&git, &head)? {
        some @ Some(_) => some,
        None => read(&git, "packed-refs", 1024 * 1024)?.and_then(|s| packed_ref(&s, &head)),
    };
    Ok(GitMetadata {
        state: if oid.is_some() {
            "branch"
        } else {
            "unborn_or_unresolved"
        },
        branch: head.strip_prefix("refs/heads/").map(str::to_owned),
        head: oid,
        remote,
    })
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::symlink};
    #[test]
    fn mac_git_pins_branch_and_rejects_detours() {
        let scratch = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("libra-git-mac-{}", std::process::id()));
        fs::create_dir(&scratch).unwrap();
        let root = scratch.join("中文 repo");
        fs::create_dir(&root).unwrap();
        let inspect = || super::super::inspect(&root);
        assert_eq!(inspect().state, "not_git");
        let git = root.join(".git");
        fs::create_dir(&git).unwrap();
        let sha = "a".repeat(40);
        fs::write(git.join("HEAD"), &sha).unwrap();
        assert_eq!(inspect().state, "detached");
        fs::write(git.join("HEAD"), "ref: refs/heads/feature/foo\n").unwrap();
        assert_eq!(inspect().state, "unborn_or_unresolved");
        fs::write(
            git.join("packed-refs"),
            format!("{sha} refs/heads/feature/foo\n"),
        )
        .unwrap();
        assert_eq!(inspect().head, Some(sha.clone()));
        fs::write(
            scratch.join("secret"),
            "[remote \"origin\"]\nurl=https://secret.invalid/user/repo",
        )
        .unwrap();
        symlink(scratch.join("secret"), git.join("config")).unwrap();
        assert!(inspect().remote.is_none());
        symlink(&scratch, git.join("refs")).unwrap();
        assert_eq!(inspect().state, "inaccessible");
        fs::remove_file(git.join("refs")).unwrap();
        fs::remove_file(git.join("HEAD")).unwrap();
        fs::hard_link(scratch.join("secret"), git.join("HEAD")).unwrap();
        assert_eq!(inspect().state, "inaccessible");
        fs::remove_file(git.join("HEAD")).unwrap();
        symlink(git.join("packed-refs"), git.join("HEAD")).unwrap();
        assert_eq!(inspect().state, "inaccessible");
        let link = scratch.join("linked");
        symlink(&root, &link).unwrap();
        assert_eq!(super::super::inspect(&link).state, "inaccessible");
        fs::remove_dir_all(scratch).unwrap();
    }
}
