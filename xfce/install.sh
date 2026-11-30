#!/usr/bin/env bash
# Install the XFCE panel adapter, and optionally add it to a panel.
#
#   ./xfce/install.sh                      # install ~/.local/bin/ai-usagebar-genmon
#   ./xfce/install.sh --add-to-panel       # ...and add a Generic Monitor to the panel
#   ./xfce/install.sh --add-to-panel -- --vendor anthropic
#                                          # flags after `--` go to ai-usagebar
#   ./xfce/install.sh --remove-from-panel  # remove every monitor running the adapter
#   ./xfce/install.sh --apply-style        # solid tooltip from xfce.toml [tooltip] background
#   ./xfce/install.sh --remove-style       # take that tooltip style out of gtk.css
#
# Environment: PANEL (default: the first panel), INTERVAL_MS (default 60000),
# FONT (default: the desktop font from xsettings, else "Sans 10").
set -euo pipefail

source_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
user_home="${HOME:?HOME is required}"
bin_dir="$user_home/.local/bin"
adapter="$bin_dir/ai-usagebar-genmon"
panel_rc_dir="${XDG_CONFIG_HOME:-$user_home/.config}/xfce4/panel"
backup_dir="$user_home/.local/share/ai-usagebar/xfce"
interval_ms="${INTERVAL_MS:-60000}"

mode=install
widget_args=()
while (($#)); do
  case "$1" in
    --add-to-panel) mode=add ;;
    --remove-from-panel) mode=remove ;;
    --) shift; widget_args=("$@"); break ;;
    --apply-style) mode=apply-style ;;
    --remove-style) mode=remove-style ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

need_xfconf() {
  command -v xfconf-query >/dev/null \
    || { echo 'xfconf-query not found (is this an XFCE session?)' >&2; exit 1; }
}

# Generic Monitor ids whose command runs this adapter.
our_monitor_ids() {
  grep -lsE "^Command=$adapter( |\$)" "$panel_rc_dir"/genmon-*.rc \
    | sed -nE 's|.*/genmon-([0-9]+)\.rc$|\1|p'
}

panel_ids() {  # $1 = panel name
  xfconf-query -c xfce4-panel -p "/panels/$1/plugin-ids" 2>/dev/null | grep -E '^[0-9]+$' || true
}

set_panel_ids() {  # $1 = panel name, rest = ids
  local panel=$1; shift
  local args=()
  for i in "$@"; do args+=(-t int -s "$i"); done
  xfconf-query -c xfce4-panel -p "/panels/$panel/plugin-ids" --force-array "${args[@]}"
}

all_panels() {
  xfconf-query -c xfce4-panel -p /panels -l | sed -nE 's|^/panels/(panel-[0-9]+)/plugin-ids$|\1|p'
}

gtk_css="${XDG_CONFIG_HOME:-$user_home/.config}/gtk-3.0/gtk.css"

# Rewrite gtk.css with our marked block replaced by stdin (empty = removed).
# Everything outside the markers is kept byte for byte.
replace_css_block() {
  mkdir -p "$(dirname "$gtk_css")"
  python3 -I - "$gtk_css" <<'PY'
import os, sys, tempfile
path = sys.argv[1]
begin = "/* >>> ai-usagebar xfce tooltip (managed by xfce/install.sh) >>> */"
end = "/* <<< ai-usagebar xfce tooltip <<< */"
block = os.environ.get("AUB_CSS_BLOCK", "")
try:
    text = open(path, encoding="utf-8").read()
except FileNotFoundError:
    text = ""
if begin in text and end in text:
    head, rest = text.split(begin, 1)
    tail = rest.split(end, 1)[1].lstrip("\n")
    text = head.rstrip("\n") + ("\n" if head.strip() else "") + tail
if block:
    text = (text.rstrip("\n") + "\n\n" if text.strip() else "") + block
fd, tmp = tempfile.mkstemp(dir=os.path.dirname(path), prefix=".gtk.css.")
with os.fdopen(fd, "w", encoding="utf-8") as f:
    f.write(text)
os.replace(tmp, path)
PY
}

if [[ $mode == apply-style || $mode == remove-style ]]; then
  if [[ $mode == apply-style ]]; then
    install -Dm755 "$source_dir/ai-usagebar-genmon" "$adapter"
    block="$("$adapter" --xfce-gtk-css)"
    if [[ -z "$block" ]]; then
      echo 'no [tooltip] background (or preset) in ~/.config/ai-usagebar/xfce.toml; nothing to apply' >&2
      exit 1
    fi
    [[ -f "$gtk_css" ]] && cp -p "$gtk_css" "$gtk_css.ai-usagebar.bak"
    AUB_CSS_BLOCK="$block"$'\n' replace_css_block
    echo "wrote the tooltip style to $gtk_css (affects every GTK3 tooltip)"
  else
    [[ -f "$gtk_css" ]] || { echo "no $gtk_css"; exit 0; }
    AUB_CSS_BLOCK="" replace_css_block
    echo "removed the tooltip style from $gtk_css"
  fi
  # Running GTK apps read gtk.css at startup; restart the panel so its
  # plugins pick it up. Other open apps change when next started.
  xfce4-panel -r >/dev/null 2>&1 || true
  exit 0
