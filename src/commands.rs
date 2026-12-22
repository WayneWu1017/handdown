//! Named commands (`run_command`): fixed commands detected from the project's own files.
//!
//! Detection looks at the project root and one directory below (git ignore rules apply,
//! hidden directories are skipped) and applies the same table to every directory.
//! `[commands]` in `.handdown.toml` may turn the whole thing off or replace single names.

use std::path::{Path, PathBuf};

use crate::config::{CommandEntry, CommandsConfig};
use crate::nested;

/// One command a task may run by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedCommand {
    /// "." or the name of one directory below the root.
    pub dir: String,
    pub name: String,
    pub run: String,
    /// The full command with `{filter}` in it; present only when a filter version exists.
    pub filter: Option<String>,
    /// `[pre, name, post]` of `package.json`'s scripts; only set for commands that come
    /// from `package.json`.
    pub package_script: Option<[Option<String>; 3]>,
}

/// Maven or Gradle, and where their wrapper script lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrapper {
    Maven,
    Gradle,
}

impl Wrapper {
    fn names(self, windows: bool) -> &'static [&'static str] {
        match (self, windows) {
            (Wrapper::Maven, true) => &["mvnw.cmd"],
            (Wrapper::Maven, false) => &["mvnw"],
            (Wrapper::Gradle, true) => &["gradlew.bat"],
            (Wrapper::Gradle, false) => &["gradlew"],
        }
    }
}

/// One entry of the detection table: the command name, its `run`, and the filter version
/// template (`{tool}` stands for `mvn` or `gradle`, `{filter}` for the filter).
type Entry = (&'static str, &'static str, Option<&'static str>);

/// One row of the detection table.
struct Row {
    /// File names (exact) or extensions (leading `.`).
    markers: &'static [&'static str],
    /// `Some` only for the format command; None = the row has no format command.
    format: Option<Entry>,
    /// Everything else, in table order; merged after `format`.
    entries: &'static [Entry],
    /// The row only counts when this file (if any) contains the text.
    requires: Option<(&'static str, &'static str)>,
    /// The tool names the row uses (replaced by the wrapper when one exists).
    tool: Option<Wrapper>,
}

/// Scripts offered from `package.json`; the table order is the listing order.
const PKG_NAMES: [&str; 6] = ["format", "lint", "test", "build", "check", "typecheck"];

const TABLE: [Row; 8] = [
    Row {
        markers: &["Cargo.toml"],
        format: Some(("format", "cargo fmt", None)),
        entries: &[
            ("lint", "cargo clippy --all-targets -- -D warnings", None),
            ("test", "cargo test", Some("cargo test {filter}")),
            ("build", "cargo build", None),
        ],
        requires: None,
        tool: None,
    },
    Row {
        markers: &["go.mod"],
        format: Some(("format", "gofmt -w .", None)),
        entries: &[
            ("lint", "go vet ./...", None),
            ("test", "go test ./...", Some("go test ./... -run {filter}")),
            ("build", "go build ./...", None),
        ],
        requires: None,
        tool: None,
    },
    Row {
        markers: &["pubspec.yaml"],
        format: Some(("format", "dart format .", None)),
        entries: &[
            ("lint", "flutter analyze", None),
            ("test", "flutter test", Some("flutter test --name {filter}")),
        ],
        requires: Some(("pubspec.yaml", "sdk: flutter")),
        tool: None,
    },
    // Ruff only when the project configures it; pytest does not depend on that.
    Row {
        markers: &["pyproject.toml"],
        format: Some(("format", "ruff format .", None)),
        entries: &[("lint", "ruff check .", None)],
        requires: Some(("pyproject.toml", "[tool.ruff")),
        tool: None,
    },
    Row {
        markers: &["pyproject.toml", "setup.py", "pytest.ini"],
        format: None,
        entries: &[("test", "pytest -q", Some("pytest -q -k {filter}"))],
        requires: None,
        tool: None,
    },
    Row {
        markers: &[".sln", ".slnx", ".csproj"],
        format: Some(("format", "dotnet format", None)),
        entries: &[
            ("lint", "dotnet format --verify-no-changes", None),
            ("test", "dotnet test", Some("dotnet test --filter {filter}")),
            ("build", "dotnet build", None),
        ],
        requires: None,
        tool: None,
    },
    Row {
        markers: &["pom.xml"],
        format: None,
        entries: &[
            ("test", "{tool} test", Some("{tool} test -Dtest={filter}")),
            ("build", "{tool} compile", None),
        ],
        requires: None,
        tool: Some(Wrapper::Maven),
    },
    Row {
        markers: &["build.gradle", "build.gradle.kts"],
        format: None,
        entries: &[
            ("test", "{tool} test", Some("{tool} test --tests {filter}")),
            ("build", "{tool} build", None),
        ],
        requires: None,
        tool: Some(Wrapper::Gradle),
    },
];

