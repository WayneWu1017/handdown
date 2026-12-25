//! The bytes of every file a named command (or `run_check`) may change, taken before the
//! command runs and settled afterwards: what changed goes to the task's recorder so
//! `revert_task` can undo it, and what happened to a protected file is put back.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use crate::sandbox::Sandbox;
use crate::store::TaskRecorder;
use crate::tools::looks_binary;

/// The most bytes of non-ignored files a snapshot holds.
pub const MAX_SNAPSHOT_BYTES: u64 = 100 * 1024 * 1024;

/// The agent directories a nested checkout (`.claude/worktrees/<w>/.git`) lives in.
const AGENT_DIRS: [&str; 3] = [".claude", ".codex", ".agents"];

/// The lock a cloud client rewrites by itself while a command runs; the one file under an
/// agent directory that a snapshot leaves alone. (The file tools still refuse it.)
const CLIENT_LOCK: &str = ".claude/scheduled_tasks.lock";

/// How a valid `CACHEDIR.TAG` begins (https://bford.info/cachedir/).
const CACHE_SIGNATURE: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";

/// One file the snapshot knows about. `original` is None when the file existed but its
/// content could not be read at snapshot time; such a file is never recorded, rewritten
/// or deleted.
#[derive(Debug)]
struct Entry {
    /// The path as shown to the model, `/`-separated.
    rel: String,
    abs: PathBuf,
    protected: bool,
    original: Option<Vec<u8>>,
}

/// The files of the project as they were before a command ran.
#[derive(Debug)]
pub struct Snapshot {
    /// Every snapshotted file, sorted by path.
    entries: Vec<Entry>,
    /// The hidden repository the walk also covered (its name below the root), when the
    /// command runs inside one; the same repo is listed again at settle time.
    repo: Option<String>,
    /// Every directory the ignore rules let the walk into ("" is the root).
    dirs: BTreeSet<String>,
    /// The bytes of every `.gitignore` in those directories, ignored ones included.
    rules: BTreeMap<String, Option<Vec<u8>>>,
    /// The bytes of `<root>/.git/info/exclude`, if it could be read.
    exclude: Option<Vec<u8>>,
    /// False when some directory could not be listed: a file may then only look new.
    complete: bool,
    /// True for the acceptance-test-only snapshot: settle must not inspect other files.
    protected_only: bool,
}

/// What a command did to the files it was allowed to touch.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CommandChanges {
    /// Changed, created or deleted, recorded in the task's recorder (sorted).
    pub changed: Vec<String>,
    /// Protected files, put back (sorted).
    pub restored: Vec<String>,
    /// The same files with the copy kept of what each one held, and those left as they
    /// are because no copy could be kept.
    pub protected: Vec<ProtectedChange>,
    /// Files the command changed that are not one of the task's own (only settled when
    /// just the task's files are kept, as `format` does), sorted and deduped.
    pub unrelated: Vec<ProtectedChange>,
    /// New files left alone because an ignore rule changed (sorted).
    pub unrecorded: Vec<String>,
    /// Recording or restoring failed (sorted).
    pub failed: Vec<String>,
}

/// A protected file that changed while a command ran. The command may not have done it:
/// whatever was there is kept before the file is put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectedChange {
    pub rel: String,
    /// Where the replaced content is; None when there was none (the file was gone).
    pub saved: Option<String>,
    /// False when no copy could be kept, so the file was left as it is.
    pub put_back: bool,
}

/// One file seen by [`list`].
#[derive(Debug)]
struct Found {
    abs: PathBuf,
    protected: bool,
    len: u64,
}

/// One look at the project.
#[derive(Debug, Default)]
struct Listing {
    /// Every file that is not ignored or build output, plus every protected file in a
    /// directory of `dirs`.
    files: BTreeMap<String, Found>,
    /// The directories the ignore rules let the walk into ("" is the root).
    dirs: BTreeSet<String>,
    /// Every `.gitignore` in those directories.
    rules: BTreeMap<String, PathBuf>,
    complete: bool,
    /// Whether each directory asked about so far is [`generated`].
    generated: HashMap<PathBuf, bool>,
}

impl Listing {
    /// The bytes the snapshot would hold; protected files do not count.
    fn size(&self) -> u64 {
        self.files
            .values()
            .filter(|f| !f.protected)
            .map(|f| f.len)
            .sum()
    }

    fn add(&mut self, sb: &Sandbox, rel: String, abs: PathBuf, len: u64) {
        let protected = sb.check_writable(&rel, &abs).is_err();
        // A project without an ignore rule for its build output must not have it tracked:
        // it can be made again, and it soon passes the size limit.
        if !protected && self.in_generated(sb.root(), &abs) {
            return;
        }
        self.files.insert(
            rel,
            Found {
                abs,
                protected,
                len,
            },
        );
    }

    fn in_generated(&mut self, root: &Path, file: &Path) -> bool {
        file.ancestors()
            .skip(1)
            .take_while(|dir| *dir != root)
            .any(|dir| {
                *self
                    .generated
                    .entry(dir.to_path_buf())
                    .or_insert_with(|| generated(dir))
            })
    }

    /// Every file under a protected folder.
    fn add_tree(&mut self, sb: &Sandbox, dir: &Path) {
        let Ok(items) = std::fs::read_dir(dir) else {
            self.complete = false;
            return;
        };
        for item in items.flatten() {
            let path = item.path();
            let Ok(kind) = item.file_type() else { continue };
            if skipped(sb.root(), &path, kind.is_dir()) {
                continue;
            }
            if kind.is_dir() {
                self.add_tree(sb, &path);
            } else if kind.is_file()
                && let Some(rel) = relative_to(sb.root(), &path)
            {
                let len = item.metadata().map(|m| m.len()).unwrap_or(0);
                self.add(sb, rel, path, len);
            }
        }
    }
}

/// A directory a build tool or package manager fills and can fill again.
pub(crate) fn generated(dir: &Path) -> bool {
    dir.file_name()
        .is_some_and(|n| n == "node_modules" || n == "__pycache__")
        || std::fs::read(dir.join("CACHEDIR.TAG"))
            .is_ok_and(|bytes| bytes.starts_with(CACHE_SIGNATURE))
}

/// Whether a working directory `cwd` lies inside the hidden repository `name` (at it or
/// below it), and so gets its files tracked.
fn in_hidden_repo(root: &Path, cwd: &Path, name: &str) -> bool {
    cwd.starts_with(root.join(name))
}

