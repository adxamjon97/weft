<p align="center"><img src="crates/weft-cli/src/brand/mark.svg" width="96" alt="Weft"></p>

<h1 align="center">Weft</h1>

<p align="center">Декларативный язык интерфейсов для Rust: пишется как QML, собирается в одну маленькую программу.</p>

<p align="center">
<a href="https://github.com/adxamjon97/weft/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/weft/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/weft/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/weft" alt="Release"></a>
<a href="#лицензия"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0%20OR%20Zlib-blue" alt="License"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Русский</b> · <a href="README.uz.md">Özbekça</a></p>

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

## Возможности

- **Маленькие обычные программы.** При сборке `.weft` превращается в обычный Rust. Ни Qt, ни браузера, ни интерпретатора внутри:
  окно с кнопкой — 6,5 МБ.
- **Hot reload.** `weft run` показывает каждое сохранение сразу и держит состояние окна.
- **Ошибки при сборке** — со строкой, колонкой и подсказкой.
- **GPU по желанию:** шейдеры WGSL и свой 3D внутри интерфейса.
- **Веб-страницы** из тех же файлов: `weft build --web --live`. Или вся программа вместе с Rust в браузере: `weft build --browser`.
- **Инструменты:** форматирование, тесты, картинки без окна, расширение для VS Code, MCP-сервер для ИИ-помощников.
- Ключевые слова на английском, русском или узбекском: один язык, один смысл.

## Установка

Готовые программы для Windows, macOS и Linux (x64 и ARM64) и расширение для VS Code лежат на
[странице релизов](https://github.com/adxamjon97/weft/releases). Они ещё не подписаны, поэтому при первом запуске Windows и macOS предупреждают.

Из исходников, нужен [Rust](https://rustup.rs) 1.92 или новее:

```sh
git clone https://github.com/adxamjon97/weft && cd weft
cargo install --path crates/weft-cli
```

В Nix: `nix run github:adxamjon97/weft`. В Docker: `docker build -f docker/Dockerfile -t weft .`

## Быстрый старт

```sh
export WEFT_PATH="$PWD"         # пока пакетов нет на crates.io
weft new hello && cd hello
weft run ui/app.weft            # живой просмотр
cargo run                       # сама программа
```

Больше примеров: [examples](examples), готовые компоненты: [kit](kit).

## Документация

| | |
|---|---|
| [Руководство](docs/guide/ru/index.md) | начало, шаг за шагом, язык, инструменты, веб, Rust |
| [Архитектура](docs/ARCHITECTURE.md) | как устроены компилятор и рантайм |
| [План версий](docs/guide/ru/09-roadmap.md) | следующие версии |
| [Изменения](CHANGELOG.md) | что изменилось |

## Состояние

Weft молод: язык ещё меняется от версии к версии. Проверен на Linux; Windows и macOS собирает и тестирует CI, и им нужны
люди, которые попробуют.

## Участие

Работа идёт открыто, в этом репозитории. Начните с [CONTRIBUTING.md](CONTRIBUTING.md). Об уязвимостях сообщайте так, как
написано в [SECURITY.md](SECURITY.md).

## Лицензия

[MIT](LICENSE-MIT), [Apache-2.0](LICENSE-APACHE) или [zlib](LICENSE-ZLIB), на выбор: программы на Weft ваши, их можно продавать и
держать закрытыми. Встроенные шрифты (Inter, JetBrains Mono) — под SIL Open Font License; `weft licenses` собирает все тексты,
которые должны идти вместе с готовой программой.
