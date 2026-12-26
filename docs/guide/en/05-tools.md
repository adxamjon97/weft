# Tools

## weft commands

| Command | What it does |
|---|---|
| `weft run app.weft` | a window with hot reload: reloads when any project file is saved, keeps state |
| `weft run app.weft --component Card` | only the `Card` component (with the data from `preview Card`) |
| `weft check app.weft` | check without running |
| `weft fmt <file or folder>` | bring to one style (2 spaces, one property per line); warns on lines over 120 chars (a hint, never a failure); `--check` only checks; `--lang en\|ru\|uz` rewrites the code in that language |
| `weft render app.weft -o app.png --scale 2` | draw to PNG without a window; `--size 800x600`, `--time <ms>` for a moment of an `enter` transition |
| `weft build --native app.weft` | compile to a small, stripped native binary (see [Targets](06-web.md)) |
| `weft build --native --debug app.weft` | fast preview binary: plain debug profile (no LTO), recompiles in a fraction of the time; uses the Cranelift backend when a nightly toolchain has it |
| `weft build --web app.weft -o app.html` | export the screen as a self-contained static HTML page |
| `weft build --web --live app.weft` | interactive page: handlers, bindings, `if`/`for` run in the browser (flex layout) |
| `weft build --browser <folder>` | the whole program with its Rust as a page, WebAssembly (see [Targets](06-web.md)) |
| `weft gen app.weft App` | show the generated Rust code |
| `weft docs [folder]` | build this site |
| `weft schema` | element descriptions as JSON (for editors) |
| `weft test [folder] [--update] [name]` | UI tests from `*.test.weft` files, no window |
| `weft new <name>` | scaffold a starter app (Cargo project + `ui/app.weft`) |
| `weft add [name ...] [--force] [--lang en\|ru\|uz]` | copy a ready Weft Kit component into `components/` (no name: the list) |
| `weft build --target <name> app.weft` | build for a platform (see Platforms below) |
| `weft serve app.weft [--port N]` | dev server: serves the live web build, reloads the browser on save |
| `weft targets` | list every build target and what it needs |
| `weft cross-init app.weft` | write a `Dockerfile.cross` + script for cross builds |
| `weft licenses [folder]` | collect the license texts to ship with a program (see below) |
| `weft mcp` | MCP server for AI assistants (see below) |

## Platforms

One app, every platform. `weft build --target <name> app.weft` turns a `.weft` file into a build for:

| Target | Artifact | Needs |
| --- | --- | --- |
| `desktop` | native executable (this machine) | nothing |
| `linux` | ELF executable | `cross` (Docker) or the rustup target |
| `windows` | `.exe` | `cross` or the rustup target + mingw |
| `macos` | `.app` | a Mac with Xcode (scaffolded otherwise) |
| `ios` | static lib + Xcode project | a Mac with Xcode (scaffolded otherwise) |
| `android` | `.so` per ABI → `.apk`/`.aab` | Android NDK + `cargo-ndk` + Gradle (project files only: the window does not start yet) |
| `web` | self-contained `.html` | nothing (same as `--web --live`) |
| `lib` | `cdylib` + `staticlib` + `weft.h` | nothing — **embed Weft in any C/C++/Swift/Kotlin app** |
| `all` | `desktop` and `lib`, which build on any machine | nothing |

