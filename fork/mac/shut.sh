#!/bin/bash
# Runs a command without a way out of this computer: fork/mac/shut.sh <command> [words]
# Not with the switch for the whole computer, as the starts of the app do it, because GitHub drops a Mac that it cannot reach for about 100 seconds.
set -euo pipefail
[ $# -gt 0 ] || { echo "usage: fork/mac/shut.sh <command> [words]" >&2; exit 2; }
fence=$(cd "$(dirname "$0")" && pwd)/shut.sb
# A short name, because the path of a socket file has at most 103 letters.
own=$(mktemp -d /private/tmp/ikarus.XXXXXX)
trap 'rm -rf -- "${own:?}"' EXIT
export TMPDIR=$own/
# The Mac starts a service that it knows for whoever asks, and that one runs outside. No rule of the fence holds it, so the way to ask is taken from the command and from all that it starts.
closed() {
  /usr/bin/python3 -I -c 'import ctypes, os, sys
mac = ctypes.CDLL(None)
bootstrap = 4
if mac.task_set_special_port(ctypes.c_uint.in_dll(mac, "mach_task_self_"), bootstrap, 0):
    sys.exit("BROKEN the way to the services of the Mac stays open")
os.execv(sys.argv[1], sys.argv[1:])' /usr/bin/sandbox-exec -D own="$own" -f "$fence" -- "$@"
}
way() { "$@" /usr/bin/curl -sS -o /dev/null --max-time 10 "$address" 2>/dev/null; }
stop() { echo "BROKEN $1" >&2; exit 3; }
# Closed counts only when the same call goes through outside.
address=https://github.com
way env || stop "no way out before the fence, so the fence proves nothing"
for address in https://github.com https://1.1.1.1; do
  if way closed; then stop "the fence lets a call to $address out"; fi
done
if closed /bin/launchctl print system >/dev/null 2>&1; then stop "the fence lets a program ask the Mac to start another one"; fi
echo "the network is closed for the build" >&2
closed "$@"
