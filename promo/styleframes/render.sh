#!/usr/bin/env bash
# Rend chaque styleframe HTML en PNG 1920x1080 avec Edge sans fenêtre.
# Usage : bash render.sh [nom-sans-extension ...]
set -e
cd "$(dirname "$0")"
EDGE="/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
mkdir -p png
names=("$@")
[ ${#names[@]} -eq 0 ] && names=($(ls *.html | sed 's/\.html$//'))
for n in "${names[@]}"; do
  win=$(cygpath -w "$PWD/$n.html")
  out=$(cygpath -w "$PWD/png/$n.png")
  "$EDGE" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
    --allow-file-access-from-files --virtual-time-budget=3000 \
    --window-size=1920,1080 --screenshot="$out" "file:///${win//\\//}" >/dev/null 2>&1
  echo "$n -> png/$n.png"
done