Embedding (`--target lib`) produces a shared and a static library plus a C header; a host app links it and calls `weft_run()`. Cross targets use [`cross`](https://github.com/cross-rs/cross) (Docker) when installed; `weft cross-init` writes a `Dockerfile.cross` and `weft-cross.sh` that build Linux, Windows and Android in one reproducible image. Apple targets are scaffolded with a `APPLE.md` next step because they need a Mac with Xcode.

## Licenses of a finished program

Weft and nearly everything it uses may be put in a program you sell or keep closed. In return most of these licenses ask for one thing: that their text goes with the program. `weft licenses` collects the texts of all libraries that are really linked into it, and of the built-in fonts:

```sh
weft licenses                                   # the Cargo project in this folder
weft licenses app --target x86_64-pc-windows-msvc -o LICENSES.txt
```

Ship `LICENSES.txt` next to the program or show it in an "About" window. For a program made with `weft build --native ui/app.weft` the project is in `ui/.weft-build/app`. A library without a license text is named in a warning.

## Tests

Tests live in `*.test.weft` files and run without a window (CI included):

```weft-test
import { LoginForm } from "components/login.weft"

test "plus twice makes two" {
  mount "counter.weft"
  click "+"
  click "+"
  expect count == 2
  expect visible "Value: 2"
}

test "login shows an error" {
  mount LoginForm theme "material"
  click "Email"
  type "wrong"
  click "Sign in"
  expect visible "Email is not valid"
  snapshot "login-error"
}
```

| Command | What it does |
|---|---|
| `mount Name` / `mount "file.weft"` | open a component (with the data from `preview`) or a window; `theme "x"`, `size 400x300` |
| `click "text"` / `click id` | press: by `id` or by visible text (buttons, tabs, list items, `placeholder`) |
| `type "text"`, `key Enter` | type into the focused field; keys `Enter Tab Escape Backspace Delete Left Right Up Down Home End` |
| `scroll "text" 300` | scroll a list with the wheel |
| `set count = 5` | set a property (`prop` or `id.prop`) |
| `expect count == 2` | check a property: `== != < <= > >=` |
| `expect visible "text"`, `expect hidden "text"` | is the text on screen |
| `snapshot "name"` | compare the picture with `__snapshots__/name.png`; if it differs, `name.new.png` appears next to it; accept with `weft test --update` |

The output is like `cargo test`: `test plus twice makes two ... ok`, and for a failed test the file, line and reason. In VS Code every test has "▶ Run test" above it, and mistakes in commands are underlined at once. AI assistants run tests with the `test` tool of `weft mcp`.

## VS Code

The extension lives in `editors/vscode`. Install:

```sh
python3 scripts/package-vscode.py
code --install-extension target/weft-*.vsix
```

What it gives:

- highlighting of `.weft` and `.wgsl`, WGSL inside `"""..."""` included;
- errors as you type, in imported files too;
- completion: elements, project components, properties of the current element, `align`/`justify` values, functions;
- property types on hover;
- Ctrl+click on a path (`import "x.weft"`, `file("x.wgsl")`, `"data.json"`) opens the file; on a component name it jumps to the declaration;
- formatting on save (`weft fmt`), 2-space indent;
- "▶ Run" above `Window {` and "▶ Preview Card" above every `component` and `preview`.

The `weft` command must be on `PATH` (or set its path in `weft.path`).

## AI assistants (MCP)

`weft mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server. With it
Claude Code, Cursor and other assistants write Weft by themselves: they check the code,
look at the result as a picture and press buttons.

Connect it to Claude Code:

```sh
claude mcp add weft -- weft mcp
```

Server tools:

| Tool | What it does |
|---|---|
| `check` | errors with file, line, column and a "did you mean" hint |
| `test` | run `*.test.weft`: what passed, what failed and why |
| `render` | a PNG of the window or of one component, in any theme |
| `interact` | press a button (by `id` or text), type text, a key, set a property → a screenshot and property values |
| `kit` | ready Weft Kit components: the list, properties and code |
| `fmt` | bring code to the style; `lang` rewrites it in English, Russian or Uzbek |
| `schema` | every element, property, type, signal, theme and the word tables of the languages |
| `components` | the project's components and their files |
| `docs` | this documentation in Markdown |

An `interact` example: `{"path": "counter.weft", "actions": [{"click": "+"}], "read": ["count"]}`
returns a screenshot and `{"count": "1"}`.

For models without MCP the docs site has `llms.txt` (the contents) and
`llms-full.txt` (all the docs in one file).
