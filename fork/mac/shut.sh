#!/bin/bash
# Runs a command without a way out of this computer: fork/mac/shut.sh <command> [words]
# Not with the switch for the whole computer, as the starts of the app do it, because GitHub drops a Mac that it cannot reach for about 100 seconds.
set -euo pipefail
fence=$(cd "$(dirname "$0")" && pwd)/shut.sb
# A short name, because the path of a socket file has at most 103 letters.
own=$(mktemp -d /private/tmp/ikarus.XXXXXX)
trap 'rm -rf -- "${own:?}"' EXIT
export TMPDIR=$own/
way() { /usr/bin/curl -sS -o /dev/null --max-time 10 "$1" 2>/dev/null; }
# Closed counts only when the same call goes through outside.
way https://github.com || { echo "BROKEN no way out before the fence, so the fence proves nothing"; exit 3; }
for address in https://github.com https://1.1.1.1; do
  if /usr/bin/sandbox-exec -D own="$own" -f "$fence" /usr/bin/curl -sS -o /dev/null --max-time 10 "$address" 2>/dev/null; then echo "BROKEN the fence lets a call to $address out"; exit 3; fi
done
echo "the network is closed for the build"
/usr/bin/sandbox-exec -D own="$own" -f "$fence" "$@"
