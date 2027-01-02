#!/bin/bash
# Copies the release out of orca/, puts our changes in and writes down what the build is made of: fork/fetch.sh <new folder>
set -euo pipefail
fork=$(cd "$(dirname "$0")" && pwd)
tree=$1
node "$fork/source.mjs" out "$tree"
node "$fork/apply.mjs" "$tree"
node "$fork/source.mjs" values >"$tree/src/shared/ikarus/source.json"
