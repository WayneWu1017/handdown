//! Keeps every file operation inside one project root.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::deps::{DepLookupError, DepRoots};
use crate::snapshot::generated;

/// handdown's own folder in the project (task state, snapshots); off limits to the model.
pub const STATE_DIR: &str = ".handdown";

// The names from before the rename. That version may still be enabled beside this one and
// runs the commands in its settings file, so both stay as closed as the current names.
const FORMER_STATE_DIR: &str = ".llm-bridge";
const FORMER_PROTECTED: [&str; 1] = [".llm-bridge.toml"];

/// True when `rel`, a `/`-separated path under the root, is a state folder itself.
pub(crate) fn is_state_dir_name(rel: &str) -> bool {
    rel.eq_ignore_ascii_case(STATE_DIR) || rel.eq_ignore_ascii_case(FORMER_STATE_DIR)
}

// The model may read the three groups below, never change them.

/// Files and folders in the project root whose content a tool on this computer runs as
/// commands.
const PROTECTED: [&str; 3] = [".handdown.toml", ".mcp.json", ".vscode"];
/// Folders a coding agent takes its settings and instructions from, at any depth.
const AGENT_DIRS: [&str; 3] = [".claude", ".codex", ".agents"];
/// Files a coding agent takes its instructions from, at any depth.
const AGENT_FILES: [&str; 5] = [
    "CLAUDE.md",
    "CLAUDE.local.md",
    "AGENTS.md",
    "AGENTS.override.md",
    "GEMINI.md",
];

/// Every protected name, for the text that tells the cloud agent about them.
#[cfg(test)]
pub(crate) fn protected_names() -> impl Iterator<Item = &'static str> {
    PROTECTED.into_iter().chain(AGENT_DIRS).chain(AGENT_FILES)
}