/// The commands the model may run in `root`, or nothing.
pub fn resolve(root: &Path, cfg: &CommandsConfig) -> Vec<NamedCommand> {
    if matches!(cfg, CommandsConfig::Enabled(false)) {
        return Vec::new();
    }
    // A table entry removes that name in every directory first; its own `run` (when not
    // blank) then lands in ".".
    let removed: Vec<&str> = match cfg {
        CommandsConfig::Table(table) => table.keys().map(String::as_str).collect(),
        CommandsConfig::Enabled(_) => Vec::new(),
    };
    let mut cmds = Vec::new();
    for (dir, path) in dirs(root) {
        cmds.extend(detect_dir(root, &path, &dir, &removed));
    }
    if let CommandsConfig::Table(table) = cfg {
        for (name, entry) in table {
            let (run, filter) = match entry {
                CommandEntry::Run(run) => (run, None),
                CommandEntry::Full(full) => (&full.run, full.filter.clone()),
            };
            // A blank run only removes the name.
            if !run.trim().is_empty() {
                cmds.push(NamedCommand {
                    dir: ".".into(),
                    name: name.clone(),
                    run: run.clone(),
                    filter,
                    package_script: None,
                });
            }
        }
    }
    cmds
}

/// "." first, then the one-level directories by name (hidden ones skipped, the project's
/// git ignore rules applied). Independent git repositories the ignore rules hide count
/// too; they come with the rest, sorted by name.
pub(crate) fn dirs(root: &Path) -> Vec<(String, PathBuf)> {
    let mut walk = ignore::WalkBuilder::new(root);
    walk.max_depth(Some(1))
        .hidden(false)
        // Only the project's own ignore files, never those of the folders above it.
        .parents(false)
        .follow_links(false)
        // The ignore rules apply even when the project is not a git checkout.
        .require_git(false);
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let result = walk
        .build()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_some_and(|t| t.is_dir()) && e.depth() <= 1);
    for entry in result {
        let path = entry.into_path();
        let dir = path.strip_prefix(root).ok().and_then(|p| {
            let s = p.to_string_lossy();
            if s.is_empty() {
                None
            } else {
                Some(s.into_owned())
            }
        });
        match dir {
            // The root itself is the "." entry and comes first.
            None => out.push((".".into(), root.to_path_buf())),
            Some(dir) if dir.starts_with('.') => {}
            Some(dir) => out.push((dir, path)),
        }
    }
    // An ignored directory that is a git repository of its own still offers its commands.
    for name in nested::hidden_repos(root) {
        if !out.iter().any(|(dir, _)| *dir == name) {
            let path = root.join(&name);
            out.push((name, path));
        }
    }
    // "." first, the rest by name; the walk order does not decide.
    let root_cmd = out.extract_if(.., |d| d.0 == ".").collect::<Vec<_>>();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    root_cmd.into_iter().chain(out).collect()
}

/// The commands in one directory: the table rows in table order, then `package.json`
/// scripts. A name an earlier row already gave, or one `removed`, wins.
fn detect_dir(root: &Path, dir: &Path, label: &str, removed: &[&str]) -> Vec<NamedCommand> {
    let mut cmds: Vec<NamedCommand> = Vec::new();
    for row in TABLE {
        if !row.marked(dir) {
            continue;
        }
        if let Some((file, needle)) = row.requires
            && !contains(&dir.join(file), needle)
        {
            continue;
        }
        let tool = match row.tool {
            Some(tool) => wrapper(root, label, tool).unwrap_or(tool.default_name().into()),
            None => String::new(),
        };
        for (name, run, filter) in row.format.into_iter().chain(row.entries.iter().copied()) {
            let run = if row.tool.is_some() {
                run.replace("{tool}", &tool)
            } else {
                run.to_string()
            };
            let filter = filter.map(|f| f.replace("{tool}", &tool));
            push(&mut cmds, label, name, &run, filter, None, removed);
        }
    }
    if let Ok(text) = std::fs::read_to_string(dir.join("package.json")) {
        let pm = package_manager(root, dir);
        let scripts = package_scripts(&text);
        for name in PKG_NAMES {
            let Some(script) = scripts.get(name) else {
                continue;
            };
            if script.contains("no test specified") {
                continue;
            }
            let run = format!("{pm} run {name}");
            let filter = (name == "test").then(|| format!("{pm} run test -- {{filter}}"));
            // Only commands that come from `package.json` carry the script values.
            push(
                &mut cmds,
                label,
                name,
                &run,
                filter,
                Some(script_of(&text, name)),
                removed,
            );
        }
    }
    cmds
}

