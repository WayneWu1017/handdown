//! Collapses failure blocks that share one cause, so a long verify or check output fits an
//! excerpt: the cause is shown once, with its count, a few test names, and the other distinct
//! failures left alone. Pure functions over ANSI-stripped lines.

use std::collections::{HashMap, HashSet};

/// Groups of this size or more (the shown one included) are collapsed.
const MIN_GROUP: usize = 4;
/// Test names the note lists beside its count.
const MAX_NAMES: usize = 3;
/// Start of the note line, and of handdown's own `… (N bytes omitted)` cut marker.
const NOTE_PREFIX: &str = "\u{2026} (";
/// What follows the count in the note line.
const NOTE_BODY: &str = " failures with the same cause, shown once below";

/// The kind of output a block comes from; blocks of different kinds never merge.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Cargo,
    Pytest,
    PytestFailed,
    Go,
    Jest,
}

/// One failure block found in the output, as a range of line indices.
struct Block {
    start: usize,
    end: usize,
    kind: Kind,
    /// The cause; `None` = never merged.
    key: Option<String>,
    name: String,
}

/// Collapses groups of [`MIN_GROUP`] or more failure blocks with the same cause: the first
/// block of a group stays verbatim, a note line goes right before it, and the other blocks go.
/// For cargo the `test <name> ... FAILED` and `failures:` list lines of the removed tests go
/// with them.
///
/// The lines are already ANSI-stripped. `None` when nothing was collapsed (no recognised
/// failure blocks, or no group large enough); the caller then keeps the output as it is.
pub(super) fn collapse(lines: &[&str]) -> Option<Vec<String>> {
    let blocks = find_blocks(lines);
    // Every group, in the order its first block appears.
    let mut groups: Vec<Vec<&Block>> = Vec::new();
    let mut index: HashMap<(Kind, &str), usize> = HashMap::new();
    for block in &blocks {
        let Some(key) = block.key.as_deref() else {
            continue;
        };
        let at = *index.entry((block.kind, key)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[at].push(block);
    }
    // Jest repeats every failure under this heading; there a name counts once.
    let jest_repeats = lines
        .iter()
        .any(|l| l.trim() == "Summary of all failing tests");
    let mut removed = vec![false; lines.len()];
    let mut notes: HashMap<usize, String> = HashMap::new();
    let mut cargo_removed: HashSet<&str> = HashSet::new();
    for group in &groups {
        let shown = group[0];
        let once = jest_repeats && shown.kind == Kind::Jest;
        let mut seen = HashSet::from([shown.name.as_str()]);
        let others: Vec<&str> = group[1..]
            .iter()
            .map(|b| b.name.as_str())
            .filter(|name| !once || seen.insert(name))
            .collect();
        let total = others.len() + 1;
        if total < MIN_GROUP {
            continue;
        }
        let names = others[..MAX_NAMES.min(others.len())].join(", ");
        let more = if others.len() > MAX_NAMES {
            ", \u{2026}"
        } else {
            ""
        };
        notes.insert(
            shown.start,
            format!("{NOTE_PREFIX}{total}{NOTE_BODY}; also: {names}{more})"),
        );
        for block in &group[1..] {
            removed[block.start..block.end].fill(true);
            if block.kind == Kind::Cargo {
                cargo_removed.insert(&block.name);
            }
        }
    }
    if notes.is_empty() {
        return None;
    }
    remove_cargo_name_lines(lines, &cargo_removed, &mut removed);
    let mut out = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        if removed[i] {
            continue;
        }
        out.extend(notes.remove(&i));
        out.push((*line).to_string());
    }
    Some(out)
}

/// True when the line is the note [`collapse`] inserts right before a shown block, so the
/// excerpt keeps it together with that block.
pub(super) fn is_collapse_note(line: &str) -> bool {
    line.strip_prefix(NOTE_PREFIX)
        .and_then(|rest| rest.split_once(NOTE_BODY))
        .is_some_and(|(count, _)| count.parse::<usize>().is_ok())
}

