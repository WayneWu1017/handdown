//! `handdown init` / `uninit` through the real binary.

use std::process::{Command, Stdio};

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_handdown"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn git_available() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

fn git(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    let old = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![
        std::path::Path::new(env!("CARGO_BIN_EXE_handdown"))
            .parent()
            .unwrap()
            .to_path_buf(),
    ];
    paths.extend(std::env::split_paths(&old));
    let path = std::env::join_paths(paths).unwrap();
    // Do not let a developer's global hooks configuration affect these tests.
    let global_config =
        std::env::temp_dir().join(format!("handdown-test-gitconfig-{}", std::process::id()));
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("PATH", path)
        .env("GIT_CONFIG_GLOBAL", global_config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn git_ok(root: &std::path::Path, args: &[&str]) {
    let out = git(root, args);
    assert!(
        out.status.success(),
        "git {args:?}: {}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn run_with_path(args: &[&str], path: &std::path::Path) -> std::process::Output {
    let old = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![path.to_path_buf()];
    paths.extend(std::env::split_paths(&old));
    let path = std::env::join_paths(paths).unwrap();
    Command::new(env!("CARGO_BIN_EXE_handdown"))
        .args(args)
        .env("PATH", path)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn files_except_git(root: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(root).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().into_owned();
        if name != ".git" {
            out.push(name);
        }
    }
    out
}

#[test]
fn cli_init_and_uninit() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join(".git")).unwrap();
    let path = d.path().to_str().unwrap();

    let out = run(&["init", "--path", path]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("created   .mcp.json"), "{stdout}");
    assert!(
        d.path()
            .join(".agents/plugins/handdown/plugin.json")
            .is_file()
    );

    let out = run(&["uninit", "--path", path]);
    assert!(out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("removed"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        files_except_git(d.path()).is_empty(),
        "{:?}",
        files_except_git(d.path())
    );
}

#[test]
fn cli_init_target_and_verify_flags() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join(".git")).unwrap();
    let path = d.path().to_str().unwrap();
    let out = run(&[
        "init",
        "--path",
        path,
        "--target",
        "claude",
        "--verify",
        "make test",
    ]);
    assert!(out.status.success());
    assert!(d.path().join(".mcp.json").is_file());
    assert!(!d.path().join(".codex").exists());
    let toml = std::fs::read_to_string(d.path().join(".handdown.toml")).unwrap();
    assert!(toml.contains("make test"), "{toml}");
}

#[test]
fn cli_init_not_repo_fails() {
    let d = tempfile::tempdir().unwrap();
    let out = run(&["init", "--path", d.path().to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("git"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn cli_version() {
    let out = run(&["--version"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
    // The list is how a user tells whether this build has the Basalt server type.
    assert!(text.contains("server types: strata, basalt,"), "{text}");
}

fn committed_repo(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join(name);
    std::fs::create_dir(&root).unwrap();
    git_ok(&root, &["init", "-q"]);
    std::fs::write(root.join("README.md"), "base\n").unwrap();
    git_ok(&root, &["add", "README.md"]);
    git_ok(
        &root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-q",
            "-m",
            "base",
        ],
    );
    (d, root)
}

fn status(root: &std::path::Path) -> String {
    let out = git(root, &["status", "--porcelain"]);
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn local_worktree_hook_copies_setup_and_uninit_preserves_shared_state() {
    if !git_available() {
        eprintln!("skipping: git is not available");
        return;
    }
    let (_tmp, main) = committed_repo("project with space");
    let main_path = main.to_str().unwrap();
    let out = run_with_path(
        &["init", "--local", "--path", main_path],
        std::path::Path::new(env!("CARGO_BIN_EXE_handdown"))
            .parent()
            .unwrap(),
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let custom = "# custom main settings\nverify = \"make custom\"\n";
    std::fs::write(main.join(".handdown.toml"), custom).unwrap();
    assert_eq!(status(&main), "");

    let outer = tempfile::tempdir().unwrap();
    let wt = outer.path().join("new worktree with space");
    git_ok(
        &main,
        &["worktree", "add", "-q", "-b", "wt", wt.to_str().unwrap()],
    );
    assert!(wt.join(".mcp.json").is_file());
    assert_eq!(
        std::fs::read(wt.join(".handdown.toml")).unwrap(),
        custom.as_bytes()
    );
    assert_eq!(status(&wt), "");
    assert_eq!(status(&main), "");

    // A branch switch is not a new worktree and must not write anything.
    let before = std::fs::read(main.join(".mcp.json")).unwrap();
    git_ok(&main, &["switch", "-q", "-c", "other"]);
    assert_eq!(std::fs::read(main.join(".mcp.json")).unwrap(), before);
    assert_eq!(status(&main), "");

    // Uninit in the linked worktree leaves the shared exclude and hook for main.
    let out = run(&["uninit", "--path", wt.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(status(&main), "");
    assert!(main.join(".git/hooks/post-checkout").is_file());

    let out = run(&["uninit", "--path", main_path]);
    assert!(out.status.success());
    assert!(!main.join(".git/hooks/post-checkout").exists());
    // A pre-existing customized settings file is preserved, so it becomes visible again.
    assert_eq!(
        std::fs::read(main.join(".handdown.toml")).unwrap(),
        custom.as_bytes()
    );
}

#[test]
fn local_init_leaves_foreign_hook_and_custom_hooks_path() {
    if !git_available() {
        eprintln!("skipping: git is not available");
        return;
    }
    let (_tmp, main) = committed_repo("foreign-hooks");
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_handdown"))
        .parent()
        .unwrap()
        .to_path_buf();
    let hook = main.join(".git/hooks/post-checkout");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\necho foreign\n").unwrap();
    let out = run_with_path(&["init", "--local", "--path", main.to_str().unwrap()], &bin);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("not set up automatically"));
    assert_eq!(
        std::fs::read_to_string(&hook).unwrap(),
        "#!/bin/sh\necho foreign\n"
    );

    std::fs::remove_file(&hook).unwrap();
    let custom_hooks = outer_hooks(&main);
    git_ok(
        &main,
        &["config", "core.hooksPath", custom_hooks.to_str().unwrap()],
    );
    let out = run_with_path(&["init", "--local", "--path", main.to_str().unwrap()], &bin);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("core.hooksPath"));
    assert!(!custom_hooks.join("post-checkout").exists());
    assert_eq!(
        git(&main, &["config", "--get", "core.hooksPath"]).stdout,
        format!("{}\n", custom_hooks.display()).into_bytes()
    );
}

fn outer_hooks(root: &std::path::Path) -> std::path::PathBuf {
    root.parent().unwrap().join("custom hooks")
}