fn push(
    cmds: &mut Vec<NamedCommand>,
    label: &str,
    name: &str,
    run: &str,
    filter: Option<String>,
    package_script: Option<[Option<String>; 3]>,
    removed: &[&str],
) {
    if removed.contains(&name) || cmds.iter().any(|c| c.name == name) {
        return;
    }
    cmds.push(NamedCommand {
        dir: label.to_string(),
        name: name.to_string(),
        run: run.to_string(),
        filter,
        package_script,
    });
}

impl Wrapper {
    fn default_name(self) -> &'static str {
        match self {
            Wrapper::Maven => "mvn",
            Wrapper::Gradle => "gradle",
        }
    }
}

impl Row {
    fn marked(&self, dir: &Path) -> bool {
        self.markers
            .iter()
            .any(|marker| match marker.strip_prefix('.') {
                Some(ext) => has_extension(dir, ext),
                None => dir.join(marker).is_file(),
            })
    }
}

fn has_extension(dir: &Path, ext: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        e.path().is_file()
            && e.path()
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(ext))
    })
}

/// The npm-family package manager of `dir`: its own lock file, else the root's.
fn package_manager(root: &Path, dir: &Path) -> &'static str {
    for p in [dir, root] {
        if p.join("pnpm-lock.yaml").is_file() {
            return "pnpm";
        }
        if p.join("yarn.lock").is_file() {
            return "yarn";
        }
        if p.join("bun.lock").is_file() || p.join("bun.lockb").is_file() {
            return "bun";
        }
    }
    "npm"
}

/// `scripts` of `package.json` text as name → script.
fn package_scripts(text: &str) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return out;
    };
    let Some(scripts) = v["scripts"].as_object() else {
        return out;
    };
    for (k, v) in scripts {
        if let Some(s) = v.as_str() {
            out.insert(k.clone(), s.to_string());
        }
    }
    out
}

/// `[pre<name>, <name>, post<name>]` of `package.json`'s scripts.
pub fn script_of(package_json: &str, name: &str) -> [Option<String>; 3] {
    let v: serde_json::Value = serde_json::from_str(package_json).unwrap_or_default();
    let script = |key: String| v["scripts"][key].as_str().map(str::to_string);
    [
        script(format!("pre{name}")),
        script(name.to_string()),
        script(format!("post{name}")),
    ]
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn contains(path: &Path, needle: &str) -> bool {
    read(path).contains(needle)
}

/// The wrapper script for `tool`: the one in `dir` when it has one (`.\mvnw.cmd` /
/// `./mvnw`), else the root's from a subdirectory (`..\mvnw.cmd` / `../mvnw`); None when
/// neither has one.
pub fn wrapper(root: &Path, dir: &str, tool: Wrapper) -> Option<String> {
    let windows = cfg!(windows);
    let local = if windows { ".\\" } else { "./" };
    let parent = if windows { "..\\" } else { "../" };
    let in_dir = if dir == "." {
        PathBuf::new()
    } else {
        PathBuf::from(dir)
    };
    for name in tool.names(windows) {
        if root.join(&in_dir).join(name).is_file() {
            return Some(format!("{local}{name}"));
        }
    }
    if dir != "." {
        for name in tool.names(windows) {
            if root.join(name).is_file() {
                return Some(format!("{parent}{name}"));
            }
        }
    }
    None
}

/// Finds the command `dir` / `name`; the error lists what is available.
pub fn find<'a>(
    cmds: &'a [NamedCommand],
    dir: &str,
    name: &str,
) -> Result<&'a NamedCommand, String> {
    let dir = normalize_dir(dir);
    cmds.iter()
        .find(|c| c.dir == dir && c.name == name)
        .ok_or_else(|| format!("no command {name} in {dir}; available:\n{}", listing(cmds)))
}

