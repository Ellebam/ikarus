#!/bin/bash
# Build the programs for the attack list and pack them with the script into one file. Needs no root.
# Call: keyward-package.sh FILE.tar
set -euo pipefail

file=$1
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
mkdir "$work/keeper" "$work/other"
export CARGO_PROFILE_DEV_DEBUG=0
target=${CARGO_TARGET_DIR:-$root/target}
cd "$root"

cargo build --locked -p keyward -p keyward-ssh -p keyward-web
cargo build --locked -p keyward --examples
cp "$target"/debug/{keyward,keyward-ssh,keyward-web} "$work/keeper"
for name in echo echonet; do cp "$target/debug/examples/echo" "$work/keeper/keyward-$name"; done

# The same source with the next number, so that an update has something newer to install.
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' crates/keyward/Cargo.toml)
next=${version%.*}.$((${version##*.} + 1))
mkdir "$work/next"
git ls-files -z --cached --others --exclude-standard Cargo.toml Cargo.lock rust-toolchain.toml crates xtask |
    xargs -0 tar -cf - | tar -xf - -C "$work/next"
sed -i '' "s/^version = \"$version\"$/version = \"$next\"/" "$work/next/crates/keyward/Cargo.toml"
(cd "$work/next" && CARGO_TARGET_DIR="$target/keyward-next" cargo build --offline -p keyward)

# A program that starts and ends at once stands for a version that does not work.
broken=${next%.*}.$((${next##*.} + 1))
"$target/debug/examples/sign" "$work/keeper" \
    "$next=$target/keyward-next/debug/keyward" "0.0.1=$target/debug/keyward" "$broken=/usr/bin/true"
"$target/debug/examples/sign" "$work/other" "$next=$target/keyward-next/debug/keyward"
mv "$work/keeper/$next.package" "$work/keeper/newer.package"
mv "$work/keeper/0.0.1.package" "$work/keeper/older.package"
mv "$work/keeper/$broken.package" "$work/keeper/broken.package"
mv "$work/other/$next.package" "$work/keeper/stranger.package"
cp .github/scripts/keyward-attack.sh crates/keyward-web/tests/tickets.py "$work/keeper"
echo "$version $next" >"$work/keeper/versions"
tar -cf "$file" -C "$work" keeper
shasum -a 256 "$file"
