//! Never trust a pathname supplied by the renderer, a previously scanned
//! directory entry, or an arbitrary field in a skill/configuration file.
mod mcp;
mod skill;

use super::{checked_info, file_info, file_revision, resolve_selection, Binding, Selection};
use serde::Serialize;
use std::{
    fs::File,
    io::{BufReader, Read},
    os::fd::{AsRawFd, FromRawFd},
    path::Path,
};

const MAX_CONFIG: u64 = 256 * 1024;
const MAX_HEADER: u64 = 16 * 1024;

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Preview {
    Skill {
        id: String,
        revision: String,
        name: String,
        description: String,
    },
    Mcp {
        id: String,
        revision: String,
        servers: Vec<mcp::Server>,
        partial: bool,
    },
}

impl Preview {
    pub(super) fn allows(&self, binding: &Binding) -> bool {
        match self {
            Self::Skill { id, revision, .. } => {
                binding.id == *id && binding.revision == *revision && binding.server_id.is_none()
            }
            Self::Mcp {
                id,
                revision,
                servers,
                ..
            } => {
                binding.id == *id
                    && binding.revision == *revision
                    && servers
                        .iter()
                        .any(|server| server.selectable(binding.server_id.as_deref()))
            }
        }
    }
}

fn matches(selected: &Selection, info: &libc::stat) -> bool {
    info.st_mode & 0o022 == 0 && file_revision(&selected.item.id, info) == selected.item.revision
}

fn still_same(file: &File, selected: &Selection) -> bool {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: the descriptor is borrowed from a live File, and a successful
    // fstat initializes the entire stat record.
    if unsafe { libc::fstat(file.as_raw_fd(), stat.as_mut_ptr()) } != 0 {
        return false;
    }
    checked_info(unsafe { stat.assume_init() }).is_ok_and(|info| matches(selected, &info))
}

fn open(selected: &Selection) -> Option<File> {
    let dir = super::directory(&selected.folder).ok()?;
    let before = file_info(&dir, selected.leaf).ok()?;
    if !matches(selected, &before) {
        return None;
    }
    // SAFETY: leaf is a fixed ASCII basename, dir is pinned, no O_CREAT.
    // Nonblocking avoids waiting on a FIFO substituted after fstatat.
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            selected.leaf.as_ptr(),
            libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY,
        )
    };
    if fd < 0 {
        return None;
    }
    // SAFETY: openat returned an owned descriptor not wrapped elsewhere.
    let file = unsafe { File::from_raw_fd(fd) };
    still_same(&file, selected).then_some(file)
}

pub(super) fn inspect(home: &Path, id: &str, revision: &str) -> Result<Preview, &'static str> {
    let selected = resolve_selection(home, id, revision).ok_or("changed")?;
    let file = open(&selected).ok_or("unavailable")?;
    let result = if selected.item.kind == "skill" {
        // Only parse the top-level public name and description. No Markdown,
        // links, script paths, instructions or arbitrary front matter.
        let (name, description) =
            skill::fields(BufReader::new((&file).take(MAX_HEADER + 1))).ok_or("private")?;
        Preview::Skill {
            id: id.to_owned(),
            revision: revision.to_owned(),
            name,
            description,
        }
    } else {
        if selected.item.bytes > MAX_CONFIG as i64 {
            return Err("limit");
        }
        let mut input = (&file).take(MAX_CONFIG + 1);
        let (servers, partial) =
            mcp::fields(id, BufReader::new(&mut input)).ok_or("unsupported")?;
        if MAX_CONFIG + 1 - input.limit() != selected.item.bytes as u64 {
            return Err("changed");
        }
        Preview::Mcp {
            id: id.to_owned(),
            revision: revision.to_owned(),
            servers,
            partial,
        }
    };
    if !still_same(&file, &selected) || selected.path().is_none() {
        return Err("changed");
    }
    Ok(result)
}
