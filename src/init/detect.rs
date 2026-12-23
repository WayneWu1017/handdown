//! Guess a verify (build/test) command from the files in the project root.

use std::path::Path;

use crate::commands::{Wrapper, wrapper};

/// The verify command for the project: from the root, or chained over the subprojects
/// one folder down when the root has no build file.
pub fn detect_verify(root: &Path) -> Option<String> {
    detect_in(root).or_else(|| sub_verify(root))
}

/// A quick check for a detected Rust verify command. Chained `cd` segments are kept,
/// while each `cargo check && cargo test --quiet` group becomes one all-targets check.
pub fn quick_check(verify: &str) -> Option<String> {
    let segments: Vec<&str> = verify.split(" && ").collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < segments.len() {
        if let Some(dir) = segments[i].strip_prefix("cd ") {
            if dir.trim().is_empty() || i + 1 >= segments.len() {
                return None;
            }
            out.push(segments[i].to_string());
            i += 1;
        }
        if i + 1 >= segments.len()
            || segments[i] != "cargo check"
            || segments[i + 1] != "cargo test --quiet"
        {
            return None;
        }
        out.push("cargo check --all-targets".to_string());
        i += 2;
    }
    (!out.is_empty()).then(|| out.join(" && "))
}

/// The root rules applied to one directory.
fn detect_in(dir: &Path) -> Option<String> {
    let has = |name: &str| dir.join(name).is_file();
    if has("Cargo.toml") {
        return Some("cargo check && cargo test --quiet".into());
    }
    if has("package.json") {
        if npm_has_real_test(&dir.join("package.json")) {
            return Some("npm test".into());
        }
    } else {
        if has("pyproject.toml") || has("setup.py") || has("pytest.ini") {
            return Some("pytest -q".into());
        }
        if has("go.mod") {
            return Some("go build ./... && go test ./...".into());
        }
    }
    // .NET, Maven and Gradle: also after a `package.json` without a real test.
    if has_dotnet(dir) {
        return Some("dotnet build && dotnet test".into());
    }
    if has("pom.xml") {
        let tool = wrapper(dir, ".", Wrapper::Maven).unwrap_or_else(|| "mvn".into());
        return Some(format!("{tool} test"));
    }
    if has("build.gradle") || has("build.gradle.kts") {
        let tool = wrapper(dir, ".", Wrapper::Gradle).unwrap_or_else(|| "gradle".into());
        return Some(format!("{tool} test"));
    }
    None
}

/// One folder down the root: the same rules per subproject, joined into one command
/// (`cd backend && ... && cd ../frontend && ...`).
fn sub_verify(root: &Path) -> Option<String> {
    let mut parts = Vec::new();
    let mut first = true;
    for (dir, path) in crate::commands::dirs(root) {
        if dir == "." {
            continue;
        }
        if let Some(cmd) = detect_in(&path) {
            parts.push(cd_to(&dir, first));
            parts.push(cmd);
            first = false;
        }
    }
    (!parts.is_empty()).then(|| parts.join(" && "))
}

/// `cd <dir>` into the first subproject, `cd ../<dir>` into a later one; quoted when the
/// name holds anything outside [A-Za-z0-9._-].
fn cd_to(dir: &str, first: bool) -> String {
    let prefix = if first { "" } else { "../" };
    if dir
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        format!("cd {prefix}{dir}")
    } else {
        format!("cd \"{prefix}{dir}\"")
    }
}

/// A solution or project file in the root itself: `dotnet` run there finds nothing deeper.
fn has_dotnet(root: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(root) else {
        return false;
    };
    entries.flatten().any(|e| {
        matches!(
            e.path().extension().and_then(|x| x.to_str()),
            Some("sln" | "slnx" | "csproj")
        ) && e.path().is_file()
    })
}

