# XFCE panel

Shows the ai-usagebar widget in the XFCE panel through the stock **Generic
Monitor** (`xfce4-genmon-plugin`). The panel label is the widget's bar text
(colored like Waybar's `low/mid/high/critical` classes), hovering shows the
same bordered tooltip in monospace, and a left click opens `ai-usagebar-tui`
in your terminal.

| Panel label | Tooltip (`preset = "terminator"`, solid background) |
|---|---|
| ![Panel label](screenshots/panel.png) | ![Tooltip](screenshots/tooltip.png) |

`ai-usagebar-genmon` is a thin adapter: it runs `ai-usagebar --json` with
whatever flags you give it and rewrites the `{text, tooltip, class}` document
as genmon's `<txt>/<tool>/<txtclick>` tags. Fetching, credentials, caching and
formatting all stay in the Rust binary. Like the widget, it always exits 0 and
always prints something, so the panel never goes blank.

Tested on XFCE 4.18 with genmon 4.1.1 (Ubuntu 24.04, aarch64 / NVIDIA DGX
Spark). Nothing here is architecture-specific; x86_64 works the same.

## Install

```bash
sudo apt install xfce4-genmon-plugin python3     # Debian/Ubuntu
cargo build --release && make install PREFIX=~/.local
ai-usagebar detect                               # enable vendors you're logged into
./xfce/install.sh --add-to-panel
```

`--add-to-panel` creates a Generic Monitor on the first panel, placed just
before the clock, refreshing every 60 seconds. It saves the panel's previous
plugin order under `~/.local/share/ai-usagebar/xfce/` first, and does nothing
if a monitor already runs the adapter. Pass widget flags after `--`:

```bash
./xfce/install.sh --add-to-panel -- --vendor copilot --icon 'GH'
PANEL=panel-2 INTERVAL_MS=120000 FONT='Sans 9' ./xfce/install.sh --add-to-panel
```

Without `--add-to-panel` it only installs `~/.local/bin/ai-usagebar-genmon`;
add the panel item yourself via *Panel → Add New Items → Generic Monitor* and
set its command to that path (plus any flags), with *Label* unchecked.

To take it off the panel again (the adapter stays installed):

```bash
./xfce/install.sh --remove-from-panel
```

## Appearance: solid tooltip, font, colors

Many GTK themes (Yaru among them) draw tooltips translucent, which makes the
box unreadable over a busy window. Copy the example config, edit it, and apply
the background:

```bash
cp xfce/xfce.example.toml ~/.config/ai-usagebar/xfce.toml
./xfce/install.sh --apply-style
```

```toml
preset = "terminator"          # colors + font from your Terminator profile

[tooltip]
background = "#000000"         # solid tooltip window (needs --apply-style)
font = "JetBrainsMono Nerd Font Mono 10"

[colors]                       # override any single color, #RRGGBB
blue  = "#729fcf"              # box border, titles
green = "#8ae234"              # low usage, also the panel label
```

`preset = "terminator"` reads your Terminator default profile: its background,
foreground and font, with the accent colors (green, yellow, orange, red, blue,
dim, bar background) taken from its 16-color palette. Keys under `[tooltip]`
and `[colors]` win over the preset. The color names are the widget's own:
`fg`, `blue`, `green`, `yellow`, `orange`, `red`, `dim`, `bar_empty`; the
[example](xfce.example.toml) says where each one shows.

**Font and colors** are applied by the adapter itself, on the next refresh, no
restart. A value it can't use is listed in red at the bottom of the tooltip and
otherwise ignored. Set `AI_USAGEBAR_XFCE_CONFIG` to read another file.

**The background** has to be set on the tooltip *window*, which only GTK's CSS
can do (a Pango text background leaves see-through stripes between lines).
`--apply-style` writes a marked block to `~/.config/gtk-3.0/gtk.css` (solid
background, the `fg` text color, a `blue` border) and restarts the panel; run
it again after changing `background`, `fg` or `blue`. GTK cannot limit a
tooltip rule to one program, so **every GTK3 app's tooltips** take this style
(each app on its next start). `./xfce/install.sh --remove-style` removes the
block and leaves the rest of the file untouched; the file as it was before the
last apply is kept as `gtk.css.ai-usagebar.bak`.

## One monitor per provider

Add more Generic Monitors by hand (*Panel → Add New Items*), each with its own
`--vendor` (and `--icon` to tell them apart):

```
~/.local/bin/ai-usagebar-genmon --vendor anthropic --icon 'Claude'
~/.local/bin/ai-usagebar-genmon --vendor copilot  --icon 'Copilot'
```

genmon has no scroll events, so Waybar's `--cycle-next`/`--cycle-prev`
scrolling is not wired; use one monitor per provider instead.

## Environment

| Variable | Effect |
|---|---|
| `AI_USAGEBAR_BIN`, `AI_USAGEBAR_TUI_BIN` | Absolute paths when the binaries are not in `~/.local/bin`, `~/.cargo/bin`, `/usr/local/bin` or `/usr/bin`. |
| `AI_USAGEBAR_TERMINAL` | Click launcher prefix, e.g. `xfce4-terminal -x`. Default `x-terminal-emulator -e`, then `exo-open --launch TerminalEmulator`. |

genmon starts commands with the panel's environment, so set these in
`~/.profile` or wrap the command: `env AI_USAGEBAR_TERMINAL='kitty' ~/.local/bin/ai-usagebar-genmon`.

## Gotchas

- genmon rewrites `~/.config/xfce4/panel/genmon-<id>.rc` from memory whenever
  the panel exits, so edit an existing monitor through its *Properties*
  dialog, not the file.
- genmon has no "theme font" value. An empty `Font=` is a 0-pt label, and
  `(default)` (the font button's placeholder) renders nothing either, so the
  installer writes your desktop font from xsettings (`/Gtk/FontName`), else
  `Sans 10`. Override with `FONT='Monospace 9'`.

## Development

```bash
make xfce-test
./xfce/ai-usagebar-genmon --vendor anthropic   # prints the genmon document
```