/// The non-ignored files (git's ignore rules only, symlinks not followed), then what those
/// rules skip but still matters: protected files and `.gitignore` files in the directories
/// the walk visited. The inside of an ignored directory is never looked at, except when
/// `repo` names a hidden repository that is listed too (with its own ignore rules).
fn list(sb: &Sandbox, repo: Option<&str>) -> Listing {
    let root = sb.root().to_path_buf();
    let mut out = Listing {
        complete: true,
        ..Listing::default()
    };
    out.dirs.insert(String::new());
    let make_filter = |walk_root: PathBuf| {
        move |e: &ignore::DirEntry| {
            e.depth() == 0
                || !skipped(
                    &walk_root,
                    e.path(),
                    e.file_type().is_some_and(|t| t.is_dir()),
                )
        }
    };
    let walk = ignore::WalkBuilder::new(&root)
        .hidden(false)
        .parents(false)
        .ignore(false)
        .git_global(false)
        .filter_entry(make_filter(root.clone()))
        .build();
    let mut walks = vec![walk];
    // The hidden repository the command runs in: one more walk rooted at it, its own
    // ignore rules applying (the outer ones do not reach into it).
    if let Some(name) = repo {
        out.dirs.insert(name.to_string());
        walks.push(
            ignore::WalkBuilder::new(root.join(name))
                .hidden(false)
                .parents(false)
                .ignore(false)
                .git_global(false)
                .filter_entry(make_filter(root.clone()))
                .build(),
        );
    }
    for walk in walks {
        for entry in walk {
            let Ok(entry) = entry else {
                out.complete = false;
                continue;
            };
            let Some(kind) = entry.file_type() else {
                continue;
            };
            let Some(rel) = relative_to(&root, entry.path()) else {
                continue;
            };
            if kind.is_dir() {
                out.dirs.insert(rel);
            } else if kind.is_file() {
                // Without metadata the size is unknown: assume it fits and read it.
                let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.add(sb, rel, entry.into_path(), len);
            }
        }
    }
    for dir in out.dirs.clone() {
        let Ok(items) = std::fs::read_dir(root.join(&dir)) else {
            out.complete = false;
            continue;
        };
        for item in items.flatten() {
            let path = item.path();
            let Ok(kind) = item.file_type() else { continue };
            let Some(rel) = relative_to(&root, &path) else {
                continue;
            };
            if skipped(&root, &path, kind.is_dir()) {
                continue;
            }
            if kind.is_file() && is_ignore_file(&rel) {
                out.rules.insert(rel.clone(), path.clone());
            }
            if sb.check_writable(&rel, &path).is_ok() {
                continue;
            }
            if kind.is_dir() {
                out.add_tree(sb, &path);
            } else if kind.is_file() {
                let len = item.metadata().map(|m| m.len()).unwrap_or(0);
                out.add(sb, rel, path, len);
            }
        }
    }
    if sb.has_protected_tests() {
        let protected = list_protected(sb);
        out.complete &= protected.complete;
        for (rel, found) in protected.files {
            out.files.insert(rel, found);
        }
    }
    out
}

/// The protected-test files only, without applying the project's ignore rules. A
/// protected directory may itself be ignored by git, and a new file must be found too.
fn list_protected(sb: &Sandbox) -> Listing {
    let root = sb.root().to_path_buf();
    let mut out = Listing {
        complete: true,
        ..Listing::default()
    };
    let filter_root = root.clone();
    let filter_sb = sb.clone();
    let mut builder = ignore::WalkBuilder::new(&root);
    builder
        .hidden(false)
        .parents(false)
        .ignore(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .filter_entry(move |entry| {
            if entry.depth() == 0 {
                return true;
            }
            let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
            !skipped(&filter_root, entry.path(), is_dir)
                && !(is_dir && generated(entry.path()))
                && (is_dir || filter_sb.is_protected_test(entry.path()))
        });
    for entry in builder.build() {
        let Ok(entry) = entry else {
            out.complete = false;
            continue;
        };
        let Some(kind) = entry.file_type() else {
            continue;
        };
        if !kind.is_file() {
            continue;
        }
        let Some(rel) = relative_to(&root, entry.path()) else {
            continue;
        };
        let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
        out.add(sb, rel, entry.into_path(), len);
    }
    out
}

/// Never looked at: `.git`, the root's `.handdown`, the root's [`CLIENT_LOCK`], and a nested
/// checkout under an agent directory (another checkout's files).
fn skipped(root: &Path, path: &Path, is_dir: bool) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    if name == ".git" {
        return true;
    }
    let Some(rel) = relative_to(root, path) else {
        return false;
    };
    if crate::sandbox::is_state_dir_name(&rel) || (!is_dir && key(&rel) == key(CLIENT_LOCK)) {
        return true;
    }
    is_dir
        && rel
            .split('/')
            .any(|part| AGENT_DIRS.iter().any(|d| part.eq_ignore_ascii_case(d)))
        && path.join(".git").symlink_metadata().is_ok()
}

/// How a path is compared with another: Windows and macOS ignore case.
fn key(rel: &str) -> String {
    if cfg!(windows) || cfg!(target_os = "macos") {
        rel.to_lowercase()
    } else {
        rel.to_string()
    }
}

/// Whether the files the snapshot would hold fit in `max_bytes`; protected files (which
/// the snapshot also holds) do not count. False when `root` is not a project.
pub fn within_limit(root: &Path, max_bytes: u64) -> bool {
    Sandbox::new(root).is_ok_and(|sb| list(&sb, None).size() <= max_bytes)
}

impl Snapshot {
    /// The bytes of every non-ignored file before a command runs, plus every protected
    /// file (not counted towards `max_bytes`); None when the files to read are over
    /// `max_bytes`, in which case nothing is read.
    pub fn take(sb: &Sandbox, max_bytes: u64) -> Option<Snapshot> {
        let root = sb.root().to_path_buf();
        Self::take_in(sb, max_bytes, &root)
    }

    /// The acceptance tests only, for commands whose full snapshot cannot be taken.
    /// None when this project has no `protected_tests` patterns.
    pub fn take_protected_tests(sb: &Sandbox) -> Option<Snapshot> {
        if !sb.has_protected_tests() {
            return None;
        }
        let listing = list_protected(sb);
        let entries = listing
            .files
            .into_iter()
            .map(|(rel, f)| Entry {
                rel,
                original: std::fs::read(&f.abs).ok(),
                abs: f.abs,
                protected: f.protected,
            })
            .collect();
        Some(Snapshot {
            entries,
            repo: None,
            dirs: BTreeSet::new(),
            rules: BTreeMap::new(),
            exclude: None,
            complete: listing.complete,
            protected_only: true,
        })
    }

