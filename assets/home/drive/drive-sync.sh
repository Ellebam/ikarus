#!/bin/bash
# Two-way sync of one local folder with its Drive folder through rclone bisync, on a machine
# Google ships no Drive client for. See docs/drive-access.md, Sync on Linux.
set -uo pipefail
REMOTE="${DRIVE_SYNC_REMOTE:-drive:}"
STATE="${DRIVE_SYNC_STATE:-$HOME/.local/state/slopmeister/drive-sync}"
# 1.74.2 carries the last fix to the conflict flags. Older releases accept the flags and can
# rename the newer version away too.
MIN_RCLONE=1.74.2
# Percent of one side's files. A run that would delete more refuses and changes nothing.
MAX_DELETE=2

usage() {
  echo "usage: slopmeister-drive-sync <vault|documents> [--resync|--force]" >&2
  exit 2
}

[ $# -ge 1 ] && [ $# -le 2 ] || usage
case "$1" in
  vault) folder="${SLOPMEISTER_VAULT:-$HOME/.slopmeister/vault}"; remote="${REMOTE}obsidian" ;;
  documents) folder="${DRIVE_SYNC_DOCUMENTS:-$HOME/My Drive}"; remote="$REMOTE" ;;
  *) usage ;;
esac

version=$(rclone version 2>/dev/null | sed -n '1s/^rclone v//p')
oldest=$(printf '%s\n' "$MIN_RCLONE" "$version" | sort -V | head -1)
if [ -z "$version" ] || [ "$oldest" != "$MIN_RCLONE" ]; then
  echo "refused: rclone $MIN_RCLONE or newer is required, found ${version:-none}" >&2
  exit 2
fi

# The vault run has no --recover. It would go on from older listings after a critical error, and a
# note that was restored meanwhile would be overwritten without a copy. So that run stops there. It
# only puts its own listings back when an orderly stop left wrong ones.
# The documents run has it, because its repair below keeps a private copy first.
# --resilient lets the run after a failed listing proceed, the failed run still exits nonzero.
args=(bisync "$folder" "$remote" --workdir "$STATE" --max-delete "$MAX_DELETE"
  --conflict-resolve newer --conflict-loser num
  --conflict-suffix "sync-conflict-linux,sync-conflict-drive" --suffix-keep-extension
  --create-empty-src-dirs --drive-skip-gdocs --drive-skip-shortcuts --resilient --max-lock 2m)
# The vault has its own run and its own deletion guard. The rest is unfinished, either a running
# backup or a file that a cut-off run of this sync left half copied.
half=.sync-unfinished
filters=(--filter "- /obsidian/**" --filter "- *$half"
  --filter "- /Backups/.backup-*/**" --filter "- /Backups/**/.backup-*/**"
  --filter "- /Backups/.*.tmp" --filter "- /Backups/**/.*.tmp"
  --filter "- /Backups/.*.part" --filter "- /Backups/**/.*.part"
  --filter "- /Backups/.vault-head-*.*"
  --filter "- /Backups/.tmp??????" --filter "- /Backups/.tmp??????/**"
  --filter "- /Backups/**/.tmp??????" --filter "- /Backups/**/.tmp??????/**")
[ "$1" = documents ] && args+=(--recover --partial-suffix "$half" "${filters[@]}")
case "${2:-}" in
  "") ;;
  --force) args+=(--force) ;;
  --resync)
    # A resync over differing files lets the local one overwrite Drive's and keeps no copy.
    if [ -n "$(ls -A "$folder" 2>/dev/null)" ]; then
      echo "refused: --resync only fills an empty folder, move $folder aside first" >&2
      exit 2
    fi
    mkdir -p "$folder"
    # A first sync takes long. A file that changes on Drive meanwhile must win over the
    # older copy fetched here, which rclone's default would upload over it.
    args+=(--resync --resync-mode newer)
    ;;
  *) usage ;;
esac

# The listings name every private file, so the state folder is the owner's alone.
mkdir -p "$STATE" && chmod 700 "$STATE" || exit 1

pair() { [ -f "$base.path1.$1" ] && [ -f "$base.path2.$1" ]; }

# Copies both listings under another ending. Each file is whole at any time.
listings() {
  local side
  for side in path1 path2; do
    cp -p "$base.$side.$1" "$base.$side.$2.new" && mv -f "$base.$side.$2.new" "$base.$side.$2" || return 1
  done
}

