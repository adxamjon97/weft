# Targets

One `.weft` UI, three ways to ship it: a native binary, a static web page, or an
interactive web page. The same file drives all of them.

| Target | Command | Output |
|---|---|---|
| Native app | `weft build --native app.weft` | a small, stripped executable |
| Static web | `weft build --web app.weft` | one self-contained HTML file (a snapshot) |
| Live web | `weft build --web --live app.weft` | one HTML file that runs in the browser |

## Native

`weft build --native app.weft` compiles the UI to a single native binary with the
real renderer and window. The release profile is size-optimized out of the box:
`opt-level = "z"` (3 for layout and painting), link-time optimization, `panic = "abort"`, and the binary is
stripped.

```sh
weft build --native app.weft
# wrote app (5.2 MB, native release)
```

Options:

| Flag | What it does |
|---|---|
| `-o <name>` | name of the output binary (default: the file's stem) |
| `--no-svg` | drop the SVG backend — about 1 MB smaller if you use no SVG or icons |
| `--features a,b` | set the feature list yourself (e.g. `window`, `dialogs`, `svg`, `gpu`, `net`, `svg-text`); without the flag `gpu` and `net` are added when the program needs them |
| `--no-build` | just write the cargo project under `.weft-build/`, don't compile |

```sh
weft build --native app.weft --no-svg -o myapp
# wrote myapp (4.4 MB, native release)
```

Under the hood this copies the file and everything it imports into a tiny cargo
crate (under `.weft-build/`, next to the source) whose `main.rs` is one line — `App::new().run()` — and runs
`cargo build --release`. It needs Rust installed. Before the `weft-ui` crate is
published, set `WEFT_PATH` to the local checkout so the crate is found:

```sh
WEFT_PATH=/path/to/weft weft build --native app.weft
```

For a project you keep (your own `main.rs`, custom logic), use
`weft new` instead and build it with plain `cargo build --release` — `--native`
is for turning `.weft` files into a binary in one step. `--no-build`
gives you that project to take further by hand.

## Static web

`weft build --web app.weft` lays the screen out exactly as the native renderer
does and writes it as one HTML file with everything inline — no server, no
assets, no JavaScript. It is a pixel-faithful snapshot: good for a preview, a
screenshot in a page, an email, or a thumbnail. It does not react to clicks.

```sh
weft build --web app.weft -o app.html
weft build --web app.weft --size 800x600   # override the window size
```

## Live web

`weft build --web --live app.weft` compiles the UI to HTML, CSS and JavaScript
that the browser lays out and re-renders. Handlers, two-way bindings, `if` and
`for`, custom components and their derived properties all run in the page. The
layout is flexbox, so it reflows with the window.

```sh
weft build --web --live app.weft -o app.html
```

The page changes only the elements that differ, so the focus, the caret and
running transitions stay in place. The keyboard works as in the native build:
`Tab` goes over the controls and everything with `onClicked`, `Enter` and
`Space` press, an open `Dialog` keeps the focus and gives it back, and
`Escape`, function keys and `Ctrl` keys reach `Window.onShortcut(key)`. The
browser keeps a key of its own, such as `Ctrl+R`, unless the handler names it
(`key == "Ctrl+R"`); a few, such as `Ctrl+T` and `Ctrl+W`, it never gives away.

What an element says of itself works in bindings and handlers as in the native
build, for each row of a `for` on its own: `hovered`, `focused`, `pressed`,
`width` and `height` after layout, `scrollY`, the text or the choice of a
control. The page follows only what the program reads. A size that depends on
itself (`width: width + 1`) stops after a few rounds with a warning in the
console. The look comes from `Window.theme`; it has to be a constant here.

Every row of a `for` has a state of its own: what a handler or a `<=>` changes
inside a row stays in that row. As in the native build it belongs to the place in
the list, not to the item, and goes when the list becomes shorter. A `ListView`
with `rowHeight` writes only the rows in view, under the same conditions as the
[native one](03-language.md); in other lists only the rows that have changed are
redrawn.

`on...Changed` handlers run after the event that made the change, not in the
middle of it. A `CodeEditor` has the line numbers, breakpoints, marks, `Tab`, `Enter`
and `Ctrl+/` of the native one; the colours of the code are left to the native
build. `ComboBox.open` needs a browser that knows the CSS selector `:open`.

The page is tested in Chrome, Firefox and WebKitGTK, the engine of Safari on
Linux; Safari itself has not been tried.

Everything is inline in the one file, so you can open it directly or drop it on
any static host. Elements that need the native backend (`Viewport3D` / `gpu`,
and shaders) are not part of the web target.

## Which one

- Shipping an app to run on a machine → **native** (`--native`, or `weft new` +
  `cargo build --release` for a real project).
- A faithful picture of the screen, no interaction → **static web**.
- An interactive UI on the web, no install → **live web**.

Next: [Weft Studio](07-studio.md) → [Rust interop](08-rust.md).
