#!/usr/bin/env bash
# Builds gaussiancraft-<version>-linux-x64.tar.gz, the name the craft launcher looks for.
# Run on Linux (or WSL) in a clean checkout. The program needs at least the glibc of the
# machine it is built on, so build on the oldest system you want to support.
# Usage: scripts/package-linux.sh [output folder, default dist]
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-dist}"
version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)"
[ -n "$version" ] || { echo "workspace version not found" >&2; exit 1; }

cargo build --release --workspace
bin="${CARGO_TARGET_DIR:-target}/release"
for p in gaussiancraft gaussiancraft-cli; do
  said="$("$bin/$p" --version | awk '{print $NF}')"
  [ "$said" = "$version" ] || { echo "$p says $said, the workspace is $version" >&2; exit 1; }
done
"$bin/gaussiancraft" --smoke

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
install -m 755 "$bin/gaussiancraft" "$bin/gaussiancraft-cli" "$stage/"
install -m 644 README.md HELP.md CHANGELOG.md LICENSE* NOTICE ATTRIBUTION.md assets/icon.png "$stage/"
mkdir -p "$out"
name="gaussiancraft-$version-linux-x64.tar.gz"
tar -C "$stage" --owner=0 --group=0 -czf "$out/$name" .
(cd "$out" && sha256sum "$name")