#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    #[error("project root is not a git repository (no .git found)")]
    NotGitRepo,
    #[error("path '{0}' is outside the project root; use a path relative to the project")]
    Escape(String),
    #[error("paths inside .git/ are not allowed")]
    GitDir,
    #[error("paths inside .handdown/ are internal to handdown and not available")]
    StateDir,
    #[error("file or directory '{0}' does not exist")]
    NotFound(String),
    #[error(
        "'{0}' can run commands or instruct the agents on this computer, so the local model may not change it; leave it and say what it needs in your finish summary"
    )]
    Protected(String),
    #[error(
        "'{0}' is a protected acceptance test (protected_tests in .handdown.toml), so the local model may not change it; make the code pass it as it is, and if the test itself is wrong, say so in your finish summary or ask with ask_cloud"
    )]
    ProtectedTest(String),
    #[error(
        "'{0}' would be run instead of a program of the same name by verify or check commands, so choose another file name"
    )]
    Shadow(String),
    #[error("dependency sources are read-only")]
    DepReadOnly,
    #[error("{0}")]
    Dep(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// What a read-only tool may open.
#[derive(Debug, PartialEq, Eq)]
pub enum Readable {
    /// A real path; `dep` is true inside a dependency's source directory.
    Path { abs: PathBuf, dep: bool },
    /// The bare `dep:` path: the dependency listing.
    DepList,
}

const DEP_PREFIX: &str = "dep:";

#[derive(Debug, Clone)]
pub struct Sandbox {
    root: PathBuf,
    deps: Arc<DepRoots>,
    /// Command names and the extra PATH used to refuse new files that would shadow them.
    shadow: Option<ShadowGuard>,
    /// Acceptance tests the model may not change; empty = all files are writable.
    protected_tests: Option<ignore::gitignore::Gitignore>,
}

#[derive(Debug, Clone)]
struct ShadowGuard {
    names: Vec<String>,
    path: Vec<PathBuf>,
    pathext: Vec<String>,
}

impl Sandbox {
    pub fn new(project_root: &Path) -> Result<Sandbox, SandboxError> {
        let root = dunce::canonicalize(project_root)?;
        if !root.join(".git").exists() {
            return Err(SandboxError::NotGitRepo);
        }
        Ok(Sandbox {
            root,
            deps: Arc::default(),
            shadow: None,
            protected_tests: None,
        })
    }

    pub fn with_deps(mut self, deps: Arc<DepRoots>) -> Sandbox {
        self.deps = deps;
        self
    }

    /// Mark gitignore-style acceptance-test patterns as read-only to the model.
    pub fn with_protected_tests(mut self, patterns: &[String]) -> Sandbox {
        let patterns: Vec<String> = patterns
            .iter()
            .filter_map(|pattern| normalize_protected_test_pattern(pattern))
            .collect();
        self.protected_tests = (!patterns.is_empty()).then(|| {
            let mut builder = ignore::gitignore::GitignoreBuilder::new("");
            builder
                .case_insensitive(cfg!(windows) || cfg!(target_os = "macos"))
                .expect("case-insensitive matching is always supported");
            for pattern in &patterns {
                builder
                    .add_line(None, pattern)
                    .expect("project config already validated protected_tests");
            }
            builder.build().expect("validated patterns build")
        });
        self
    }

    /// Whether `abs` is a protected test file or directory, excluding build output.
    pub fn is_protected_test(&self, abs: &Path) -> bool {
        let Some(matcher) = &self.protected_tests else {
            return false;
        };
        if !starts_with_root(abs, &self.root) {
            return false;
        }
        let rel = self.relative(abs);
        if rel.is_empty() {
            return false;
        }
        let is_dir = abs.is_dir();
        let rel = PathBuf::from(
            rel.split('/')
                .map(windows_name)
                .collect::<Vec<_>>()
                .join("/"),
        );
        // Build output is never protected, even when a pattern names it. It is looked for
        // only after a match, because that reads a file in every parent directory.
        matcher.matched_path_or_any_parents(rel, is_dir).is_ignore()
            && !abs
                .ancestors()
                .skip(usize::from(!is_dir))
                .take_while(|dir| *dir != self.root)
                .any(generated)
    }

    pub fn has_protected_tests(&self) -> bool {
        self.protected_tests.is_some()
    }

    /// Refuse new files that a `cmd /C` command could run instead of its real program.
    /// `env` contains the project's extra environment, including a possible PATH override.
    pub fn guard_commands(mut self, lines: &[&str], env: &[(String, String)]) -> Sandbox {
        let pathext =
            std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
        let pathext = split_list(&pathext, ';')
            .into_iter()
            .map(|ext| ext.trim_start_matches('.').to_string())
            .collect::<Vec<_>>();
        let path = env
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case("path"))
            .map(|(_, value)| value.clone())
            .or_else(|| std::env::var("PATH").ok())
            .unwrap_or_default();
        self.shadow = Some(ShadowGuard {
            names: command_names(lines, &pathext),
            path: std::env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .collect(),
            pathext,
        });
        self
    }

    /// Check a file that is about to be created. Existing files are not covered here.
    pub fn check_creatable(&self, rel: &str, abs: &Path) -> Result<(), SandboxError> {
        if !cfg!(windows) {
            return Ok(());
        }
        let Some(guard) = &self.shadow else {
            return Ok(());
        };
        let file_name = abs.file_name().map(|name| name.to_string_lossy());
        let Some(file_name) = file_name else {
            return Ok(());
        };
        let name = windows_name(&file_name);
        let (stem, extension) = name
            .rsplit_once('.')
            .map(|(stem, ext)| (stem, Some(ext.to_string())))
            .unwrap_or((name.as_str(), None));
        let core = extension.as_deref().is_some_and(|ext| {
            ["com", "exe", "bat", "cmd"]
                .iter()
                .any(|core| ext.eq_ignore_ascii_case(core))
        });
        let other_pathext = !core
            && extension.as_deref().is_some_and(|ext| {
                guard
                    .pathext
                    .iter()
                    .any(|pathext| pathext.eq_ignore_ascii_case(ext))
            });
        let matches_command = guard
            .names
            .iter()
            .any(|command| command.eq_ignore_ascii_case(stem));
        if !core && !other_pathext {
            return Ok(());
        }
        let shadowed = matches_command
            || (core
                && (path_has_program(&guard.path, stem, &guard.pathext)
                    || node_bin_has_program(abs, stem, &guard.pathext, &self.root)
                    || same_folder_has_program(abs, stem)));
        if shadowed {
            return Err(SandboxError::Shadow(rel.to_string()));
        }
        Ok(())
    }

    pub fn deps(&self) -> &DepRoots {
        &self.deps
    }

    /// `dep:` paths go through the dependency table; everything else through `resolve`.
    pub fn resolve_readable(&self, rel: &str) -> Result<Readable, SandboxError> {
        let Some(spec) = rel.strip_prefix(DEP_PREFIX) else {
            return Ok(Readable::Path {
                abs: self.resolve(rel)?,
                dep: false,
            });
        };
        if spec.trim_matches(['/', '\\']).is_empty() {
            return Ok(Readable::DepList);
        }
        match self.deps.resolve(spec) {
            Ok(abs) => Ok(Readable::Path { abs, dep: true }),
            Err(DepLookupError::Invalid(m)) => Err(SandboxError::Dep(m)),
            Err(DepLookupError::NotFound(_)) => Err(SandboxError::NotFound(rel.to_string())),
        }
    }

    /// Path as shown to the model: `dep:name@ver/...` inside a dependency, else `relative`.
    pub fn display_path(&self, abs: &Path) -> String {
        self.deps.display(abs).unwrap_or_else(|| self.relative(abs))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolve an existing path inside the root.
    pub fn resolve(&self, rel: &str) -> Result<PathBuf, SandboxError> {
        let lexical = self.lexical(rel)?;
        let canon = match dunce::canonicalize(&lexical) {
            Ok(p) => p,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(SandboxError::NotFound(rel.to_string()));
            }
            Err(e) => return Err(e.into()),
        };
        self.check(&canon, rel)?;
        Ok(canon)
    }

    /// Resolve a path that may not exist yet (for file creation).
    pub fn resolve_new(&self, rel: &str) -> Result<PathBuf, SandboxError> {
        let lexical = self.lexical(rel)?;
        // The path itself exists (possibly as a symlink): resolve it fully. A dangling
        // symlink cannot be canonicalized and is refused, so writes never follow it.
        if std::fs::symlink_metadata(&lexical).is_ok() {
            let canon =
                dunce::canonicalize(&lexical).map_err(|_| SandboxError::Escape(rel.to_string()))?;
            self.check(&canon, rel)?;
            return Ok(canon);
        }
        // Canonicalize the deepest existing ancestor so symlinks are followed.
        // symlink_metadata (not exists()) so a dangling link counts as existing.
        let mut existing = lexical.as_path();
        let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
        while std::fs::symlink_metadata(existing).is_err() {
            match (existing.parent(), existing.file_name()) {
                (Some(parent), Some(name)) => {
                    rest.push(name);
                    existing = parent;
                }
                _ => return Err(SandboxError::Escape(rel.to_string())),
            }
        }
        let mut full = dunce::canonicalize(existing)?;
        for name in rest.into_iter().rev() {
            full.push(name);
        }
        self.check(&full, rel)?;
        Ok(full)
    }

    /// Refuse to change a file that runs commands or instructs an agent. `rel` is the path as given and `abs`
    /// what it resolved to; both are checked, so a symbolic link cannot hide either side.
    pub fn check_writable(&self, rel: &str, abs: &Path) -> Result<(), SandboxError> {
        let skip = self.root.components().count();
        let protected = |p: &Path| {
            let names: Vec<String> = p
                .components()
                .skip(skip)
                .map(|c| windows_name(&c.as_os_str().to_string_lossy()))
                .collect();
            let listed =
                |list: &[&str], name: &String| list.iter().any(|p| name.eq_ignore_ascii_case(p));
            names
                .first()
                .is_some_and(|n| listed(&PROTECTED, n) || listed(&FORMER_PROTECTED, n))
                || names.iter().any(|n| listed(&AGENT_DIRS, n))
                || names.last().is_some_and(|n| listed(&AGENT_FILES, n))
        };
        if protected(&self.lexical(rel)?) || protected(abs) {
            return Err(SandboxError::Protected(rel.to_string()));
        }
        if self.is_protected_test(&self.lexical(rel)?) || self.is_protected_test(abs) {
            return Err(SandboxError::ProtectedTest(rel.to_string()));
        }
        Ok(())
    }

    /// `/`-separated path relative to the root, for display.
    pub fn relative(&self, abs: &Path) -> String {
        let skip = self.root.components().count();
        abs.components()
            .skip(skip)
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }

    /// True for `<root>/.handdown` itself (the folder, not a same-named one deeper down).
    pub fn is_state_dir(&self, abs: &Path) -> bool {
        is_state_dir_name(&self.relative(abs))
    }

    /// The path joined onto the root and normalized, without touching the filesystem
    /// (symlinks are not followed). Fails like `resolve` when it leaves the root.
    pub fn lexical_path(&self, rel: &str) -> Result<PathBuf, SandboxError> {
        self.lexical(rel)
    }

    /// Join onto the root and resolve `.`/`..` without touching the filesystem.
    fn lexical(&self, rel: &str) -> Result<PathBuf, SandboxError> {
        if rel.starts_with(DEP_PREFIX) {
            return Err(SandboxError::DepReadOnly);
        }
        let p = Path::new(rel);
        let joined = if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.root.join(p)
        };
        let mut out = PathBuf::new();
        for c in joined.components() {
            match c {
                Component::CurDir => {}
                Component::ParentDir => {
                    if !out.pop() {
                        return Err(SandboxError::Escape(rel.to_string()));
                    }
                }
                other => out.push(other.as_os_str()),
            }
        }
        if !self.contains(&out) {
            return Err(SandboxError::Escape(rel.to_string()));
        }
        Ok(out)
    }

    fn check(&self, abs: &Path, rel: &str) -> Result<(), SandboxError> {
        if !self.contains(abs) {
            return Err(SandboxError::Escape(rel.to_string()));
        }
        let skip = self.root.components().count();
        if abs
            .components()
            .skip(skip)
            .any(|c| c.as_os_str().eq_ignore_ascii_case(".git"))
        {
            return Err(SandboxError::GitDir);
        }
        let first = abs.components().nth(skip);
        if first.is_some_and(|c| is_state_dir_name(&c.as_os_str().to_string_lossy())) {
            return Err(SandboxError::StateDir);
        }
        Ok(())
    }

    fn contains(&self, p: &Path) -> bool {
        starts_with_root(p, &self.root)
    }
}

