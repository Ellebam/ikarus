#!/bin/bash
# Runs one step of the build: step.sh <name> <command...>. It prints the time, and the end of the output only after a fault.
name=$1 log=/tmp/$1.log
shift
"$@" >"$log" 2>&1
code=$?
echo "$name: exit $code after $SECONDS s"
[ "$code" = 0 ] || tail -n 40 "$log"
exit "$code"