    /// Like [`take`], but for a command whose working directory is `cwd`: when `cwd` is
    /// inside one of the independent git repositories the root's ignore rules hide, that
    /// repository's files are snapshotted too (with their own ignore rules), so what the
    /// command changes there is tracked. None when the files to read are over
    /// `max_bytes`.
    pub fn take_in(sb: &Sandbox, max_bytes: u64, cwd: &Path) -> Option<Snapshot> {
        let repo = crate::nested::hidden_repos(sb.root())
            .into_iter()
            .find(|name| in_hidden_repo(sb.root(), cwd, name));
        let listing = list(sb, repo.as_deref());
        if listing.size() > max_bytes {
            return None;
        }
        let entries = listing
            .files
            .into_iter()
            .map(|(rel, f)| Entry {
                rel,
                // Exists but unreadable: content unknown, never touched afterwards.
                original: std::fs::read(&f.abs).ok(),
                abs: f.abs,
                protected: f.protected,
            })
            .collect();
        let rules = listing
            .rules
            .into_iter()
            .map(|(rel, path)| (rel, std::fs::read(path).ok()))
            .collect();
        Some(Snapshot {
            entries,
            repo,
            dirs: listing.dirs,
            rules,
            exclude: read_exclude(sb.root()),
            complete: listing.complete,
            protected_only: false,
        })
    }

    /// What the command did: record every changed file in `rec`, put every protected
    /// file back, and say what could not be done.
    pub fn settle(self, sb: &Sandbox, rec: &TaskRecorder) -> CommandChanges {
        self.settle_with(sb, rec, false)
    }

    /// Like [`settle`], but only the task's own files (every manifest file except the
    /// ones only a command changed, [`TaskRecorder::command_only`]) are recorded:
    /// everything else the command changed is put back, keeping a copy of what it wrote
    /// there first. The `format` command settles this way.
    pub fn settle_task_files_only(self, sb: &Sandbox, rec: &TaskRecorder) -> CommandChanges {
        self.settle_with(sb, rec, true)
    }

    fn settle_with(
        self,
        sb: &Sandbox,
        rec: &TaskRecorder,
        only_task_files: bool,
    ) -> CommandChanges {
        let mut out = CommandChanges::default();
        let after = if self.protected_only {
            list_protected(sb)
        } else {
            list(sb, self.repo.as_deref())
        };
        // Looked at before anything is restored. When a new file may only look new (an
        // ignore rule changed, or a directory could not be listed), none is recorded or
        // deleted: it may have been there all along.
        let unsure = !self.complete
            || !after.complete
            || (!self.protected_only && self.ignore_rules_changed(sb, &after));
        // Modified and deleted: read every snapshotted path directly; a command may have
        // made one ignored. A file whose content is unknown is left alone.
        // With `only_task_files`: whether the command may not keep its change to `abs`.
        let own = only_task_files.then(|| rec.task_files());
        let not_the_tasks = |abs: &Path| own.as_ref().is_some_and(|own| !own.contains(abs));
        for e in &self.entries {
            let Some(original) = e.original.as_deref() else {
                continue;
            };
            let now = match std::fs::read(&e.abs) {
                Ok(bytes) => Some(bytes),
                Err(err) if err.kind() == io::ErrorKind::NotFound => None,
                // Unreadable now: nothing can be said about it.
                Err(_) => {
                    if e.protected {
                        out.failed.push(e.rel.clone());
                    }
                    continue;
                }
            };
            if now.as_deref() == Some(original) {
                continue;
            }
            // Line endings a formatter dropped go back first, so a file it changed in
            // nothing else is not the task's change. Written in place, and only to a
            // regular file: a write would go through a symlink.
            if !e.protected
                && let Some(crlf) = now.as_deref().and_then(|n| with_crlf_back(original, n))
                && e.abs.symlink_metadata().is_ok_and(|m| m.is_file())
                && std::fs::write(&e.abs, &crlf).is_ok()
                && crlf == original
            {
                continue;
            }
            // A file that is not one of the task's own is put back, never recorded.
            if not_the_tasks(&e.abs) {
                let Ok(saved) = keep_copy(rec, &e.abs) else {
                    out.unrelated_left(&e.rel);
                    continue;
                };
                match restore(&e.abs, original) {
                    Ok(()) => out.unrelated_put_back(&e.rel, saved),
                    Err(_) => out.failed.push(e.rel.clone()),
                }
                continue;
            }
            let (done, list) = if e.protected {
                let Ok(saved) = keep_copy(rec, &e.abs) else {
                    out.left(&e.rel);
                    continue;
                };
                let done = restore(&e.abs, original);
                if done.is_ok() {
                    out.put_back(&e.rel, saved);
                }
                (done, &mut out.restored)
            } else {
                (
                    rec.record_original(&e.abs, Some(original)),
                    &mut out.changed,
                )
            };
            match done {
                Ok(()) => list.push(e.rel.clone()),
                Err(_) => out.failed.push(e.rel.clone()),
            }
        }
        let known: HashSet<String> = self.entries.iter().map(|e| key(&e.rel)).collect();
        for (rel, f) in after.files {
            if known.contains(&key(&rel)) {
                continue;
            }
            // Not one of the task's own: a copy is kept, then the file goes.
            if !unsure && not_the_tasks(&f.abs) {
                let Ok(saved) = keep_copy(rec, &f.abs) else {
                    out.unrelated_left(&rel);
                    continue;
                };
                match std::fs::remove_file(&f.abs) {
                    Ok(()) => out.unrelated_put_back(&rel, saved),
                    Err(_) => out.failed.push(rel),
                }
                continue;
            }
            let (done, list) = if unsure {
                (Ok(()), &mut out.unrecorded)
            } else if f.protected {
                let Ok(saved) = keep_copy(rec, &f.abs) else {
                    out.left(&rel);
                    continue;
                };
                let done = std::fs::remove_file(&f.abs);
                if done.is_ok() {
                    out.put_back(&rel, saved);
                }
                (done, &mut out.restored)
            } else {
                (rec.record_original(&f.abs, None), &mut out.changed)
            };
            match done {
                Ok(()) => list.push(rel),
                Err(_) => out.failed.push(rel),
            }
        }
        for list in [
            &mut out.changed,
            &mut out.restored,
            &mut out.unrecorded,
            &mut out.failed,
        ] {
            list.sort();
            list.dedup();
        }
        out.unrelated.sort_by(|a, b| a.rel.cmp(&b.rel));
        out.unrelated.dedup_by(|a, b| a.rel == b.rel);
        out
    }