/// Split a semicolon-separated Windows list, keeping an empty entry out of the result.
fn split_list(value: &str, separator: char) -> Vec<String> {
    value
        .split(separator)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

/// Normalize one configured pattern: blank entries are absent and `./` is not significant.
pub(crate) fn normalize_protected_test_pattern(pattern: &str) -> Option<String> {
    let pattern = pattern.trim();
    let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
    (!pattern.is_empty()).then(|| pattern.to_string())
}

/// The name Windows opens: `name::$DATA`, `name.` and `name ` are all `name`.
fn windows_name(name: &str) -> String {
    name.split(':')
        .next()
        .unwrap_or_default()
        .trim_end_matches(['.', ' '])
        .to_string()
}

/// Remove a PATHEXT extension from a command word, when it has one.
fn without_pathext(word: &str, pathext: &[String]) -> Option<String> {
    let name = windows_name(word);
    let (stem, extension) = name.rsplit_once('.')?;
    pathext
        .iter()
        .any(|ext| ext.eq_ignore_ascii_case(extension))
        .then(|| stem.to_string())
}

/// Strip an optional command prefix and surrounding quotes from one word.
fn command_word(word: &str) -> String {
    word.strip_prefix('@')
        .unwrap_or(word)
        .trim_matches(['\"', '\''])
        .trim_start_matches('@')
        .to_string()
}

/// Command names in shell lines, with one word after `call` or `npx` included.
fn command_names(lines: &[&str], pathext: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for line in lines {
        for part in line.split(['&', '|', '(', ')', '\n', '\r']) {
            let words: Vec<String> = part
                .split_whitespace()
                .map(|word| word.trim_matches(['\"', '\'']).to_string())
                .collect();
            let Some(first) = words.first() else {
                continue;
            };
            let first = command_word(first);
            let mut selected = vec![first];
            if (selected[0].eq_ignore_ascii_case("call") || selected[0].eq_ignore_ascii_case("npx"))
                && let Some(next) = words.get(1)
            {
                selected.push(command_word(next));
            }
            for word in selected {
                if word.contains(['/', '\\']) {
                    continue;
                }
                if let Some(name) = without_pathext(&word, pathext) {
                    names.push(name);
                } else {
                    names.push(windows_name(&word));
                }
            }
        }
    }
    names
}

/// Whether `dir` holds `<stem>.<ext>` for an extension in PATHEXT. Directory entries are
/// compared case-insensitively so a temporary test PATH also works on a case-sensitive FS.
fn file_with_extension(dir: &Path, stem: &str, pathext: &[String]) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = windows_name(&entry.file_name().to_string_lossy());
        let Some((candidate, extension)) = name.rsplit_once('.') else {
            return false;
        };
        candidate.eq_ignore_ascii_case(stem)
            && pathext
                .iter()
                .any(|ext| ext.eq_ignore_ascii_case(extension))
            && entry.path().is_file()
    })
}

