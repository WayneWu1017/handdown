//! File tools the local model can call.

pub mod glob;
pub mod grep;
pub mod read;
pub mod write;

use std::path::{Path, PathBuf};

use crate::nested;
use crate::sandbox::{Sandbox, SandboxError};

pub const MAX_TOOL_OUTPUT_CHARS: usize = 32_000;
pub const MAX_READ_LINES: usize = 400;
/// `read_file` refuses a larger file unless it is given a line range.
pub const MAX_WHOLE_READ_BYTES: usize = 256 * 1024;
/// `delete_file` and `move_file` refuse a larger file (the snapshot copies it to disk).
pub const MAX_MOVE_BYTES: usize = 8 * 1024 * 1024;
/// `grep` inside a dependency stops after this many seconds.
pub const MAX_DEP_GREP_SECS: u64 = 10;
/// `grep` cuts a matching line longer than this (minified bundles, lockfiles).
pub const MAX_GREP_LINE_CHARS: usize = 300;
/// `glob` lists at most this many files; the rest is left to `path` or a longer pattern.
pub const MAX_GLOB_RESULTS: usize = 200;

/// Errors are shown to the model as tool results, so messages say what to do next.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error(transparent)]
    Sandbox(#[from] SandboxError),
    #[error("'{0}' looks like a binary file; it cannot be read as text")]
    Binary(String),
    #[error(
        "old_text matches {count} places; add more surrounding lines so it matches exactly once, or set replace_all to change all {count}"
    )]
    NotUnique { count: usize },
    #[error("{0}")]
    NotFound(String),
    #[error("'{0}' already exists; use edit_file to change it")]
    Exists(String),
    #[error("{0}")]
    Invalid(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Cap a tool result at [`MAX_TOOL_OUTPUT_CHARS`] characters.
pub fn truncate_output(s: String) -> String {
    let total = s.chars().count();
    if total <= MAX_TOOL_OUTPUT_CHARS {
        return s;
    }
    let mut out: String = s.chars().take(MAX_TOOL_OUTPUT_CHARS).collect();
    out.push_str(&format!(
        "\n…[truncated, {} more chars]",
        total - MAX_TOOL_OUTPUT_CHARS
    ));
    out
}

/// True when the first 8 KiB contain a NUL byte.
pub(crate) fn looks_binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(8192)].contains(&0)
}

/// The walk `grep`, `glob` and `list_dir` share, as a small builder: hidden files stay out
/// except `.gitignore` itself, `.git` and the state dir are skipped, and inside a
/// dependency the `.gitignore` rules do not apply.
///
/// Besides the walk from `start`, independent git repositories directly under the root
/// whose names the root's own ignore rules hide are walked as well, one extra walk per
/// repository (`.parents(false)`, so the outer rules do not apply inside and the
/// repository's own `.gitignore` does). They only appear when `dep` is false, when
/// `max_depth` leaves room below `start` and when `start` is not inside such a repository
/// (then a single walk from `start` takes their place).
pub(crate) struct ProjectWalk {
    sb: Sandbox,
    start: PathBuf,
    dep: bool,
    max_depth: Option<usize>,
    overrides: Option<ignore::overrides::Override>,
}

impl ProjectWalk {
    /// The same glob filter every walk applies.
    pub(crate) fn overrides(&mut self, ov: ignore::overrides::Override) -> &mut Self {
        self.overrides = Some(ov);
        self
    }

    /// The depth limit every walk applies; the extra walks get one less so the repository
    /// itself still shows up at the same depth.
    pub(crate) fn max_depth(&mut self, d: Option<usize>) -> &mut Self {
        self.max_depth = d;
        self
    }

    /// The main walk first, then one walk per hidden repository below `start`, by name.
    pub(crate) fn build(self) -> impl Iterator<Item = Result<ignore::DirEntry, ignore::Error>> {
        let ProjectWalk {
            sb,
            start,
            dep,
            max_depth,
            overrides,
        } = self;
        let hidden = nested::hidden_repos(sb.root());
        let inside_repo = !dep
            && hidden
                .iter()
                .any(|name| start.starts_with(sb.root().join(name)));
        let root = sb.root().to_path_buf();
        let make = move |from: &Path, inside: bool, exclude: &[String], depth: Option<usize>| {
            walk_from(&sb, from, inside, exclude, depth, overrides.as_ref(), dep)
        };
        let walks: Vec<ignore::WalkBuilder> = if dep || inside_repo {
            // A dependency keeps its usual behavior; a start inside (or at) a hidden
            // repository gets a single walk whose outer ignore rules do not apply.
            vec![make(&start, inside_repo, &[], max_depth)]
        } else if max_depth == Some(1) {
            // One level: no room below the repository, so no extra walks.
            vec![make(&start, false, &hidden, max_depth)]
        } else {
            let depth = max_depth.map(|d| d.saturating_sub(1));
            std::iter::once(make(&start, false, &hidden, max_depth))
                .chain(
                    hidden
                        .iter()
                        .map(|name| root.join(name))
                        .filter(|repo| repo.starts_with(&start))
                        .map(|repo| make(&repo, true, &[], depth)),
                )
                .collect()
        };
        walks.into_iter().flat_map(|walk| walk.build())
    }
}

/// One walk with the shared settings: hidden files stay out except `.gitignore` itself,
/// `.git` and the state dir are skipped. `exclude` names the directories directly under
/// the root the walk skips; `inside_repo` turns off the outer ignore rules
/// (`.parents(false)`), so the repository's own `.gitignore` decides.
fn walk_from(
    sb: &Sandbox,
    start: &Path,
    inside_repo: bool,
    exclude: &[String],
    max_depth: Option<usize>,
    overrides: Option<&ignore::overrides::Override>,
    dep: bool,
) -> ignore::WalkBuilder {
    let sb_filter = sb.clone();
    let root = sb.root().to_path_buf();
    let exclude: Vec<String> = exclude.to_vec();
    let mut walk = ignore::WalkBuilder::new(start);
    walk.hidden(false).max_depth(max_depth);
    if dep {
        // A dependency's own .gitignore says nothing about what the model should see.
        walk.standard_filters(false);
    }
    if inside_repo {
        walk.parents(false);
    }
    if let Some(ov) = overrides {
        walk.overrides(ov.clone());
    }
    walk.filter_entry(move |e| {
        if e.file_name() == ".git" || sb_filter.is_state_dir(e.path()) {
            return false;
        }
        !(e.file_type().is_some_and(|t| t.is_dir())
            && exclude.iter().any(|name| e.path() == root.join(name)))
    });
    walk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_output_marks_cut() {
        let short = "abc".to_string();
        assert_eq!(truncate_output(short.clone()), short);
        let long = "é".repeat(MAX_TOOL_OUTPUT_CHARS + 10);
        let out = truncate_output(long);
        assert!(out.starts_with(&"é".repeat(100)));
        assert!(out.ends_with("[truncated, 10 more chars]"));
    }
}
