<p align="center"><img src="assets/icon-128.png" width="96" alt="Weft"></p>

<h1 align="center">Weft</h1>

<p align="center">Декларативный язык интерфейсов для Rust: пишется как QML, собирается в одну маленькую программу.</p>

<p align="center">
<a href="https://github.com/adxamjon97/weft/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/weft/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/weft/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/weft" alt="Release"></a>
<a href="#лицензия"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0%20OR%20Zlib-blue" alt="License"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Русский</b> · <a href="README.uz.md">Oʻzbekcha</a></p>

Интерфейс пишется в `.weft` (стиль QML), при сборке превращается в обычный Rust-код, получается один маленький бинарь.
Без Qt, без интерпретатора в релизе. При разработке — `weft run` с hot reload. По желанию — GPU: WGSL-шейдеры и свой 3D.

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
weft::include_weft!("ui/counter.weft");   // -> struct Counter с типизированным API

fn main() {
    let ui = Counter::new();
    ui.on_reset(|ui| ui.set_count(0));       // сигнал из .weft
    ui.run();
}
```

![counter](docs/screenshots/counter.png)

## Быстрый старт

| Задача | Команда |
|---|---|
| Проверить файл | `weft check ui/app.weft` |
| Живой просмотр, перезагрузка при сохранении (состояние сохраняется) | `weft run ui/app.weft` |
| Картинка без окна | `weft render ui/app.weft -o app.png --scale 2` |
| Только один компонент | `weft run ui/app.weft --component Card` |
| Привести к стилю (2 пробела) | `weft fmt ui/` |
| Посмотреть сгенерированный Rust | `weft gen ui/app.weft App` |
| Сайт документации | `weft docs site` → `site/index.html` |
| Все проверки | `scripts/test.sh` |

В своём проекте: `weft-ui = { path = ".../weft/crates/weft" }`, в коде — `weft::` (+ `features = ["gpu"]` для шейдеров и 3D, `net` для `Http` и `WebSocket`).

## Размер и скорость (Linux x86_64, release)

| | Размер |
|---|---|
| Weft, CPU (counter) | **4,56 МБ** (шрифт Inter 0,36 МБ внутри) |
| Weft, GPU (`gpu`, wgpu) | 7,4 МБ |
| egui/eframe, окно с кнопкой | 11,9 МБ |
| Qt QML | 30+ МБ библиотек рядом |

Форма 800×600 из ~90 элементов: полный кадр на CPU — медиана **4,3 мс** (первый кадр 7,5 мс).
Весь цикл `weft render` (разбор + компиляция + раскладка + рисование + PNG) — 8 мс.

## Документы

- Сайт: `weft docs site` и открыть `site/index.html` — разделы «Документация» и «Примеры».
- Руководство (исходники сайта, узбекский/русский/английский): [docs/guide/](docs/guide/) — начало, язык, проект из нескольких файлов, инструменты, Rust, план версий.
- VS Code: [editors/vscode](editors/vscode/README.md).
- Архитектура: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), схема — `docs/architecture.html`.
- Решение о стеке: [docs/decisions/0001-stack.md](docs/decisions/0001-stack.md), ТЗ: [docs/SPEC.md](docs/SPEC.md).
- Примеры: `examples/*.weft`, `examples/dashboard/` (несколько файлов), приложения `examples/apps/counter` (CPU), `examples/apps/tasks` (список задач в файле, `#[weft::app]`), `examples/apps/tasks-sqlite` (то же в SQLite), `examples/apps/spin` (Viewport3D).

## Лицензия

Бесплатно и открыто: MIT, Apache-2.0 или zlib на выбор. Можно использовать, продавать, менять; упоминать Weft не обязательно. Подробно: [LICENSE.md](LICENSE.md).
