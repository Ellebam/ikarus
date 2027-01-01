#!/bin/bash
# Starts the packed app in an empty home with the outside blocked, opens a terminal and names the program that holds it.
# Only for a throwaway Mac: for these minutes the whole computer has no way out. usage: fork/mac/terminal.sh <Ikarus.app>
# With our own program in IKARUS_COMMAND the terminal also calls the app through it.
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "only for the throwaway Mac at GitHub"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
app=$(cd "$1" && pwd)
name=$(basename "$app" .app)
id=$(node -p 'require(process.argv[1]).id' "$here/../brand.json")
inner=$(node -p 'require(process.argv[1]).innerName' "$here/../brand.json")
port=$(node -p 'require(process.argv[1]).port' "$here/../brand.json")
# An invented address of the private network, with the sign by which the app knows the adapter of Tailscale.
private=100.64.77.7
work=$(mktemp -d "$RUNNER_TEMP/first-start.XXXXXX")
home="$work/home"
mkdir -p "$home/work/demo"
fault=0
say() { echo "== $*"; }
bad() { echo "FAULT $*"; fault=1; }
outside() { curl -sS -o /dev/null --max-time 8 https://github.com 2>/dev/null; }

say "signature"
if codesign --verify --deep --strict "$app"; then echo "the signature is whole"; else bad "the signature is broken"; fi
codesign -dv "$app" 2>&1 | grep -E '^(Identifier|Signature|TeamIdentifier)='
codesign -d -r- "$app" 2>&1 | grep -E 'designated' | sed -E 's/H"[0-9a-f]{8}[0-9a-f]*"/its own checksum/'
[ "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = "$id" ] || bad "the app has another id"

git -C "$home/work/demo" init -q -b main
git -C "$home/work/demo" -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m start

# Every account on a Mac has a keychain. Without one the system opens a window at the first start and the app waits for it.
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

say "the outside"
if outside; then echo "open before"; else echo "BROKEN no way out before the block, so the block proves nothing"; exit 3; fi
open_again() {
  sudo pfctl -q -d >/dev/null 2>&1 || true
  sudo pfctl -q -f /etc/pf.conf >/dev/null 2>&1 || true
}
# Everything of the app goes before the way out opens, also a helper that the system started.
stop_app() {
  pkill -TERM -f "$app/Contents/" 2>/dev/null || true
  sleep 2
  pkill -KILL -f "$app/Contents/" 2>/dev/null || true
}
pids=()
# shellcheck disable=SC2329 # the trap below calls it
finish() {
  for pid in ${pids[@]+"${pids[@]}"}; do kill "$pid" 2>/dev/null || true; done
  stop_app
  open_again
}
trap finish EXIT
# GitHub ends a job that it cannot reach for about 100 seconds, so the way opens before that, even if this script hangs.
# shellcheck disable=SC2016 # the inner shell fills these in
sudo nohup sh -c 'sleep 85; pkill -KILL -f "$1/Contents/"; pfctl -d; pfctl -f /etc/pf.conf' sh "$app" >/dev/null 2>&1 &
printf 'set skip on lo0\nblock return out quick all\n' >"$work/pf.conf"
sudo pfctl -q -F all -f "$work/pf.conf" >/dev/null 2>&1 || true
sudo pfctl -q -e >/dev/null 2>&1 || true
if outside; then echo "BROKEN the block lets calls out"; exit 3; else echo "closed now"; fi
closed=$SECONDS
python3 -I -m http.server 18080 --bind 127.0.0.1 --directory "$work" >/dev/null 2>&1 & pids+=($!)
for _ in $(seq 8); do curl -s -o /dev/null --max-time 2 http://127.0.0.1:18080/ && break; sleep 1; done
curl -sS -o /dev/null --max-time 2 http://127.0.0.1:18080/ && echo "this computer itself stays open"

# listening <folder of the programs>: every place where they wait for a call, without the ones of this computer alone.
listening() {
  local programs
  programs=$(pgrep -d, -f "$1") || return 0
  { lsof -nP -a -p "$programs" -iTCP -sTCP:LISTEN -Fn 2>/dev/null || true; } | sed -n 's/^n//p' | grep -vE '^(127\.|\[::1\])' | sort -u || true
}

run() {
  : >"$work/answer"
  python3 -I "$here/start.py" "$home" "$work/answer" "$app/Contents/Resources/bin/orca" "$@"
}
field() { node -e 'const t=require("fs").readFileSync(process.argv[1],"utf8");const o=JSON.parse(t.slice(t.indexOf("{")));let v=o;for(const k of process.argv[2].split("."))v=v?.[k];console.log(v??"")' "$work/answer" "$1" 2>/dev/null || true; }
# What hangs: our programs, the windows of the system that ask something, and where the first program waits.
# Names of system functions and of our programs only, nothing of the output itself.
waiting() {
  echo "programs:"
  ps -axo pid=,ppid=,stat=,etime=,comm= | awk -v name="$name" -v app="$app" '
    index($0, name) || /SecurityAgent|CoreServicesUIAgent|UserNotificationCenter|syspolicyd|ReportCrash/ {
      at = index($0, app); if (at) $0 = substr($0, 1, at - 1) name ".app" substr($0, at + length(app)); print
    }' | head -n 25
  echo "the app waits in:"
  sudo sample "$main" 1 -mayDie -file "$work/sample" >/dev/null 2>&1 || true
  awk '/Thread_/ { if (seen++) exit } seen' "$work/sample" 2>/dev/null | sed -E 's/^[ +!:|0-9]*//; s/ +\+ .*$//; s/ +\[0x.*$//' | tail -n 30 || true
  echo "the app said $(wc -l <"$work/app.log" | tr -d ' ') lines, from:"
  grep -oE '^(\[[a-z][a-z-]+\]|\[[0-9:/.]+:[A-Z]+:[a-z_/]+\.(cc|mm):[0-9]+\])' "$work/app.log" | sed -E 's/^\[[0-9:/.]+:/[/' | sort | uniq -c | head -n 20 || true
  grep -oE "\\bE[A-Z]{4,}\\b|errSec[A-Za-z]+|ERR_[A-Z_]+" "$work/app.log" | sort | uniq -c || true
  echo "the command said $(wc -c <"$work/answer" | tr -d ' ') bytes, code $(field error.code)"
}
# start_app <limit in seconds> [words for the app]
start_app() {
  local limit=$((SECONDS + $1)) begun=$SECONDS tries=0 code
  shift
  IKARUS_OWN_SESSION=1 python3 -I "$here/start.py" "$home" "$work/app.log" "$app/Contents/MacOS/$name" "$@" & main=$!
  pids+=("$main")
  while [ "$SECONDS" -lt "$limit" ]; do
    if ! kill -0 "$main" 2>/dev/null; then
      code=0
      wait "$main" || code=$?
      echo "the app ended by itself with $code"
      break
    fi
    tries=$((tries + 1))
    if run status --json && [ "$(field result.runtime.reachable)" = true ]; then
      echo "the app answers after $((SECONDS - begun)) s"
      return 0
    fi
    sleep 1
  done
  echo "no answer after $((SECONDS - begun)) s and $tries questions"
  waiting
  return 1
}

say "a private address"
if ! { sudo ifconfig lo0 alias "$private/32" && sudo ifconfig lo0 inet6 fd7a:115c:a1e0::7/128 alias; }; then bad "no private address was made"; fi
if nc -z -w 1 "$private" "$port"; then bad "something answers on our port before the start"; else echo "nothing answers there yet"; fi

say "start"
ready=0
if start_app 22; then
  ready=1
else
  bad "the app does not answer in an empty home"
  stop_app
  # This switch of the browser engine answers for the keychain, so the terminal can still be tried.
  say "second start, without the keychain of the system"
  : >"$work/app.log"
  if start_app 18 --use-mock-keychain; then ready=1; fi
fi

if [ "$ready" = 1 ]; then
  say "port"
  for _ in 1 2 3 4; do [ -z "$(listening "$app/Contents/")" ] || break; sleep 1; done
  places=$(listening "$app/Contents/" | paste -sd ' ' -)
  if [ "$places" = "$private:$port" ]; then echo "ANSWER it listens on $places and nowhere else"; else bad "it listens on ${places:-nothing}"; fi
  if nc -z -w 1 "$private" "$port"; then echo "the port answers"; else bad "the port does not answer"; fi
  grep -oE "$name (does not listen for other computers|listens on)[^/]*" "$work/app.log" || true
fi

say "terminal"
holder=""
if [ "$ready" = 1 ]; then
  run repo add --path "$home/work/demo" --json || bad "the project was not taken"
  run terminal create --worktree "path:$home/work/demo" --json || bad "no terminal"
  handle=$(field result.terminal.handle)
  [ -n "$handle" ] || handle=$(field result.handle)
  mark="mark-$RANDOM$RANDOM"
  for _ in 1 2 3; do
    sleep 3
    # The full path, because login gives the shell the real home of the account.
    # shellcheck disable=SC2016 # the shell in the terminal fills these in
    run terminal send --terminal "$handle" --text 'printf "%s %s %s %s\n" '"$mark"' "$$" "$(tty)" "$HOME" > '"'$home/mark'" --enter --json || bad "nothing could be typed"
    for _ in 1 2 3 4; do [ -s "$home/mark" ] && break 2; sleep 1; done
  done
  if grep -q "^$mark " "$home/mark" 2>/dev/null; then
    read -r _ shell line shell_home <"$home/mark"
    if [ "$shell_home" = "$home" ]; then echo "the shell has the empty home"; else echo "the shell has the real home of the account"; fi
    echo "typed text arrived in a shell on $line, held by:"
    pid=$shell
    while [ "$pid" -gt 1 ]; do
      program=$(ps -o comm= -p "$pid" | sed -e "s#$app#$name.app#" -e "s#$home#HOME#")
      script=$(ps -ww -o args= -p "$pid" | grep -oE '[a-z-]+-entry\.js|orca-terminal-host' | head -n 1 || true)
      echo "  $program${script:+ with $script}"
      [ "$pid" = "$shell" ] || holder="$holder$program|"
      pid=$(ps -o ppid= -p "$pid" | tr -d ' ')
    done
    echo "  launchd"
    if [ -n "${IKARUS_COMMAND:-}" ]; then
      run terminal send --terminal "$handle" --text "'$IKARUS_COMMAND' terminal list --json > '$home/list' 2>&1; '$IKARUS_COMMAND' mail chek > '$home/wrong' 2>&1; echo \$? > '$home/ended'" --enter --json || bad "the call could not be typed"
      for _ in 1 2 3 4 5 6 7 8; do [ -s "$home/ended" ] && break; sleep 1; done
      if grep -qF "$handle" "$home/list" 2>/dev/null; then echo "ANSWER ikarus in the terminal reaches the app of this terminal"; else bad "ikarus in the terminal does not reach its app"; fi
      if grep -qF 'ikarus mail check' "$home/wrong" 2>/dev/null; then echo "a wrong word gets the right one"; else bad "a wrong word gets no answer"; fi
    fi
  else
    bad "typed text did not arrive"
    # Not the screen itself, because everybody can read this log.
    run terminal read --terminal "$handle" --screen --limit 12 || true
    echo "the terminal shows $(wc -l <"$work/answer" | tr -d ' ') lines, the mark in $(grep -c "$mark" "$work/answer" || true) of them"
    echo "programs with a terminal, and programs of the app:"
    ps -axo pid=,ppid=,tty=,stat=,comm= | awk -v name="$name" -v app="$app" '
      $3 != "??" || index($0, name ".app/Contents") { at = index($0, app); if (at) $0 = substr($0, 1, at - 1) name ".app" substr($0, at + length(app)); print }' | head -n 25
  fi
  case "$holder" in
    "") bad "no program holds the terminal" ;;
    "$name.app/Contents/MacOS/$name|") echo "ANSWER the app itself holds the terminal" ;;
    *"$name.app/Contents/MacOS/$name|"*) echo "ANSWER a separate program of the app holds the terminal" ;;
    *) echo "ANSWER a separate program holds the terminal, started by the system" ;;
  esac
