#!/usr/bin/env bash
# The tests of Weft built for Windows and run under wine. Wine is not Windows, but it finds a lot.
# Needs: rustup target add x86_64-pc-windows-gnu; apt install mingw-w64 wine64
set -euo pipefail
cd "$(dirname "$0")/../.."
export WINEPREFIX="${WINEPREFIX:-$PWD/target/wine}" WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="
# The wine of Ubuntu 24.04 crashes without this folder.
[ -d "/run/user/$(id -u)" ] || echo "note: if wine says 'free(): invalid pointer', create /run/user/$(id -u)"
mkdir -p "$WINEPREFIX"
# insta cannot ask cargo for the folder from inside wine.
export INSTA_WORKSPACE_ROOT="Z:${PWD//\//\\}" INSTA_UPDATE=no
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine
cargo test --no-fail-fast --target x86_64-pc-windows-gnu \
  -p weft-ui-syntax -p weft-ui-compiler -p weft-ui-runtime -p weft-ui-interp -p weft-ui-cli "$@"
