"""Contract tests for the XFCE genmon adapter. Hermetic: no real binary,
terminal, panel or $HOME is touched — runner/which/isexec are injected."""

import importlib.machinery
import importlib.util
import json
import os
import subprocess
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
_loader = importlib.machinery.SourceFileLoader(
    "genmon", os.path.join(HERE, "ai-usagebar-genmon"))
_spec = importlib.util.spec_from_loader("genmon", _loader)
genmon = importlib.util.module_from_spec(_spec)
_loader.exec_module(genmon)


class Proc:
    def __init__(self, stdout="", stderr=""):
        self.stdout, self.stderr = stdout, stderr


def runner_returning(stdout="", stderr="", calls=None):
    def run(argv, **kw):
        if calls is not None:
            calls.append(argv)
        return Proc(stdout, stderr)
    return run


def fake_exec(path):
    return path.startswith("/opt/aub/")


ENV = {"AI_USAGEBAR_BIN": "/opt/aub/ai-usagebar",
       "AI_USAGEBAR_TUI_BIN": "/opt/aub/ai-usagebar-tui"}


class DocumentTests(unittest.TestCase):
    def test_text_and_tooltip_are_wrapped_in_genmon_tags(self):
        doc = genmon.genmon_document(
            {"text": "42% · 2h", "tooltip": "line1\nline2", "class": "low"})
        self.assertEqual(
            doc,
            '<txt> 42% · 2h </txt>'
            '<tool><span font_family="monospace">line1\nline2</span></tool>')

    def test_non_low_class_colors_plain_text(self):
        doc = genmon.genmon_document({"text": "91%", "class": "critical"})
        self.assertIn('<span foreground="#e06c75">91%</span>', doc)

    def test_text_that_already_carries_a_color_is_left_alone(self):
        text = '<span foreground="#123456">80%</span>'
        doc = genmon.genmon_document({"text": text, "class": "high"})
        self.assertIn(f"<txt> {text} </txt>", doc)

    def test_literal_genmon_tags_in_payload_are_removed(self):
        doc = genmon.genmon_document(
            {"text": "a</txt>b", "tooltip": "x<tool>y", "class": "low"})
        self.assertEqual(doc.count("</txt>"), 1)
        self.assertEqual(doc.count("<tool>"), 1)

    def test_empty_text_falls_back_to_warning_glyph(self):
        self.assertIn("<txt> ⚠ </txt>", genmon.genmon_document({"text": "  "}))

    def test_click_command_is_appended(self):
        doc = genmon.genmon_document({"text": "1%"}, click="x -e /t")
        self.assertTrue(doc.endswith("<txtclick>x -e /t</txtclick>"))


class ClickTests(unittest.TestCase):
    def test_prefers_x_terminal_emulator_and_quotes_path(self):
        which = lambda n: "/usr/bin/" + n if n == "x-terminal-emulator" else None
        self.assertEqual(genmon.click_command("/a b/tui", which),
                         "x-terminal-emulator -e '/a b/tui'")

    def test_falls_back_to_exo_open(self):
        which = lambda n: "/usr/bin/exo-open" if n == "exo-open" else None
        self.assertEqual(genmon.click_command("/t", which),
                         "exo-open --launch TerminalEmulator /t")

    def test_no_tui_means_no_click(self):
        self.assertIsNone(genmon.click_command(None, lambda n: "/usr/bin/" + n))


class FindBinaryTests(unittest.TestCase):
    def test_override_must_be_executable(self):
        self.assertEqual(genmon.find_binary("x", "/o/x", isexec=lambda p: True), "/o/x")
        self.assertIsNone(genmon.find_binary("x", "/o/x", isexec=lambda p: False))

    def test_searches_user_dirs_when_not_on_path(self):
        want = os.path.join(os.path.expanduser("~/.cargo/bin"), "x")
        got = genmon.find_binary("x", which=lambda n: None,
                                 isexec=lambda p: p == want)
        self.assertEqual(got, want)


class RunTests(unittest.TestCase):
    def test_passes_flags_through_with_json_forced(self):
        calls = []
        out = json.dumps({"text": "5%", "tooltip": "t", "class": "low"})
        doc = genmon.run(["--vendor", "anthropic"], ENV,
                         runner_returning(out + "\n", calls=calls), fake_exec)
        self.assertEqual(calls, [["/opt/aub/ai-usagebar", "--json",
                                  "--vendor", "anthropic"]])
        self.assertIn("<txt> 5% </txt>", doc)

    def test_garbage_output_becomes_escaped_warning(self):
        doc = genmon.run([], ENV, runner_returning("", "boom <bad> & co"), fake_exec)
        self.assertIn("<txt> <span foreground=\"#e06c75\">⚠</span> </txt>", doc)
        self.assertIn("boom &lt;bad&gt; &amp; co", doc)

    def test_timeout_becomes_warning(self):
        def slow(argv, **kw):
            raise subprocess.TimeoutExpired(argv, 1)
        self.assertIn("did not answer", genmon.run([], ENV, slow, fake_exec))

    def test_missing_binary_becomes_warning(self):
        env = {"AI_USAGEBAR_BIN": "/definitely/not/here"}
        self.assertIn("ai-usagebar not found", genmon.run([], env, runner_returning(), fake_exec))


if __name__ == "__main__":
    unittest.main()