# Prepares the run after one that was cut off or failed. The mark names the folder of the private
# copies and stays until a run succeeds, so a repair that is cut off starts again.
repair() {
  local stamp lists="$base.repair" code=0
  stamp=$(date -u +%Y%m%dT%H%M%SZ)-$$
  saved=$(cat "$base.recovering" 2>/dev/null)
  if [ -z "$saved" ]; then
    saved="$STATE/recovery-backup/$stamp"
    printf '%s\n' "$saved" >"$base.recovering" || return 1
  fi
  echo "repair: the last run did not end well, private copies go to $saved" >&2
  # bisync itself keeps what it replaces here. Drive offers no place outside the synced folder, so
  # first fetch all that the run could replace or delete there.
  rm -rf "${lists:?}" && mkdir "$lists" || return 1
  rclone check "$folder" "$remote" "${filters[@]}" --drive-skip-gdocs --drive-skip-shortcuts \
    --differ "$lists/differ" --missing-on-src "$lists/only" --error "$lists/error" \
    --log-level NOTICE >/dev/null 2>"$lists/log" || code=$?
  # Each difference counts as one error. A folder that cannot be read is in no list, only in the
  # sum. A comparison that broke off early has no sum at all.
  count() { sed -n "s/.*: \([0-9]*\) $1\$/\1/p" "$lists/log" | head -1; }
  if [ "$code" -ne 0 ] && { [ "$code" -ne 1 ] || [ -s "$lists/error" ] \
    || [ -z "$(count 'differences found')" ] \
    || [ "$(count 'differences found')" != "$(count 'errors while checking')" ]; }; then
    cat "$lists/log" >&2
    echo "refused: both sides could not be compared, so nothing was changed" >&2
    return 1
  fi
  cat "$lists/differ" "$lists/only" >"$lists/names" || return 1
  if [ -s "$lists/names" ]; then
    rclone copy "$remote" "$saved/drive" --files-from-raw "$lists/names" \
      --backup-dir "$saved/drive-$stamp" || return 1
  fi
  rm -rf "${lists:?}"
  # A cut tears the listings of rclone, and even an orderly stop can leave wrong ones. Go on from
  # those that were kept before that run. Only the first run of this version can lack them.
  if pair lst-start; then
    listings lst-start lst-old && rm -f "$base.path1.lst" "$base.path2.lst" || return 1
  fi
  rm -f "$base.lck"
  args+=(--backup-dir1 "$saved/local-$stamp")
}

# The name that rclone gives the listings of this pair. Both runs share the state folder.
name() { printf '%s' "$1" | LC_ALL=C sed -E 's|^[/\\]+||; s|[/\\]+$||; s|[[:space:]\\/:?*]|_|g'; }
if ! here=$(cd "$folder" 2>/dev/null && pwd); then
  echo "refused: $folder is missing" >&2
  exit 2
fi
base="$STATE/$(name "$here")..$(name "$remote")"
if [ "$1" = documents ]; then
  here=$(cd -P "$folder" && pwd) && there=$(cd -P "$STATE" && pwd) || exit 1
  case "$here/" in "/" | "$there/"*) here= ;; esac
  case "$there/" in "$here/"*) here= ;; esac
  if [ -z "$here" ]; then
    echo "refused: $folder overlaps $STATE" >&2
    exit 2
  fi
fi
# rclone inherits this lock, so whoever gets it knows that no earlier run is alive. A run of an
# older version has only the lock of rclone, which renews it each minute.
exec 9>"$base.running" || exit 1
if ! flock -n 9 || { [ ! -e "$base.recovering" ] && [ -n "$(find "$base.lck" -mmin -3 2>/dev/null)" ]; }; then
  echo "refused: another sync of these folders is running" >&2
  exit 1
fi
saved=
if [ "${2:-}" = --resync ]; then
  # After a first sync that is cut off, older listings would make its missing files deleted ones.
  for side in path1 path2; do rm -f "$base.$side.lst" "$base.$side".lst-{old,start}; done
  rm -f "$base.recovering" "$base.lck"
elif [ ! -e "$base.lck" ] && pair lst && { [ "$1" = vault ] || [ ! -e "$base.recovering" ]; }; then
  # The mark says that the last run was stopped, so its listings can be wrong. The vault run puts
  # the kept ones back.
  if [ -e "$base.recovering" ] && pair lst-start; then listings lst-start lst || exit 1; fi
  listings lst lst-start && : >"$base.recovering" || exit 1
elif [ "$1" = documents ] && { pair lst-start || pair lst-old || pair lst; }; then
  repair || exit 1
fi
# In all other cases rclone itself refuses and names the way out.

# A service stop signals the whole group. Let rclone end in order and wait for it. Its exit code
# does not always tell of the signal, so this script notes it too.
stopped=
trap 'stopped=1' TERM INT HUP
# A run that failed by itself left right listings or none. A stopped one keeps the mark, and so does
# one that met the lock of a killed run.
ended() {
  [ "$1" -lt 128 ] || stopped=1
  if [ -z "$stopped" ] && [ ! -e "$base.lck" ] && { [ "$1" -eq 0 ] || [ -z "$saved" ]; }; then
    [ -z "$saved" ] || find "$here" -type f -name "*.????????$half" -delete
    rm -f "$base.recovering"
  fi
}
if [ "$1" = documents ]; then
  (exec rclone "${args[@]}")
  code=$?
  ended "$code"
  exit "$code"
fi

# rclone logs skipped duplicates on stderr but can still return success.
log=$(mktemp "$STATE/output.XXXXXX") || exit 1
trap 'rm -f "$log"' EXIT
# Only rclone receives the signal of a stop, so its log stays open.
{
  (exec rclone "${args[@]}") 2>&1 1>&3 | (trap '' TERM INT HUP; exec tee "$log") >&2
  status=("${PIPESTATUS[@]}")
} 3>&1
ended "${status[0]}"
[ "${status[0]}" -eq 0 ] || exit "${status[0]}"
[ "${status[1]}" -eq 0 ] || exit "${status[1]}"
if grep -Eq 'Duplicate (object|directory) found in (source|destination) - ignoring' "$log"; then
  exit 1
fi
exit 0
