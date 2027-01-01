#!/bin/bash
# Starts the packed app in an empty home with the outside blocked, opens a terminal and names the program that holds it.
# Only for a throwaway Mac: for these minutes the whole computer has no way out. usage: fork/mac/terminal.sh <Ikarus.app>
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "only for the throwaway Mac at GitHub"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
app=$(cd "$1" && pwd)
name=$(basename "$app" .app)
id=$(node -p 'require(process.argv[1]).id' "$here/../brand.json")
inner=$(node -p 'require(process.argv[1]).innerName' "$here/../brand.json")
work=$(mktemp -d "$RUNNER_TEMP/first-start.XXXXXX")
home="$work/home"
mkdir -p "$home/work/demo"
fault=0
say() { echo "== $*"; }
bad() { echo "FAULT $*"; fault=1; }
outside() { curl -sS -o /dev/null --max-time 8 https://github.com 2>/dev/null; }

say "signature"
codesign --verify --deep --strict "$app" && echo "the signature is whole"
codesign -dv "$app" 2>&1 | grep -E '^(Identifier|Signature|TeamIdentifier)='
codesign -d -r- "$app" 2>&1 | grep -E 'designated' | sed -E 's/H"[0-9a-f]{8}[0-9a-f]*"/its own checksum/'
[ "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = "$id" ] || bad "the app has another id"

git -C "$home/work/demo" init -q -b main
git -C "$home/work/demo" -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m start

say "the outside"
if outside; then echo "open before"; else echo "BROKEN no way out before the block, so the block proves nothing"; exit 3; fi
open_again() {
  sudo pfctl -q -d >/dev/null 2>&1 || true
  sudo pfctl -q -f /etc/pf.conf >/dev/null 2>&1 || true
}
pids=()
# shellcheck disable=SC2329 # the trap below calls it
finish() {
  for pid in ${pids[@]+"${pids[@]}"}; do kill "$pid" 2>/dev/null || true; done
  open_again
}
trap finish EXIT
# Opens the way again even if this script hangs or dies.
sudo nohup sh -c 'sleep 420; pfctl -d; pfctl -f /etc/pf.conf' >/dev/null 2>&1 &
printf 'set skip on lo0\nblock return out quick all\n' >"$work/pf.conf"
sudo pfctl -q -F all -f "$work/pf.conf" >/dev/null 2>&1 || true
sudo pfctl -q -e >/dev/null 2>&1 || true
if outside; then echo "BROKEN the block lets calls out"; exit 3; else echo "closed now"; fi
python3 -I -m http.server 18080 --bind 127.0.0.1 --directory "$work" >/dev/null 2>&1 & pids+=($!)
sleep 1
curl -sS -o /dev/null --max-time 5 http://127.0.0.1:18080/ && echo "this computer itself stays open"

say "start"
IKARUS_OWN_SESSION=1 python3 -I "$here/start.py" "$home" "$work/app.log" "$app/Contents/MacOS/$name" & main=$!
pids+=("$main")
run() {
  : >"$work/answer"
  python3 -I "$here/start.py" "$home" "$work/answer" "$app/Contents/Resources/bin/orca" "$@"
}
field() { node -e 'const t=require("fs").readFileSync(process.argv[1],"utf8");const o=JSON.parse(t.slice(t.indexOf("{")));let v=o;for(const k of process.argv[2].split("."))v=v?.[k];console.log(v??"")' "$work/answer" "$1"; }
ready=0
for _ in $(seq 60); do
  kill -0 "$main" 2>/dev/null || break
  if run status --json && [ "$(field result.runtime.reachable)" = true ]; then ready=1; break; fi
  sleep 1
done
if [ "$ready" = 1 ]; then
  echo "the app answers after $SECONDS s"
else
  if kill -0 "$main" 2>/dev/null; then bad "the app runs and does not answer"; else bad "the app ended by itself"; fi
fi

say "terminal"
holder=""
if [ "$ready" = 1 ]; then
  run repo add --path "$home/work/demo" --json || bad "the project was not taken"
  run terminal create --worktree "path:$home/work/demo" --json || bad "no terminal"
  handle=$(field result.terminal.handle)
  [ -n "$handle" ] || handle=$(field result.handle)
  mark="mark-$RANDOM$RANDOM"
  sleep 3
  # shellcheck disable=SC2016 # the shell in the terminal fills these in
  run terminal send --terminal "$handle" --text 'printf "%s %s %s\n" '"$mark"' "$$" "$(tty)" > "$HOME/mark"' --enter --json || bad "nothing could be typed"
  for _ in $(seq 20); do [ -s "$home/mark" ] && break; sleep 1; done
  if grep -q "^$mark " "$home/mark" 2>/dev/null; then
    read -r _ shell line <"$home/mark"
    echo "typed text arrived in a shell on $line, held by:"
    pid=$shell
    while [ "$pid" -gt 1 ]; do
      program=$(ps -o comm= -p "$pid" | sed -e "s#$app#$name.app#" -e "s#$home#HOME#")
      echo "  $program"
      [ "$pid" = "$shell" ] || holder="$holder$program|"
      pid=$(ps -o ppid= -p "$pid" | tr -d ' ')
    done
    echo "  launchd"
  else
    bad "typed text did not arrive"
  fi
  case "$holder" in
    *"$name.app/Contents/MacOS/$name|"*) echo "ANSWER a child of the app holds the terminal" ;;
    "") bad "no program holds the terminal" ;;
    *) echo "ANSWER a program of its own holds the terminal, started by the system" ;;
  esac
fi
grep -oE 'terminal host fallback reason=[a-z-]+' "$work/app.log" | sort | uniq -c || echo "the app names no reason to fall back"
launchctl list | awk '{print $3}' | grep -F "$id" || echo "no job of ours at launchd"

say "places"
for folder in "$home/Library/Application Support/orca" "$home/Library/Application Support/Orca" "$home/orca"; do
  [ ! -e "$folder" ] || bad "a folder of Orca appeared: ${folder#"$home"/}"
done
[ -d "$home/Library/Application Support/$inner" ] || bad "our own folder is missing"
# Names only, for the next part that closes every writer outside our folders.
(cd "$home" && find . -maxdepth 3 -not -path './work*' -not -path './Library/*/*' | sort | head -n 60)

say "the outside after it"
if outside; then bad "the block did not hold to the end"; else echo "still closed"; fi
open_again
for _ in $(seq 10); do outside && break; sleep 2; done
outside && echo "open again"
exit "$fault"