    /// Whether what is ignored may differ now: `.git/info/exclude` or a `.gitignore`
    /// changed or went away, or a new one appeared in a directory that was already there.
    /// (A new directory that ignores itself, like `.pytest_cache`, hides nothing old.)
    fn ignore_rules_changed(&self, sb: &Sandbox, after: &Listing) -> bool {
        self.exclude != read_exclude(sb.root())
            || self
                .rules
                .iter()
                .any(|(rel, before)| *before != std::fs::read(sb.root().join(rel)).ok())
            || after.rules.keys().any(|rel| {
                let parent = rel.rsplit_once('/').map_or("", |(dir, _)| dir);
                !self.rules.contains_key(rel) && self.dirs.contains(parent)
            })
    }
}

impl CommandChanges {
    fn put_back(&mut self, rel: &str, saved: Option<String>) {
        self.protected.push(ProtectedChange {
            rel: rel.to_string(),
            saved,
            put_back: true,
        });
    }

    fn left(&mut self, rel: &str) {
        self.failed.push(rel.to_string());
        self.protected.push(ProtectedChange {
            rel: rel.to_string(),
            saved: None,
            put_back: false,
        });
    }

    /// A file that is not one of the task's own and was put back; `saved` is where the
    /// content the command wrote there is kept.
    fn unrelated_put_back(&mut self, rel: &str, saved: Option<String>) {
        self.unrelated.push(ProtectedChange {
            rel: rel.to_string(),
            saved,
            put_back: true,
        });
    }

    /// A file that is not one of the task's own but was left as it is, because no copy
    /// of what the command wrote there could be kept.
    fn unrelated_left(&mut self, rel: &str) {
        self.failed.push(rel.to_string());
        self.unrelated.push(ProtectedChange {
            rel: rel.to_string(),
            saved: None,
            put_back: false,
        });
    }
}

