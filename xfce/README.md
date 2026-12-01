# XFCE panel

The [Generic Monitor](https://docs.xfce.org/panel-plugins/xfce4-genmon-plugin/start)
plugin shows the ai-usagebar widget in your XFCE panel. Hover for the usage
tooltip, or left-click to open the TUI in a terminal if one is available.
The adapter uses the widget's JSON output; it doesn't read credentials or
implement provider logic itself.

## Set up

1. Install ai-usagebar, Python 3.8 or newer, and the
   `xfce4-genmon-plugin` package (Generic Monitor). Use files from the same
   checkout or release tag when updating the adapter.
2. From the ai-usagebar source checkout, run `./xfce/install.sh`.
3. Right-click the panel and choose **Panel → Add New Items → Generic Monitor**.
4. Open the new item's **Properties**. Set **Command** to the full path
   printed by the installer (quote it if it contains spaces), uncheck
   **Label**, and set the **Period** to 60 seconds. If the label is invisible,
   choose a panel font like Sans 10 in the same dialog.

To choose a provider instead of following the active one, append normal
widget flags to the command:

```sh
/home/YOU/.local/bin/ai-usagebar-genmon --vendor anthropic --icon 'Claude'
```

Add another Generic Monitor for each provider or account you want to show.
Generic Monitor controls the refresh rate and doesn't wire Waybar's
scroll-to-cycle bindings. Long tooltips may lose styling or be replaced by a
short notice to avoid blocking the panel.

To uninstall, remove the Generic Monitor item through the panel and delete
`~/.local/bin/ai-usagebar-genmon`. The installer doesn't edit XFCE settings
or GTK CSS.

## Optional settings

- **Binaries:** `AI_USAGEBAR_BIN` and `AI_USAGEBAR_TUI_BIN` select absolute
  paths. Otherwise the adapter checks `~/.local/bin`, `~/.cargo/bin`,
  `/usr/local/bin`, and `/usr/bin`.
- **Terminal:** Left-click uses `/usr/bin/xfce4-terminal --execute`, or
  `/usr/bin/x-terminal-emulator -e` when available. To use another terminal,
  set `AI_USAGEBAR_TERMINAL` to the absolute launcher path and its arguments
  for running a command, e.g. `/usr/bin/kitty`.
- **Appearance:** The tooltip uses a monospace font. Set
  `AI_USAGEBAR_XFCE_FONT` to a Pango font description such as
  `Monospace 10`, or use widget flags to adjust the quota colors.
  Tooltip backgrounds follow your GTK theme.

To set a variable for only one monitor, prefix its **Command** with
`/usr/bin/env`. For example:

```sh
/usr/bin/env AI_USAGEBAR_XFCE_FONT='Monospace 10' /home/YOU/.local/bin/ai-usagebar-genmon
```

Run `make xfce-test` to test the adapter without a desktop session.
