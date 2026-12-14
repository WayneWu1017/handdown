//! Guess a verify (build/test) command from the files in the project root.

use std::path::Path;

use crate::commands::{Wrapper, wrapper};

pub fn detect_verify(root: &Path) -> Option<String> {
    let has = |name: &str| root.join(name).is_file();
    if has("Cargo.toml") {
        return Some("cargo check && cargo test --quiet".into());
    }
    if has("package.json") {
        if npm_has_real_test(&root.join("package.json")) {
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
    if has_dotnet(root) {
        return Some("dotnet build && dotnet test".into());
    }
    if has("pom.xml") {
        let tool = wrapper(root, ".", Wrapper::Maven).unwrap_or_else(|| "mvn".into());
        return Some(format!("{tool} test"));
    }
    if has("build.gradle") || has("build.gradle.kts") {
        let tool = wrapper(root, ".", Wrapper::Gradle).unwrap_or_else(|| "gradle".into());
        return Some(format!("{tool} test"));
    }
    None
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
        // `dotnet test` in the root would fail for a project file further down.
        let d = with(&[("src/App.csproj", "<Project/>")]);
        assert_eq!(detect_verify(d.path()), None);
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