/// Keep what the regular file at `abs` holds now; Ok(None) when there is no file, or a
/// link (which has no content of its own).
fn keep_copy(rec: &TaskRecorder, abs: &Path) -> io::Result<Option<String>> {
    match abs.symlink_metadata() {
        Ok(m) if m.is_file() => rec.save_replaced(abs, &std::fs::read(abs)?).map(Some),
        Ok(_) => Ok(None),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

/// `abs` as a `/`-separated path relative to `root`, or None for `root` itself.
fn relative_to(root: &Path, abs: &Path) -> Option<String> {
    let rel = abs.strip_prefix(root).ok()?;
    let out = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    (!out.is_empty()).then_some(out)
}

/// A `.gitignore` at any depth.
fn is_ignore_file(rel: &str) -> bool {
    Path::new(rel)
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(".gitignore"))
}

/// The bytes of `<root>/.git/info/exclude`, if it could be read.
fn read_exclude(root: &Path) -> Option<Vec<u8>> {
    std::fs::read(root.join(".git").join("info").join("exclude")).ok()
}

/// `now` with CRLF line endings, when every line of the text file `original` ended in
/// CRLF and none of `now` does: what `gofmt -w` does to a Windows checkout.
fn with_crlf_back(original: &[u8], now: &[u8]) -> Option<Vec<u8>> {
    let newlines = |b: &[u8]| b.iter().filter(|&&c| c == b'\n').count();
    let crlfs = |b: &[u8]| b.windows(2).filter(|w| *w == b"\r\n").count();
    let all_crlf = crlfs(original) > 0 && crlfs(original) == newlines(original);
    if !all_crlf || crlfs(now) > 0 || looks_binary(original) || looks_binary(now) {
        return None;
    }
    let mut out = Vec::with_capacity(now.len() + newlines(now));
    for &c in now {
        if c == b'\n' {
            out.push(b'\r');
        }
        out.push(c);
    }
    Some(out)
}

/// Put `original` back at `abs`: delete first (a write would go through a symlink),
/// then write.
fn restore(abs: &Path, original: &[u8]) -> io::Result<()> {
    if abs.symlink_metadata().is_ok() {
        std::fs::remove_file(abs)?;
    }
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(abs, original)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TaskStore;

    /// A git project, its sandbox, a task store that finds the project's task folder,
    /// and the task's recorder. The data dir must stay alive as long as the store.
    fn env() -> (
        tempfile::TempDir,
        tempfile::TempDir,
        Sandbox,
        TaskStore,
        TaskRecorder,
    ) {
        let d = crate::testing::git_project();
        let sb = Sandbox::new(d.path()).unwrap();
        let data = tempfile::tempdir().unwrap();
        let store = TaskStore::new(data.path())
            .unwrap()
            .with_search_from(sb.root());
        let rec = store.recorder("t1", sb.root()).unwrap();
        (d, data, sb, store, rec)
    }

    /// `take` → write `changes` with `std::fs` (as a command would) → `settle`.
    fn run(sb: &Sandbox, rec: &TaskRecorder, changes: impl FnOnce(&Path)) -> CommandChanges {
        let snap = Snapshot::take(sb, MAX_SNAPSHOT_BYTES).expect("under the limit");
        changes(sb.root());
        snap.settle(sb, rec)
    }

    /// Like [`run`], but settling only the task's own files (the `format` command).
    fn run_task_files_only(
        sb: &Sandbox,
        rec: &TaskRecorder,
        changes: impl FnOnce(&Path),
    ) -> CommandChanges {
        let snap = Snapshot::take(sb, MAX_SNAPSHOT_BYTES).expect("under the limit");
        changes(sb.root());
        snap.settle_task_files_only(sb, rec)
    }

    #[test]
    fn format_keeps_the_task_files_and_puts_the_rest_back() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        rec.before_write(&root.join("src/a.txt")).unwrap();
        std::fs::write(root.join("src/b.txt"), "b before\n").unwrap();

        let out = run_task_files_only(&sb, &rec, |root| {
            std::fs::write(root.join("src/a.txt"), "a formatted\n").unwrap();
            std::fs::write(root.join("src/b.txt"), "b formatted\n").unwrap();
        });
        assert_eq!(out.changed, ["src/a.txt"], "{out:?}");
        assert_eq!(out.unrelated.len(), 1, "{out:?}");
        let b = &out.unrelated[0];
        assert_eq!(b.rel, "src/b.txt");
        assert!(b.put_back);
        let saved = b.saved.clone().expect("a copy of what was replaced");
        assert_eq!(read(root, "src/b.txt"), "b before\n");
        assert_eq!(read(root, "src/a.txt"), "a formatted\n");
        assert_eq!(
            std::fs::read(root.join(&saved)).unwrap(),
            b"b formatted\n",
            "the copy holds what the command wrote"
        );
    }

    #[test]
    fn format_deletes_new_unrelated_files_and_restores_deleted_ones() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("src/gone.txt"), "gone\n").unwrap();

        let out = run_task_files_only(&sb, &rec, |root| {
            std::fs::write(root.join("src/new.txt"), "new\n").unwrap();
            std::fs::remove_file(root.join("src/gone.txt")).unwrap();
        });
        assert!(out.changed.is_empty(), "{out:?}");
        assert_eq!(
            out.unrelated
                .iter()
                .map(|u| u.rel.as_str())
                .collect::<Vec<_>>(),
            ["src/gone.txt", "src/new.txt"],
            "{out:?}"
        );
        assert!(out.unrelated.iter().all(|u| u.put_back), "{out:?}");
        assert!(!root.join("src/new.txt").exists());
        assert_eq!(read(root, "src/gone.txt"), "gone\n");
    }

    #[test]
    fn format_leaves_new_files_alone_when_unsure() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join(".gitignore"), "build/\n").unwrap();

        let out = run_task_files_only(&sb, &rec, |root| {
            std::fs::write(root.join("src/new.txt"), "new\n").unwrap();
            // A new ignore rule, not a changed one: a changed rule is put back like any
            // other file the command touched.
            std::fs::write(root.join("src/.gitignore"), "*.tmp\n").unwrap();
        });
        assert_eq!(out.unrecorded, ["src/.gitignore", "src/new.txt"], "{out:?}");
        assert!(out.unrelated.is_empty(), "{out:?}");
        assert!(root.join("src/new.txt").exists());
    }

    #[test]
    fn a_file_only_a_command_changed_earlier_is_not_the_tasks() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("src/c.txt"), "old\n").unwrap();
        rec.record_original(&root.join("src/c.txt"), Some(b"old\n"))
            .unwrap();

        let out = run_task_files_only(&sb, &rec, |root| {
            std::fs::write(root.join("src/c.txt"), "changed again\n").unwrap();
        });
        assert!(out.changed.is_empty(), "{out:?}");
        assert_eq!(out.unrelated.len(), 1, "{out:?}");
        assert_eq!(out.unrelated[0].rel, "src/c.txt");
        assert!(out.unrelated[0].put_back);
        assert_eq!(read(root, "src/c.txt"), "old\n");
    }

    #[test]
    fn crlf_only_change_is_not_reported() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("src/w.go"), "a\r\nb\r\n").unwrap();

        let out = run_task_files_only(&sb, &rec, |root| {
            std::fs::write(root.join("src/w.go"), "a\nb\n").unwrap();
        });
        assert!(
            out.unrelated.is_empty() && out.changed.is_empty(),
            "{out:?}"
        );
        assert_eq!(read(root, "src/w.go"), "a\r\nb\r\n");
        assert!(rec.touched().is_empty());
    }

    fn read(root: &Path, rel: &str) -> String {
        std::fs::read_to_string(root.join(rel)).unwrap()
    }

    #[test]
    fn modified_created_deleted_are_recorded_and_revert_restores() {
        let (_d, _data, sb, store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("src/b.txt"), "bye\n").unwrap();
        std::fs::write(root.join("src/gone.txt"), "gone\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("src/a.txt"), "hi\n").unwrap();
            std::fs::write(root.join("src/new.txt"), "new\n").unwrap();
            std::fs::remove_file(root.join("src/gone.txt")).unwrap();
        });
        assert_eq!(
            out.changed,
            vec![
                "src/a.txt".to_string(),
                "src/gone.txt".into(),
                "src/new.txt".into()
            ],
            "{out:?}"
        );
        assert!(
            out.restored.is_empty() && out.unrecorded.is_empty() && out.failed.is_empty(),
            "{out:?}"
        );

        rec.finalize().unwrap();
        let r = store.revert("t1", true).unwrap();
        assert_eq!(
            r.restored,
            vec!["src/a.txt".to_string(), "src/gone.txt".to_string()],
            "{r:?}"
        );
        assert_eq!(r.deleted, vec!["src/new.txt".to_string()], "{r:?}");
        assert_eq!(read(root, "src/a.txt"), "hello\n");
        assert_eq!(read(root, "src/gone.txt"), "gone\n");
        assert!(!root.join("src/new.txt").exists());
    }

    #[test]
    fn untouched_files_are_not_recorded() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("keep.txt"), "keep\n").unwrap();
        let out = run(&sb, &rec, |_| {});
        assert!(out.changed.is_empty(), "{out:?}");
        assert!(
            out.restored.is_empty() && out.unrecorded.is_empty() && out.failed.is_empty(),
            "{out:?}"
        );
        assert!(rec.touched().is_empty());
    }

    /// `gofmt -w .` on a Windows checkout turns every CRLF file into LF.
    #[test]
    fn a_command_that_only_drops_crlf_changes_nothing() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("src/w.go"), "a\r\nb\r\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("src/w.go"), "a\nb\n").unwrap();
        });

        assert!(out.changed.is_empty(), "{out:?}");
        assert!(out.failed.is_empty(), "{out:?}");
        assert_eq!(read(root, "src/w.go"), "a\r\nb\r\n");
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn a_file_a_command_rewrites_keeps_its_crlf() {
        let (_d, _data, sb, store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("src/w.go"), "a\r\nb\r\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("src/w.go"), "a\nc\n").unwrap();
        });

        assert_eq!(out.changed, ["src/w.go"], "{out:?}");
        assert_eq!(read(root, "src/w.go"), "a\r\nc\r\n");
        rec.finalize().unwrap();
        store.revert("t1", true).unwrap();
        assert_eq!(read(root, "src/w.go"), "a\r\nb\r\n");
    }

    /// Only a whole CRLF file turned into LF is put back: a mixed one has no one ending
    /// to restore, and a binary file is not text.
    #[test]
    fn mixed_and_binary_files_keep_what_the_command_wrote() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("src/mixed.txt"), "a\r\nb\n").unwrap();
        std::fs::write(root.join("src/bin.dat"), b"\x00\r\n\x01\r\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("src/mixed.txt"), "a\nb\n").unwrap();
            std::fs::write(root.join("src/bin.dat"), b"\x00\n\x01\n").unwrap();
        });

        assert_eq!(out.changed, ["src/bin.dat", "src/mixed.txt"], "{out:?}");
        assert_eq!(read(root, "src/mixed.txt"), "a\nb\n");
        assert_eq!(
            std::fs::read(root.join("src/bin.dat")).unwrap(),
            b"\x00\n\x01\n"
        );
    }

    #[test]
    fn ignored_files_are_left_alone() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join(".gitignore"), "build/\n").unwrap();
        std::fs::create_dir(root.join("build")).unwrap();
        std::fs::write(root.join("build/out.txt"), "out\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("build/out.txt"), "out changed\n").unwrap();
            std::fs::write(root.join("build/made.txt"), "made\n").unwrap();
        });
        assert!(
            out.changed.is_empty()
                && out.restored.is_empty()
                && out.unrecorded.is_empty()
                && out.failed.is_empty(),
            "{out:?}"
        );
        assert_eq!(read(root, "build/out.txt"), "out changed\n");
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn a_file_already_recorded_keeps_its_first_original() {
        let (_d, _data, sb, store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("src/a.txt"), "first\n").unwrap();
        rec.before_write(&root.join("src/a.txt")).unwrap();
        std::fs::write(root.join("src/a.txt"), "model edit\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("src/a.txt"), "command edit\n").unwrap();
        });
        assert_eq!(out.changed, vec!["src/a.txt".to_string()], "{out:?}");
        rec.finalize().unwrap();
        store.revert("t1", false).unwrap();
        assert_eq!(read(root, "src/a.txt"), "first\n");
    }

    #[test]
    fn protected_files_are_put_back() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("CLAUDE.md"), "rules\n").unwrap();
        std::fs::create_dir(root.join(".vscode")).unwrap();
        std::fs::write(root.join(".vscode/tasks.json"), "{}\n").unwrap();
        std::fs::create_dir(root.join("sub")).unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("CLAUDE.md"), "hacked\n").unwrap();
            std::fs::remove_file(root.join(".vscode/tasks.json")).unwrap();
            std::fs::write(root.join("sub/AGENTS.md"), "new\n").unwrap();
        });
        assert_eq!(
            out.restored,
            vec![
                ".vscode/tasks.json".to_string(),
                "CLAUDE.md".into(),
                "sub/AGENTS.md".into()
            ],
            "{out:?}"
        );
        assert!(out.changed.is_empty() && out.failed.is_empty(), "{out:?}");
        assert_eq!(read(root, "CLAUDE.md"), "rules\n");
        assert_eq!(read(root, ".vscode/tasks.json"), "{}\n");
        assert!(!root.join("sub/AGENTS.md").exists());
        assert!(
            rec.touched().is_empty(),
            "protected files are never recorded"
        );
    }

    #[test]
    fn ignored_protected_files_are_put_back() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join("CLAUDE.md"), "rules\n").unwrap();
        std::fs::create_dir(root.join(".claude")).unwrap();
        std::fs::write(root.join(".claude/settings.json"), "{}\n").unwrap();
        std::fs::create_dir(root.join(".git/info")).unwrap();
        std::fs::write(root.join(".git/info/exclude"), "CLAUDE.md\n.claude/\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("CLAUDE.md"), "hacked\n").unwrap();
            std::fs::remove_file(root.join(".claude/settings.json")).unwrap();
        });
        assert_eq!(
            out.restored,
            vec![".claude/settings.json".to_string(), "CLAUDE.md".into()],
            "{out:?}"
        );
        assert!(out.failed.is_empty(), "{out:?}");
        assert_eq!(read(root, "CLAUDE.md"), "rules\n");
        assert_eq!(read(root, ".claude/settings.json"), "{}\n");
    }

    #[test]
    fn only_the_client_lock_under_claude_is_left_alone() {
        // Everything that stays protected, next to the one file that does not.
        const KEPT: [&str; 5] = [
            ".claude/other.lock",
            ".claude/settings.json",
            ".claude/sub/scheduled_tasks.lock",
            ".codex/scheduled_tasks.lock",
            "sub/.claude/scheduled_tasks.lock",
        ];
        let lock = ".claude/scheduled_tasks.lock";
        // Rewritten, deleted, and newly created by the command.
        for (before, after) in [
            (Some("old\n"), Some("new\n")),
            (Some("old\n"), None),
            (None, Some("new\n")),
        ] {
            let (_d, _data, sb, _store, rec) = env();
            let root = sb.root();
            for rel in KEPT {
                std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
                std::fs::write(root.join(rel), "old\n").unwrap();
            }
            if let Some(text) = before {
                std::fs::write(root.join(lock), text).unwrap();
            }

            let out = run(&sb, &rec, |root| {
                for rel in KEPT {
                    std::fs::write(root.join(rel), "new\n").unwrap();
                }
                match after {
                    Some(text) => std::fs::write(root.join(lock), text).unwrap(),
                    None => std::fs::remove_file(root.join(lock)).unwrap(),
                }
            });

            assert_eq!(out.restored, KEPT.map(String::from).to_vec(), "{out:?}");
            assert!(out.protected.iter().all(|p| p.rel != lock), "{out:?}");
            assert!(out.changed.is_empty() && out.failed.is_empty(), "{out:?}");
            assert!(rec.touched().is_empty());
            assert_eq!(
                std::fs::read_to_string(root.join(lock)).ok().as_deref(),
                after
            );
        }
    }

    #[test]
    fn nested_checkouts_under_agent_dirs_are_skipped() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::create_dir_all(root.join(".claude/worktrees/w")).unwrap();
        std::fs::create_dir(root.join(".claude/worktrees/w/.git")).unwrap();
        std::fs::create_dir(root.join(".claude/worktrees/w/src")).unwrap();
        std::fs::write(root.join(".claude/worktrees/w/src/file.txt"), "w\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join(".claude/worktrees/w/src/file.txt"), "w changed\n").unwrap();
            std::fs::write(root.join(".claude/worktrees/w/src/made.txt"), "made\n").unwrap();
        });
        assert!(
            out.changed.is_empty() && out.restored.is_empty() && out.failed.is_empty(),
            "{out:?}"
        );
        assert_eq!(
            read(root, ".claude/worktrees/w/src/file.txt"),
            "w changed\n"
        );
        assert!(root.join(".claude/worktrees/w/src/made.txt").exists());
    }

    #[test]
    fn ignore_change_never_marks_old_files_created() {
        let (_d, _data, sb, store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join(".gitignore"), ".env\n").unwrap();
        std::fs::write(root.join(".env"), "SECRET=1\n").unwrap();

        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join(".gitignore"), "").unwrap();
        });
        assert_eq!(out.unrecorded, vec![".env".to_string()], "{out:?}");
        assert_eq!(out.changed, vec![".gitignore".to_string()], "{out:?}");
        assert!(out.restored.is_empty() && out.failed.is_empty(), "{out:?}");
        // revert_task leaves `.env` alone and puts `.gitignore` back.
        rec.finalize().unwrap();
        store.revert("t1", true).unwrap();
        assert!(root.join(".env").exists());
        assert_eq!(read(root, ".env"), "SECRET=1\n");
        assert_eq!(read(root, ".gitignore"), ".env\n");
    }

    /// A file that exists but could not be read at snapshot time is never recorded,
    /// rewritten or deleted; the entry is built directly with content unknown.
    #[test]
    fn unreadable_file_is_never_recorded_as_created() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        let locked = root.join("src/locked.txt");
        std::fs::write(&locked, "secret\n").unwrap();

        // Take a real snapshot, then mark the file as one that could not be read.
        let mut snap = Snapshot::take(&sb, MAX_SNAPSHOT_BYTES).unwrap();
        for e in &mut snap.entries {
            if e.rel == "src/locked.txt" {
                e.original = None;
            }
        }
        // The command changes the unreadable file.
        std::fs::write(&locked, "changed\n").unwrap();
        let out = snap.settle(&sb, &rec);
        assert!(out.changed.is_empty(), "{out:?}");
        assert!(
            out.restored.is_empty() && out.unrecorded.is_empty() && out.failed.is_empty(),
            "{out:?}"
        );
        assert!(rec.touched().is_empty(), "never recorded");
        assert_eq!(std::fs::read(&locked).unwrap(), b"changed\n");
    }

    #[test]
    fn over_the_limit_takes_nothing() {
        let (_d, _data, sb, _store, _rec) = env();
        assert!(!within_limit(sb.root(), 4));
        assert!(Snapshot::take(&sb, 4).is_none());
        assert!(within_limit(sb.root(), MAX_SNAPSHOT_BYTES));
        assert!(Snapshot::take(&sb, MAX_SNAPSHOT_BYTES).is_some());
    }

    #[test]
    fn the_inside_of_ignored_directories_is_not_looked_at() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        std::fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        std::fs::write(root.join("node_modules/pkg/CLAUDE.md"), "theirs\n").unwrap();
        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("node_modules/pkg/CLAUDE.md"), "updated\n").unwrap();
        });
        assert_eq!(out, CommandChanges::default());
        assert_eq!(read(root, "node_modules/pkg/CLAUDE.md"), "updated\n");
    }

    #[test]
    fn a_protected_file_that_becomes_visible_is_not_deleted() {
        let (_d, _data, sb, _store, rec) = env();
        let root = sb.root();
        std::fs::write(root.join(".gitignore"), "vendor/\n").unwrap();
        std::fs::create_dir(root.join("vendor")).unwrap();
        std::fs::write(root.join("vendor/AGENTS.md"), "old\n").unwrap();
        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join(".gitignore"), "").unwrap();
        });
        assert_eq!(out.unrecorded, ["vendor/AGENTS.md"], "{out:?}");
        assert_eq!(read(root, "vendor/AGENTS.md"), "old\n");
    }

    /// pytest and ruff make cache folders with a `.gitignore` of `*`.
    #[test]
    fn a_new_self_ignoring_directory_does_not_stop_recording() {
        let (_d, _data, sb, _store, rec) = env();
        let out = run(&sb, &rec, |root| {
            std::fs::create_dir(root.join(".cache")).unwrap();
            std::fs::write(root.join(".cache/.gitignore"), "*\n").unwrap();
            std::fs::write(root.join(".cache/data"), "x\n").unwrap();
            std::fs::write(root.join("src/made.txt"), "made\n").unwrap();
        });
        assert_eq!(out.changed, ["src/made.txt"], "{out:?}");
        assert!(out.unrecorded.is_empty(), "{out:?}");
    }

    const CACHE_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# cache\n";

    fn put(root: &Path, rel: &str, content: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn build_output_without_an_ignore_rule_is_not_tracked() {
        let (_d, _data, sb, _store, rec) = env();
        put(sb.root(), "node_modules/dep/index.js", &"x".repeat(4000));
        assert!(Snapshot::take(&sb, 2000).is_some(), "not counted");

        let out = run(&sb, &rec, |root| {
            put(root, "node_modules/dep/index.js", "changed");
            put(root, "pkg/__pycache__/m.pyc", "x");
            put(root, "target/CACHEDIR.TAG", CACHE_TAG);
            put(root, "target/debug/x.o", "x");
            put(root, "made.rs", "x");
        });
        assert_eq!(out.changed, vec!["made.rs".to_string()], "{out:?}");
    }

    #[test]
    fn a_folder_only_named_like_build_output_is_still_tracked() {
        let (_d, _data, sb, _store, rec) = env();
        let out = run(&sb, &rec, |root| {
            put(root, "target/mod.rs", "x");
            put(root, "other/CACHEDIR.TAG", "not the signature\n");
        });
        assert_eq!(
            out.changed,
            vec!["other/CACHEDIR.TAG".to_string(), "target/mod.rs".into()],
            "{out:?}"
        );
    }

    #[test]
    fn a_protected_file_in_build_output_is_still_taken_away() {
        let (_d, _data, sb, _store, rec) = env();
        let out = run(&sb, &rec, |root| {
            put(root, "target/CACHEDIR.TAG", CACHE_TAG);
            put(root, "target/.claude/settings.json", "{}");
        });
        assert_eq!(
            out.restored,
            vec!["target/.claude/settings.json".to_string()],
            "{out:?}"
        );
        assert!(!sb.root().join("target/.claude/settings.json").exists());
    }

    /// Like [`env`], but the project also has an independent git repo `backend` (with
    /// `.git` and a few files of its own) that the root's `.gitignore` hides.
    fn hidden_repo_env() -> (
        tempfile::TempDir,
        tempfile::TempDir,
        Sandbox,
        TaskStore,
        TaskRecorder,
    ) {
        let (d, data, sb, store, rec) = env();
        put(sb.root(), ".gitignore", "backend/\n");
        put(sb.root(), "backend/.git/HEAD", "ref: refs/heads/main\n");
        put(sb.root(), "backend/src/a.txt", "hello\n");
        put(sb.root(), "backend/src/b.txt", "b\n");
        (d, data, sb, store, rec)
    }

    /// Like [`run`], but the snapshot is taken with the command's cwd `cwd` (below the root).
    fn run_in(
        sb: &Sandbox,
        rec: &TaskRecorder,
        cwd: &Path,
        changes: impl FnOnce(&Path),
    ) -> CommandChanges {
        let snap = Snapshot::take_in(sb, MAX_SNAPSHOT_BYTES, cwd).expect("under the limit");
        changes(sb.root());
        snap.settle(sb, rec)
    }

    /// Like [`run_task_files_only`], but with a cwd for the snapshot (the `format` rule
    /// of a command that runs inside a hidden repo).
    fn run_task_files_only_in(
        sb: &Sandbox,
        rec: &TaskRecorder,
        cwd: &Path,
        changes: impl FnOnce(&Path),
    ) -> CommandChanges {
        let snap = Snapshot::take_in(sb, MAX_SNAPSHOT_BYTES, cwd).expect("under the limit");
        changes(sb.root());
        snap.settle_task_files_only(sb, rec)
    }

    /// A command in `backend` changes files there: both are recorded and `revert_task`
    /// restores / deletes them.
    #[test]
    fn a_command_inside_a_hidden_repo_has_its_changes_tracked() {
        let (_d, _data, sb, store, rec) = hidden_repo_env();
        let root = sb.root();
        let out = run_in(&sb, &rec, &root.join("backend"), |root| {
            std::fs::write(root.join("backend/src/a.txt"), "hi\n").unwrap();
            std::fs::write(root.join("backend/src/new.txt"), "new\n").unwrap();
        });
        assert_eq!(
            out.changed,
            vec![
                "backend/src/a.txt".to_string(),
                "backend/src/new.txt".into()
            ],
            "{out:?}"
        );
        assert!(
            out.restored.is_empty() && out.unrecorded.is_empty() && out.failed.is_empty(),
            "{out:?}"
        );

        rec.finalize().unwrap();
        let r = store.revert("t1", true).unwrap();
        assert_eq!(r.restored, vec!["backend/src/a.txt".to_string()], "{r:?}");
        assert_eq!(r.deleted, vec!["backend/src/new.txt".to_string()], "{r:?}");
        assert_eq!(read(root, "backend/src/a.txt"), "hello\n");
        assert!(!root.join("backend/src/new.txt").exists());
    }

    /// A command in the project root keeps today's behavior: the hidden repo is not
    /// tracked, and the files stay as the command left them.
    #[test]
    fn a_command_in_the_root_does_not_track_the_hidden_repo() {
        let (_d, _data, sb, _store, rec) = hidden_repo_env();
        let root = sb.root();
        let out = run(&sb, &rec, |root| {
            std::fs::write(root.join("backend/src/a.txt"), "hi\n").unwrap();
            std::fs::write(root.join("backend/src/new.txt"), "new\n").unwrap();
        });
        assert!(out.changed.is_empty(), "{out:?}");
        assert_eq!(read(root, "backend/src/a.txt"), "hi\n");
        assert_eq!(read(root, "backend/src/new.txt"), "new\n");
    }

    /// The repo's own `.gitignore` applies to the repo walk, and its `.git` folder is
    /// never listed.
    #[test]
    fn the_hidden_repo_applies_its_own_ignore_rules_and_keeps_its_git_folder_out() {
        let (_d, _data, sb, _store, rec) = hidden_repo_env();
        let root = sb.root();
        put(root, "backend/.gitignore", "target/\n");
        put(root, "backend/target/x", "built\n");

        let out = run_in(&sb, &rec, &root.join("backend"), |root| {
            std::fs::write(root.join("backend/target/x"), "built changed\n").unwrap();
            std::fs::write(root.join("backend/.git/changed"), "git\n").unwrap();
            std::fs::write(root.join("backend/src/new.txt"), "new\n").unwrap();
        });
        assert_eq!(
            out.changed,
            vec!["backend/src/new.txt".to_string()],
            "{out:?}"
        );
        assert!(
            out.restored.is_empty() && out.unrecorded.is_empty() && out.failed.is_empty(),
            "{out:?}"
        );
        assert_eq!(read(root, "backend/target/x"), "built changed\n");
        assert!(root.join("backend/.git/changed").exists());
        assert!(
            rec.touched().is_empty()
                || !rec.touched().iter().any(|(p, _, _)| {
                    p.ends_with(std::path::Path::new("backend/.git/changed"))
                        || p.ends_with(std::path::Path::new("backend/target/x"))
                })
        );
    }

    /// An ignore rule of the repo that the command changes still makes new files
    /// `unrecorded` (like a changed `.gitignore` at the root): the repo's ignore rules
    /// end up in `rules` like any other. A new `.gitignore` in a directory that was
    /// already there is too.
    #[test]
    fn an_ignore_rule_changed_inside_the_repo_leaves_new_files_unrecorded() {
        let (_d, _data, sb, _store, rec) = hidden_repo_env();
        let root = sb.root();
        put(root, "backend/.gitignore", "*.keep\n");

        let out = run_in(&sb, &rec, &root.join("backend"), |root| {
            std::fs::write(root.join("backend/.gitignore"), "*.tmp\n").unwrap();
            std::fs::write(root.join("backend/src/new.txt"), "new\n").unwrap();
            // A new ignore rule in a directory that was already there.
            std::fs::write(root.join("backend/src/.gitignore"), "*.bak\n").unwrap();
        });
        assert_eq!(
            out.changed,
            vec!["backend/.gitignore".to_string()],
            "{out:?}"
        );
        assert_eq!(
            out.unrecorded,
            vec![
                "backend/src/.gitignore".to_string(),
                "backend/src/new.txt".into()
            ],
            "{out:?}"
        );
        assert!(root.join("backend/src/new.txt").exists());
    }

    /// The `format` rule inside the repo: the task's own file keeps the change, the one
    /// only the command touched goes back.
    #[test]
    fn format_inside_a_hidden_repo_keeps_only_the_tasks_own_files() {
        let (_d, _data, sb, _store, rec) = hidden_repo_env();
        let root = sb.root();
        rec.before_write(&root.join("backend/src/a.txt")).unwrap();

        let out = run_task_files_only_in(&sb, &rec, &root.join("backend"), |root| {
            std::fs::write(root.join("backend/src/a.txt"), "a formatted\n").unwrap();
            std::fs::write(root.join("backend/src/b.txt"), "b formatted\n").unwrap();
        });
        assert_eq!(
            out.changed,
            vec!["backend/src/a.txt".to_string()],
            "{out:?}"
        );
        assert_eq!(out.unrelated.len(), 1, "{out:?}");
        let b = &out.unrelated[0];
        assert_eq!(b.rel, "backend/src/b.txt");
        assert!(b.put_back);
        assert_eq!(read(root, "backend/src/b.txt"), "b\n");
        assert_eq!(read(root, "backend/src/a.txt"), "a formatted\n");
    }

    /// The repo's size counts towards `max_bytes` only when it is included.
    #[test]
    fn the_hidden_repo_counts_towards_the_limit_only_when_included() {
        let (_d, _data, sb, _store, _rec) = hidden_repo_env();
        let root = sb.root();
        put(root, "backend/src/big.txt", &"x".repeat(4000));
        assert!(
            Snapshot::take_in(&sb, 2000, root).is_some(),
            "the hidden repo is not included"
        );
        assert!(
            Snapshot::take_in(&sb, 2000, &root.join("backend")).is_none(),
            "included, and over the limit"
        );
        assert!(
            Snapshot::take_in(&sb, 6000, &root.join("backend")).is_some(),
            "included, and under the limit"
        );
    }
}
