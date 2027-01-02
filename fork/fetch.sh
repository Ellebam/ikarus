#!/bin/bash
# Fetches the release of Orca that fork/brand.json names, compares its commit and puts our changes in: fork/fetch.sh <new folder>
set -euo pipefail
fork=$(cd "$(dirname "$0")" && pwd)
tree=$1
read -r url tag commit < <(node -p 'const b=JSON.parse(require("fs").readFileSync(process.argv[1])).base; [b.repository,b.tag,b.commit].join(" ")' "$fork/brand.json")
git init -q "$tree"
git -C "$tree" fetch -q --depth 1 "$url" "refs/tags/$tag"
test "$(git -C "$tree" rev-parse 'FETCH_HEAD^{commit}')" = "$commit" || { echo "$tag is not $commit any more"; exit 1; }
git -C "$tree" checkout -q --detach FETCH_HEAD
echo "$tag is $commit"
node "$fork/apply.mjs" "$tree"
