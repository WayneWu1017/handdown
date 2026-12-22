//! Independent git repositories the project's own ignore rules hide.
//!
//! A workspace root may list sub-repos (like `backend/`) in its `.gitignore` while each of
//! them has its own `.git`. The search tools and the named-command detection walk past the
//! outer rules with the names found here.

use std::path::Path;

/// Names of the directories directly under `root` that hold a git repository of their own
/// (`.git` as folder or file) and that `root`'s own ignore rules hide: its `.gitignore` and
/// `.git/info/exclude`, nothing else (no global gitignore, no `.ignore`). Hidden names
/// (leading `.`) and symlinks never count. Sorted by name; a `!name/` negation un-hides.
pub(crate) fn hidden_repos(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut gitignore = ignore::gitignore::GitignoreBuilder::new(root);
    // A missing file is fine; only the rules that exist apply.
    let _ = gitignore.add(root.join(".gitignore"));
    let _ = gitignore.add(root.join(".git/info/exclude"));
    let Ok(gi) = gitignore.build() else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !entry.path().is_dir() {
            continue;
        }
        let git = entry.path().join(".git");
        if !git.is_dir() && !git.is_file() {
            continue;
        }
        if gi.matched(entry.path(), true).is_ignore() {
            out.push(name);
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project root whose `.gitignore` holds `lines`, with `.git` and the sub-repos of
    /// `repos` (a repo name may also be given as a tuple pair of files).
    fn project(lines: &str, repos: &[&str]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join(".git")).unwrap();
        std::fs::write(d.path().join(".gitignore"), lines).unwrap();
        for repo in repos {
            std::fs::create_dir_all(d.path().join(repo).join(".git")).unwrap();
        }
        d
    }

    #[test]
    fn ignored_sub_repo_with_git_folder_counts() {
        let d = project("backend/\n", &["backend"]);
        assert_eq!(hidden_repos(d.path()), ["backend"]);
    }

    #[test]
    fn ignored_sub_repo_with_git_file_counts() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join(".git")).unwrap();
        std::fs::write(d.path().join(".gitignore"), "backend/\n").unwrap();
        std::fs::create_dir(d.path().join("backend")).unwrap();
        std::fs::write(
            d.path().join("backend/.git"),
            "gitdir: ../.git/modules/backend\n",
        )
        .unwrap();
        assert_eq!(hidden_repos(d.path()), ["backend"]);
    }

    #[test]
    fn ignored_folder_without_git_does_not_count() {
        let d = project("vendor/\n", &[]);
        std::fs::create_dir(d.path().join("vendor")).unwrap();
        assert!(hidden_repos(d.path()).is_empty());
    }

    #[test]
    fn sub_repo_that_is_not_ignored_does_not_count() {
        let d = project("target/\n", &["backend"]);
        assert!(hidden_repos(d.path()).is_empty());
    }

    #[test]
    fn hidden_name_never_counts() {
        let d = project(".x/\n", &[".x"]);
        assert!(hidden_repos(d.path()).is_empty());
    }

    #[test]
    fn negation_un_hides() {
        let d = project("target/\nbackend/\n!backend/\n", &["backend"]);
        assert!(hidden_repos(d.path()).is_empty());
    }

    #[test]
    fn no_gitignore_is_empty() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join(".git")).unwrap();
        std::fs::create_dir(d.path().join("backend")).unwrap();
        assert!(hidden_repos(d.path()).is_empty());
    }

    #[test]
    fn names_are_sorted() {
        let d = project("zoo/\natlas/\n", &["zoo", "atlas"]);
        assert_eq!(hidden_repos(d.path()), ["atlas", "zoo"]);
    }

    #[test]
    fn exclude_file_counts_too() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".git/info")).unwrap();
        std::fs::write(d.path().join(".git/info/exclude"), "backend/\n").unwrap();
        std::fs::create_dir(d.path().join("backend")).unwrap();
        std::fs::create_dir(d.path().join("backend/.git")).unwrap();
        assert_eq!(hidden_repos(d.path()), ["backend"]);
    }
}
