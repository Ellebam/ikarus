#!/bin/bash
# For the build scripts: one named step after the other.
# The full output stays in a file. The log only gets step names, times and, after a fault, the places in the files, or the message of the two programs for names and pictures.
logs=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/build-logs.XXXXXX")

places() {
  grep -oE '(config|src|native|mobile|node_modules)/[]A-Za-z0-9@._/+[-]+(:[0-9]+(:[0-9]+)?|\([0-9]+,[0-9]+\))|error TS[0-9]+|error\[E[0-9]+\]|\bE[A-Z]{4,}\b|exit(ed)?( with)?( code)? [0-9]+' "$1" | sort | uniq -c | sort -rn | head -n 15
}

step() {
  local name=$1 started=$SECONDS code=0
  shift
  "$@" >"$logs/$name.log" 2>&1 || code=$?
  echo "$name: exit $code after $((SECONDS - started)) s"
  if [ "$code" != 0 ]; then
    # These two are our own programs. Their message is short and says what a person has to decide.
    case "$name" in
      names | pictures) head -n 20 "$logs/$name.log" | cut -c1-280 | sed "s/^/$name: /" ;;
      *) places "$logs/$name.log" || true ;;
    esac
  fi
  return "$code"
}

# together <pid>...: waits for all of them and fails when one did.
together() {
  local failed=0 pid
  for pid in "$@"; do
    wait "$pid" || failed=1
  done
  [ "$failed" = 0 ]
}
