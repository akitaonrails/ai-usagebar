"""Contract tests for the XFCE genmon adapter. Hermetic: no real binary,
terminal, panel or $HOME is touched — runner/which/isexec are injected."""

import importlib.machinery
import importlib.util
import json
import os
import subprocess
import tempfile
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
       "AI_USAGEBAR_TUI_BIN": "/opt/aub/ai-usagebar-tui",
       "AI_USAGEBAR_XFCE_CONFIG": "/nonexistent/ai-usagebar-test/xfce.toml",
       "XDG_CONFIG_HOME": "/nonexistent/ai-usagebar-test"}


class DocumentTests(unittest.TestCase):
    def test_text_and_tooltip_are_wrapped_in_genmon_tags(self):
        doc = genmon.genmon_document(
            {"text": "42% · 2h", "tooltip": "line1\nline2", "class": "low"})
        self.assertEqual(
            doc,
            '<txt> 42% · 2h </txt>'
            '<tool><span font_desc="monospace">line1\nline2</span></tool>')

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


TERMINATOR = """\
[global_config]
[profiles]
  [[other]]
    foreground_color = "#123456"
  [[default]]
    font = JetBrainsMono Nerd Font Mono 10
    foreground_color = "#00ff00"
    use_system_font = False
    [[[nested]]]
      foreground_color = "#abcdef"
[layouts]
  [[default]]
    foreground_color = "#ffffff"
"""


class StyleTests(unittest.TestCase):
    def test_terminator_profile_is_read_over_its_defaults(self):
        t = genmon.parse_terminator_profile(TERMINATOR)
        self.assertEqual(t["foreground_color"], "#00ff00")
        self.assertEqual(t["background_color"], "#000000")  # Terminator default
        self.assertEqual(t["font"], "JetBrainsMono Nerd Font Mono 10")

    def test_terminator_preset_maps_palette_and_font(self):
        style, warnings = genmon.resolve_style(
            {"preset": "terminator"}, lambda: TERMINATOR)
        self.assertEqual(warnings, [])
        self.assertEqual(style["colors"]["fg"], "#00ff00")
        self.assertEqual(style["colors"]["green"], "#8ae234")
        self.assertEqual(style["colors"]["blue"], "#729fcf")
        self.assertEqual(style["background"], "#000000")
        self.assertEqual(style["font"], "JetBrainsMono Nerd Font Mono 10")

    def test_explicit_keys_beat_the_preset(self):
        style, _ = genmon.resolve_style(
            {"preset": "terminator", "tooltip": {"background": "#101010"},
             "colors": {"blue": "#00ff00"}}, lambda: TERMINATOR)
        self.assertEqual(style["background"], "#101010")
        self.assertEqual(style["colors"]["blue"], "#00ff00")

    def test_missing_terminator_config_warns_and_keeps_defaults(self):
        def missing():
            raise FileNotFoundError(2, "No such file or directory")
        style, warnings = genmon.resolve_style({"preset": "terminator"}, missing)
        self.assertEqual(style, genmon.default_style())
        self.assertEqual(len(warnings), 1)

    def test_bad_values_are_skipped_with_warnings(self):
        style, warnings = genmon.resolve_style(
            {"preset": "neon", "tooltip": {"background": "black", "font": ""},
             "colors": {"blue": "blue", "pink": "#ff00ff", "red": "#ff0000"}})
        self.assertEqual(style["colors"]["red"], "#ff0000")
        self.assertEqual(style["colors"]["blue"], genmon.THEME["blue"])
        self.assertIsNone(style["background"])
        self.assertEqual(len(warnings), 5)

    def test_recolor_swaps_theme_values_in_one_pass(self):
        colors = dict(genmon.THEME, blue="#98c379", green="#00ff00")
        out = genmon.recolor(
            "<span foreground='#61AFEF'>a</span><span foreground=\"#98c379\">b</span>"
            "<span foreground='#777777'>c</span>", colors)
        self.assertEqual(
            out, "<span foreground='#98c379'>a</span><span foreground=\"#00ff00\">b</span>"
                 "<span foreground='#777777'>c</span>")

    def test_background_stays_out_of_the_markup_and_goes_to_gtk_css(self):
        style = dict(genmon.default_style(), background="#000000")
        style["colors"] = dict(style["colors"], fg="#00ff00")
        doc = genmon.genmon_document({"text": "1%", "tooltip": "ab"}, style=style)
        self.assertNotIn("background=", doc)
        self.assertIn('foreground="#00ff00"', doc)
        css = genmon.gtk_css(style)
        self.assertTrue(css.startswith(genmon.GTK_CSS_BEGIN))
        self.assertIn("background-color: #000000;", css)
        self.assertIn("color: #00ff00;", css)
        self.assertEqual(genmon.gtk_css(genmon.default_style()), "")

    def test_warnings_are_appended_to_the_tooltip(self):
        doc = genmon.genmon_document({"text": "1%", "tooltip": "t"},
                                     warnings=["colors.x <bad>"])
        self.assertIn("xfce.toml: colors.x &lt;bad&gt;", doc)

    def test_load_style_reads_the_configured_file(self):
        with tempfile.TemporaryDirectory() as d:
            cfg = os.path.join(d, "xfce.toml")
            with open(cfg, "w") as f:
                f.write('[tooltip]\nbackground = "#111111"\n')
            style, warnings = genmon.load_style({"AI_USAGEBAR_XFCE_CONFIG": cfg})
        self.assertEqual((style["background"], warnings), ("#111111", []))

    def test_unparseable_config_warns_instead_of_failing(self):
        with tempfile.TemporaryDirectory() as d:
            cfg = os.path.join(d, "xfce.toml")
            with open(cfg, "w") as f:
                f.write("[tooltip\n")
            style, warnings = genmon.load_style({"AI_USAGEBAR_XFCE_CONFIG": cfg})
        self.assertEqual(style, genmon.default_style())
        self.assertTrue(warnings[0].startswith("xfce.toml:"))


if __name__ == "__main__":
    unittest.main()
