<p align="center"><img src="crates/weft-cli/src/brand/mark.svg" width="96" alt="Weft"></p>

<h1 align="center">Weft</h1>

<p align="center">A declarative UI language for Rust: written like QML, compiled to one small native program.</p>

<p align="center">
<a href="https://github.com/adxamjon97/weft/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/weft/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/weft/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/weft" alt="Release"></a>
<a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0%20OR%20Zlib-blue" alt="License"></a>
</p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a> · <a href="README.uz.md">Özbekça</a></p>

```weft
Window {
  title: "Counter"
  width: 320
  height: 200
  align: center

  property int count: 0
  signal reset()

  Column {
    align: center
    spacing: 12

    Text {
      text: "Value: {count}"
      font.size: 20
      color: count < 0 ? "#d33" : "#222"
    }
    Row {
      spacing: 8

      Button {
        text: "-"
        onClicked: count -= 1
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
}
```

```rust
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

![counter](docs/screenshots/counter.png)

## Features

- **Small and native.** `.weft` files become plain Rust at build time. No Qt, no browser, no interpreter in the program: a window
  with a button is 6.5 MB.
- **Hot reload.** `weft run` shows every save at once and keeps the state of the window.
- **Errors at build time,** with the line, the column and a hint.
- **Optional GPU:** WGSL shaders and your own 3D inside the interface.
- **Web pages** from the same files: `weft build --web --live`. Or the whole program with its Rust in the browser: `weft build --browser`.
- **Tools:** formatter, tests, pictures without a window, a VS Code extension, an MCP server for AI assistants.
- Keywords in English, Russian or Uzbek: one language, the same meaning.

## Install

Ready programs for Windows, macOS and Linux (x64 and ARM64) and the VS Code extension are on the
[releases page](https://github.com/adxamjon97/weft/releases). They are not signed yet, so Windows and macOS warn at the first start.

From source, with [Rust](https://rustup.rs) 1.92 or newer:

```sh
git clone https://github.com/adxamjon97/weft && cd weft
cargo install --path crates/weft-cli
```

On Nix: `nix run github:adxamjon97/weft`. In Docker: `docker build -f docker/Dockerfile -t weft .`

## Quick start

```sh
export WEFT_PATH="$PWD"         # until the packages are on crates.io
weft new hello && cd hello
weft run ui/app.weft            # live preview
cargo run                       # the program
```

More examples: [examples](examples), and ready components in [kit](kit).

## Documentation

| | |
|---|---|
| [Guide](docs/guide/en/index.md) | getting started, tutorial, language, tools, web, Rust. Also in [Russian](docs/guide/ru/index.md) and [Uzbek](docs/guide/uz/index.md) |
| [Architecture](docs/ARCHITECTURE.md) | how the compiler and the runtime are made (Russian) |
| [Roadmap](docs/guide/en/09-roadmap.md) | the next versions |
| [Changelog](CHANGELOG.md) | what changed (Russian) |

## Status

Young: the language still changes between versions. Checked on Linux; Windows and macOS are built and tested by CI and need
people who try them.

## Contributing

Work goes on in the open, in this repository. Start with [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities as
[SECURITY.md](SECURITY.md) says.

## License

[MIT](LICENSE-MIT), [Apache-2.0](LICENSE-APACHE) or [zlib](LICENSE-ZLIB), whichever you like: programs made with Weft are yours, free
to sell and to keep closed. The fonts inside (Inter, JetBrains Mono) are under the SIL Open Font License; `weft licenses` collects
every text that has to go with a finished program.
