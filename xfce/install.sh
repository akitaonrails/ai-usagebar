#!/bin/bash
set -euo pipefail

if (($#)); then
  printf 'Usage: %s  # install the XFCE adapter in ~/.local/bin\n' "$0" >&2
  exit 2
fi
if [[ ! -x /usr/bin/python3 ]]; then
  printf 'Install python3 first.\n' >&2
  exit 1
fi

source_dir="$(cd -- "$(/usr/bin/dirname -- "${BASH_SOURCE[0]}")" && pwd)"
adapter="${HOME:?HOME is required}/.local/bin/ai-usagebar-genmon"
/usr/bin/install -Dm755 -- "$source_dir/ai-usagebar-genmon" "$adapter"
printf 'Installed %s\n' "$adapter"
