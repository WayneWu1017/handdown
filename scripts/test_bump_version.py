import contextlib
import io
import os
import tempfile
import unittest

from bump_version import bump, main, package_fields, release_notes, rewrite

TOML = """[package]
name = "demo"
version = "0.2.0"
edition = "2024"

[dependencies]
serde = { version = "1.0.1", features = ["derive"] }

[profile.dist]
inherits = "release"
"""

LOCK = """version = 4

[[package]]
name = "demo"
version = "0.2.0"
dependencies = [
 "other",
]

[[package]]
name = "other"
version = "0.2.0"
"""

CHANGELOG = """# Changelog

## Unreleased

### Added

- A new thing.

## v0.2.0 - 2026-01-02

- An older thing.
"""

NOTHING_NEW = """# Changelog

## Unreleased

### Added

## v0.2.0 - 2026-01-02

- An older thing.
"""


class BumpTests(unittest.TestCase):
    def test_each_part(self):
        self.assertEqual(bump("0.2.9", "patch"), "0.2.10")
        self.assertEqual(bump("0.2.9", "minor"), "0.3.0")
        self.assertEqual(bump("0.2.9", "major"), "1.0.0")

    def test_refuses_prerelease_and_unknown_part(self):
        with self.assertRaises(ValueError):
            bump("0.3.0-rc.1", "patch")
        with self.assertRaises(ValueError):
            bump("0.3.0", "huge")

    def test_package_fields_ignores_dependency_versions(self):
        self.assertEqual(package_fields(TOML), ("demo", "0.2.0"))

    def test_rewrite_touches_only_the_package_in_both_files(self):
        toml, lock, new = rewrite(TOML, LOCK, "minor")
        self.assertEqual(new, "0.3.0")
        self.assertEqual(toml, TOML.replace('version = "0.2.0"', 'version = "0.3.0"'))
        # `other` has the same version number and must stay as it was.
        self.assertIn('name = "demo"\nversion = "0.3.0"', lock)
        self.assertIn('name = "other"\nversion = "0.2.0"', lock)
        self.assertIn('serde = { version = "1.0.1"', toml)

    def test_crlf_files_keep_their_line_endings(self):
        toml, lock, _ = rewrite(TOML.replace("\n", "\r\n"), LOCK, "patch")
        self.assertEqual(toml.count("\r\n"), TOML.count("\n"))
        self.assertIn('version = "0.2.1"', toml)

    def test_lock_without_the_package_is_an_error(self):
        with self.assertRaises(ValueError):
            rewrite(TOML, LOCK.replace('name = "demo"', 'name = "renamed"'), "patch")

    def test_release_notes_move_under_the_new_version(self):
        out = release_notes(CHANGELOG, "0.2.1", "2026-02-03")
        self.assertEqual(
            out,
            CHANGELOG.replace(
                "## Unreleased\n\n", "## Unreleased\n\n## v0.2.1 - 2026-02-03\n\n"
            ),
        )

    def test_release_notes_keep_crlf(self):
        out = release_notes(CHANGELOG.replace("\n", "\r\n"), "0.2.1", "2026-02-03")
        self.assertIn("## v0.2.1 - 2026-02-03\r\n", out)
        self.assertNotIn("\n", out.replace("\r\n", ""))

    def test_release_with_nothing_written_is_an_error(self):
        for text in (NOTHING_NEW, "# Changelog\n\n## Unreleased\n", "# Changelog\n"):
            with self.assertRaises(ValueError, msg=text):
                release_notes(text, "0.2.1", "2026-02-03")


class MainTests(unittest.TestCase):
    def run_main(self, changelog):
        with tempfile.TemporaryDirectory() as d:
            paths = [os.path.join(d, n) for n in ("Cargo.toml", "Cargo.lock", "CHANGELOG.md")]
            for path, text in zip(paths, (TOML, LOCK, changelog)):
                with open(path, "w", encoding="utf-8", newline="") as f:
                    f.write(text)
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                code = main(["bump_version.py", "patch", *paths])
            after = []
            for path in paths:
                with open(path, encoding="utf-8", newline="") as f:
                    after.append(f.read())
            return code, after

    def test_writes_all_three_files(self):
        code, (toml, lock, changelog) = self.run_main(CHANGELOG)
        self.assertEqual(code, 0)
        self.assertIn('version = "0.2.1"', toml)
        self.assertIn('name = "demo"\nversion = "0.2.1"', lock)
        self.assertRegex(changelog, r"## v0\.2\.1 - \d{4}-\d\d-\d\d\n")

    def test_changes_nothing_without_release_notes(self):
        code, after = self.run_main(NOTHING_NEW)
        self.assertEqual(code, 1)
        self.assertEqual(after, [TOML, LOCK, NOTHING_NEW])


if __name__ == "__main__":
    unittest.main()
