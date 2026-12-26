# Weft

## What it is

**Weft** is a declarative UI language. In `.weft` files, which look like QML, you describe *what* should be on screen: elements, properties, bindings, components. Weft tracks data changes itself and redraws only what depends on them.

At build time `.weft` turns into plain Rust code, and you get one small, fast executable: no Qt, no browser, no interpreter inside. While you develop, the same file opens with `weft run`: the window updates on every save and typed data is kept.

The name comes from *weft* (Russian «уток», Uzbek «arqoq»), the cross thread of a fabric: it passes through the lengthwise threads and binds them into one cloth. In the same way the language binds components, data and logic into one interface.

```weft
Window {
  title: "Counter"
  width: 320
  height: 200
  align: center

  property int count: 0

  Column {
    align: center
    spacing: 12

    Text {
      text: "Value: {count}"
      font.size: 20
    }
    Button {
      text: "+1"
      primary: true
      onClicked: count += 1
    }
  }
}
```

## Technologies

Weft takes the best ideas of other systems and proven Rust libraries:

| Part | What is used | Where the idea comes from |
|---|---|---|
| Syntax | its own `.weft` language: elements, `property`, `signal`, bindings, `<=>` | QML |
| Reactivity | fine-grained signals: only what depends on a change is recomputed | SolidJS, Slint |
| Layout | Flexbox and Grid through **taffy**, plain words `Row`, `Column`, `align`, `grow` | CSS, SwiftUI |
| Text | **cosmic-text**: shaping, wrapping, Cyrillic; the Inter font is built in, other scripts and emoji come from the system's fonts | — |
| Drawing | **tiny-skia** on the CPU (works everywhere) | — |
| GPU (optional) | **wgpu**: WGSL shaders and custom 3D inside the interface | Godot, Bevy |
| Window and input | **winit** + softbuffer: Windows, Linux (X11/Wayland), macOS | — |
| Build | `.weft` compiler → Rust (`include_weft!`), one binary | Svelte, Slint |
| Development | an interpreter of the same code, hot reload that keeps state | Flutter |
| Project layout | a folder per component, `components/` is picked up by itself, logic kept apart | Flutter + GetX |
| Editor | VS Code: highlighting, errors as you type, completion, ▶ Preview | Slint, Flutter |

## Comparison

Sizes are for a "window with a button" program, Linux x86_64, release.

| | Weft | Qt / QML | Slint | egui | Flutter | Electron |
|---|---|---|---|---|---|---|
| UI language | `.weft` (like QML) | QML | `.slint` | Rust code | Dart code | HTML/CSS/JS |
| Program size | **6.5 MB** (9.2 MB with GPU) | 30+ MB of libraries | small | 11.9 MB | ~20 MB and more | 100+ MB |
| Needed next to it | nothing | Qt libraries | nothing | nothing | Flutter engine | Chromium inside |
| Hot reload | yes, keeps state | partly | preview | no | yes | yes |
| Shaders and 3D in the UI | yes (wgpu) | yes | limited | with your own code | limited | WebGL |
| Errors at build time | yes, like cargo | at run time | yes | yes (Rust) | yes | at run time |
| License | MIT / Apache-2.0 / zlib, your choice, free | LGPL / commercial | GPL / paid / free with attribution | MIT / Apache | BSD | MIT |

The next versions are in the [Roadmap](09-roadmap.md).

## Where Weft runs

| Target | Status |
|---|---|
| Linux (X11 + Wayland), Windows | ✅ native window |
| macOS | ⚙️ builds, not yet tested on our machine |
| Server / CLI, no window | ✅ headless, Docker (~7 MB) |
| Browser (web) | ✅ a picture of the screen or a working page, one HTML file ([Targets](06-web.md)) |
| Android / iOS | ❌ not yet |
| Microcontroller / embedded screen | ❌ not yet |

From one IR the same code runs two ways: an **interpreter** while you develop (`weft run` — instant, hot reload, keeps state) and a **compiled** small binary for release.

## Stats and architecture

| | |
|---|---|
| Crates | 9 (`weft-schema` … `weft-cli`) |
| Rust code | ~34,000 lines, tests included |
| Tests | about 270 + `.test.weft` |
| Elements | 36 · Kit components 18 · themes 4×2 |
| Words (en / ru / uz) | 179 |
| Release binary | 6.5 MB (counter) |

The system diagram (crates and how they fit together): [architecture.html](../../architecture.html).

## Examples

The files are in the `examples` folder; any of them starts with `weft run examples/counter.weft`.

<!-- examples -->

This guide is also a site: `weft docs` in the Weft folder writes it to `site/`. Only there are the pages made from the program itself: Elements (every property with its type and default), Components, Themes and the word table.

Next: [Getting started](01-start.md) → [Step by step](02-tutorial.md) → [Language](03-language.md) → [Multi-file projects](04-project.md) → [Weft Studio](07-studio.md).