fn normalize_dir(dir: &str) -> String {
    let trimmed = dir.trim().replace('\\', "/");
    let stripped = trimmed.strip_prefix("./").unwrap_or(&trimmed);
    let stripped = stripped.strip_suffix('/').unwrap_or(stripped);
    if stripped.is_empty() {
        ".".into()
    } else {
        stripped.to_string()
    }
}

/// True when `filter` is safe to put into a command line: 1–100 characters, the first an
/// ASCII letter, digit or `_`, the rest also allowing `_ : . / -`.
pub fn valid_filter(filter: &str) -> bool {
    !filter.is_empty()
        && filter.len() <= 100
        && filter.chars().enumerate().all(|(i, c)| {
            c.is_ascii_alphanumeric() || c == '_' || (i > 0 && matches!(c, ':' | '.' | '/' | '-'))
        })
}

/// The shell command line for `cmd`, with `filter` put into its `{filter}` template.
pub fn command_line(cmd: &NamedCommand, filter: Option<&str>) -> Result<String, String> {
    match filter {
        None => Ok(cmd.run.clone()),
        Some(filter) => {
            if !valid_filter(filter) {
                return Err(format!("invalid filter: {filter:?}"));
            }
            match &cmd.filter {
                Some(template) => Ok(template.replace("{filter}", filter)),
                None => Err(format!(
                    "command {} in {} has no filter version",
                    cmd.name, cmd.dir
                )),
            }
        }
    }
}

