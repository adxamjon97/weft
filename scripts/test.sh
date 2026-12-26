#!/usr/bin/env bash
# All checks in one command: format, lint, tests (CPU and GPU feature sets).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy --workspace --all-targets --features weft-ui-runtime/gpu,weft-ui-runtime/accessibility -- -D warnings
cargo test --workspace
cargo test -p weft-ui-runtime --features accessibility --lib reader
# Licenses of the dependencies (deny.toml). CI also looks for known vulnerabilities.
if command -v cargo-deny > /dev/null; then
  cargo deny check licenses bans sources
else
  echo "skipped: cargo-deny is not installed (cargo install cargo-deny)"
fi
cargo build -p weft-ui-runtime --no-default-features
cargo build -p weft-ui-cli --no-default-features
cargo run -q -p weft-ui-cli -- fmt examples --check
cargo run -q -p weft-ui-cli -- fmt kit --check
cargo run -q -p weft-ui-cli -- test examples/tests > /dev/null
cargo run -q -p weft-ui-cli -- test examples/tips > /dev/null
cargo run -q -p weft-ui-cli -- docs target/site > /dev/null
# Web target: static export and interactive (--live) build must produce the expected output.
cargo run -q -p weft-ui-cli -- build --web examples/counter.weft -o target/web-counter.html > /dev/null
grep -q 'weft-root' target/web-counter.html
cargo run -q -p weft-ui-cli -- build --web --live examples/counter.weft -o target/live-counter.html > /dev/null
grep -q 'function h0' target/live-counter.html
cargo run -q -p weft-ui-cli -- build --web --live examples/gallery/main.weft -o target/live-gallery.html > /dev/null
grep -q 'w-tab' target/live-gallery.html
grep -q 'w-prog' target/live-gallery.html          # ProgressBar renders in --live
grep -q 'overflow:auto' target/live-gallery.html    # ListView / ScrollView scroll
cargo run -q -p weft-ui-cli -- build --web --live scripts/live/page.weft -o target/live-page.html > /dev/null
# Native target: the generated cargo project must be well-formed (compile checked by examples/apps).
rm -rf target/native-smoke && mkdir -p target/native-smoke
cp examples/counter.weft target/native-smoke/counter.weft
WEFT_PATH="$PWD" cargo run -q -p weft-ui-cli -- build --native target/native-smoke/counter.weft --no-svg --no-build > /dev/null
grep -q 'include_weft!("ui/counter.weft"' target/native-smoke/.weft-build/counter/src/main.rs
grep -q 'panic = "abort"' target/native-smoke/.weft-build/counter/Cargo.toml
if command -v node > /dev/null; then
  node --check editors/vscode/extension.js
  # The generated interactive pages must be syntactically valid JavaScript.
  for f in target/live-counter.html target/live-gallery.html target/live-page.html; do
    node -e "const h=require('fs').readFileSync('$f','utf8');const m=h.match(/<script>([\s\S]*?)<\/script>/);new Function(m[1]);"
  done
  # Keys, focus and transitions of a live page in a real browser.
  if chrome=$(command -v google-chrome || command -v chromium); then
    node scripts/live/test.mjs target/live-page.html "$chrome"
  else
    echo "skipped: no Chrome for scripts/live/test.mjs"
  fi
  # The same runtime as a page: a program built for WebAssembly.
  if [ -n "$chrome" ] && rustup target list --installed 2> /dev/null | grep -q wasm32-unknown-unknown; then
    # Away from here, or cargo takes the project for a part of this workspace.
    away=$(mktemp -d)
    cp -r scripts/live/window/. "$away"
    sed -i.bak "s|WEFT|$PWD|" "$away/Cargo.toml"
    WEFT_PATH="$PWD" CARGO_TARGET_DIR="$PWD/target/browser-build" \
      cargo run -q -p weft-ui-cli --target-dir target -- build --browser "$away" -o target/browser > /dev/null
    rm -rf "$away"
    node scripts/live/window.mjs target/browser "$chrome"
  else
    echo "skipped: scripts/live/window.mjs needs Chrome and rustup target add wasm32-unknown-unknown"
  fi
fi
echo "all checks passed"
