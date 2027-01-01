#!/bin/bash
# Puts the one picture of Ikarus, fork/icon/icon.svg, into the three icons and the start screen of the phone app.
# The line with id="background" stays out, because each build has a colour of its own in its icon.json.
set -euo pipefail
fork=$(cd "$(dirname "$0")/.." && pwd)
icons="$fork/own/mobile/ikarus/icons"
for build in prod staging dev; do
  grep -v 'id="background"' "$fork/icon/icon.svg" >"$icons/$build.icon/Assets/logo.svg"
done
sips -s format png -z 512 512 "$icons/prod.icon/Assets/logo.svg" --out "$icons/splash.png" >/dev/null
