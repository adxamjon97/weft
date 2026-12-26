# Weft

A declarative UI language for Rust. The interface is written in `.weft` files, in the style of QML,
and compiled to plain Rust at build time: one small program, no interpreter in it, no Qt.

```weft
Window {
  title: "Counter"
  width: 320
  height: 200
  align: center

  property int count: 0
  signal reset()

  Column {
    spacing: 12

    Text {
      text: "Value: {count}"
      font.size: 20
    }
    Button {
      text: "+"
      primary: true
      onClicked: count += 1
    }
    Button {
      text: "0"
      onClicked: reset()
    }
  }
}
```

```rust,ignore
#[weft::app("ui/counter.weft")]
impl Counter {
    fn reset(&self) {
        self.set_count(0);
    }
}

fn main() {
    Counter::new().run();
}
```

## Start

```sh
cargo install weft-ui-cli       # the `weft` command
weft new hello && cd hello
weft run ui/app.weft            # live preview, reloads on every save
cargo run                       # the program
```

In a project of your own: `cargo add weft-ui`. The package is `weft-ui`, in code it is `weft`.

`weft` also checks, formats and tests `.weft` files, renders them to pictures (`weft render`) and
builds web pages (`weft build --web --live`). `weft --help` lists everything.

## Features of `weft-ui`

| Feature | | |
|---|---|---|
| `window` | default | window, input, clipboard |
| `dialogs` | default | `FileDialog`: the system's window for choosing a file |
| `svg` | default | `Svg`, `Icon`, and JPEG and WebP in `Image` |
| `svg-text` | | text inside SVG files, about 1 MB |
| `net` | | `Http` and `WebSocket`; without it they stay idle |
| `accessibility` | | screen readers see the elements of the window, through AccessKit: about 1.5 MB on Linux, 230 KB on Windows |
| `gpu` | | `Shader` (WGSL) and `Viewport3D`, through wgpu |

The other `weft-ui-*` packages are the parts Weft is made of; a program needs only `weft-ui`.
All of them have the same version.

On Linux, building needs nothing but Rust and a C linker.

## License

MIT, Apache-2.0 or zlib, whichever you like. The fonts inside (Inter, JetBrains Mono) are under the
SIL Open Font License; `weft licenses` collects every text that has to go with a finished program.
