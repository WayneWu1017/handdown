use super::{ChangeKind, FileChange, InlineTestsChange, MAX_CHANGED_LISTED, one_line};

/// Compare the implementation and inline-test parts of a Rust file, ignoring CRLF.
pub(super) fn compare_inline_tests(before: &str, after: &str) -> Option<InlineTestsChange> {
    let old_parts = split_rust_inline(before);
    let new_parts = split_rust_inline(after);
    let same = |a: &str, b: &str| normalize_newlines(a) == normalize_newlines(b);
    let implementation_changed = match (old_parts, new_parts) {
        (Some((old, _)), Some((new, _))) => !same(old, new),
        (None, Some((new, _))) => !same(before, new),
        (Some((old, _)), None) => !same(old, after),
        (None, None) => false,
    };
    let existing_tests_changed = match (old_parts, new_parts) {
        (Some((_, old)), Some((_, new))) => !same(old, new),
        (Some((_, old)), None) => !old.is_empty(),
        _ => false,
    };
    let new_tests_added = match (old_parts, new_parts) {
        (None, Some((_, new))) => !new.is_empty(),
        _ => false,
    };
    (old_parts.is_some() || new_parts.is_some()).then_some(InlineTestsChange {
        implementation_changed,
        existing_tests_changed,
        new_tests_added,
    })
}

/// Split a Rust file at the first inline test module. `None` means there is no such module.
fn split_rust_inline(text: &str) -> Option<(&str, &str)> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    for (index, line) in lines.iter().enumerate() {
        if line.trim() != "#[cfg(test)]" {
            continue;
        }
        let mut next = index + 1;
        while next < lines.len() && lines[next].trim_start().starts_with('#') {
            next += 1;
        }
        if next < lines.len() && is_inline_mod(lines[next]) {
            // The attribute belongs to the test part, not the implementation.
            let split = lines[..index].concat().len();
            return Some((&text[..split], &text[split..]));
        }
    }
    None
}

fn is_inline_mod(line: &str) -> bool {
    let line = line.trim();
    let Some(rest) = line.strip_prefix("mod ") else {
        return false;
    };
    let Some((name, rest)) = rest.split_once(char::is_whitespace) else {
        return false;
    };
    !name.is_empty()
        && name.chars().all(|c| c == '_' || c.is_alphanumeric())
        && rest.trim_start().starts_with('{')
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Whether a changed path is a test file by its path, or an explicitly protected test.
pub(super) fn is_test_file(rel: &str, protected: bool) -> bool {
    if protected {
        return true;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    let Some(name) = parts.last() else {
        return false;
    };
    if parts[..parts.len() - 1].iter().any(|part| {
        [
            "test",
            "tests",
            "__tests__",
            "spec",
            "specs",
            "e2e",
            "testdata",
            "__snapshots__",
        ]
        .iter()
        .any(|dir| part.eq_ignore_ascii_case(dir))
    }) {
        return true;
    }
    let (stem, extension) = name
        .rsplit_once('.')
        .map(|(stem, extension)| (stem, Some(extension)))
        .unwrap_or((*name, None));
    if name.contains(".test.") || name.contains(".spec.") {
        return true;
    }
    let stem_lower = stem.to_ascii_lowercase();
    if stem_lower.starts_with("test_")
        || stem_lower.ends_with("_test")
        || stem_lower.ends_with("_tests")
        || stem_lower.ends_with("_spec")
        || matches!(stem_lower.as_str(), "test" | "tests" | "conftest")
    {
        return true;
    }
    if matches!(extension, Some("java" | "kt" | "cs" | "swift"))
        && (stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("Spec"))
    {
        return true;
    }
    false
}

/// The `tests:` summary after all `changed:` lines.
pub(super) fn tests_line(changes: &[FileChange]) -> Option<String> {
    if changes.is_empty() {
        return None;
    }
    let mut existing = Vec::new();
    let mut new = Vec::new();
    let mut implementation = false;
    let mut tests_changed = false;
    for change in changes {
        if is_documentation(&change.rel) {
            continue;
        }
        let path_test = is_test_file(&change.rel, change.protected);
        let inline = change.inline_tests.as_ref();
        let existing_inline = inline.is_some_and(|i| i.existing_tests_changed);
        let new_inline = inline.is_some_and(|i| i.new_tests_added);
        if path_test {
            tests_changed = true;
            if change.kind == ChangeKind::Created {
                new.push(one_line(&change.rel));
            } else {
                existing.push(format!(
                    "{}{}",
                    one_line(&change.rel),
                    if change.kind == ChangeKind::Deleted {
                        " (deleted)"
                    } else {
                        ""
                    }
                ));
            }
        } else if inline.is_some() {
            if existing_inline {
                existing.push(format!("{} (inline)", one_line(&change.rel)));
            }
            if new_inline {
                new.push(format!("{} (inline)", one_line(&change.rel)));
            }
            implementation |= inline.is_some_and(|i| i.implementation_changed);
            tests_changed |= existing_inline || new_inline;
        } else {
            implementation = true;
        }
    }
    let existing = if existing.is_empty() {
        "existing tests unchanged".to_string()
    } else {
        format!("existing tests changed: {}", list(existing))
    };
    let mut line = format!("tests: {existing}");
    if !new.is_empty() {
        line.push_str(&format!("; new tests: {}", list(new)));
    }
    if tests_changed && implementation {
        line.push_str("; tests and implementation written together");
    }
    Some(line)
}

fn is_documentation(rel: &str) -> bool {
    rel.rsplit_once('.').is_some_and(|(_, extension)| {
        extension.eq_ignore_ascii_case("md")
            || extension.eq_ignore_ascii_case("markdown")
            || extension.eq_ignore_ascii_case("txt")
    })
}

fn list(names: Vec<String>) -> String {
    let (shown, rest) = names.split_at(MAX_CHANGED_LISTED.min(names.len()));
    let mut items = shown.to_vec();
    if !rest.is_empty() {
        items.push(format!("… and {} more", rest.len()));
    }
    items.join(", ")
}
