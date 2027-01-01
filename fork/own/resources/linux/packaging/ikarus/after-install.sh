#!/bin/bash
# Runs as root after the package of Ikarus came in. It touches the folder of Ikarus alone.
# No command in /usr/bin and no update source: those of Orca stay as they are, and Ikarus has none.
set -e

app="/opt/Ikarus"
if [ ! -d "$app" ] || [ -L "$app" ]; then
  exit 0
fi

# An update keeps the rights of a folder that is there, so nobody else may write in it. As with Orca, a system that refuses one of these lines still gets the package.
chmod go-w "$app" || true
find "$app" -xdev \( -type d -o -type f \) \( -perm -020 -o -perm -002 \) -exec chmod go-w {} \; || true

# The window needs this helper where the system allows no other closed room.
if [ -f "$app/chrome-sandbox" ] && [ ! -L "$app/chrome-sandbox" ]; then
  chmod 4755 "$app/chrome-sandbox" || true
fi
