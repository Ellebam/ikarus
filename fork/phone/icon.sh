#!/bin/bash
# Puts the one picture of Ikarus, fork/icon/icon.svg, into the three icons and the start screen of the phone app.
# The line with id="background" stays out, because each build has a colour of its own in its icon.json.
# A browser draws the start screen, as in fork/icon/render.sh, because sips leaves parts of the drawing out: fork/phone/icon.sh [browser]
set -euo pipefail
fork=$(cd "$(dirname "$0")/.." && pwd)
icons="$fork/own/mobile/ikarus/icons"
browser=${1:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
for build in prod staging dev; do
  grep -v 'id="background"' "$fork/icon/icon.svg" >"$icons/$build.icon/Assets/logo.svg"
done
printf '<style>*{margin:0}svg{display:block;width:512px;height:512px}</style>%s' "$(cat "$icons/prod.icon/Assets/logo.svg")" >"$work/splash.html"
"$browser" --headless=new --disable-gpu --hide-scrollbars --user-data-dir="$work/profile" --default-background-color=00000000 \
  --force-device-scale-factor=1 --window-size=512,512 --screenshot="$work/splash.png" "file://$work/splash.html" 2>"$work/log" || { cat "$work/log" >&2; exit 1; }
mv "$work/splash.png" "$icons/splash.png"
