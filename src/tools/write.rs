//! edit_file (exact search/replace) and create_file. Both snapshot before writing.

use super::read::human_size;
use super::{MAX_MOVE_BYTES, ToolError, looks_binary};
use crate::sandbox::Sandbox;
use crate::store::TaskRecorder;

/// One `edit_file` call takes at most this many edits.
pub const MAX_EDITS: usize = 50;

/// One replacement of an `edit_file` call: `old_text` -> `new_text` in one file, or every
/// occurrence of it when `replace_all` is set.
#[derive(Debug, Clone)]
pub struct FileEdit {
    pub path: String,
    pub old_text: String,
    pub new_text: String,
    pub replace_all: bool,
}

pub fn edit_file(
    sb: &Sandbox,
    rec: &TaskRecorder,
    path: &str,
    old_text: &str,
    new_text: &str,
) -> Result<String, ToolError> {
    edit_file_many(sb, rec, path, &[(old_text, new_text)])
}

/// Applies every edit in order to one file (all or nothing): the file is written once,
/// after all of them succeeded.
pub fn edit_file_many(
    sb: &Sandbox,
    rec: &TaskRecorder,
    path: &str,
    edits: &[(&str, &str)],
) -> Result<String, ToolError> {
    edit_files(
        sb,
        rec,
        &edits
            .iter()
            .map(|(old_text, new_text)| FileEdit {
                path: path.to_string(),
                old_text: (*old_text).to_string(),
                new_text: (*new_text).to_string(),
                replace_all: false,
            })
            .collect::<Vec<_>>(),
    )
}

/// One file and its edits, in the order they first appeared.
struct FileEdits<'a> {
    /// The path as first given, for messages.
    path: String,
    abs: std::path::PathBuf,
    /// `(1-based position in the call, the edit)`.
    items: Vec<(usize, &'a FileEdit)>,
}

/// A checked file waiting to be written.
struct PendingWrite {
    abs: std::path::PathBuf,
    original: Vec<u8>,
    content: String,
}

/// One file of the result: its path, how many places were replaced, the -/+ line counts.
struct FileResult {
    path: String,
    replaced: usize,
    removed: usize,
    added: usize,
}

/// Edits several files in one call: every item is applied to the files in order (items of
/// the same file see the results of the earlier ones), and nothing is written until every
/// item matched. A write that fails part way restores the files already written.
pub fn edit_files(
    sb: &Sandbox,
    rec: &TaskRecorder,
    edits: &[FileEdit],
) -> Result<String, ToolError> {
    if edits.is_empty() {
        return Err(ToolError::Invalid(
            "edits is empty; give at least one {old_text, new_text} edit".into(),
        ));
    }
    if edits.len() > MAX_EDITS {
        return Err(ToolError::Invalid(format!(
            "edits has {} items; max {MAX_EDITS} edits per call",
            edits.len()
        )));
    }
    // Group by the resolved absolute path (`a.txt` and `./a.txt` are one file), in the
    // order the files first appear.
    let mut files: Vec<FileEdits<'_>> = Vec::new();
    for (i, e) in edits.iter().enumerate() {
        let abs = sb.resolve(&e.path)?;
        match files.iter_mut().find(|f| f.abs == abs) {
            Some(f) => f.items.push((i + 1, e)),
            None => files.push(FileEdits {
                path: e.path.clone(),
                abs,
                items: vec![(i + 1, e)],
            }),
        }
    }
    // First pass: every file passes the checks and every item matches. Nothing is written.
    let mut writes: Vec<PendingWrite> = Vec::with_capacity(files.len());
    let mut results: Vec<FileResult> = Vec::with_capacity(files.len());
    for f in &files {
        sb.check_writable(&f.path, &f.abs)?;
        let original = std::fs::read(&f.abs)?;
        if looks_binary(&original) {
            return Err(ToolError::Binary(f.path.clone()));
        }
        let mut content = String::from_utf8(original.clone()).map_err(|_| {
            ToolError::Invalid(format!(
                "'{}' is not valid UTF-8; it cannot be edited",
                f.path
            ))
        })?;
        let mut result = FileResult {
            path: sb.relative(&f.abs),
            replaced: 0,
            removed: 0,
            added: 0,
        };
        for (i, e) in &f.items {
            // Each place is replaced once; the new text is not rescanned.
            let (next, n) = apply_edit(&content, &f.path, e).map_err(|err| {
                // With one item the message stays exactly as a single edit_file always was.
                if edits.len() == 1 {
                    return err;
                }
                ToolError::Invalid(format!("edit {i} of {} ({}): {err}", edits.len(), f.path))
            })?;
            content = next;
            result.replaced += n;
            result.removed += e.old_text.lines().count() * n;
            result.added += e.new_text.lines().count() * n;
        }
        writes.push(PendingWrite {
            abs: f.abs.clone(),
            original,
            content,
        });
        results.push(result);
    }
    // Second pass: snapshot every file, then write. A failed write puts back the files
    // written so far, the failed one included (it may be half written).
    for p in &writes {
        rec.before_write(&p.abs)?;
    }
    for (i, p) in writes.iter().enumerate() {
        if let Err(e) = std::fs::write(&p.abs, p.content.as_bytes()) {
            restore(&writes[..=i]);
            return Err(e.into());
        }
    }
    for p in &writes {
        rec.wrote(&p.abs);
    }
    // The one file with one replacement keeps the message a single edit_file always gave.
    if let [r] = &results[..]
        && edits.len() == 1
        && r.replaced == 1
    {
        return Ok(format!(
            "edited {}: -{} +{} lines",
            r.path, r.removed, r.added
        ));
    }
    let (removed, added) = results
        .iter()
        .fold((0, 0), |(r, a), x| (r + x.removed, a + x.added));
    let list = results
        .iter()
        .map(|r| format!("{} ({})", r.path, r.replaced))
        .collect::<Vec<_>>()
        .join(", ");
    let n = results.len();
    let word = if n == 1 { "file" } else { "files" };
    Ok(format!(
        "edited {n} {word}: {list}; -{removed} +{added} lines"
    ))
}

