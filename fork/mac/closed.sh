#!/bin/bash
# For the scripts that start the app on a throwaway Mac: an empty home with a keychain, and a way out that is closed for a short time.
# They source it after they have set here, work and home, and apps, the folders whose programs end before the way opens again.
# shellcheck disable=SC2034,SC2154 # the scripts that source this set and read these
fault=0
say() { echo "== $*"; }
bad() { echo "FAULT $*"; fault=1; }
# said <log>: where the lines of an app come from and its error words, and nothing else of it, because everybody can read this log.
said() {
  echo "the app said $(wc -l <"$1" | tr -d ' ') lines, from:"
  grep -oE '^(\[[a-z][a-z-]+\]|\[[0-9:/.]+:[A-Z]+:[a-z_/]+\.(cc|mm):[0-9]+\])' "$1" | sed -E 's/^\[[0-9:/.]+:/[/' | sort | uniq -c | head -n 20 || true
  grep -oE "\\bE[A-Z]{4,}\\b|errSec[A-Za-z]+|ERR_[A-Z_]+" "$1" | sort | uniq -c || true
}
outside() { curl -sS -o /dev/null --max-time 8 https://github.com 2>/dev/null; }

# Every account on a Mac has a keychain. Without one the system opens a window at the first start and the app waits for it.
make_home() {
  say "keychain of the empty home"
  # Without this file the shell asks a new user its first questions and takes the typed text as an answer.
  touch "$home/.zshrc"
  chain="$home/Library/Keychains/login.keychain-db"
  mkdir -p "$home/Library/Keychains" "$home/Library/Preferences"
  keychain() { python3 -I "$here/start.py" "$home" "$work/keychain.log" /usr/bin/security "$@"; }
  keychain create-keychain -p empty "$chain" || bad "no keychain was made"
  keychain default-keychain -d user -s "$chain" || bad "the keychain is not the default one"
  keychain login-keychain -d user -s "$chain" || true
  keychain unlock-keychain -p empty "$chain" || bad "the keychain stays locked"
  keychain set-keychain-settings "$chain" || true
  keychain default-keychain -d user || true
  grep -oE 'Library/Keychains/[a-z.-]+' "$work/keychain.log" | tail -n 1 || true
}

timer=""
open_again() {
  # The timer of this window must not end the next one.
  [ -z "$timer" ] || sudo kill "$timer" 2>/dev/null || true
  timer=""
  sudo pfctl -q -d >/dev/null 2>&1 || true
  sudo pfctl -q -f /etc/pf.conf >/dev/null 2>&1 || true
}
# Everything of the app goes before the way out opens, also a helper that the system started.
stop_app() {
  local one
  for one in "${apps[@]}"; do pkill -TERM -f "$one/Contents/" 2>/dev/null || true; done
  sleep 2
  for one in "${apps[@]}"; do pkill -KILL -f "$one/Contents/" 2>/dev/null || true; done
}
pids=()
# shellcheck disable=SC2329 # the trap below calls it
finish() {
  for pid in ${pids[@]+"${pids[@]}"}; do kill "$pid" 2>/dev/null || true; done
  stop_app
  open_again
}
close_outside() {
  say "the outside"
  if outside; then echo "open before"; else echo "BROKEN no way out before the block, so the block proves nothing"; exit 3; fi
  trap finish EXIT
  # GitHub ends a job that it cannot reach for about 100 seconds, so the way opens before that, even if this script hangs.
  # shellcheck disable=SC2016 # the inner shell fills these in
  sudo nohup sh -c 'sleep 85; for one in "$@"; do pkill -KILL -f "$one/Contents/"; done; pfctl -d; pfctl -f /etc/pf.conf' sh "${apps[@]}" >/dev/null 2>&1 & timer=$!
  printf 'set skip on lo0\nblock return out quick all\n' >"$work/pf.conf"
  sudo pfctl -q -F all -f "$work/pf.conf" >/dev/null 2>&1 || true
  sudo pfctl -q -e >/dev/null 2>&1 || true
  if outside; then echo "BROKEN the block lets calls out"; exit 3; else echo "closed now"; fi
  closed=$SECONDS
  python3 -I -m http.server 18080 --bind 127.0.0.1 --directory "$work" >/dev/null 2>&1 & pids+=($!)
  for _ in $(seq 8); do curl -s -o /dev/null --max-time 2 http://127.0.0.1:18080/ && break; sleep 1; done
  curl -sS -o /dev/null --max-time 2 http://127.0.0.1:18080/ && echo "this computer itself stays open"
}
