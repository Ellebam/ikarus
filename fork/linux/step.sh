#!/bin/bash
# Runs one step of the build: step.sh <name> <command...>
# The full output stays in a file. The log only gets names, times and, after a fault, the places in the files, no text of Orca's files.
name=$1 log=/tmp/$1.log
shift
"$@" >"$log" 2>&1
code=$?
echo "$name: exit $code after $SECONDS s"
[ "$code" = 0 ] || grep -oE '(config|src|native|mobile|node_modules)/[A-Za-z0-9@._/+-]+:[0-9]+(:[0-9]+)?|error TS[0-9]+|error\[E[0-9]+\]|\bE[A-Z]{4,}\b|exit(ed)?( with)?( code)? [0-9]+' "$log" | sort | uniq -c | sort -rn | head -n 15
exit "$code"
