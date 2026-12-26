# Начало

## Установка

Нужен [Rust](https://rustup.rs) 1.92 или новее. В папке Weft:

```sh
cargo install --path crates/weft-cli
```

После первого релиза папка не нужна: `cargo install weft-ui-cli`. (Имена `weft` и `weft-cli` на crates.io заняты другими проектами.)

Появится команда `weft`. Расширение для VS Code: [Инструменты](05-tools.md#vs-code).

**Docker** — один маленький образ (≈7 МБ, статический бинарник на `scratch`, без окна и GPU): `check`, `fmt`, `test`, `render`, `docs`, `mcp`.

```sh
docker build -f docker/Dockerfile -t weft .
docker run --rm -v "$PWD:/app" weft test
docker run --rm -i -v "$PWD:/app" weft mcp        # MCP-сервер для AI-агентов
```

`docker/Dockerfile.dev` — тот же `weft` плюс Rust, чтобы собирать приложения в контейнере.

**NixOS / Nix** — `flake.nix` в корне:

```sh
nix run .                     # weft с окном (Wayland, X11, Vulkan подключены)
nix build .#headless          # без окна, для серверов и CI
nix develop                   # Rust, rust-analyzer, Node и библиотеки окна
```

Без окна (`cargo install --path crates/weft-cli --no-default-features`) работают все команды, кроме `weft run`.

## Первая программа

Создайте `hello.weft`:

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

Запустите живой просмотр:

```sh
weft run hello.weft
```

Окно открывается сразу. Меняйте файл и сохраняйте — окно обновится за несколько миллисекунд, введённый текст сохранится. Если в файле ошибка, в окне появится её текст с номером строки.

## Программа на Rust

`weft new hello` создаёт готовый проект: `Cargo.toml`, `src/main.rs` и `ui/app.weft`. До первого релиза укажите, где папка Weft, — проект возьмёт Weft оттуда:

```sh
WEFT_PATH=/path/to/weft weft new hello
cd hello
cargo run
```

В своём проекте:

```rust
// Cargo.toml: weft-ui = { path = ".../weft/crates/weft" }
weft::include_weft!("ui/hello.weft");   // -> struct Hello

fn main() {
    let ui = Hello::new();
    ui.set_name("Weft");
    ui.run();
}
```

Для Windows поставьте в начало `main.rs` строку `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`, иначе рядом с окном откроется консоль. `weft new` и `weft build` делают это сами.

`cargo build --release` проверяет `.weft` так же строго, как Rust-код: ошибка в интерфейсе останавливает сборку и показывается с файлом, строкой и колонкой.

## Стиль кода

- Отступ — **2 пробела**, табуляция не используется.
- Одно свойство на строку; `;` в конце строки не нужна.
- Имена — полными словами: `user`, а не `u`; `Users.items`, а не `c.items`. Код пишется по-английски, по-русски или по-узбекски — см. [Язык](03-language.md).
- Пути в `import` пишутся полностью, с расширением: `import { Header } from "widgets/header.weft"`.
- `weft fmt` приводит файлы к этому стилю, VS Code делает это при сохранении.