/// Marks the `test <name> ... FAILED` lines and the indented `    <name>` lines of the
/// `failures:` name list that belong to the removed cargo tests.
fn remove_cargo_name_lines(lines: &[&str], names: &HashSet<&str>, removed: &mut [bool]) {
    let mut in_list = false;
    for (line, removed) in lines.iter().zip(removed) {
        if line.trim_end() == "failures:" {
            in_list = true;
            continue;
        }
        if in_list {
            if line.trim().is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix("    ") {
                *removed |= names.contains(name.trim_end());
                continue;
            }
            // Anything else ends the list (the `---- … stdout ----` blocks that follow).
            in_list = false;
        }
        let name = line
            .strip_prefix("test ")
            .and_then(|rest| rest.trim_end().strip_suffix(" ... FAILED"));
        *removed |= name.is_some_and(|name| names.contains(name));
    }
}

/// Finds every recognised failure block in `lines`, each with its cause key. One pass: a line
/// can start at most one block and ends the one before it.
fn find_blocks(lines: &[&str]) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let start = i;
        let mut block: Option<Block> = None;
        if let Some(rest) = line.strip_prefix("---- ") {
            if let Some(name) = rest.strip_suffix(" stdout ----") {
                block = Some(cargo_block(lines, start, name.trim()));
            }
        } else if let Some(rest) = line.trim_start().strip_prefix("--- FAIL: ") {
            block = go_block(lines, start, rest);
        } else if is_pytest_header(line) {
            block = Some(pytest_block(lines, start));
        } else if let Some(rest) = line.strip_prefix("FAILED ") {
            // A short summary line: its own one-line block; without ` - ` it is never merged.
            if let Some((name, message)) = rest.split_once(" - ") {
                blocks.push(Block {
                    start,
                    end: start + 1,
                    kind: Kind::PytestFailed,
                    key: Some(message.to_string()),
                    name: name.to_string(),
                });
            }
        } else if line.trim_start().starts_with("\u{25cf} ") {
            block = Some(jest_block(lines, start));
        }
        match block {
            Some(b) => {
                i = b.end;
                blocks.push(b);
            }
            None => i += 1,
        }
    }
    blocks
}

/// The `___`/`___` bounds of a pytest header line, when it is one: a name of word characters
/// between at least three underscores. The run may be longer than the name (the header may be
/// centred: `________ TestA ________`), but the name must touch neither end of the line, so an
/// all-underscores line is never a header.
fn pytest_bounds(line: &str) -> Option<(usize, usize)> {
    let t = line.trim();
    let lead = t.len() - t.trim_start_matches('_').len();
    let trail = t.len() - t.trim_end_matches('_').len();
    if lead < 3 || trail < 3 || lead >= t.len() || trail >= t.len() {
        return None;
    }
    // pytest puts spaces around the name; a parameter id may hold some too.
    let name = t[lead..t.len() - trail].trim();
    if name.is_empty()
        || !name
            .chars()
            .take_while(|&c| c != '[')
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':'))
    {
        return None;
    }
    Some((lead, t.len() - trail))
}

/// True when the line is `___ test_name ___` (a pytest section header): underscores around a
/// test name.
fn is_pytest_header(line: &str) -> bool {
    pytest_bounds(line).is_some()
}

/// The name between the underscores of a pytest header.
fn pytest_name(line: &str) -> String {
    match pytest_bounds(line) {
        Some((lead, end)) => line.trim()[lead..end].trim().to_string(),
        None => line.trim().to_string(),
    }
}

fn cargo_block(lines: &[&str], start: usize, name: &str) -> Block {
    let mut end = start + 1;
    let mut cut = false;
    while end < lines.len() {
        let line = lines[end];
        if is_bytes_omitted(line) {
            cut = true;
            break;
        }
        if line.starts_with("---- ") || line == "failures:" || line.starts_with("test result:") {
            break;
        }
        end += 1;
    }
    Block {
        start,
        end,
        kind: Kind::Cargo,
        key: (!cut).then(|| cargo_key(&lines[start + 1..end])),
        name: name.to_string(),
    }
}

