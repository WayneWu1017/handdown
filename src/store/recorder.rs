//! Pre-write snapshots of a task's files, the manifest, and what revert reports.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use super::io::*;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RevertReport {
    pub restored: Vec<String>,
    pub deleted: Vec<String>,
    pub skipped_conflicts: Vec<String>,
    /// Only changed while commands ran, so maybe by someone else: left as they are.
    pub kept_command_changes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct ManifestEntry {
    pub(super) rel: String,
    pub(super) abs: PathBuf,
    pub(super) existed: bool,
    pub(super) snapshot: Option<String>,
    pub(super) final_hash: Option<String>,
    /// The file was changed by someone else: between two runs of the task, or while one
    /// was running (it no longer held what the task last saw in it).
    #[serde(default)]
    pub(super) outside_edit: bool,
    /// First seen as changed after a command ran: the command changed it, or someone else
    /// did while it ran. `snapshot` is its content from before that command.
    #[serde(default)]
    pub(super) by_command: bool,
    /// For a `by_command` file the editing tools wrote later: what it held just before,
    /// which is what a revert without `force` puts back.
    #[serde(default)]
    pub(super) tool_base: Option<ToolBase>,
    /// What the file held when the task last wrote it, or after its last command.
    #[serde(default)]
    pub(super) seen: Option<Seen>,
}