fi

if [[ $mode == remove ]]; then
  need_xfconf
  mapfile -t ours < <(our_monitor_ids)
  if ((${#ours[@]} == 0)); then echo 'no Generic Monitor runs the adapter'; exit 0; fi
  for panel in $(all_panels); do
    mapfile -t ids < <(panel_ids "$panel")
    keep=()
    for i in "${ids[@]}"; do [[ " ${ours[*]} " == *" $i "* ]] || keep+=("$i"); done
    ((${#keep[@]} == ${#ids[@]})) || set_panel_ids "$panel" "${keep[@]}"
  done
  for id in "${ours[@]}"; do
    xfconf-query -c xfce4-panel -p "/plugins/plugin-$id" -r -R 2>/dev/null || true
  done
  # Restart first: a running genmon rewrites its .rc on exit.
  xfce4-panel -r >/dev/null 2>&1 || true
  sleep 2
  for id in "${ours[@]}"; do rm -f "$panel_rc_dir/genmon-$id.rc"; done
  echo "removed Generic Monitor(s): ${ours[*]}"
  exit 0
fi

command -v python3 >/dev/null || { echo 'python3 is required.' >&2; exit 1; }
if [[ ! -x "$bin_dir/ai-usagebar" && ! -x "$user_home/.cargo/bin/ai-usagebar" \
      && ! -x /usr/local/bin/ai-usagebar && ! -x /usr/bin/ai-usagebar \
      && -z "${AI_USAGEBAR_BIN:-}" ]]; then
  echo 'Install ai-usagebar first (make install PREFIX=~/.local), or set AI_USAGEBAR_BIN.' >&2
  exit 1
fi

install -Dm755 "$source_dir/ai-usagebar-genmon" "$adapter"
echo "installed $adapter"

[[ $mode == add ]] || exit 0

if [[ ! -e /usr/lib/x86_64-linux-gnu/xfce4/panel/plugins/libgenmon.so \
      && ! -e /usr/lib/aarch64-linux-gnu/xfce4/panel/plugins/libgenmon.so \
      && ! -e /usr/lib/xfce4/panel/plugins/libgenmon.so ]]; then
  echo 'xfce4-genmon-plugin is not installed: sudo apt install xfce4-genmon-plugin' >&2
  exit 1
fi
need_xfconf

command_line="$adapter"
for a in "${widget_args[@]}"; do command_line+=" $(printf '%q' "$a")"; done

# Idempotent: an existing Generic Monitor running this adapter is left as is.
if [[ -n "$(our_monitor_ids)" ]]; then
  echo "a Generic Monitor already runs $adapter; not adding another"
  echo "(./xfce/install.sh --remove-from-panel first to replace it)"
  exit 0
fi

panel="${PANEL:-$(all_panels | head -1)}"
[[ -n "$panel" ]] || { echo 'no XFCE panel found' >&2; exit 1; }

# genmon has no "use the theme font" value: an empty Font= is a 0-pt label and
# "(default)" is only the font button's placeholder text — both render nothing.
font="${FONT:-$(xfconf-query -c xsettings -p /Gtk/FontName 2>/dev/null || true)}"
font="${font:-Sans 10}"

mapfile -t ids < <(panel_ids "$panel")
last=$(xfconf-query -c xfce4-panel -p /plugins -l \
  | sed -nE 's|^/plugins/plugin-([0-9]+)$|\1|p' | sort -n | tail -1)
id=$(( ${last:-0} + 1 ))

mkdir -p "$backup_dir"
backup="$backup_dir/$panel-plugin-ids.$(date +%Y%m%d%H%M%S).txt"
printf '%s\n' "${ids[@]}" > "$backup"
echo "saved previous $panel plugin order to $backup"

mkdir -p "$panel_rc_dir"
cat > "$panel_rc_dir/genmon-$id.rc" <<EOF
Command=$command_line
UseLabel=0
Text=
UpdatePeriod=$interval_ms
Font=$font
EOF

xfconf-query -c xfce4-panel -p "/plugins/plugin-$id" -n -t string -s genmon

# Place it just before the clock when there is one, else at the end.
new_ids=() placed=0
for i in "${ids[@]}"; do
  if ((!placed)) && [[ "$(xfconf-query -c xfce4-panel -p "/plugins/plugin-$i" 2>/dev/null)" == clock ]]; then
    new_ids+=("$id"); placed=1
  fi
  new_ids+=("$i")
done
((placed)) || new_ids+=("$id")
set_panel_ids "$panel" "${new_ids[@]}"

xfce4-panel -r >/dev/null 2>&1 || true
echo "added Generic Monitor plugin-$id to $panel (font '$font', refresh every $((interval_ms / 1000))s)"
echo "undo: ./xfce/install.sh --remove-from-panel"