fi
grep -oE 'terminal host fallback reason=[a-z-]+' "$work/app.log" | sort | uniq -c || echo "the app names no reason to fall back"
launchctl list | awk '{print $3}' | grep -F "$id" || echo "no job of ours at launchd"

if [ -n "$holder" ]; then
  say "the app ends"
  kill -TERM "$main" 2>/dev/null || true
  for _ in 1 2 3 4 5 6; do kill -0 "$main" 2>/dev/null || break; sleep 1; done
  if kill -0 "$main" 2>/dev/null; then echo "the app is still there after 6 s"; else echo "the app is gone"; fi
  if kill -0 "$shell" 2>/dev/null; then echo "the terminal lives on"; else echo "the terminal ended with it"; fi
fi

say "places"
# The shell has the real home of the account, so nothing of Orca may appear there either.
for base in "$home" "$HOME"; do
  for folder in "Library/Application Support/orca" "Library/Application Support/Orca" orca .orca; do
    [ ! -e "$base/$folder" ] || bad "a folder of Orca appeared: $folder"
  done
done
[ -d "$home/Library/Application Support/$inner" ] || bad "our own folder is missing"
# Names only, for the next part that closes every writer outside our folders.
(cd "$home" && find . -maxdepth 3 -not -path './work*' -not -path './Library/*/*' | sort | head -n 60)

say "the outside after it"
if outside; then bad "the block did not hold to the end"; else echo "still closed after $((SECONDS - closed)) s"; fi
stop_app
open_again
for _ in $(seq 10); do outside && break; sleep 2; done
outside && echo "open again"
exit "$fault"
