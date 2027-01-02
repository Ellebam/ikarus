#!/bin/bash
# Draws each source of this folder as a picture. Run it after each change of a source: fork/icon/render.sh [browser]
# icon is the icon, small is the drawing for tiny sizes, light is the one on a light ground, and mark is the shape of small in one colour.
# The build only scales the pictures, so it needs no program that can read SVG.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
browser=${1:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
for name in icon small light mark; do
  printf '<style>*{margin:0}svg{display:block;width:1024px;height:1024px}</style>%s' "$(cat "$here/$name.svg")" >"$work/$name.html"
  "$browser" --headless=new --disable-gpu --hide-scrollbars --user-data-dir="$work/profile" --default-background-color=00000000 \
    --force-device-scale-factor=1 --window-size=1024,1024 --screenshot="$work/$name.png" "file://$work/$name.html" 2>"$work/log" || { cat "$work/log" >&2; exit 1; }
  mv "$work/$name.png" "$here/$name.png"
done
(cd "$here" && shasum -a 256 icon.svg small.svg light.svg mark.svg >drawn-from.txt)