/// `scripts.test` exists and is not npm's placeholder.
fn npm_has_real_test(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    v["scripts"]["test"]
        .as_str()
        .is_some_and(|t| !t.contains("no test specified"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(files: &[(&str, &str)]) -> tempfile::TempDir {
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
    fn wrapper_name(tool: crate::commands::Wrapper) -> &'static str {
        match (tool, cfg!(windows)) {
            (crate::commands::Wrapper::Maven, true) => "mvnw.cmd",
            (crate::commands::Wrapper::Maven, false) => "mvnw",
            (crate::commands::Wrapper::Gradle, true) => "gradlew.bat",
            (crate::commands::Wrapper::Gradle, false) => "gradlew",
        }
    }

    #[test]
    fn detect_cargo() {
        let d = with(&[("Cargo.toml", "[package]\n")]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cargo check && cargo test --quiet")
        );
    }

    #[test]
    fn quick_check_examples() {
        assert_eq!(
            quick_check("cargo check && cargo test --quiet").as_deref(),
            Some("cargo check --all-targets")
        );
        assert_eq!(
            quick_check(
                "cd a && cargo check && cargo test --quiet && cd ../b && cargo check && cargo test --quiet"
            )
            .as_deref(),
            Some("cd a && cargo check --all-targets && cd ../b && cargo check --all-targets")
        );
        assert_eq!(
            quick_check(
                "cd backend && cargo check && cargo test --quiet && cd ../frontend && npm test"
            ),
            None
        );
        assert_eq!(quick_check(""), None);
    }

    #[test]
    fn detect_npm_with_real_test_script() {
        let d = with(&[("package.json", r#"{"scripts":{"test":"vitest run"}}"#)]);
        assert_eq!(detect_verify(d.path()).as_deref(), Some("npm test"));
    }

    #[test]
    fn detect_npm_default_script_is_none() {
        let d = with(&[(
            "package.json",
            r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#,
        )]);
        assert_eq!(detect_verify(d.path()), None);
        let d = with(&[("package.json", r#"{"name":"x"}"#)]);
        assert_eq!(detect_verify(d.path()), None);
    }

    #[test]
    fn detect_python() {
        let d = with(&[("pyproject.toml", "[project]\n")]);
        assert_eq!(detect_verify(d.path()).as_deref(), Some("pytest -q"));
    }

    #[test]
    fn detect_go() {
        let d = with(&[("go.mod", "module x\n")]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("go build ./... && go test ./...")
        );
    }

    #[test]
    fn detect_nothing() {
        let d = with(&[("README.md", "hi")]);
        assert_eq!(detect_verify(d.path()), None);
    }

    #[test]
    fn detect_dotnet() {
        let d = with(&[("App.sln", "")]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("dotnet build && dotnet test")
        );
        // A project file further down: the fallback finds it one folder below.
        let d = with(&[("src/App.csproj", "<Project/>")]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cd src && dotnet build && dotnet test")
        );
    }

    #[test]
    fn detect_maven() {
        let d = with(&[("pom.xml", "<project/>")]);
        assert_eq!(detect_verify(d.path()).as_deref(), Some("mvn test"));
        let name = wrapper_name(crate::commands::Wrapper::Maven);
        let d = with(&[("pom.xml", "<project/>"), (name, "")]);
        let prefix = if cfg!(windows) { ".\\" } else { "./" };
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some(format!("{prefix}{name} test").as_str())
        );
    }

    #[test]
    fn detect_gradle_wrapper() {
        let d = with(&[("build.gradle", "")]);
        assert_eq!(detect_verify(d.path()).as_deref(), Some("gradle test"));
        let name = wrapper_name(crate::commands::Wrapper::Gradle);
        let d = with(&[("build.gradle.kts", ""), (name, "")]);
        let prefix = if cfg!(windows) { ".\\" } else { "./" };
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some(format!("{prefix}{name} test").as_str())
        );
    }

    #[test]
    fn detect_subprojects_cargo_and_npm() {
        let d = with(&[
            ("backend/Cargo.toml", "[package]\n"),
            (
                "frontend/package.json",
                r#"{"scripts":{"test":"vitest run"}}"#,
            ),
        ]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cd backend && cargo check && cargo test --quiet && cd ../frontend && npm test")
        );
    }

    #[test]
    fn detect_single_subproject() {
        let d = with(&[("api/pyproject.toml", "[project]\n")]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cd api && pytest -q")
        );
    }

    #[test]
    fn root_build_file_still_wins() {
        let d = with(&[
            ("Cargo.toml", "[package]\n"),
            (
                "frontend/package.json",
                r#"{"scripts":{"test":"vitest run"}}"#,
            ),
        ]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cargo check && cargo test --quiet")
        );
    }

    #[test]
    fn subproject_without_real_test_is_skipped() {
        let d = with(&[
            ("backend/Cargo.toml", "[package]\n"),
            (
                "frontend/package.json",
                r#"{"scripts":{"build":"vite build"}}"#,
            ),
        ]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cd backend && cargo check && cargo test --quiet")
        );
    }

    #[test]
    fn subprojects_with_nothing_detected_is_none() {
        let d = with(&[("docs/readme.md", "hi")]);
        assert_eq!(detect_verify(d.path()), None);
    }

    #[test]
    fn hidden_and_ignored_directories_are_skipped() {
        let d = with(&[
            (".hidden/Cargo.toml", "[package]\n"),
            (".gitignore", "vendor/\n"),
            ("vendor/go.mod", "module x\n"),
            ("app/go.mod", "module x\n"),
        ]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cd app && go build ./... && go test ./...")
        );
    }

    #[test]
    fn directory_name_with_a_space_is_quoted() {
        let d = with(&[("my app/Cargo.toml", "[package]\n")]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cd \"my app\" && cargo check && cargo test --quiet")
        );
        // The later segment goes one level up.
        let d = with(&[
            ("my app/Cargo.toml", "[package]\n"),
            ("zeta/go.mod", "module x\n"),
        ]);
        let got = detect_verify(d.path()).unwrap();
        assert!(
            got.starts_with("cd \"my app\" && cargo check && cargo test --quiet && cd ../zeta && go build ./... && go test ./..."),
            "{got}"
        );
    }

    #[test]
    fn package_json_without_test_falls_through_to_dotnet() {
        // The temp path itself can end in a dotted segment, so the file name decides.
        let d = with(&[
            ("package.json", r#"{"scripts":{"build":"vite build"}}"#),
            ("App.sln", ""),
        ]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("dotnet build && dotnet test")
        );
        // Cargo still wins over everything.
        let d = with(&[
            ("package.json", r#"{"scripts":{"build":"vite build"}}"#),
            ("Cargo.toml", "[package]\n"),
        ]);
        assert_eq!(
            detect_verify(d.path()).as_deref(),
            Some("cargo check && cargo test --quiet")
        );
    }
}
