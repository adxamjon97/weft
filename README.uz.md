<p align="center"><img src="assets/icon-128.png" width="96" alt="Weft"></p>

<h1 align="center">Weft</h1>

<p align="center">Rust uchun deklarativ interfeys tili: QML kabi yoziladi, bitta kichik dasturga yig'iladi.</p>

<p align="center">
<a href="https://github.com/adxamjon97/weft/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/weft/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/weft/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/weft" alt="Release"></a>
<a href="#litsenziya"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0%20OR%20Zlib-blue" alt="License"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Oʻzbekcha</b></p>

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

## O'rnatish

Windows, macOS va Linux uchun tayyor dasturlar [relizlar sahifasida](https://github.com/adxamjon97/weft/releases). Ular hali
imzolanmagan, shuning uchun Windows va macOS birinchi ochilishda ogohlantiradi.

Manbadan yig'ish uchun [Rust](https://rustup.rs) 1.92 yoki yangirog'i kerak:

```sh
git clone https://github.com/adxamjon97/weft && cd weft
cargo install --path crates/weft-cli
```

## Tez boshlash

```sh
export WEFT_PATH="$PWD"         # paketlar crates.io'ga chiqquncha
weft new hello && cd hello
weft run ui/app.weft            # jonli ko'rish: har saqlashda yangilanadi
cargo run                       # dasturning o'zi
```

## Hujjatlar

- [Qo'llanma](docs/guide/uz/index.md): boshlash, darslik, til, vositalar, veb, Rust
- [Misollar](examples), [tayyor komponentlar](kit), [o'zgarishlar](CHANGELOG.md), [hissa qo'shish](CONTRIBUTING.md)

## Litsenziya

[MIT](LICENSE-MIT), [Apache-2.0](LICENSE-APACHE) yoki [zlib](LICENSE-ZLIB), tanlash sizdan. Weft'da yozilgan dasturlar sizniki: sotish va
yopiq saqlash mumkin.