/// `hash` is None when there was no file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Seen {
    pub(super) hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct ToolBase {
    pub(super) existed: bool,
    pub(super) snapshot: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(super) struct Manifest {
    pub(super) finalized: bool,
    pub(super) entries: Vec<ManifestEntry>,
}

/// Remember what the file holds now; unreadable, nothing is expected of it.
fn see(e: &mut ManifestEntry) {
    e.seen = hash_file(&e.abs).ok().map(|hash| Seen { hash });
}

/// Mark a file that no longer holds what the task last saw; true when newly marked.
fn flag_if_unexpected(e: &mut ManifestEntry) -> bool {
    let changed = !e.outside_edit
        && e.seen
            .as_ref()
            .is_some_and(|seen| hash_file(&e.abs).is_ok_and(|now| now != seen.hash));
    e.outside_edit |= changed;
    changed
}

/// Records each file's original content before the task first writes it.
#[derive(Debug, Clone)]
pub struct TaskRecorder {
    pub(super) inner: Arc<Mutex<RecorderInner>>,
}

#[derive(Debug)]
pub(super) struct RecorderInner {
    pub(super) task_dir: PathBuf,
    pub(super) root: PathBuf,
    pub(super) manifest: Manifest,
}

impl TaskRecorder {
    pub fn before_write(&self, abs: &Path) -> io::Result<()> {
        let mut inner = self.inner.lock().expect("recorder lock");
        if let Some(i) = inner.manifest.entries.iter().position(|e| e.abs == abs) {
            if flag_if_unexpected(&mut inner.manifest.entries[i]) {
                inner.save_manifest()?;
            }
            let e = &inner.manifest.entries[i];
            if !e.by_command || e.tool_base.is_some() {
                return Ok(());
            }
            let existed = abs.exists();
            let snapshot = if existed {
                let name = format!("{i}-tool");
                std::fs::copy(abs, inner.task_dir.join("snapshots").join(&name))?;
                Some(name)
            } else {
                None
            };
            inner.manifest.entries[i].tool_base = Some(ToolBase { existed, snapshot });
            return inner.save_manifest();
        }
        let existed = abs.exists();
        let snapshot = if existed {
            let name = inner.manifest.entries.len().to_string();
            std::fs::copy(abs, inner.task_dir.join("snapshots").join(&name))?;
            Some(name)
        } else {
            None
        };
        let rel = abs
            .strip_prefix(&inner.root)
            .unwrap_or(abs)
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        inner.manifest.entries.push(ManifestEntry {
            rel,
            abs: abs.to_path_buf(),
            existed,
            snapshot,
            final_hash: None,
            outside_edit: false,
            by_command: false,
            tool_base: None,
            seen: None,
        });
        inner.save_manifest()
    }

    /// After a command has already changed the file, register it with the content left
    /// from before the command; a file already in the manifest keeps its first original.
    /// `original` is None when the file did not exist (or its content could not be read)
    /// before the command.
    pub fn record_original(&self, abs: &Path, original: Option<&[u8]>) -> io::Result<()> {
        let mut inner = self.inner.lock().expect("recorder lock");
        if inner.manifest.entries.iter().any(|e| e.abs == abs) {
            return Ok(());
        }
        let (existed, snapshot) = match original {
            Some(bytes) => {
                let name = inner.manifest.entries.len().to_string();
                std::fs::write(inner.task_dir.join("snapshots").join(&name), bytes)?;
                (true, Some(name))
            }
            None => (false, None),
        };
        let rel = abs
            .strip_prefix(&inner.root)
            .unwrap_or(abs)
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        inner.manifest.entries.push(ManifestEntry {
            rel,
            abs: abs.to_path_buf(),
            existed,
            snapshot,
            final_hash: None,
            outside_edit: false,
            by_command: true,
            tool_base: None,
            seen: None,
        });
        inner.save_manifest()
    }

    /// Keep a copy of what a protected file held before handdown puts it back, under the
    /// task's folder; returns where, relative to the project when it is inside it. The name
    /// ends in `.bak` so that no agent takes a saved `CLAUDE.md` for instructions.
    pub fn save_replaced(&self, abs: &Path, bytes: &[u8]) -> io::Result<String> {
        let inner = self.inner.lock().expect("recorder lock");
        let dir = inner.task_dir.join("replaced");
        std::fs::create_dir_all(&dir)?;
        let name = abs.file_name().unwrap_or_default().to_string_lossy();
        // The first free number: a later command must not overwrite an earlier copy.
        let path = (0u32..)
            .map(|n| dir.join(format!("{n}-{name}.bak")))
            .find(|p| p.symlink_metadata().is_err())
            .expect("a free name");
        std::fs::write(&path, bytes)?;
        let shown = path.strip_prefix(&inner.root).unwrap_or(&path);
        Ok(shown.to_string_lossy().replace('\\', "/"))
    }

    /// The files no editing tool wrote: they only changed while a command ran.
    pub fn command_only(&self) -> Vec<PathBuf> {
        let inner = self.inner.lock().expect("recorder lock");
        inner
            .manifest
            .entries
            .iter()
            .filter(|e| e.by_command && e.tool_base.is_none())
            .map(|e| e.abs.clone())
            .collect()
    }

    /// The absolute paths of every file of the task's manifest except the ones only a
    /// command changed (which [`TaskRecorder::command_only`] returns).
    pub fn task_files(&self) -> std::collections::HashSet<PathBuf> {
        let inner = self.inner.lock().expect("recorder lock");
        inner
            .manifest
            .entries
            .iter()
            .filter(|e| !(e.by_command && e.tool_base.is_none()))
            .map(|e| e.abs.clone())
            .collect()
    }

    /// An editing tool has just written (or removed) `abs`.
    pub fn wrote(&self, abs: &Path) {
        let mut inner = self.inner.lock().expect("recorder lock");
        if let Some(e) = inner.manifest.entries.iter_mut().find(|e| e.abs == abs) {
            see(e);
        }
    }

    /// Before the task runs a command: a file that differs from what the task last saw was
    /// changed by someone else, and would be indistinguishable after the command.
    pub fn check_outside(&self) {
        let mut inner = self.inner.lock().expect("recorder lock");
        for e in inner.manifest.entries.iter_mut() {
            flag_if_unexpected(e);
        }
    }

    /// After a command: what the files hold now is the task's own doing.
    pub fn mark_seen(&self) {
        let mut inner = self.inner.lock().expect("recorder lock");
        inner.manifest.entries.iter_mut().for_each(see);
    }

    /// The files of the task that someone else changed too.
    pub fn edited_outside(&self) -> Vec<PathBuf> {
        let inner = self.inner.lock().expect("recorder lock");
        inner
            .manifest
            .entries
            .iter()
            .filter(|e| e.outside_edit)
            .map(|e| e.abs.clone())
            .collect()
    }

    pub fn finalize(&self) -> io::Result<()> {
        let mut inner = self.inner.lock().expect("recorder lock");
        for e in inner.manifest.entries.iter_mut() {
            flag_if_unexpected(e);
            e.final_hash = hash_file(&e.abs)?;
        }
        inner.manifest.finalized = true;
        inner.save_manifest()
    }

    /// `(abs path, existed before the task, original bytes)` for every touched file.
    pub fn touched(&self) -> Vec<(PathBuf, bool, Option<Vec<u8>>)> {
        let inner = self.inner.lock().expect("recorder lock");
        inner
            .manifest
            .entries
            .iter()
            .map(|e| {
                let original = e
                    .snapshot
                    .as_ref()
                    .and_then(|s| std::fs::read(inner.task_dir.join("snapshots").join(s)).ok());
                (e.abs.clone(), e.existed, original)
            })
            .collect()
    }
}

impl RecorderInner {
    fn save_manifest(&self) -> io::Result<()> {
        write_json_atomic(&self.task_dir.join("manifest.json"), &self.manifest)
    }
}
