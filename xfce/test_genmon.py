"""Exercises the adapter without a real panel, provider, or user home."""

import fcntl
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
ADAPTER = HERE / "ai-usagebar-genmon"
LOADER = importlib.machinery.SourceFileLoader("genmon", str(ADAPTER))
genmon = importlib.util.module_from_spec(importlib.util.spec_from_loader("genmon", LOADER))
LOADER.exec_module(genmon)


class DocumentTests(unittest.TestCase):
    def test_pango_markup_and_escaped_entities_are_preserved(self):
        output = {"text": "42% · 2h", "tooltip": "<b>line 1</b>\nline 2 &amp; more",
                  "class": "mid"}
        self.assertEqual(
            genmon.genmon_document(output),
            '<txt> <span foreground="#e5c07b">42% · 2h</span> </txt>'
            '<tool><span font_desc="monospace"><b>line 1</b>\nline 2 &amp; more</span></tool>',
        )

    def test_text_that_already_carries_a_color_is_left_alone(self):
        text = '<span foreground="#123456">80%</span>'
        self.assertIn(
            f"<txt> {text} </txt>",
            genmon.genmon_document({"text": text, "class": "high"}),
        )

    def test_literal_unknown_tags_and_ampersands_become_display_text(self):
        doc = genmon.genmon_document({"text": "a < b & c", "tooltip": "<detail>x</detail>"})
        self.assertIn("<txt> a &lt; b &amp; c </txt>", doc)
        self.assertIn("&lt;detail&gt;x&lt;/detail&gt;", doc)

    def test_font_is_an_attribute_value(self):
        doc = genmon.genmon_document({"text": "1%", "tooltip": "line"}, font='Name "Alt"')
        self.assertIn('font_desc="Name &quot;Alt&quot;"', doc)

    def test_missing_fields_still_produce_a_label(self):
        self.assertEqual(genmon.genmon_document({"text": " "}), "<txt> ⚠ </txt><tool></tool>")

    def test_long_styled_tooltip_sheds_markup_before_text(self):
        out = {"text": "7%", "tooltip": "<b>●</b>" * 500}
        doc = genmon.genmon_document(out)
        self.assertIn("●" * 500, doc)
        self.assertLessEqual(len((doc + "\n").encode("utf-8")), 4096)

    def test_large_tooltip_retains_label_and_click(self):
        out = {"text": "9%", "tooltip": "●" * 5000}
        click = "/usr/bin/xfce4-terminal --execute /usr/bin/ai-usagebar-tui"
        doc = genmon.genmon_document(out, click=click)
        self.assertIn("<txt> 9% </txt>", doc)
        self.assertIn("Tooltip is too long", doc)
        self.assertTrue(doc.endswith(f"<txtclick>{click}</txtclick>"))
        self.assertLessEqual(len((doc + "\n").encode("utf-8")), 4096)


class CommandTests(unittest.TestCase):
    def test_binary_override_must_be_absolute_and_executable(self):
        self.assertEqual(genmon.find_binary("x", "/opt/x", (), lambda p: True), "/opt/x")
        self.assertIsNone(genmon.find_binary("x", "/opt/x", (), lambda p: False))
        self.assertIsNone(genmon.find_binary("x", "somewhere/x", (), lambda p: True))

    def test_binary_search_uses_only_declared_locations(self):
        paths = []

        def isexec(path):
            paths.append(path)
            return path == "/usr/local/bin/x"

        self.assertEqual(genmon.find_binary("x", None, ("/home/test/bin", "/usr/local/bin"), isexec),
                         "/usr/local/bin/x")
        self.assertEqual(paths, ["/home/test/bin/x", "/usr/local/bin/x"])

    def test_click_terminal_receives_one_tui_path(self):
        cmd = genmon.click_command("/opt/AI Usage/ai-usagebar-tui", None,
                                   lambda p: p == "/usr/bin/xfce4-terminal")
        self.assertEqual(shlex.split(cmd),
                         ["/usr/bin/xfce4-terminal", "--execute", "/opt/AI Usage/ai-usagebar-tui"])

    def test_custom_terminal_must_be_an_executable_absolute_path(self):
        cmd = genmon.click_command("/opt/AI Usage/tui", "'/opt/My Terminal/term' -x", lambda p: True)
        self.assertEqual(shlex.split(cmd), ["/opt/My Terminal/term", "-x", "/opt/AI Usage/tui"])
        self.assertIsNone(genmon.click_command("/tui", "term -x", lambda p: True))
        self.assertIsNone(genmon.click_command(None, "/usr/bin/term", lambda p: True))


class RuntimeTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.home = self.root / "home with spaces"
        self.home.mkdir()
        self.bin = self.root / "fake-usagebar"
        self.env = {
            "HOME": str(self.home),
            "PATH": "/usr/bin:/bin",
            "AI_USAGEBAR_BIN": str(self.bin),
            "AI_USAGEBAR_TUI_BIN": str(self.root / "no-tui"),
        }

    def fixture(self, source):
        self.bin.write_text("#!/usr/bin/python3 -I\n" + source, encoding="utf-8")
        self.bin.chmod(0o755)

    def invoke(self, *flags):
        return subprocess.run([str(ADAPTER), *flags], cwd=self.root, env=self.env,
                              check=True, capture_output=True, encoding="utf-8", timeout=5)

    def test_executes_widget_with_literal_flags_and_passes_through_its_markup(self):
        argv = ["--vendor", "anthropic", "--icon", "Claude & friends"]
        self.fixture(f"import sys\nassert sys.argv[1:] == {['--json', *argv]!r}\n"
                     'print(\'{"text":"5%","tooltip":"<b>Claude</b>","class":"low"}\')\n')
        rendered = self.invoke(*argv)
        self.assertEqual(rendered.stderr, "")
        self.assertIn("<txt> 5% </txt>", rendered.stdout)
        self.assertIn("<b>Claude</b>", rendered.stdout)

    def test_ignores_stderr_when_widget_does_not_return_a_document(self):
        self.fixture("import sys\nprint('fixture diagnostic', file=sys.stderr)\nsys.exit(1)\n")
        rendered = self.invoke()
        self.assertEqual(rendered.stderr, "")
        self.assertIn("⚠", rendered.stdout)
        self.assertNotIn("fixture diagnostic", rendered.stdout)

    def test_missing_binary_keeps_the_warning_visible(self):
        self.assertIn("ai-usagebar not found", self.invoke().stdout)

    def test_widget_stdout_is_bounded(self):
        self.fixture("print('long line' * 40000)\n")
        self.assertIn("output is too large", self.invoke().stdout)

    def test_timeout_stops_a_slow_widget(self):
        self.fixture("import time\ntime.sleep(10)\n")
        with self.assertRaises(subprocess.TimeoutExpired):
            genmon.read_widget([str(self.bin)], self.env, timeout=0.1)

    @unittest.skipUnless(hasattr(fcntl, "F_SETPIPE_SZ"), "requires Linux pipe sizing")
    def test_output_fits_genmon_pipe_when_parent_waits_first(self):
        output = json.dumps({"text": "3%", "tooltip": "<b>●</b>" * 600})
        self.fixture(f"print({output!r})\n")
        read, write = os.pipe()
        with os.fdopen(read, "rb") as pipe, os.fdopen(write, "wb") as writer:
            fcntl.fcntl(pipe, fcntl.F_SETPIPE_SZ, 4096)
            with subprocess.Popen([str(ADAPTER)], env=self.env, stdout=writer,
                                  stderr=subprocess.PIPE) as proc:
                writer.close()
                try:
                    self.assertEqual(proc.wait(timeout=5), 0)
                finally:
                    if proc.poll() is None:
                        proc.kill()
                _, err = proc.communicate(timeout=5)
            out = pipe.read()
        self.assertEqual(err, b"")
        self.assertIn(b"<txt> 3% </txt>", out)
        self.assertLessEqual(len(out), 4096)

    def test_install_only_adds_the_adapter(self):
        config = self.home / ".config"
        gtk = config / "gtk-3.0" / "gtk.css"
        panel = config / "xfce4" / "panel" / "genmon-1.rc"
        for setting in (gtk, panel):
            setting.parent.mkdir(parents=True)
            setting.write_bytes(b"user settings\n\n")
        before = set(self.home.rglob("*"))
        cmd = [str(HERE / "install.sh")]
        for _ in range(2):
            subprocess.run(cmd, cwd=self.root, env=self.env, check=True,
                           capture_output=True, timeout=5)
        installed = self.home / ".local" / "bin" / ADAPTER.name
        self.assertEqual(installed.read_bytes(), ADAPTER.read_bytes())
        self.assertTrue(os.access(installed, os.X_OK))
        self.assertEqual(set(self.home.rglob("*")) - before,
                         {installed, installed.parent, installed.parent.parent})
        for setting in (gtk, panel):
            self.assertEqual(setting.read_bytes(), b"user settings\n\n")
        result = subprocess.run([*cmd, "--apply-style"], cwd=self.root, env=self.env,
                                capture_output=True, timeout=5)
        self.assertEqual(result.returncode, 2)


if __name__ == "__main__":
    unittest.main()