fn path_has_program(path: &[PathBuf], stem: &str, pathext: &[String]) -> bool {
    path.iter()
        .any(|dir| file_with_extension(dir, stem, pathext))
}

/// Look in `node_modules\.bin` in the new file's folder and each folder up to the root.
fn node_bin_has_program(abs: &Path, stem: &str, pathext: &[String], root: &Path) -> bool {
    let mut dir = abs.parent();
    while let Some(folder) = dir {
        if file_with_extension(&folder.join("node_modules").join(".bin"), stem, pathext) {
            return true;
        }
        if !starts_with_root(folder, root)
            || folder.components().count() <= root.components().count()
        {
            break;
        }
        dir = folder.parent();
    }
    false
}

/// Whether the destination folder already holds the wrapper or executable with this stem.
fn same_folder_has_program(abs: &Path, stem: &str) -> bool {
    let Some(dir) = abs.parent() else {
        return false;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        if !entry.path().is_file() {
            return false;
        }
        let name = windows_name(&entry.file_name().to_string_lossy()).to_lowercase();
        let stem = stem.to_lowercase();
        name == stem
            || [".com", ".exe", ".bat", ".cmd"]
                .iter()
                .any(|ext| name.strip_suffix(ext) == Some(stem.as_str()))
    })
}

/// `p` is `base` or inside it (Windows ignores case).
pub(crate) fn starts_with_root(p: &Path, base: &Path) -> bool {
    if cfg!(windows) {
        let norm = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
        norm(p).starts_with(norm(base))
    } else {
        p.starts_with(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> (tempfile::TempDir, Sandbox) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        std::fs::write(dir.path().join(".git/config"), "x").unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/a.rs"), "fn a() {}").unwrap();
        let sb = Sandbox::new(dir.path()).unwrap();
        (dir, sb)
    }

    #[cfg(windows)]
    fn guarded(sb: &Sandbox, lines: &[&str], path: &Path) -> Sandbox {
        sb.clone().guard_commands(
            lines,
            &[("pAtH".to_string(), path.to_string_lossy().into_owned())],
        )
    }

    #[cfg(windows)]
    fn is_shadow(sb: &Sandbox, rel: &str) -> bool {
        let abs = sb.root().join(rel);
        matches!(sb.check_creatable(rel, &abs), Err(SandboxError::Shadow(_)))
    }

    #[test]
    fn protected_tests_match_and_ignore_build_output() {
        let (d, sb) = project();
        std::fs::create_dir_all(d.path().join("tests")).unwrap();
        std::fs::write(d.path().join("tests/api.rs"), "original").unwrap();
        std::fs::write(d.path().join("expected.golden"), "original").unwrap();
        std::fs::create_dir_all(d.path().join("node_modules/tests")).unwrap();
        std::fs::write(d.path().join("node_modules/tests/api.rs"), "generated").unwrap();
        let sb =
            sb.with_protected_tests(&["tests/".into(), "*.golden".into(), "!tests/api.rs".into()]);
        assert!(!sb.is_protected_test(&sb.root().join("tests/api.rs")));
        assert!(sb.is_protected_test(&sb.root().join("expected.golden")));
        assert!(!sb.is_protected_test(&sb.root().join("node_modules/tests/api.rs")));
        assert!(!sb.is_protected_test(&sb.root().join("src/a.rs")));
        assert!(
            !Sandbox::new(d.path())
                .unwrap()
                .is_protected_test(&sb.root().join("tests/api.rs"))
        );
    }

    #[test]
    fn protected_test_directory_and_cached_directory_are_excluded() {
        let (d, sb) = project();
        std::fs::create_dir_all(d.path().join("tests")).unwrap();
        let sb = sb.with_protected_tests(&["tests/".into()]);
        assert!(sb.is_protected_test(&sb.root().join("tests")));
        std::fs::create_dir_all(d.path().join("tests/__pycache__")).unwrap();
        assert!(!sb.is_protected_test(&sb.root().join("tests/__pycache__")));
        assert!(!sb.is_protected_test(&sb.root().join("tests/__pycache__/api.rs")));
    }

    #[test]
    fn protected_test_path_patterns_are_anchored_at_the_root() {
        let (_d, sb) = project();
        let sb = sb.with_protected_tests(&["tests/api_contract.rs".into(), "/accept/".into()]);
        let protected_in_root = |rel: &str| sb.is_protected_test(&sb.root().join(rel));
        assert!(protected_in_root("tests/api_contract.rs"));
        assert!(protected_in_root("accept/a.rs"));
        assert!(!protected_in_root("sub/tests/api_contract.rs"));
        assert!(!protected_in_root("sub/accept/a.rs"));
        assert_eq!(
            protected_in_root("Tests/API_Contract.rs"),
            cfg!(windows) || cfg!(target_os = "macos")
        );
    }

    #[test]
    fn rejects_non_git_root() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            Sandbox::new(dir.path()),
            Err(SandboxError::NotGitRepo)
        ));
    }

    #[test]
    fn lexical_path_does_not_follow_symlinks_and_rejects_escape() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join(".git")).unwrap();
        std::fs::create_dir(d.path().join("src")).unwrap();
        let sb = Sandbox::new(d.path()).unwrap();
        // Missing paths are fine: nothing is looked up on disk.
        let p = sb.lexical_path("src/../src/none.rs").unwrap();
        assert_eq!(sb.relative(&p), "src/none.rs");
        assert!(matches!(
            sb.lexical_path("../x"),
            Err(SandboxError::Escape(_))
        ));
        #[cfg(unix)]
        {
            std::fs::write(d.path().join("src/real.rs"), "x").unwrap();
            std::os::unix::fs::symlink(d.path().join("src/real.rs"), d.path().join("src/l.rs"))
                .unwrap();
            let p = sb.lexical_path("src/l.rs").unwrap();
            assert!(p.symlink_metadata().unwrap().file_type().is_symlink());
        }
    }

    fn project_with_dep() -> (tempfile::TempDir, Sandbox, std::path::PathBuf) {
        use crate::deps::test_support::{fake_home, lock_for};
        let (d, sb) = project();
        let home = fake_home(d.path(), &[("foo", "1.0.0")]);
        std::fs::write(d.path().join("Cargo.lock"), lock_for(&[("foo", "1.0.0")])).unwrap();
        let roots = DepRoots::discover_in(d.path(), Some(&home));
        let dir = home.join("registry/src/index.crates.io-abc/foo-1.0.0");
        (
            d,
            sb.with_deps(Arc::new(roots)),
            dunce::canonicalize(dir).unwrap(),
        )
    }

    #[test]
    fn dep_paths_are_read_only_for_every_resolver() {
        let (_d, sb, _dir) = project_with_dep();
        for f in [
            Sandbox::resolve,
            Sandbox::resolve_new,
            Sandbox::lexical_path,
        ] {
            let err = f(&sb, "dep:foo/src/lib.rs").unwrap_err();
            assert!(matches!(err, SandboxError::DepReadOnly), "{err}");
            assert_eq!(err.to_string(), "dependency sources are read-only");
        }
    }

    #[test]
    fn resolve_readable_sends_dep_paths_to_the_table() {
        let (_d, sb, dir) = project_with_dep();
        match sb.resolve_readable("dep:foo/src/lib.rs").unwrap() {
            Readable::Path { abs, dep } => {
                assert!(dep);
                assert!(abs.starts_with(&dir), "{abs:?}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(sb.resolve_readable("dep:").unwrap(), Readable::DepList);
        assert_eq!(sb.resolve_readable("dep:/").unwrap(), Readable::DepList);
        assert!(matches!(
            sb.resolve_readable("dep:foo/nothing.rs"),
            Err(SandboxError::NotFound(_))
        ));
    }

    #[test]
    fn resolve_readable_leaves_project_paths_alone() {
        let (_d, sb) = project();
        assert!(matches!(
            sb.resolve_readable("src/a.rs").unwrap(),
            Readable::Path { dep: false, .. }
        ));
        assert!(matches!(
            sb.resolve_readable("../x"),
            Err(SandboxError::Escape(_))
        ));
        assert!(matches!(
            sb.resolve_readable(".git/config"),
            Err(SandboxError::GitDir)
        ));
    }

    #[test]
    fn resolve_readable_with_no_deps_explains() {
        let (_d, sb) = project();
        let err = sb.resolve_readable("dep:foo").unwrap_err();
        assert!(matches!(err, SandboxError::Dep(_)));
        assert!(err.to_string().contains("list_dir"), "{err}");
    }

    #[test]
    fn display_path_uses_dep_prefix_only_inside_packages() {
        let (d, sb, dir) = project_with_dep();
        assert_eq!(
            sb.display_path(&dir.join("src/lib.rs")),
            "dep:foo@1.0.0/src/lib.rs"
        );
        let a = sb.resolve("src/a.rs").unwrap();
        assert_eq!(sb.display_path(&a), "src/a.rs");
        let _ = d;
    }

    #[test]
    fn resolves_relative_inside() {
        let (_d, sb) = project();
        let p = sb.resolve("src/a.rs").unwrap();
        assert!(p.starts_with(sb.root()));
        assert_eq!(sb.relative(&p), "src/a.rs");
    }

    #[test]
    fn rejects_parent_escape() {
        let (_d, sb) = project();
        assert!(matches!(sb.resolve("../x"), Err(SandboxError::Escape(_))));
        assert!(matches!(
            sb.resolve_new("src/../../x"),
            Err(SandboxError::Escape(_))
        ));
    }

    #[test]
    fn rejects_absolute_outside() {
        let (_d, sb) = project();
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join("f"), "x").unwrap();
        let abs = other.path().join("f");
        assert!(matches!(
            sb.resolve(abs.to_str().unwrap()),
            Err(SandboxError::Escape(_))
        ));
        assert!(matches!(
            sb.resolve_new(other.path().join("g").to_str().unwrap()),
            Err(SandboxError::Escape(_))
        ));
    }

    #[test]
    fn rejects_git_dir() {
        let (_d, sb) = project();
        assert!(matches!(
            sb.resolve(".git/config"),
            Err(SandboxError::GitDir)
        ));
        assert!(matches!(
            sb.resolve_new(".git/hooks/x"),
            Err(SandboxError::GitDir)
        ));
    }

    #[test]
    fn rejects_state_dir() {
        let (d, sb) = project();
        std::fs::create_dir_all(d.path().join(".handdown/tasks/x")).unwrap();
        std::fs::write(d.path().join(".handdown/tasks/x/state.json"), "{}").unwrap();
        assert!(matches!(
            sb.resolve(".handdown/tasks/x/state.json"),
            Err(SandboxError::StateDir)
        ));
        // Any casing is refused (Windows folders are case-insensitive). `resolve_new` is
        // used for the upper-case spelling: on Linux `resolve` would say "not found" first.
        for p in [".handdown/new.txt", ".HANDDOWN/new.txt"] {
            assert!(
                matches!(sb.resolve_new(p), Err(SandboxError::StateDir)),
                "{p}"
            );
        }
    }

    #[test]
    fn allows_nested_state_named_dir() {
        let (d, sb) = project();
        std::fs::create_dir_all(d.path().join("sub/.handdown")).unwrap();
        std::fs::write(d.path().join("sub/.handdown/a.txt"), "x").unwrap();
        assert!(sb.resolve("sub/.handdown/a.txt").is_ok());
    }

    #[test]
    fn resolve_new_allows_missing_file() {
        let (_d, sb) = project();
        let p = sb.resolve_new("src/new/b.rs").unwrap();
        assert!(p.starts_with(sb.root()));
        assert_eq!(sb.relative(&p), "src/new/b.rs");
    }

    #[test]
    fn resolve_missing_is_not_found() {
        let (_d, sb) = project();
        assert!(matches!(
            sb.resolve("src/missing.rs"),
            Err(SandboxError::NotFound(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape() {
        let (d, sb) = project();
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join("f"), "x").unwrap();
        std::os::unix::fs::symlink(other.path(), d.path().join("src/link")).unwrap();
        assert!(matches!(
            sb.resolve("src/link/f"),
            Err(SandboxError::Escape(_))
        ));
        assert!(matches!(
            sb.resolve_new("src/link/new"),
            Err(SandboxError::Escape(_))
        ));
    }

    /// A dangling symlink must not let a "new" path write through to its target.
    #[test]
    fn rejects_dangling_symlink_target() {
        let (d, sb) = project();
        let other = tempfile::tempdir().unwrap();
        let target = other.path().join("outside.txt");
        let link = d.path().join("src/link.txt");
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&target, &link);
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(&target, &link);
        if made.is_err() {
            eprintln!("skipping: cannot create symlinks here");
            return;
        }
        assert!(sb.resolve_new("src/link.txt").is_err());
        assert!(!target.exists());
    }

    #[cfg(windows)]
    #[test]
    fn case_insensitive_root() {
        let (d, _sb) = project();
        let upper = d.path().to_str().unwrap().to_uppercase();
        let sb = Sandbox::new(Path::new(&upper)).unwrap();
        assert!(sb.resolve("src/a.rs").is_ok());
        assert!(sb.resolve("SRC/A.RS").is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn shadow_guard_refuses_command_names_and_path_programs() {
        let (_d, sb) = project();
        let path = tempfile::tempdir().unwrap();
        std::fs::write(path.path().join("from-path.exe"), "x").unwrap();
        let sb = guarded(&sb, &["cargo test", "echo ok"], path.path());
        assert!(is_shadow(&sb, "cargo.bat"));
        assert!(is_shadow(&sb, "CARGO.CMD"));
        assert!(is_shadow(&sb, "from-path.bat"));
        assert!(!is_shadow(&sb, "ordinary.bat"));
    }

    #[cfg(windows)]
    #[test]
    fn shadow_guard_refuses_node_bin_and_same_folder_programs() {
        let (d, sb) = project();
        let path = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("node_modules/.bin")).unwrap();
        std::fs::write(d.path().join("node_modules/.bin/local-tool.cmd"), "x").unwrap();
        std::fs::write(d.path().join("gradlew"), "wrapper").unwrap();
        std::fs::write(d.path().join("mvnw.cmd"), "wrapper").unwrap();
        let sb = guarded(&sb, &["echo ok"], path.path());
        assert!(is_shadow(&sb, "scripts/local-tool.bat"));
        assert!(is_shadow(&sb, "gradlew.bat"));
        assert!(is_shadow(&sb, "mvnw.bat"));
        assert!(
            sb.check_writable("gradlew", &d.path().join("gradlew"))
                .is_ok()
        );
        assert!(
            sb.check_writable("mvnw.cmd", &d.path().join("mvnw.cmd"))
                .is_ok()
        );
    }

    #[cfg(windows)]
    #[test]
    fn shadow_guard_allows_ordinary_scripts() {
        let (_d, sb) = project();
        let path = tempfile::tempdir().unwrap();
        let sb = guarded(&sb, &["node x.js", "python tree.py"], path.path());
        for rel in [
            "scripts/build.bat",
            "format.js",
            "tree.py",
            "README",
            "notes.txt",
        ] {
            assert!(!is_shadow(&sb, rel), "{rel} was refused");
        }
    }

    #[cfg(windows)]
    #[test]
    fn shadow_guard_parses_command_lines() {
        let (_d, sb) = project();
        let path = tempfile::tempdir().unwrap();
        let sb = guarded(
            &sb,
            &[
                "cd a && call gradlew test",
                "npx eslint x.js",
                "@\"quoted-tool\" arg",
            ],
            path.path(),
        );
        assert!(is_shadow(&sb, "gradlew.bat"));
        assert!(is_shadow(&sb, "eslint.cmd"));
        assert!(is_shadow(&sb, "quoted-tool.bat"));
        assert!(!is_shadow(&sb, "test.bat"));
    }

    #[cfg(windows)]
    #[test]
    fn shadow_guard_applies_rule_a_to_other_pathext_extensions() {
        let (_d, sb) = project();
        let path = tempfile::tempdir().unwrap();
        let mut sb = guarded(&sb, &["node x.js"], path.path());
        if let Some(guard) = &mut sb.shadow {
            guard.pathext = vec!["js".to_string()];
            guard.names = command_names(&["node x.js"], &guard.pathext);
        }
        assert!(is_shadow(&sb, "node.js"));
        assert!(!is_shadow(&sb, "format.js"));
    }

    #[test]
    fn the_former_names_stay_off_limits() {
        let (d, sb) = project();
        std::fs::create_dir_all(d.path().join(".llm-bridge/tasks")).unwrap();
        std::fs::write(d.path().join(".llm-bridge/tasks/s.json"), "{}").unwrap();
        std::fs::write(d.path().join(".llm-bridge.toml"), "verify = \"x\"\n").unwrap();
        assert!(matches!(
            sb.resolve(".llm-bridge/tasks/s.json"),
            Err(SandboxError::StateDir)
        ));
        assert!(matches!(
            sb.resolve_new(".LLM-BRIDGE/new.txt"),
            Err(SandboxError::StateDir)
        ));
        assert!(sb.is_state_dir(&sb.root().join(".llm-bridge")));
        assert!(is_state_dir_name(".llm-bridge"));
        let abs = sb.resolve(".llm-bridge.toml").unwrap();
        assert!(matches!(
            sb.check_writable(".llm-bridge.toml", &abs),
            Err(SandboxError::Protected(_))
        ));
    }
}