/// The cause key of a cargo body: the thread name and its number out of the panic line;
/// blank lines (the last block has one more) and `note: run with ...` (printed once per test
/// binary) out. Location, message and left/right values stay.
fn cargo_key(body: &[&str]) -> String {
    body.iter()
        .filter(|l| !l.trim().is_empty() && !l.starts_with("note: run with "))
        .map(|l| strip_panic(l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Removes `'<name>' (123) ` from a `thread '<name>' (123) panicked at ...` line (the number
/// is optional), keeping the rest. Any other line stays as it is.
fn strip_panic(line: &str) -> String {
    const PREFIX: &str = "thread '";
    let Some(at) = line.find(PREFIX) else {
        return line.to_string();
    };
    let name_start = at + PREFIX.len();
    let Some(close) = line[name_start..].find('\'') else {
        return line.to_string();
    };
    let close = name_start + close;
    let rest = &line[close + 1..];
    // An optional ` (123)` right after the closing quote.
    let end = match rest.strip_prefix(" (") {
        Some(r) => match r.bytes().position(|b| !b.is_ascii_digit()) {
            Some(0) | None => 0,
            Some(n) if r.as_bytes().get(n) == Some(&b')') => n + 2,
            _ => 0,
        },
        None => 0,
    };
    let mut out = String::with_capacity(line.len());
    out.push_str(&line[..name_start]);
    out.push_str(&line[close + 1 + end..]);
    out
}

fn go_block(lines: &[&str], start: usize, header_rest: &str) -> Option<Block> {
    let name = header_rest
        .split_once(" (")
        .map_or(header_rest, |(n, _)| n)
        .to_string();
    // Subtests have indented headers; a body is what is indented deeper than its header.
    let indent = lines[start].len() - lines[start].trim_start().len();
    let mut end = start + 1;
    let mut body: Vec<&str> = Vec::new();
    let mut cut = false;
    while end < lines.len() {
        let line = lines[end];
        if is_bytes_omitted(line) {
            cut = true;
            break;
        }
        if !deeper(line, indent) || line.trim().starts_with("--- FAIL") {
            break;
        }
        body.push(line);
        end += 1;
    }
    if body.is_empty() {
        // An empty body (a parent test with only subtests) is never merged.
        return None;
    }
    Some(Block {
        start,
        end,
        kind: Kind::Go,
        key: (!cut).then(|| body.join("\n")),
        name,
    })
}

fn deeper(line: &str, indent: usize) -> bool {
    !line.trim().is_empty() && line.len() - line.trim_start().len() > indent
}

fn pytest_block(lines: &[&str], start: usize) -> Block {
    let mut end = start + 1;
    let mut cut = false;
    let mut key_lines: Vec<&str> = Vec::new();
    let mut has_e = false;
    while end < lines.len() {
        let line = lines[end];
        if is_bytes_omitted(line) {
            cut = true;
            break;
        }
        if is_pytest_header(line) || line.starts_with("===") {
            break;
        }
        if let Some(rest) = line.trim_start().strip_prefix("E ") {
            key_lines.push(rest);
            has_e = true;
        } else if let Some(loc) = location_line(line) {
            key_lines.push(loc);
        }
        end += 1;
    }
    Block {
        start,
        end,
        kind: Kind::Pytest,
        // Without an `E ` line the block is never merged.
        key: (has_e && !cut).then(|| key_lines.join("\n")),
        name: pytest_name(lines[start]),
    }
}

/// The `path.py:12: ErrorType` location line of a pytest body, trimmed, when it is one.
fn location_line(line: &str) -> Option<&str> {
    let t = line.trim();
    let (path, rest) = t.split_once(':')?;
    if path.is_empty() || !path.chars().all(|c| c != ' ' && c != '\t') {
        return None;
    }
    let (num, kind) = rest.split_once(':')?;
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let kind = kind.trim();
    kind.starts_with(|c: char| c.is_ascii_uppercase())
        .then_some(t)
}

fn jest_block(lines: &[&str], start: usize) -> Block {
    let indent = lines[start].len() - lines[start].trim_start().len();
    let mut end = start + 1;
    let mut cut = false;
    while end < lines.len() {
        let line = lines[end];
        if is_bytes_omitted(line) {
            cut = true;
            break;
        }
        if line.trim_start().starts_with("\u{25cf} ") {
            break;
        }
        if line.trim().is_empty() || deeper(line, indent) {
            end += 1;
            continue;
        }
        break;
    }
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    // The key: the message, up to the code frame or the stack (both differ from test to test).
    let key: Vec<&str> = lines[start + 1..end]
        .iter()
        .map(|l| l.trim())
        .take_while(|t| !t.starts_with("at ") && !is_code_frame(t))
        .filter(|t| !t.is_empty())
        .collect();
    Block {
        start,
        end,
        kind: Kind::Jest,
        key: (!key.is_empty() && !cut).then(|| key.join("\n")),
        name: lines[start]
            .trim()
            .trim_start_matches('\u{25cf}')
            .trim()
            .to_string(),
    }
}

/// True for a code frame line of a Jest failure: `  12 | ...` or `> 13 | ...`.
fn is_code_frame(line: &str) -> bool {
    let t = line.trim_start_matches(['>', ' ']);
    let Some(bar) = t.find(" | ") else {
        return false;
    };
    bar > 0 && t[..bar].bytes().all(|b| b.is_ascii_digit())
}

/// True when the line is handdown's own `… (N bytes omitted)` cut marker.
fn is_bytes_omitted(line: &str) -> bool {
    let Some(rest) = line.strip_prefix(NOTE_PREFIX) else {
        return false;
    };
    let Some(rest) = rest.strip_suffix(" bytes omitted)") else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(out: &str) -> Option<String> {
        collapse(&out.lines().collect::<Vec<_>>()).map(|l| l.join("\n"))
    }

    fn blocks(n: usize, block: impl Fn(usize) -> String) -> String {
        (0..n).map(block).collect()
    }

    fn note(n: usize, names: &str) -> String {
        format!("… ({n} failures with the same cause, shown once below; also: {names})")
    }

    fn cargo(i: usize, left: usize) -> String {
        format!(
            "---- m::t{i} stdout ----\n\nthread 'm::t{i}' (9{i}) panicked at src/a.rs:3:5:\nassertion failed\n left: {left}\n\n"
        )
    }

    fn pytest(i: usize) -> String {
        format!(
            "_______________ test_a[{i}-x y] _______________\n\n    def test_a(n):\n>       assert n == 0\nE       assert 1 == 0\n\ntests/test_a.py:5: AssertionError\n"
        )
    }

    /// A Jest failure as printed: message, code frame, stack.
    fn jest(i: usize) -> String {
        format!(
            "  ● math › case {i}\n\n    expect(received).toBe(expected)\n\n    Expected: 2\n    Received: 1\n\n      {i}1 |   test('x', () => {{\n    > {i}2 |     expect(1).toBe(2);\n         |               ^\n\n      at Object.toBe (src/math.test.js:{i}2:15)\n\n"
        )
    }

    fn go(i: usize, indent: &str) -> String {
        format!("{indent}--- FAIL: TestX/c{i} (0.00s)\n{indent}    x_test.go:9: got 1, want 2\n")
    }

    #[test]
    fn cargo_note_first_block_and_other_causes() {
        let out = blocks(5, |i| cargo(i, 1)) + &cargo(5, 2);
        let r = run(&out).unwrap();
        assert!(
            r.starts_with(&(note(5, "m::t1, m::t2, m::t3, …") + "\n---- m::t0 ")),
            "{r}"
        );
        assert!(
            r.ends_with(cargo(5, 2).trim_end_matches('\n')) || r.contains(" left: 2"),
            "{r}"
        );
        assert!(!r.contains("m::t4"), "{r}");
    }

    /// The last block cargo prints has one blank line more, and one block has the note.
    #[test]
    fn cargo_blank_lines_and_the_note_do_not_split_a_cause() {
        let noted = cargo(1, 1) + "note: run with `RUST_BACKTRACE=1` to display a backtrace\n\n";
        let out = cargo(0, 1) + &noted + &cargo(2, 1) + &cargo(3, 1) + "\nfailures:\n";
        let r = run(&out).unwrap();
        assert!(r.contains("… (4 failures "), "{r}");
    }

    #[test]
    fn pytest_sections() {
        let r = run(&blocks(4, pytest)).unwrap();
        assert!(
            r.starts_with(&note(4, "test_a[1-x y], test_a[2-x y], test_a[3-x y]")),
            "{r}"
        );
        assert_eq!(r.matches("assert 1 == 0").count(), 1, "{r}");
    }

    #[test]
    fn pytest_summary_lines() {
        let out = blocks(6, |i| format!("FAILED t.py::a{i} - KeyError: 'k'\n"))
            + "FAILED t.py::b - ValueError\nFAILED t.py::c\n";
        assert_eq!(
            run(&out).unwrap(),
            note(6, "t.py::a1, t.py::a2, t.py::a3, …")
                + "\nFAILED t.py::a0 - KeyError: 'k'\nFAILED t.py::b - ValueError\nFAILED t.py::c"
        );
    }

    #[test]
    fn go_tests_and_subtests() {
        for indent in ["", "    "] {
            let r = run(&(blocks(4, |i| go(i, indent)) + "FAIL\n")).unwrap();
            assert!(
                r.starts_with(&note(4, "TestX/c1, TestX/c2, TestX/c3")),
                "{r}"
            );
            assert_eq!(r.matches("got 1, want 2").count(), 1, "{r}");
            assert!(r.ends_with("\nFAIL"), "{r}");
        }
        // Headers without a body say nothing about the cause.
        assert_eq!(run(&"--- FAIL: T (0.00s)\n".repeat(6)), None);
    }

    #[test]
    fn jest_ignores_code_frame_and_stack() {
        let r = run(&(blocks(4, jest) + "Tests: 4 failed\n")).unwrap();
        assert!(
            r.starts_with(&note(4, "math › case 1, math › case 2, math › case 3")),
            "{r}"
        );
        assert_eq!(r.matches("Received: 1").count(), 1, "{r}");
        assert!(r.ends_with("Tests: 4 failed"), "{r}");
    }

    #[test]
    fn jest_summary_repeats_are_counted_once() {
        let out = blocks(4, jest) + "Summary of all failing tests\n" + &blocks(4, jest);
        let r = run(&out).unwrap();
        assert!(r.contains("… (4 failures "), "{r}");
        assert_eq!(r.matches("Received: 1").count(), 1, "{r}");
    }

    #[test]
    fn what_is_left_alone() {
        assert_eq!(run("error[E0308]: x\n".repeat(20).as_str()), None);
        assert_eq!(run(&blocks(3, |i| cargo(i, 1))), None);
        assert_eq!(run(&blocks(9, |i| cargo(i, i))), None);
        // No `E ` line, or nothing but a stack: no cause to compare.
        assert_eq!(run(&"____ test_a ____\nt.py:1: Error\n".repeat(6)), None);
        assert_eq!(run(&"  ● a\n\n      at x (a.js:1:1)\n\n".repeat(6)), None);
    }

    #[test]
    fn a_cut_block_is_not_merged() {
        let cut = "---- m::cut stdout ----\n… (12 bytes omitted)\nrest\n";
        let r = run(&(blocks(4, |i| cargo(i, 1)) + cut)).unwrap();
        assert!(r.contains(cut.trim_end()), "{r}");
        assert!(r.contains("… (4 failures "), "{r}");
    }
}