/// Writes the original bytes back, after a failed write.
fn restore(writes: &[PendingWrite]) {
    for p in writes {
        let _ = std::fs::write(&p.abs, &p.original);
    }
}

/// Applies one edit to `content`: returns the new text and how many places it replaced,
/// or an error the caller may wrap.
fn apply_edit(content: &str, path: &str, e: &FileEdit) -> Result<(String, usize), ToolError> {
    if e.old_text.is_empty() {
        return Err(ToolError::Invalid(
            "old_text is empty; to add a new file use create_file".into(),
        ));
    }
    let (old, new) = if content.contains("\r\n") {
        (to_crlf(&e.old_text), to_crlf(&e.new_text))
    } else {
        (e.old_text.clone(), e.new_text.clone())
    };
    let count = content.matches(old.as_str()).count();
    if count == 0 {
        return Err(ToolError::NotFound(format!(
            "old_text was not found in '{path}'; read_file it again and copy the exact text (without line numbers)"
        )));
    }
    if e.replace_all {
        return Ok((content.replace(old.as_str(), new.as_str()), count));
    }
    match count {
        1 => Ok((content.replacen(old.as_str(), new.as_str(), 1), 1)),
        _ => Err(ToolError::NotUnique { count }),
    }
}

pub fn create_file(
    sb: &Sandbox,
    rec: &TaskRecorder,
    path: &str,
    content: &str,
) -> Result<String, ToolError> {
    let abs = sb.resolve_new(path)?;
    sb.check_writable(path, &abs)?;
    if std::fs::symlink_metadata(&abs).is_ok() {
        return Err(ToolError::Exists(path.to_string()));
    }
    rec.before_write(&abs)?;
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // create_new (O_EXCL) refuses anything that appeared meanwhile, symlinks included.
    let mut f = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&abs)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(ToolError::Exists(path.to_string()));
        }
        Err(e) => return Err(e.into()),
    };
    std::io::Write::write_all(&mut f, content.as_bytes())?;
    rec.wrote(&abs);
    Ok(format!(
        "created {}: {} lines",
        sb.relative(&abs),
        content.lines().count()
    ))
}

/// Checks shared by `delete_file` and `move_file`; returns the file's absolute path.
fn check_movable(sb: &Sandbox, path: &str) -> Result<std::path::PathBuf, ToolError> {
    // resolve() follows symlinks, so a link must be refused before it is resolved.
    let lexical = sb.lexical_path(path)?;
    if std::fs::symlink_metadata(&lexical).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(ToolError::Invalid(format!(
            "'{path}' is a symbolic link; symbolic links are not supported"
        )));
    }
    let abs = sb.resolve(path)?;
    sb.check_writable(path, &abs)?;
    if abs.is_dir() {
        return Err(ToolError::Invalid(format!(
            "'{path}' is a directory; use these tools on files: list_dir it and handle each file"
        )));
    }
    let size = std::fs::metadata(&abs)?.len();
    if size > MAX_MOVE_BYTES as u64 {
        return Err(ToolError::Invalid(format!(
            "'{path}' is {}; too large to delete or move",
            human_size(size)
        )));
    }
    Ok(abs)
}

pub fn delete_file(sb: &Sandbox, rec: &TaskRecorder, path: &str) -> Result<String, ToolError> {
    let abs = check_movable(sb, path)?;
    rec.before_write(&abs)?;
    std::fs::remove_file(&abs)?;
    rec.wrote(&abs);
    Ok(format!("deleted {}", sb.relative(&abs)))
}

pub fn move_file(
    sb: &Sandbox,
    rec: &TaskRecorder,
    from: &str,
    to: &str,
) -> Result<String, ToolError> {
    let from_abs = check_movable(sb, from)?;
    let to_abs = sb.resolve_new(to)?;
    sb.check_writable(to, &to_abs)?;
    // resolve_new canonicalizes an existing path, so the same file (whatever its
    // spelling or case) compares equal here, before the "already exists" check.
    if to_abs == from_abs {
        return Err(ToolError::Invalid(format!(
            "'{from}' and '{to}' are the same file"
        )));
    }
    if std::fs::symlink_metadata(&to_abs).is_ok() {
        return Err(ToolError::Exists(to.to_string()));
    }
    rec.before_write(&from_abs)?;
    rec.before_write(&to_abs)?;
    if let Some(parent) = to_abs.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&from_abs, &to_abs)?;
    rec.wrote(&from_abs);
    rec.wrote(&to_abs);
    Ok(format!(
        "moved {} -> {}",
        sb.relative(&from_abs),
        sb.relative(&to_abs)
    ))
}

