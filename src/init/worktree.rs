//! The git worktree hook and the repository paths shared by all worktrees.

use std::path::{Path, PathBuf};
use std::process::Command;

pub const MARKER: &str = "# handdown:post-checkout";
pub const HOOK_REL: &str = ".git/hooks/post-checkout";
pub const WORKTREE_INCLUDE_REL: &str = ".worktreeinclude";
pub const MANUAL_HOOK: &str =
    r#"[ -z "$(printf '%s' "$1" | tr -d 0)" ] && handdown init --from-main"#;

pub const SCRIPT: &str = r#"#!/bin/sh
# handdown:post-checkout
# A new worktree (no previous HEAD) gets the handdown setup of the main one.
case "$1" in
  *[!0]*) exit 0 ;;
esac
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
if command -v handdown >/dev/null 2>&1; then
  handdown init --from-main || true
else
  echo "handdown: not on PATH, this worktree has no handdown setup" >&2
fi
exit 0
"#;

/// Resolve a checkout's git directory and, for a linked worktree, its common directory.
/// This is the same resolution `exclude::exclude_path` uses.
pub(crate) fn git_dirs(root: &Path) -> Result<(PathBuf, PathBuf), String> {
    let dot_git = root.join(".git");
    let git_dir = if dot_git.is_dir() {
        dot_git
    } else if dot_git.is_file() {
        let text = std::fs::read_to_string(&dot_git).map_err(|e| format!(".git: {e}"))?;
        let target = text
            .lines()
            .find_map(|l| l.strip_prefix("gitdir:"))
            .map(str::trim)
            .ok_or_else(|| ".git is a file without a `gitdir:` line".to_string())?;
        root.join(target) // an absolute `target` replaces `root`
    } else {
        return Err(format!("{}: no .git here", root.display()));
    };
    let common = match std::fs::read_to_string(git_dir.join("commondir")) {
        Ok(text) => {
            let common = git_dir.join(text.trim());
            dunce::canonicalize(&common).unwrap_or(common)
        }
        Err(_) => git_dir.clone(),
    };
    Ok((git_dir, common))
}

/// The main checkout of a linked worktree, or `None` for a main checkout, a submodule,
/// a separate git dir, or a bare repository.
pub fn main_worktree(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    if !dot_git.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(&dot_git).ok()?;
    let target = text
        .lines()
        .find_map(|l| l.strip_prefix("gitdir:"))
        .map(str::trim)?;
    let git_dir = root.join(target);
    let common = std::fs::read_to_string(git_dir.join("commondir"))
        .ok()
        .map(|text| git_dir.join(text.trim()))?;
    let common = dunce::canonicalize(common).ok()?;
    if common.file_name()? != ".git" {
        return None;
    }
    let parent = common.parent()?;
    dunce::canonicalize(parent).ok()
}

/// `<git common dir>/hooks/post-checkout`, resolved like the exclude file.
pub fn hook_path(root: &Path) -> Result<PathBuf, String> {
    let (_, common) = git_dirs(root)?;
    Ok(common.join("hooks").join("post-checkout"))
}

/// Whether a file at `path` contains our marker line.
pub fn is_ours(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|text| text.lines().any(|line| line == MARKER))
}

/// Set the executable bit on unix after writing or replacing the hook.
pub fn set_executable(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(path)?.permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions)?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// `git -C root config --get core.hooksPath`: empty/unset when git cannot be run.
pub fn custom_hooks_path(root: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["config", "--get", "core.hooksPath"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .is_ok_and(|out| {
            out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canon(path: &Path) -> PathBuf {
        dunce::canonicalize(path).unwrap()
    }

    #[test]
    fn main_worktree_requires_a_linked_worktree_with_a_dot_git_common_dir() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("main");
        let wt = d.path().join("wt");
        let common = main.join(".git");
        let admin = common.join("worktrees/wt");
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::create_dir(&wt).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        assert_eq!(main_worktree(&wt), Some(canon(&main)));
        assert_eq!(main_worktree(&main), None);

        std::fs::write(admin.join("commondir"), "../elsewhere\n").unwrap();
        assert_eq!(main_worktree(&wt), None);
    }

    #[test]
    fn hook_path_uses_the_common_dir() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("wt");
        std::fs::create_dir(&root).unwrap();
        let common = d.path().join("main/.git");
        let admin = common.join("worktrees/wt");
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::write(root.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        let hook = hook_path(&root).unwrap();
        assert_eq!(hook.file_name().unwrap(), "post-checkout");
        // Compare real paths: a temp dir can have a short or symlinked spelling.
        assert_eq!(
            canon(hook.parent().unwrap().parent().unwrap()),
            canon(&common)
        );
    }

    #[test]
    fn script_has_lf_endings_and_the_marker() {
        assert!(SCRIPT.starts_with("#!/bin/sh\n"));
        assert!(SCRIPT.lines().any(|line| line == MARKER));
        assert!(!SCRIPT.contains("\r"));
        assert!(SCRIPT.ends_with("exit 0\n"));
    }

    #[test]
    fn ownership_requires_the_marker_line() {
        let d = tempfile::tempdir().unwrap();
        let hook = d.path().join("post-checkout");
        std::fs::write(&hook, format!("#!/bin/sh\n{MARKER}\n")).unwrap();
        assert!(is_ours(&hook));
        std::fs::write(&hook, "# handdown:post-checkout extra\n").unwrap();
        assert!(!is_ours(&hook));
    }
}
