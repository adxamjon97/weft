<p align="center"><img src="crates/weft-cli/src/brand/mark.svg" width="96" alt="Weft"></p>

<h1 align="center">Weft</h1>

<p align="center">Rust uçun deklarativ interfeys tili: QML kabi yoziladi, bitta kiçik dasturga yiğiladi.</p>

<p align="center">
<a href="https://github.com/adxamjon97/weft/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/weft/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/weft/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/weft" alt="Release"></a>
<a href="#litsenziya"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0%20OR%20Zlib-blue" alt="License"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Özbekça</b></p>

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

## Örnatiş

Windows, macOS va Linux uçun tayyor dasturlar [relizlar sahifasida](https://github.com/adxamjon97/weft/releases). Ular hali
imzolanmagan, şuning uçun Windows va macOS birinçi oçilişda ogohlantiradi.

Manbadan yiğiş uçun [Rust](https://rustup.rs) 1.92 yoki yangiroği kerak:

```sh
git clone https://github.com/adxamjon97/weft && cd weft
cargo install --path crates/weft-cli
```

## Tez boşlaş

```sh
export WEFT_PATH="$PWD"         # paketlar crates.io'ga çiqqunça
weft new hello && cd hello
weft run ui/app.weft            # jonli köriş: har saqlaşda yangilanadi
cargo run                       # dasturning özi
```

## Hujjatlar

- [Qöllanma](docs/guide/uz/index.md): boşlaş, darslik, til, vositalar, veb, Rust
- [Misollar](examples), [tayyor komponentlar](kit), [özgarişlar](CHANGELOG.md), [hissa qöşiş](CONTRIBUTING.md)

## Litsenziya

[MIT](LICENSE-MIT), [Apache-2.0](LICENSE-APACHE) yoki [zlib](LICENSE-ZLIB), tanlaş sizdan. Weft'da yozilgan dasturlar sizniki: sotiş va
yopiq saqlaş mumkin.