/// Normalize any mix of `\n` / `\r\n` to `\r\n`.
fn to_crlf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TaskStore;
    use crate::tools::read::tests::project;

    fn recorder(sb: &Sandbox) -> (tempfile::TempDir, TaskStore, TaskRecorder) {
        let data = tempfile::tempdir().unwrap();
        let store = TaskStore::new(data.path()).unwrap();
        let rec = store.recorder("t1", sb.root()).unwrap();
        (data, store, rec)
    }

    /// One item of an `edit_files` call.
    fn fe(path: &str, old_text: &str, new_text: &str) -> FileEdit {
        fe_with(path, old_text, new_text, false)
    }

    fn fe_with(path: &str, old_text: &str, new_text: &str, replace_all: bool) -> FileEdit {
        FileEdit {
            path: path.to_string(),
            old_text: old_text.to_string(),
            new_text: new_text.to_string(),
            replace_all,
        }
    }

    /// Writes a file for the edit tests (parents are created).
    fn put(d: &std::path::Path, rel: &str, content: &[u8]) {
        let p = d.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, content).unwrap();
    }

    #[test]
    fn writers_refuse_dependency_paths() {
        use crate::deps::test_support::{fake_home, lock_for};
        use crate::sandbox::SandboxError;
        use std::sync::Arc;
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x").unwrap();
        let home = fake_home(d.path(), &[("foo", "1.0.0")]);
        std::fs::write(d.path().join("Cargo.lock"), lock_for(&[("foo", "1.0.0")])).unwrap();
        let sb = sb.with_deps(Arc::new(crate::deps::DepRoots::discover_in(
            d.path(),
            Some(&home),
        )));
        let lib = home.join("registry/src/index.crates.io-abc/foo-1.0.0/src/lib.rs");
        let (_x, _s, rec) = recorder(&sb);
        let p = "dep:foo/src/lib.rs";
        let errs = [
            edit_file(&sb, &rec, p, "marker", "x").unwrap_err(),
            create_file(&sb, &rec, "dep:foo/new.rs", "x").unwrap_err(),
            delete_file(&sb, &rec, p).unwrap_err(),
            move_file(&sb, &rec, p, "src/x.rs").unwrap_err(),
            move_file(&sb, &rec, "src/a.rs", "dep:foo/src/x.rs").unwrap_err(),
        ];
        for e in errs {
            assert!(
                matches!(e, ToolError::Sandbox(SandboxError::DepReadOnly)),
                "{e}"
            );
        }
        assert_eq!(
            std::fs::read_to_string(lib).unwrap(),
            "pub fn marker() {}
"
        );
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn writers_refuse_files_that_run_commands() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let mut protected = vec![
            ".handdown.toml",
            ".mcp.json",
            ".claude/settings.json",
            ".codex/config.toml",
            ".agents/x.json",
            ".vscode/tasks.json",
            ".MCP.json",
        ];
        // Windows opens the same file under these spellings.
        if cfg!(windows) {
            protected.extend([".mcp.json.", ".mcp.json ", ".mcp.json::$DATA"]);
        }
        let refused = |r: Result<String, ToolError>, p: &str| {
            let e = r.expect_err(p).to_string();
            assert!(e.contains("can run commands"), "{p}: {e}");
        };
        for p in &protected {
            refused(create_file(&sb, &rec, p, "y"), p);
            assert!(!d.path().join(p).exists(), "{p} was created");
            refused(move_file(&sb, &rec, "src/a.rs", p), p);
        }
        for dir in [".claude", ".codex", ".agents", ".vscode"] {
            std::fs::create_dir(d.path().join(dir)).unwrap();
        }
        for p in &protected[..6] {
            std::fs::write(d.path().join(p), "x").unwrap();
        }
        for p in &protected {
            // Where the spelling is a different file that does not exist, skip.
            if !d.path().join(p).exists() {
                continue;
            }
            refused(edit_file(&sb, &rec, p, "x", "y"), p);
            refused(delete_file(&sb, &rec, p), p);
            refused(move_file(&sb, &rec, p, "src/moved"), p);
        }
        for p in &protected[..6] {
            assert_eq!(
                std::fs::read_to_string(d.path().join(p)).unwrap(),
                "x",
                "{p}"
            );
        }
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/a.rs")).unwrap(),
            "x"
        );
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn protected_files_are_refused_through_dots_and_links() {
        let (d, sb) = project();
        std::fs::create_dir(d.path().join(".vscode")).unwrap();
        // Joined one part at a time: `mklink` reads a `/` in a path as an option.
        let link = d.path().join("src").join("link");
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.path().join(".vscode"), &link).unwrap();
        // A junction needs no special right on Windows, unlike a symbolic link.
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(d.path().join(".vscode"))
                .output()
                .unwrap()
                .status
                .success()
        );
        let (_x, _s, rec) = recorder(&sb);
        for p in ["src/../.mcp.json", "./.mcp.json", "src/link/tasks.json"] {
            let e = create_file(&sb, &rec, p, "y").expect_err(p).to_string();
            assert!(e.contains("can run commands"), "{p}: {e}");
        }
        assert!(!d.path().join(".mcp.json").exists());
        assert!(!d.path().join(".vscode/tasks.json").exists());
    }

    #[test]
    fn files_that_instruct_agents_are_refused_in_any_folder() {
        let (d, sb) = project();
        std::fs::write(d.path().join("CLAUDE.md"), "x").unwrap();
        std::fs::write(d.path().join("src/a.rs"), "a").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        for p in [
            "sub/dir/AGENTS.md",
            "GEMINI.md",
            "CLAUDE.local.md",
            "AGENTS.override.md",
            "docs/claude.MD::$DATA",
            "src/.claude/skills/x/SKILL.md",
            "a/.codex/config.toml",
            "a/.agents/rules/x.md",
        ] {
            let e = create_file(&sb, &rec, p, "y").expect_err(p).to_string();
            assert!(e.contains("can run commands"), "{p}: {e}");
        }
        let e = edit_file(&sb, &rec, "CLAUDE.md", "x", "y").unwrap_err();
        assert!(e.to_string().contains("can run commands"), "{e}");
        let e = move_file(&sb, &rec, "src/a.rs", "src/CLAUDE.md").unwrap_err();
        assert!(e.to_string().contains("can run commands"), "{e}");
        assert_eq!(std::fs::read(d.path().join("CLAUDE.md")).unwrap(), b"x");
    }

    #[test]
    fn protected_names_elsewhere_are_ordinary_files() {
        let (_d, sb) = project();
        let (_x, _s, rec) = recorder(&sb);
        for p in [
            "docs/.mcp.json",
            ".claude-notes.md",
            ".handdown.toml.example",
            "docs/CLAUDE.md.bak",
            "my-AGENTS.md",
            "sub/.vscode/settings.json",
        ] {
            create_file(&sb, &rec, p, "y").unwrap_or_else(|e| panic!("{p}: {e}"));
        }
    }

    fn revert(store: &TaskStore, rec: &TaskRecorder) -> crate::store::RevertReport {
        rec.finalize().unwrap();
        store.revert("t1", false).unwrap()
    }

    #[test]
    fn delete_removes_the_file_and_revert_restores_it() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), b"fn a() {}\r\n\x01").unwrap();
        let (_x, store, rec) = recorder(&sb);
        assert_eq!(
            delete_file(&sb, &rec, "src/a.rs").unwrap(),
            "deleted src/a.rs"
        );
        assert!(!d.path().join("src/a.rs").exists());
        let r = revert(&store, &rec);
        assert_eq!(r.restored, vec!["src/a.rs".to_string()]);
        assert_eq!(
            std::fs::read(d.path().join("src/a.rs")).unwrap(),
            b"fn a() {}\r\n\x01"
        );
    }

    #[test]
    fn delete_missing_file_is_not_found() {
        let (_d, sb) = project();
        let (_x, _s, rec) = recorder(&sb);
        let err = delete_file(&sb, &rec, "src/none.rs").unwrap_err();
        assert!(matches!(err, ToolError::Sandbox(_)), "{err}");
    }

    #[test]
    fn delete_directory_is_refused() {
        let (d, sb) = project();
        std::fs::create_dir(d.path().join("src/sub")).unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = delete_file(&sb, &rec, "src/sub").unwrap_err();
        assert!(matches!(err, ToolError::Invalid(_)));
        assert!(err.to_string().contains("list_dir"), "{err}");
        assert!(d.path().join("src/sub").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn delete_symlink_is_refused() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/real.rs"), "x").unwrap();
        std::os::unix::fs::symlink(d.path().join("src/real.rs"), d.path().join("src/link.rs"))
            .unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = delete_file(&sb, &rec, "src/link.rs").unwrap_err();
        assert!(err.to_string().contains("symbolic link"), "{err}");
        assert!(d.path().join("src/real.rs").exists());
        assert!(d.path().join("src/link.rs").symlink_metadata().is_ok());
    }

    #[test]
    fn delete_rejects_escape_git_and_state_dir() {
        let (d, sb) = project();
        std::fs::write(d.path().join(".git/config"), "c").unwrap();
        std::fs::create_dir(d.path().join(".handdown")).unwrap();
        std::fs::write(d.path().join(".handdown/x"), "x").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        for p in ["../x", ".git/config", ".handdown/x"] {
            let err = delete_file(&sb, &rec, p).unwrap_err();
            assert!(matches!(err, ToolError::Sandbox(_)), "{p}: {err}");
        }
        assert!(d.path().join(".git/config").exists());
        assert!(d.path().join(".handdown/x").exists());
    }

    #[test]
    fn delete_too_large_file_is_refused() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/big.bin"), vec![0u8; MAX_MOVE_BYTES + 1]).unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = delete_file(&sb, &rec, "src/big.bin").unwrap_err();
        assert!(matches!(err, ToolError::Invalid(_)), "{err}");
        assert!(d.path().join("src/big.bin").exists());
        assert!(rec.touched().is_empty(), "no snapshot for a refused delete");
    }

    #[test]
    fn delete_a_file_the_task_created_leaves_nothing() {
        let (d, sb) = project();
        let (_x, store, rec) = recorder(&sb);
        create_file(&sb, &rec, "src/new.rs", "x\n").unwrap();
        delete_file(&sb, &rec, "src/new.rs").unwrap();
        let r = revert(&store, &rec);
        assert!(!d.path().join("src/new.rs").exists());
        assert!(r.restored.is_empty());
    }

    #[test]
    fn delete_after_edit_restores_the_original_content() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "one\n").unwrap();
        let (_x, store, rec) = recorder(&sb);
        edit_file(&sb, &rec, "src/a.rs", "one", "two").unwrap();
        delete_file(&sb, &rec, "src/a.rs").unwrap();
        revert(&store, &rec);
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/a.rs")).unwrap(),
            "one\n"
        );
    }

    #[test]
    fn move_renames_and_revert_restores_both_sides() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "body\n").unwrap();
        let (_x, store, rec) = recorder(&sb);
        assert_eq!(
            move_file(&sb, &rec, "src/a.rs", "src/b.rs").unwrap(),
            "moved src/a.rs -> src/b.rs"
        );
        assert!(!d.path().join("src/a.rs").exists());
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/b.rs")).unwrap(),
            "body\n"
        );
        let r = revert(&store, &rec);
        assert_eq!(r.restored, vec!["src/a.rs".to_string()]);
        assert_eq!(r.deleted, vec!["src/b.rs".to_string()]);
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/a.rs")).unwrap(),
            "body\n"
        );
        assert!(!d.path().join("src/b.rs").exists());
    }

    #[test]
    fn move_creates_parent_dirs() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        move_file(&sb, &rec, "src/a.rs", "src/deep/er/a.rs").unwrap();
        assert!(d.path().join("src/deep/er/a.rs").is_file());
    }

    #[test]
    fn move_refuses_existing_destination() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "from").unwrap();
        std::fs::write(d.path().join("src/b.rs"), "to").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = move_file(&sb, &rec, "src/a.rs", "src/b.rs").unwrap_err();
        assert!(matches!(err, ToolError::Exists(_)), "{err}");
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/a.rs")).unwrap(),
            "from"
        );
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/b.rs")).unwrap(),
            "to"
        );
    }

    #[test]
    fn move_same_path_is_refused() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        for to in ["src/a.rs", "src/../src/a.rs"] {
            let err = move_file(&sb, &rec, "src/a.rs", to).unwrap_err();
            assert!(matches!(err, ToolError::Invalid(_)), "{to}: {err}");
            assert!(err.to_string().contains("same file"), "{err}");
        }
        assert!(d.path().join("src/a.rs").exists());
    }

    #[cfg(windows)]
    #[test]
    fn move_same_file_with_other_case_is_refused() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = move_file(&sb, &rec, "src/a.rs", "src/A.rs").unwrap_err();
        assert!(err.to_string().contains("same file"), "{err}");
        assert!(d.path().join("src/a.rs").exists());
    }

    #[test]
    fn move_rejects_escape() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = move_file(&sb, &rec, "src/a.rs", "../x").unwrap_err();
        assert!(matches!(err, ToolError::Sandbox(_)), "{err}");
        let err = move_file(&sb, &rec, "../x", "src/b.rs").unwrap_err();
        assert!(matches!(err, ToolError::Sandbox(_)), "{err}");
        assert!(d.path().join("src/a.rs").exists());
    }

    #[test]
    fn move_directory_is_refused() {
        let (d, sb) = project();
        std::fs::create_dir(d.path().join("src/sub")).unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = move_file(&sb, &rec, "src/sub", "src/sub2").unwrap_err();
        assert!(matches!(err, ToolError::Invalid(_)), "{err}");
        assert!(d.path().join("src/sub").is_dir());
    }

    #[test]
    fn move_then_revert_after_second_move() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "body\n").unwrap();
        let (_x, store, rec) = recorder(&sb);
        move_file(&sb, &rec, "src/a.rs", "src/b.rs").unwrap();
        move_file(&sb, &rec, "src/b.rs", "src/c.rs").unwrap();
        revert(&store, &rec);
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/a.rs")).unwrap(),
            "body\n"
        );
        assert!(!d.path().join("src/b.rs").exists());
        assert!(!d.path().join("src/c.rs").exists());
    }

    #[test]
    fn create_file_into_state_dir_is_refused() {
        let (d, sb) = project();
        let (_x, _s, rec) = recorder(&sb);
        let err = create_file(&sb, &rec, ".handdown/x.txt", "hi").unwrap_err();
        assert!(err.to_string().contains(".handdown"), "{err}");
        assert!(!d.path().join(".handdown/x.txt").exists());
    }

    #[test]
    fn edit_replaces_unique_match() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "fn a() {\n    1\n}\n").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let out = edit_file(&sb, &rec, "src/a.rs", "    1\n", "    2\n    3\n").unwrap();
        assert_eq!(out, "edited src/a.rs: -1 +2 lines");
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/a.rs")).unwrap(),
            "fn a() {\n    2\n    3\n}\n"
        );
    }

    #[test]
    fn edit_rejects_zero_matches() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "abc").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = edit_file(&sb, &rec, "src/a.rs", "zzz", "y").unwrap_err();
        assert!(matches!(err, ToolError::NotFound(_)));
        assert!(err.to_string().contains("read_file"));
    }

    #[test]
    fn edit_rejects_multiple_matches() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x\nx\n").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let err = edit_file(&sb, &rec, "src/a.rs", "x", "y").unwrap_err();
        assert!(matches!(err, ToolError::NotUnique { count: 2 }));
        assert!(err.to_string().contains("surrounding lines"));
        assert!(err.to_string().contains("replace_all"));
    }

    #[test]
    fn edits_across_files() {
        let (d, sb) = project();
        put(d.path(), "a.txt", b"keep one\n");
        put(d.path(), "b.txt", b"get target begot\n");
        let (_x, _s, rec) = recorder(&sb);
        let out = edit_files(
            &sb,
            &rec,
            &[
                fe("a.txt", "one", "two"),
                fe_with("b.txt", "get", "put", true),
            ],
        )
        .unwrap();
        assert_eq!(out, "edited 2 files: a.txt (1), b.txt (2); -3 +3 lines");
        assert_eq!(
            std::fs::read_to_string(d.path().join("a.txt")).unwrap(),
            "keep two\n"
        );
        assert_eq!(
            std::fs::read_to_string(d.path().join("b.txt")).unwrap(),
            "put tarput begot\n"
        );
    }

    #[test]
    fn failed_item_leaves_every_file_unchanged() {
        let (d, sb) = project();
        let a = b"one two\n".to_vec();
        let b = b"three four\n".to_vec();
        put(d.path(), "a.txt", &a);
        put(d.path(), "b.txt", &b);
        let (_x, _s, rec) = recorder(&sb);
        let err = edit_files(
            &sb,
            &rec,
            &[fe("a.txt", "one", "1"), fe("b.txt", "nope", "2")],
        )
        .unwrap_err();
        assert!(
            err.to_string().starts_with("edit 2 of 2 (b.txt): "),
            "{err}"
        );
        assert_eq!(std::fs::read(d.path().join("a.txt")).unwrap(), a);
        assert_eq!(std::fs::read(d.path().join("b.txt")).unwrap(), b);
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn protected_file_rejects_the_whole_batch() {
        let (d, sb) = project();
        put(d.path(), "a.txt", b"one\n");
        put(d.path(), "CLAUDE.md", b"keep\n");
        let (_x, _s, rec) = recorder(&sb);
        let err = edit_files(
            &sb,
            &rec,
            &[fe("a.txt", "one", "two"), fe("CLAUDE.md", "keep", "gone")],
        )
        .unwrap_err();
        assert!(err.to_string().contains("can run commands"), "{err}");
        assert_eq!(
            std::fs::read_to_string(d.path().join("a.txt")).unwrap(),
            "one\n"
        );
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn replace_all_does_not_rescan_new_text() {
        let (d, sb) = project();
        put(d.path(), "a.txt", b"load load\n");
        let (_x, _s, rec) = recorder(&sb);
        let out = edit_files(&sb, &rec, &[fe_with("a.txt", "load", "load_all", true)]).unwrap();
        assert_eq!(out, "edited 1 file: a.txt (2); -2 +2 lines");
        assert_eq!(
            std::fs::read_to_string(d.path().join("a.txt")).unwrap(),
            "load_all load_all\n"
        );
    }

    #[test]
    fn replace_all_with_no_match_is_an_error() {
        let (d, sb) = project();
        put(d.path(), "a.txt", b"one\n");
        let (_x, _s, rec) = recorder(&sb);
        let err = edit_files(&sb, &rec, &[fe_with("a.txt", "nope", "yes", true)]).unwrap_err();
        assert!(matches!(err, ToolError::NotFound(_)), "{err}");
        assert_eq!(
            std::fs::read_to_string(d.path().join("a.txt")).unwrap(),
            "one\n"
        );
    }

    #[test]
    fn replace_all_keeps_crlf() {
        let (d, sb) = project();
        let f = d.path().join("a.txt");
        put(d.path(), "a.txt", b"get\r\ny\r\nget\r\ny\r\n");
        let (_x, _s, rec) = recorder(&sb);
        edit_files(&sb, &rec, &[fe_with("a.txt", "get\ny\n", "put\ny\n", true)]).unwrap();
        let after = std::fs::read_to_string(&f).unwrap();
        assert_eq!(after, "put\r\ny\r\nput\r\ny\r\n");
        assert_eq!(after.matches('\n').count(), after.matches("\r\n").count());
    }

    #[test]
    fn same_file_spelled_two_ways() {
        let (d, sb) = project();
        put(d.path(), "a.txt", b"x\n");
        let (_x, _s, rec) = recorder(&sb);
        // The 2nd item sees what the 1st did: `y` only exists after it.
        let out = edit_files(
            &sb,
            &rec,
            &[fe("a.txt", "x", "y"), fe_with("./a.txt", "y", "z", true)],
        )
        .unwrap();
        assert_eq!(out, "edited 1 file: a.txt (2); -2 +2 lines");
        assert_eq!(
            std::fs::read_to_string(d.path().join("a.txt")).unwrap(),
            "z\n"
        );
    }

    #[test]
    fn write_failure_restores_earlier_files() {
        let (d, sb) = project();
        let a = d.path().join("a.txt");
        let b = d.path().join("b.txt");
        put(d.path(), "a.txt", b"one two\n");
        put(d.path(), "b.txt", b"three\n");
        let writable = std::fs::metadata(&b).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&b, read_only).unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let edits = [fe("a.txt", "one", "1"), fe("b.txt", "three", "4")];
        let err = edit_files(&sb, &rec, &edits).unwrap_err();
        // Back to writable so the temp dir can be removed.
        std::fs::set_permissions(&b, writable).unwrap();
        assert!(matches!(err, ToolError::Io(_)), "{err}");
        // The first file was written, then went back to its original bytes.
        assert_eq!(std::fs::read(&a).unwrap(), b"one two\n");
        assert_eq!(std::fs::read(&b).unwrap(), b"three\n");
    }

    #[test]
    fn edit_files_revert_restores_every_file() {
        let (d, sb) = project();
        put(d.path(), "a.txt", b"get get\n");
        put(d.path(), "src/b.txt", b"one two\n");
        let (_x, store, rec) = recorder(&sb);
        edit_files(
            &sb,
            &rec,
            &[
                fe_with("a.txt", "get", "put", true),
                fe("src/b.txt", "two", "2"),
            ],
        )
        .unwrap();
        let r = revert(&store, &rec);
        assert_eq!(
            r.restored,
            vec!["a.txt".to_string(), "src/b.txt".to_string()]
        );
        assert_eq!(
            std::fs::read_to_string(d.path().join("a.txt")).unwrap(),
            "get get\n"
        );
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/b.txt")).unwrap(),
            "one two\n"
        );
    }

    #[test]
    fn edit_files_over_the_cap_is_invalid() {
        let (_d, sb) = project();
        let (_x, _s, rec) = recorder(&sb);
        let edits: Vec<FileEdit> = (0..=MAX_EDITS).map(|_| fe("a.txt", "old", "new")).collect();
        let err = edit_files(&sb, &rec, &edits).unwrap_err();
        assert!(matches!(err, ToolError::Invalid(_)), "{err}");
        assert!(err.to_string().contains("max 50"), "{err}");
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn edit_crlf_file_with_lf_old_text() {
        let (d, sb) = project();
        let f = d.path().join("src/w.rs");
        std::fs::write(&f, "line1\r\nline2\r\nline3\r\n").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        edit_file(&sb, &rec, "src/w.rs", "line1\nline2\n", "one\ntwo\nmore\n").unwrap();
        let after = std::fs::read_to_string(&f).unwrap();
        assert_eq!(after, "one\r\ntwo\r\nmore\r\nline3\r\n");
        assert_eq!(after.matches('\n').count(), after.matches("\r\n").count());
    }

    #[test]
    fn edit_calls_recorder_before_writing() {
        let (d, sb) = project();
        let f = d.path().join("src/a.rs");
        std::fs::write(&f, "before").unwrap();
        let (_x, store, rec) = recorder(&sb);
        edit_file(&sb, &rec, "src/a.rs", "before", "after").unwrap();
        rec.finalize().unwrap();
        store.revert("t1", false).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "before");
    }

    #[test]
    fn create_rejects_existing() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        assert!(matches!(
            create_file(&sb, &rec, "src/a.rs", "y"),
            Err(ToolError::Exists(_))
        ));
    }

    #[test]
    fn create_makes_parent_dirs() {
        let (d, sb) = project();
        let (_x, _s, rec) = recorder(&sb);
        let out = create_file(&sb, &rec, "src/deep/new.rs", "a\nb\n").unwrap();
        assert_eq!(out, "created src/deep/new.rs: 2 lines");
        assert_eq!(
            std::fs::read_to_string(d.path().join("src/deep/new.rs")).unwrap(),
            "a\nb\n"
        );
    }

    #[test]
    fn edit_rejects_escape() {
        let (_d, sb) = project();
        let (_x, _s, rec) = recorder(&sb);
        assert!(matches!(
            edit_file(&sb, &rec, "../x", "a", "b"),
            Err(ToolError::Sandbox(_))
        ));
        assert!(matches!(
            create_file(&sb, &rec, "../x", "a"),
            Err(ToolError::Sandbox(_))
        ));
    }

    #[test]
    fn edits_apply_in_order() {
        let (d, sb) = project();
        let f = d.path().join("src/a.rs");
        std::fs::write(&f, "one two").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let edits = [("one", "1"), ("two", "2")];
        let out = edit_file_many(&sb, &rec, "src/a.rs", &edits).unwrap();
        assert_eq!(out, "edited 1 file: src/a.rs (2); -2 +2 lines");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "1 2");
    }

    #[test]
    fn edits_later_item_sees_earlier_result() {
        let (d, sb) = project();
        let f = d.path().join("src/a.rs");
        std::fs::write(&f, "a c").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let edits = [("a", "b"), ("b c", "d")];
        edit_file_many(&sb, &rec, "src/a.rs", &edits).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "d");
    }

    #[test]
    fn edits_failure_leaves_the_file_untouched() {
        let (d, sb) = project();
        let f = d.path().join("src/a.rs");
        let before: Vec<u8> = b"one two three".to_vec();
        std::fs::write(&f, &before).unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let edits = [("one", "1"), ("nope", "2"), ("three", "3")];
        let err = edit_file_many(&sb, &rec, "src/a.rs", &edits).unwrap_err();
        assert!(
            err.to_string().starts_with("edit 2 of 3 (src/a.rs): "),
            "{err}"
        );
        assert_eq!(std::fs::read(&f).unwrap(), before);
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn edits_not_unique_names_the_item() {
        let (d, sb) = project();
        std::fs::write(d.path().join("src/a.rs"), "x\nx\n").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let edits = [("x", "y"), ("x", "z")];
        let err = edit_file_many(&sb, &rec, "src/a.rs", &edits).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("edit 1 of 2 (src/a.rs):"), "{msg}");
        assert!(msg.contains("matches 2 places"), "{msg}");
    }

    #[test]
    fn edits_keep_crlf() {
        let (d, sb) = project();
        let f = d.path().join("src/w.rs");
        std::fs::write(&f, "line1\r\nline2\r\nline3\r\n").unwrap();
        let edits = [("line1\nline2\n", "one\ntwo\n"), ("line3\n", "three\n")];
        let (_x, _s, rec) = recorder(&sb);
        edit_file_many(&sb, &rec, "src/w.rs", &edits).unwrap();
        let after = std::fs::read_to_string(&f).unwrap();
        assert_eq!(after, "one\r\ntwo\r\nthree\r\n");
        assert_eq!(after.matches('\n').count(), after.matches("\r\n").count());
        // The 2nd edit is not found: the bytes stay as they were.
        let (d, sb) = project();
        let f = d.path().join("src/w.rs");
        let before = b"line1\r\nline2\r\nline3\r\n".to_vec();
        std::fs::write(&f, &before).unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let edits = [("line1\nline2\n", "one\ntwo\n"), ("nope\n", "x\n")];
        let err = edit_file_many(&sb, &rec, "src/w.rs", &edits).unwrap_err();
        assert!(
            err.to_string().starts_with("edit 2 of 2 (src/w.rs): "),
            "{err}"
        );
        assert_eq!(std::fs::read(&f).unwrap(), before);
    }

    #[test]
    fn edits_snapshot_once_and_revert_restores() {
        let (d, sb) = project();
        let f = d.path().join("src/a.rs");
        std::fs::write(&f, "one two three\n").unwrap();
        let (_x, store, rec) = recorder(&sb);
        let edits = [("one", "1"), ("two", "2"), ("three", "3")];
        edit_file_many(&sb, &rec, "src/a.rs", &edits).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "1 2 3\n");
        revert(&store, &rec);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one two three\n");
    }

    #[test]
    fn edits_empty_list_is_invalid() {
        let (_d, sb) = project();
        let (_x, _s, rec) = recorder(&sb);
        let err = edit_file_many(&sb, &rec, "src/a.rs", &[]).unwrap_err();
        assert!(matches!(err, ToolError::Invalid(_)), "{err}");
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn edits_over_the_cap_is_invalid() {
        let (_d, sb) = project();
        let (_x, _s, rec) = recorder(&sb);
        // `old` does not have to be in the file: the cap is checked first.
        let edits: Vec<(&str, &str)> = (0..=MAX_EDITS).map(|_| ("old", "new")).collect();
        let err = edit_file_many(&sb, &rec, "src/a.rs", &edits).unwrap_err();
        assert!(matches!(err, ToolError::Invalid(_)), "{err}");
        assert!(err.to_string().contains("max 50"), "{err}");
        assert!(rec.touched().is_empty());
    }

    #[test]
    fn edits_empty_old_text_is_invalid() {
        let (d, sb) = project();
        let f = d.path().join("src/a.rs");
        std::fs::write(&f, "a").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        let edits = [("a", "b"), ("", "c")];
        let err = edit_file_many(&sb, &rec, "src/a.rs", &edits).unwrap_err();
        assert!(matches!(err, ToolError::Invalid(_)), "{err}");
        assert!(
            err.to_string().starts_with("edit 2 of 2 (src/a.rs): "),
            "{err}"
        );
        assert!(err.to_string().contains("create_file"), "{err}");
        // The first edit was fine, but nothing is written.
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "a");
    }

    #[test]
    fn single_edit_message_and_errors_are_unchanged() {
        let (d, sb) = project();
        let f = d.path().join("src/a.rs");
        std::fs::write(&f, "old\n").unwrap();
        let (_x, _s, rec) = recorder(&sb);
        assert_eq!(
            edit_file(&sb, &rec, "src/a.rs", "old", "new").unwrap(),
            "edited src/a.rs: -1 +1 lines"
        );
        let err = edit_file(&sb, &rec, "src/a.rs", "nope", "x").unwrap_err();
        let msg = err.to_string();
        assert!(!msg.contains("edit 1 of 1"), "{msg}");
        assert!(msg.contains("old_text was not found"), "{msg}");
    }
}
