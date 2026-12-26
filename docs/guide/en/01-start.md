# Getting started

## Install

You need [Rust](https://rustup.rs) 1.92 or newer. In the Weft folder:

```sh
cargo install --path crates/weft-cli
```

After the first release the folder is not needed: `cargo install weft-ui-cli`. (The names `weft` and `weft-cli` on crates.io belong to other projects.)

This gives you the `weft` command. The VS Code extension: [Tools](05-tools.md#vs-code).

**Docker** — one small image (≈7 MB, a static binary on `scratch`, no window or GPU): `check`, `fmt`, `test`, `render`, `docs`, `mcp`.

```sh
docker build -f docker/Dockerfile -t weft .
docker run --rm -v "$PWD:/app" weft test
docker run --rm -i -v "$PWD:/app" weft mcp        # MCP server for AI agents
```

`docker/Dockerfile.dev` is the same `weft` plus Rust, to build apps inside the container.

**NixOS / Nix** — `flake.nix` in the root:

```sh
nix run .                     # weft with a window (Wayland, X11, Vulkan wired in)
nix build .#headless          # no window, for servers and CI
nix develop                   # Rust, rust-analyzer, Node and the window libraries
```

Without a window (`cargo install --path crates/weft-cli --no-default-features`) every command works except `weft run`.

## Your first program

Create `hello.weft`:

```weft
Window {
  title: "Hello"
  width: 360
  height: 200
  align: center

  property string name: "World"

  Column {
    spacing: 8

    TextInput {
      text <=> name
      placeholder: "Your name"
    }
    Text {
      text: "Hello, {name}!"
      font.size: 20
    }
  }
}
```

Start the live preview:

```sh
weft run hello.weft
```

The window opens at once. Change the file and save: the window updates within milliseconds and the typed text stays. If the file has an error, the window shows it with the line number.

## A Rust program

`weft new hello` makes a ready project: `Cargo.toml`, `src/main.rs` and `ui/app.weft`. Until the first release, say where the Weft folder is, and the project takes Weft from there:

```sh
WEFT_PATH=/path/to/weft weft new hello
cd hello
cargo run
```

In a project of your own:

```rust
// Cargo.toml: weft-ui = { path = ".../weft/crates/weft" }
weft::include_weft!("ui/hello.weft");   // -> struct Hello

fn main() {
    let ui = Hello::new();
    ui.set_name("Weft");
    ui.run();
}
```

For Windows, put `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` at the top of `main.rs`, or a console window opens beside yours. `weft new` and `weft build` do it themselves.

`cargo build --release` checks `.weft` as strictly as Rust code: an error in the interface stops the build and is shown with file, line and column.

## Code style

- Indent with **2 spaces**, never tabs.
- One property per line; no `;` at the end of a line.
- Names are whole words: `user`, not `u`; `Users.items`, not `c.items`. Code is written in English, Russian or Uzbek, see [Language](03-language.md).
- `import` paths are written in full, with the extension: `import { Header } from "widgets/header.weft"`.
- `weft fmt` brings files to this style; VS Code does it on save.
