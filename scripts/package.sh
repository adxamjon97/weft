#!/usr/bin/env bash
# dist/<name>.tar.gz from the built program: scripts/package.sh <name> <program>
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
mkdir -p dist "$tmp/$1"
cp "$2" LICENSE-MIT LICENSE-APACHE LICENSE-ZLIB README.md "$tmp/$1/"
tar -C "$tmp" -czf "dist/$1.tar.gz" "$1"
ls -l dist