/// One line per directory: `.: format, lint, test (filter), build`.
pub fn listing(cmds: &[NamedCommand]) -> String {
    let mut lines: Vec<String> = Vec::new();
    for cmd in cmds {
        let mark = if cmd.filter.is_some() {
            " (filter)"
        } else {
            ""
        };
        match lines.last_mut() {
            Some(last) if last.starts_with(&format!("{}:", cmd.dir)) => {
                last.push_str(&format!(", {}{mark}", cmd.name))
            }
            _ => lines.push(format!("{}: {}{mark}", cmd.dir, cmd.name)),
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled() -> CommandsConfig {
        CommandsConfig::Enabled(true)
    }

    /// A project with the given files; returns the resolved commands. A wrapper name is
    /// spelled with the platform's own extension (`mvnw` / `mvnw.cmd`, …).
    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for (name, body) in files {
            let path = d.path().join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(path, body).unwrap();
        }
        d
    }

    /// The Maven / Gradle wrapper file name on this platform.
    fn wrapper_name(tool: Wrapper) -> &'static str {
        match (tool, cfg!(windows)) {
            (Wrapper::Maven, true) => "mvnw.cmd",
            (Wrapper::Maven, false) => "mvnw",
            (Wrapper::Gradle, true) => "gradlew.bat",
            (Wrapper::Gradle, false) => "gradlew",
        }
    }

    fn with(files: &[(&str, &str)]) -> Vec<NamedCommand> {
        let d = project(files);
        resolve(d.path(), &enabled())
    }

    fn cmd<'a>(cmds: &'a [NamedCommand], dir: &str, name: &str) -> &'a NamedCommand {
        cmds.iter()
            .find(|c| c.dir == dir && c.name == name)
            .unwrap_or_else(|| panic!("no {name} in {dir}: {:?}", listing(cmds)))
    }

    #[test]
    fn cargo_row() {
        let cmds = with(&[("Cargo.toml", "[package]\n")]);
        assert_eq!(cmd(&cmds, ".", "format").run, "cargo fmt");
        assert_eq!(
            cmd(&cmds, ".", "lint").run,
            "cargo clippy --all-targets -- -D warnings"
        );
        assert_eq!(cmd(&cmds, ".", "test").run, "cargo test");
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some("cargo test {filter}")
        );
        assert_eq!(cmd(&cmds, ".", "build").run, "cargo build");
    }

    #[test]
    fn go_row() {
        let cmds = with(&[("go.mod", "module x\n")]);
        assert_eq!(cmd(&cmds, ".", "format").run, "gofmt -w .");
        assert_eq!(cmd(&cmds, ".", "lint").run, "go vet ./...");
        assert_eq!(cmd(&cmds, ".", "test").run, "go test ./...");
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some("go test ./... -run {filter}")
        );
        assert_eq!(cmd(&cmds, ".", "build").run, "go build ./...");
    }

    #[test]
    fn flutter_row_needs_the_sdk_line() {
        let cmds = with(&[("pubspec.yaml", "name: x\nenvironment:\n  sdk: flutter\n")]);
        assert_eq!(cmd(&cmds, ".", "format").run, "dart format .");
        assert_eq!(cmd(&cmds, ".", "lint").run, "flutter analyze");
        assert_eq!(cmd(&cmds, ".", "test").run, "flutter test");
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some("flutter test --name {filter}")
        );
        assert!(cmds.iter().all(|c| c.name != "build"));
        let plain = with(&[("pubspec.yaml", "name: x\n")]);
        assert!(plain.is_empty(), "{plain:?}");
    }

    #[test]
    fn python_row_needs_ruff_only_in_pyproject() {
        let cmds = with(&[("pyproject.toml", "[project]\n[tool.ruff]\n")]);
        assert_eq!(cmd(&cmds, ".", "format").run, "ruff format .");
        assert_eq!(cmd(&cmds, ".", "lint").run, "ruff check .");
        assert_eq!(cmd(&cmds, ".", "test").run, "pytest -q");
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some("pytest -q -k {filter}")
        );
        let no_ruff = with(&[("pyproject.toml", "[project]\n")]);
        let names: Vec<&str> = no_ruff.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["test"]);
    }

    #[test]
    fn dotnet_row() {
        let cmds = with(&[("App.csproj", "<Project/>")]);
        assert_eq!(cmd(&cmds, ".", "format").run, "dotnet format");
        assert_eq!(
            cmd(&cmds, ".", "lint").run,
            "dotnet format --verify-no-changes"
        );
        assert_eq!(cmd(&cmds, ".", "test").run, "dotnet test");
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some("dotnet test --filter {filter}")
        );
        assert_eq!(cmd(&cmds, ".", "build").run, "dotnet build");
    }

    #[test]
    fn maven_row() {
        let cmds = with(&[("pom.xml", "<project/>")]);
        assert_eq!(cmd(&cmds, ".", "test").run, "mvn test");
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some("mvn test -Dtest={filter}")
        );
        assert_eq!(cmd(&cmds, ".", "build").run, "mvn compile");
        assert!(cmds.iter().all(|c| c.name != "format" && c.name != "lint"));
    }

    #[test]
    fn gradle_row() {
        let cmds = with(&[("build.gradle.kts", "")]);
        assert_eq!(cmd(&cmds, ".", "test").run, "gradle test");
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some("gradle test --tests {filter}")
        );
        assert_eq!(cmd(&cmds, ".", "build").run, "gradle build");
    }

    #[test]
    fn wrapper_replaces_mvn_and_gradle() {
        let cmds = with(&[
            ("pom.xml", "<project/>"),
            (wrapper_name(Wrapper::Maven), ""),
        ]);
        let mvnw = wrapper_name(Wrapper::Maven);
        let local = if cfg!(windows) { ".\\" } else { "./" };
        assert_eq!(
            cmd(&cmds, ".", "test").run,
            format!("{local}{mvnw} test").as_str()
        );
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some(format!("{local}{mvnw} test -Dtest={{filter}}").as_str())
        );
        assert_eq!(
            cmd(&cmds, ".", "build").run,
            format!("{local}{mvnw} compile")
        );
        let cmds = with(&[
            ("sub/build.gradle", ""),
            (wrapper_name(Wrapper::Gradle), ""),
        ]);
        let gradlew = wrapper_name(Wrapper::Gradle);
        let expected = if cfg!(windows) { "..\\" } else { "../" };
        assert_eq!(
            cmd(&cmds, "sub", "test").run,
            format!("{expected}{gradlew} test").as_str()
        );
        assert_eq!(
            cmd(&cmds, "sub", "test").filter.as_deref(),
            Some(format!("{expected}{gradlew} test --tests {{filter}}").as_str())
        );
    }

    #[test]
    fn detects_one_level_down_and_skips_ignored() {
        let d = project(&[
            (".gitignore", "vendor/\n"),
            ("backend/go.mod", "module backend\n"),
            ("web/package.json", r#"{"scripts":{"build":"vite build"}}"#),
            ("vendor/go.mod", "module vendor\n"),
            ("a/b/go.mod", "module a\n"),
        ]);
        let cmds = resolve(d.path(), &enabled());
        let dirs: Vec<&str> = cmds.iter().map(|c| c.dir.as_str()).collect();
        assert!(dirs.contains(&"backend"), "{dirs:?}");
        assert!(dirs.contains(&"web"), "{dirs:?}");
        assert!(!dirs.contains(&"vendor"), "{dirs:?}");
        assert!(!dirs.contains(&"a"), "{dirs:?}");
    }

    #[test]
    fn ignored_sub_repo_still_offers_its_commands() {
        let d = project(&[
            (".gitignore", "target/\nbackend/\n"),
            (".git/HEAD", "ref: refs/heads/main\n"),
            ("Cargo.toml", "[package]\n"),
            ("backend/.git/HEAD", "ref: refs/heads/main\n"),
            ("backend/Cargo.toml", "[package]\n"),
        ]);
        let cmds = resolve(d.path(), &enabled());
        assert_eq!(cmd(&cmds, "backend", "test").run, "cargo test");
        assert!(cmds.iter().any(|c| c.dir == "backend" && c.name == "build"));
        let dirs: Vec<&str> = cmds.iter().map(|c| c.dir.as_str()).collect();
        assert_eq!(dirs.first().copied(), Some("."));
        // The rest stays sorted by name even though the walk skipped `backend/`.
        let mut rest: Vec<&str> = dirs[1..].to_vec();
        rest.sort_unstable();
        assert_eq!(dirs[1..], rest[..], "{dirs:?}");
    }

    #[test]
    fn a_plain_project_without_the_ignore_line_still_works() {
        let d = project(&[
            (".gitignore", "target/\n"),
            (".git/HEAD", "ref: refs/heads/main\n"),
            ("Cargo.toml", "[package]\n"),
            ("backend/.git/HEAD", "ref: refs/heads/main\n"),
            ("backend/Cargo.toml", "[package]\n"),
        ]);
        let cmds = resolve(d.path(), &enabled());
        // `backend/` is not hidden, so the walk found it once and nothing was added twice.
        assert_eq!(cmd(&cmds, "backend", "test").run, "cargo test");
        assert_eq!(
            listing(&cmds),
            ".: format, lint, test (filter), build\nbackend: format, lint, test (filter), build"
        );
    }

    #[test]
    fn lock_file_picks_the_package_manager() {
        let cmds = with(&[
            ("pnpm-lock.yaml", ""),
            ("package.json", r#"{"scripts":{"test":"vitest run"}}"#),
            ("sub/package.json", r#"{"scripts":{"test":"vitest run"}}"#),
            ("other/yarn.lock", ""),
            ("other/package.json", r#"{"scripts":{"test":"vitest run"}}"#),
            ("third/package.json", r#"{"scripts":{"test":"vitest run"}}"#),
        ]);
        assert_eq!(cmd(&cmds, ".", "test").run, "pnpm run test");
        assert_eq!(
            cmd(&cmds, ".", "test").filter.as_deref(),
            Some("pnpm run test -- {filter}")
        );
        // A subdirectory without a lock file uses the root's.
        assert_eq!(cmd(&cmds, "sub", "test").run, "pnpm run test");
        assert_eq!(cmd(&cmds, "third", "test").run, "pnpm run test");
        // `other/` has its own lock file and does not look at the root's.
        assert_eq!(cmd(&cmds, "other", "test").run, "yarn run test");
        // No lock file anywhere: npm.
        let bare = with(&[("package.json", r#"{"scripts":{"test":"vitest run"}}"#)]);
        assert_eq!(cmd(&bare, ".", "test").run, "npm run test");
        let bun = with(&[
            ("bun.lock", ""),
            ("package.json", r#"{"scripts":{"test":"bun test"}}"#),
        ]);
        assert_eq!(cmd(&bun, ".", "test").run, "bun run test");
    }

    #[test]
    fn package_json_only_offers_known_scripts_and_skips_placeholder() {
        let cmds = with(&[(
            "package.json",
            r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1","lint":"eslint .","weird":"x"}}"#,
        )]);
        assert_eq!(cmd(&cmds, ".", "lint").run, "npm run lint");
        assert!(cmds.iter().all(|c| c.name != "test"));
        assert!(cmds.iter().all(|c| c.name != "weird"));
        let full = with(&[(
            "package.json",
            r#"{"scripts":{"test":"vitest run","build":"tsc","typecheck":"tsc --noEmit"}}"#,
        )]);
        assert_eq!(cmd(&full, ".", "test").run, "npm run test");
        assert_eq!(
            cmd(&full, ".", "test").filter.as_deref(),
            Some("npm run test -- {filter}")
        );
        assert_eq!(
            cmd(&full, ".", "test").package_script,
            Some([None, Some("vitest run".into()), None])
        );
        assert_eq!(cmd(&full, ".", "build").run, "npm run build");
        assert_eq!(cmd(&full, ".", "typecheck").run, "npm run typecheck");
        assert!(cmd(&full, ".", "build").filter.is_none());
        assert_eq!(
            cmd(&full, ".", "build").package_script,
            Some([None, Some("tsc".into()), None])
        );
    }

    #[test]
    fn merge_keeps_the_upper_row() {
        let cmds = with(&[
            ("Cargo.toml", "[package]\n"),
            (
                "package.json",
                r#"{"scripts":{"test":"vitest run","lint":"eslint .","format":"prettier --w .","build":"cargo build --release"}}"#,
            ),
        ]);
        assert_eq!(cmd(&cmds, ".", "test").run, "cargo test");
        assert_eq!(
            cmd(&cmds, ".", "lint").run,
            "cargo clippy --all-targets -- -D warnings"
        );
        assert_eq!(cmd(&cmds, ".", "build").run, "cargo build");
        // The Cargo row is higher in the table, so it wins over `package.json`'s format.
        assert_eq!(cmd(&cmds, ".", "format").run, "cargo fmt");
    }

    #[test]
    fn config_overrides_every_dir() {
        let d = project(&[
            ("Cargo.toml", "[package]\n"),
            ("backend/Cargo.toml", "[package]\n"),
        ]);
        let cfg: CommandsConfig =
            toml::from_str("test = \"cargo test --workspace\"\ndeploy = \"./deploy.sh\"\n")
                .unwrap();
        let cmds = resolve(d.path(), &cfg);
        let test: Vec<&NamedCommand> = cmds.iter().filter(|c| c.name == "test").collect();
        assert_eq!(test.len(), 1, "{:?}", listing(&cmds));
        assert_eq!(test[0].dir, ".");
        assert_eq!(test[0].run, "cargo test --workspace");
        assert!(cmds.iter().any(|c| c.name == "lint" && c.dir == "backend"));
        assert_eq!(cmd(&cmds, ".", "deploy").run, "./deploy.sh");
    }

    #[test]
    fn blank_run_removes_a_name() {
        let d = project(&[("Cargo.toml", "[package]\n")]);
        let cfg: CommandsConfig = toml::from_str("[build]\nrun = \"\"\n").unwrap();
        let cmds = resolve(d.path(), &cfg);
        assert!(cmds.iter().all(|c| c.name != "build"), "{cmds:?}");
        assert!(cmds.iter().any(|c| c.name == "test"));
    }

    #[test]
    fn commands_false_is_empty() {
        let d = project(&[("Cargo.toml", "[package]\n")]);
        assert!(resolve(d.path(), &CommandsConfig::Enabled(false)).is_empty());
    }

    #[test]
    fn filter_template_without_placeholder_is_an_error() {
        let d = project(&[("Cargo.toml", "[package]\n")]);
        std::fs::write(
            d.path().join(".handdown.toml"),
            "[commands.test]\nrun = \"cargo test\"\nfilter = \"--exact\"\n",
        )
        .unwrap();
        let err = crate::config::ProjectConfig::load(d.path())
            .unwrap_err()
            .to_string();
        assert!(err.contains("test"), "{err}");
        assert!(err.contains("{filter}"), "{err}");
    }

    #[test]
    fn unknown_key_in_a_commands_entry_is_an_error() {
        let d = project(&[("Cargo.toml", "[package]\n")]);
        std::fs::write(
            d.path().join(".handdown.toml"),
            "[commands.test]\nrun = \"cargo test\"\nextra = 1\n",
        )
        .unwrap();
        // An untagged enum cannot name the offending key; the load must fail.
        assert!(crate::config::ProjectConfig::load(d.path()).is_err());
    }

    #[test]
    fn filter_rules() {
        for ok in ["a", "foo::bar_1", "src/a.test.ts", "_x", &"a".repeat(100)] {
            assert!(valid_filter(ok), "accepted: {ok}");
        }
        for bad in [
            "",
            &"a".repeat(101),
            "a b",
            "a&b",
            "a|b",
            "a;b",
            "a\"b",
            "-x",
            ".x",
            "é",
        ] {
            assert!(!valid_filter(bad), "rejected: {bad}");
        }
    }

    #[test]
    fn command_line_checks_filter_and_templates() {
        let cmds = with(&[("Cargo.toml", "[package]\n")]);
        let test = cmd(&cmds, ".", "test");
        assert_eq!(command_line(test, None).unwrap(), "cargo test");
        assert_eq!(
            command_line(test, Some("foo::bar")).unwrap(),
            "cargo test foo::bar"
        );
        assert!(command_line(test, Some("a b")).is_err());
        let build = cmd(&cmds, ".", "build");
        assert_eq!(command_line(build, None).unwrap(), "cargo build");
        assert!(command_line(build, Some("x")).is_err());
    }

    #[test]
    fn find_normalizes_dir() {
        let cmds = with(&[
            ("go.mod", "module x\n"),
            ("backend/go.mod", "module backend\n"),
        ]);
        assert!(find(&cmds, "./backend/", "test").is_ok());
        assert!(find(&cmds, "backend\\", "test").is_ok());
        assert!(find(&cmds, "", "test").is_ok());
        assert_eq!(find(&cmds, "backend", "test").unwrap().dir, "backend");
        let err = find(&cmds, "nope", "test").unwrap_err();
        assert!(err.contains("backend"), "{err}");
    }

    #[test]
    fn listing_is_one_line_per_dir() {
        let cmds = with(&[
            ("Cargo.toml", "[package]\n"),
            ("backend/go.mod", "module backend\n"),
        ]);
        assert_eq!(
            listing(&cmds),
            ".: format, lint, test (filter), build\nbackend: format, lint, test (filter), build"
        );
        assert!(listing(&[]).is_empty());
    }

    #[test]
    fn script_of_reads_pre_name_post() {
        let text = r#"{"scripts":{"pretest":"a","test":"b","posttest":"c","other":"d"}}"#;
        assert_eq!(
            script_of(text, "test"),
            [Some("a".into()), Some("b".into()), Some("c".into())]
        );
        assert_eq!(script_of(text, "lint"), [None, None, None]);
        assert_eq!(script_of("not json", "test"), [None, None, None]);
    }

    #[test]
    fn wrapper_uses_the_root_when_dir_has_none() {
        let d = project(&[(wrapper_name(Wrapper::Maven), ""), ("sub/keep.txt", "")]);
        let mvnw = wrapper_name(Wrapper::Maven);
        let local = if cfg!(windows) { ".\\" } else { "./" };
        assert_eq!(
            wrapper(d.path(), ".", Wrapper::Maven).as_deref(),
            Some(format!("{local}{mvnw}").as_str())
        );
        let expected = format!("{}{mvnw}", if cfg!(windows) { "..\\" } else { "../" });
        assert_eq!(
            wrapper(d.path(), "sub", Wrapper::Maven).as_deref(),
            Some(expected.as_str())
        );
        assert_eq!(wrapper(d.path(), "sub", Wrapper::Gradle), None);
        assert_eq!(
            wrapper(d.path(), "nope", Wrapper::Maven).as_deref(),
            Some(expected.as_str())
        );
        assert_eq!(wrapper(d.path(), ".", Wrapper::Gradle), None);
    }

    #[test]
    fn config_entry_with_a_filter_is_offered() {
        let d = tempfile::tempdir().unwrap();
        let cfg: crate::config::ProjectConfig = toml::from_str(
            "[commands]\ne2e = { run = \"npm run e2e\", filter = \"npm run e2e -- {filter}\" }\n",
        )
        .unwrap();
        let cmds = resolve(d.path(), &cfg.commands);
        let e2e = find(&cmds, ".", "e2e").unwrap();
        assert_eq!(command_line(e2e, None).unwrap(), "npm run e2e");
        assert_eq!(command_line(e2e, Some("a")).unwrap(), "npm run e2e -- a");
    }

    #[test]
    fn pytest_does_not_need_ruff() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("pyproject.toml"), "[project]\n").unwrap();
        let cmds = resolve(d.path(), &CommandsConfig::Enabled(true));
        let names: Vec<&str> = cmds.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["test"]);
    }

    #[test]
    fn maven_and_gradle_build_use_the_wrapper() {
        for (marker, tool, verb) in [
            ("pom.xml", Wrapper::Maven, "compile"),
            ("build.gradle", Wrapper::Gradle, "build"),
        ] {
            let d = tempfile::tempdir().unwrap();
            std::fs::write(d.path().join(marker), "").unwrap();
            std::fs::write(d.path().join(tool.names(cfg!(windows))[0]), "").unwrap();
            let cmds = resolve(d.path(), &CommandsConfig::Enabled(true));
            let wrapped = wrapper(d.path(), ".", tool).unwrap();
            assert_eq!(
                find(&cmds, ".", "build").unwrap().run,
                format!("{wrapped} {verb}")
            );
        }
    }
}
