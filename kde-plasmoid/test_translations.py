"""Exercise the two KDE install paths without touching the real session."""

import gettext
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parent.parent


class TranslationsTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.temp = Path(scratch.name)
        self.repo = self.temp / "checkout with spaces"
        self.repo.mkdir()
        for name in ("Makefile", "Cargo.toml"):
            shutil.copyfile(ROOT / name, self.repo / name)
        self.kde = self.repo / "kde-plasmoid"
        shutil.copytree(
            ROOT / "kde-plasmoid", self.kde,
            ignore=shutil.ignore_patterns("locale", "providers", "__pycache__"),
        )
        icons = "windows/popover/src/icons/providers"
        shutil.copytree(ROOT / icons, self.repo / icons)
        metadata = json.loads((self.kde / "package/metadata.json").read_text())
        plugin = metadata["KPlugin"]["Id"]
        self.domain = f"plasma_applet_{plugin}"
        self.catalog = Path(f"contents/locale/pt_BR/LC_MESSAGES/{self.domain}.mo")
        self.stage = self.temp / "dest"
        self.staged_package = self.stage / "usr/share/plasma/plasmoids" / plugin
        self.dev_package = self.temp / ".local/share/plasma/plasmoids" / plugin
        self.tools = self.temp / "bin"
        self.tools.mkdir()
        # Whitelist the installer tools. This also lets the test simulate a
        # host without gettext and replace the Plasma restart with a no-op.
        for name in ("awk", "basename", "bash", "chmod", "cp", "dirname", "find",
                     "install", "ln", "make", "mkdir", "mktemp", "mv", "rm",
                     "true", "msgfmt", "xgettext", "msgcmp"):
            self.add_tool(name)
        (self.tools / "systemctl").symlink_to(self.tools / "true")
        self.env = {"HOME": str(self.temp), "PATH": str(self.tools), "LC_ALL": "C.UTF-8"}

    def add_tool(self, name):
        executable = shutil.which(name)
        self.assertIsNotNone(executable, f"missing test tool: {name}")
        (self.tools / name).symlink_to(executable)

    def run_command(self, *args):
        return subprocess.run(
            args, cwd=self.repo, env=self.env, text=True, capture_output=True, timeout=20,
        )

    def assert_ok(self, result):
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def source_install(self):
        return self.run_command("make", "install-plasmoid", f"DESTDIR={self.stage}",
                                "PREFIX=/usr")

    def dev_install(self):
        return self.run_command("./kde-plasmoid/install.sh")

    def assert_translated(self, package):
        self.assertTrue((package / "contents/ui/main.qml").is_file())
        with (package / self.catalog).open("rb") as catalog:
            translation = gettext.GNUTranslations(catalog)
        self.assertEqual(translation.gettext("Refresh now"), "Atualizar agora")
        self.assertEqual(translation.gettext("Regenerates %1 in %2"), "Regenera %1 em %2")

    def test_source_install_compiles_and_then_skips_missing_gettext(self):
        self.assert_ok(self.source_install())
        self.assert_translated(self.staged_package)
        self.assertTrue(list((self.staged_package / "contents/icons/providers").glob("*.svg")))
        (self.tools / "msgfmt").unlink()
        result = self.source_install()
        self.assert_ok(result)
        self.assertIn("msgfmt", result.stderr)
        self.assertTrue((self.staged_package / "contents/ui/main.qml").is_file())
        self.assertFalse((self.staged_package / self.catalog).exists())
        self.assertFalse((self.kde / "package" / self.catalog).exists())

    def test_dev_install_does_not_ignore_invalid_catalogs(self):
        self.assert_ok(self.dev_install())
        self.assertTrue(self.dev_package.is_symlink())
        self.assert_translated(self.dev_package)
        previous = (self.dev_package / self.catalog).read_bytes()
        catalog = self.kde / "po/pt_BR.po"
        catalog.write_text(catalog.read_text().replace(
            "Regenera %1 em %2", "Regenera em %2",
        ))
        result = self.dev_install()
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("format", result.stderr)
        self.assertEqual((self.dev_package / self.catalog).read_bytes(), previous)
        self.assertFalse(self.staged_package.exists())
        self.assertNotEqual(self.source_install().returncode, 0)
        self.assertFalse(self.staged_package.exists())

    def test_dev_install_skips_only_missing_gettext(self):
        self.assert_ok(self.dev_install())
        self.assert_translated(self.dev_package)
        (self.tools / "msgfmt").unlink()
        result = self.dev_install()
        self.assert_ok(result)
        self.assertIn("msgfmt", result.stderr)
        self.assertTrue((self.dev_package / "contents/ui/main.qml").is_file())
        self.assertFalse((self.dev_package / self.catalog).exists())

    def test_copy_install_does_not_overwrite_a_dev_symlink(self):
        self.assert_ok(self.dev_install())
        result = self.run_command("make", "install-plasmoid",
                                  f"DESTDIR={self.temp}", "PREFIX=/.local")
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("dev symlink", result.stderr)
        self.assertTrue(self.dev_package.is_symlink())
        self.assert_translated(self.dev_package)

    def test_extraction_matches_committed_template_and_catalog(self):
        template = self.kde / "po" / f"{self.domain}.pot"
        original = self.temp / "committed.pot"
        shutil.copyfile(template, original)
        self.assert_ok(self.run_command("./kde-plasmoid/build-translations.sh", "--update-pot"))
        self.assert_ok(self.run_command("msgcmp", "--use-untranslated", original, template))
        self.assert_ok(self.run_command("msgcmp", "--use-untranslated", template, original))
        self.assert_ok(self.run_command("msgcmp", self.kde / "po/pt_BR.po", template))
        self.assert_ok(self.run_command("./kde-plasmoid/build-translations.sh", "--check"))

    def test_copy_install_requires_a_direct_contents_directory(self):
        self.staged_package.mkdir(parents=True)
        external = self.temp / "shared-contents"
        external.mkdir()
        (self.staged_package / "contents").symlink_to(external, target_is_directory=True)
        result = self.source_install()
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("must be a directory", result.stderr)
        self.assertEqual(list(external.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
