# Инструменты

## Команды weft

| Команда | Что делает |
|---|---|
| `weft run app.weft` | окно с hot reload: перезагрузка при сохранении любого файла проекта, состояние сохраняется |
| `weft run app.weft --component Card` | только компонент `Card` (с данными из `preview Card`) |
| `weft check app.weft` | проверить без запуска |
| `weft fmt <файл или папка>` | привести к единому стилю (2 пробела, одно свойство на строку); предупреждает о строках длиннее 120 символов (подсказка, не ошибка); `--check` — только проверить; `--lang en\|ru\|uz` — переписать код на этом языке |
| `weft render app.weft -o app.png --scale 2` | нарисовать в PNG без окна; `--size 800x600`, `--time <мс>` — момент перехода `enter` |
| `weft build --native app.weft` | компиляция в небольшой стрипнутый нативный бинарник (см. [Цели сборки](06-web.md)) |
| `weft build --native --debug app.weft` | быстрый бинарник для предпросмотра: обычный debug-профиль (без LTO), пересборка в разы быстрее; использует бэкенд Cranelift, если он есть в nightly-тулчейне |
| `weft build --web app.weft -o app.html` | экспорт экрана в самостоятельную статическую HTML-страницу |
| `weft build --web --live app.weft` | интерактивная страница: обработчики, привязки, `if`/`for` работают в браузере |
| `weft build --browser <folder>` | вся программа вместе с Rust как страница, WebAssembly (см. [Цели сборки](06-web.md)) |
| `weft gen app.weft App` | показать сгенерированный Rust-код |
| `weft docs [папка]` | собрать этот сайт |
| `weft schema` | описание элементов в JSON (для редакторов) |
| `weft test [папка] [--update] [имя]` | UI-тесты из файлов `*.test.weft`, без окна |
| `weft new <name>` | создать стартовое приложение (Cargo-проект + `ui/app.weft`) |
| `weft add [имя ...] [--force] [--lang en\|ru\|uz]` | скопировать готовый компонент Weft Kit в `components/` (без имени — список) |
| `weft build --target <name> app.weft` | собрать для платформы (см. «Платформы» ниже) |
| `weft serve app.weft [--port N]` | сервер разработки: отдаёт живую веб-сборку, перезагружает браузер при сохранении |
| `weft targets` | список всех целей сборки и что для них нужно |
| `weft cross-init app.weft` | записать `Dockerfile.cross` и скрипт для сборки под другие системы |
| `weft licenses [папка]` | собрать тексты лицензий, которые идут вместе с программой (см. ниже) |
| `weft mcp` | MCP-сервер для AI-ассистентов (см. ниже) |

## Платформы

Одно приложение — все платформы. `weft build --target <name> app.weft` собирает `.weft`-файл для:

| Цель | Что получится | Что нужно |
| --- | --- | --- |
| `desktop` | программа для этого компьютера | ничего |
| `linux` | программа ELF | `cross` (Docker) или цель rustup |
| `windows` | `.exe` | `cross` или цель rustup + mingw |
| `macos` | `.app` | Mac с Xcode (иначе только заготовка) |
| `ios` | статическая библиотека + проект Xcode | Mac с Xcode (иначе только заготовка) |
| `android` | `.so` для каждого ABI → `.apk`/`.aab` | Android NDK + `cargo-ndk` + Gradle (только файлы проекта: окно пока не запускается) |
| `web` | самостоятельный `.html` | ничего (то же, что `--web --live`) |
| `lib` | `cdylib` + `staticlib` + `weft.h` | ничего: **Weft внутри любого приложения на C/C++/Swift/Kotlin** |
| `all` | `desktop` и `lib`: они собираются на любом компьютере | ничего |

`--target lib` даёт динамическую и статическую библиотеки и заголовок C; приложение подключает их и вызывает `weft_run()`. Для других систем используется [`cross`](https://github.com/cross-rs/cross) (Docker), если он установлен; `weft cross-init` записывает `Dockerfile.cross` и `weft-cross.sh`, которые собирают Linux, Windows и Android в одном образе. Для Apple создаётся заготовка со следующим шагом в `APPLE.md`: нужен Mac с Xcode.

## Лицензии готовой программы

Weft и почти всё, что он использует, можно включать в программу, которую вы продаёте или держите закрытой. Взамен большинство этих лицензий просят одного: чтобы их текст шёл вместе с программой. `weft licenses` собирает тексты всех библиотек, которые действительно попали в программу, и встроенных шрифтов:

```sh
weft licenses                                   # проект Cargo в этой папке
weft licenses app --target x86_64-pc-windows-msvc -o LICENSES.txt
```

Положите `LICENSES.txt` рядом с программой или покажите его в окне «О программе». У программы, собранной через `weft build --native ui/app.weft`, проект лежит в `ui/.weft-build/app`. Библиотека без текста лицензии называется в предупреждении.

## Тесты

Тесты лежат в файлах `*.test.weft` и работают без окна (в том числе в CI):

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

| Команда | Что делает |
|---|---|
| `mount Name` / `mount "file.weft"` | открыть компонент (с данными из `preview`) или окно; `theme "x"`, `size 400x300` |
| `click "текст"` / `click id` | нажать: по `id` или по видимому тексту (кнопки, вкладки, пункты списка, `placeholder`) |
| `type "текст"`, `key Enter` | ввод в поле с фокусом; клавиши `Enter Tab Escape Backspace Delete Left Right Up Down Home End` |
| `scroll "текст" 300` | прокрутить список колёсиком |
| `set count = 5` | задать свойство (`prop` или `id.prop`) |
| `expect count == 2` | проверить свойство: `== != < <= > >=` |
| `expect visible "текст"`, `expect hidden "текст"` | есть ли текст на экране |
| `snapshot "имя"` | сравнить картинку с `__snapshots__/имя.png`; при отличии рядом появится `имя.new.png`, принять — `weft test --update` |

Вывод как у `cargo test`: `test plus twice makes two ... ok`, а для упавшего теста — файл, строка и причина. В VS Code над каждым тестом есть «▶ Run test», ошибки в командах подсвечиваются сразу. AI-ассистенты запускают тесты через инструмент `test` сервера `weft mcp`.

## VS Code

Расширение лежит в `editors/vscode`. Установка:

```sh
python3 scripts/package-vscode.py
code --install-extension target/weft-*.vsix
```

Что даёт:

- подсветку `.weft` и `.wgsl`, в том числе WGSL внутри `"""..."""`;
- ошибки прямо при наборе, в том числе в импортированных файлах;
- подсказки: элементы, компоненты проекта, свойства текущего элемента, значения `align`/`justify`, функции;
- типы свойств при наведении;
- Ctrl+клик по пути (`import "x.weft"`, `file("x.wgsl")`, `"data.json"`) открывает файл, по имени компонента — переходит к объявлению;
- форматирование при сохранении (`weft fmt`), отступ 2 пробела;
- «▶ Run» над `Window {` и «▶ Preview Card» над каждым `component` и `preview`.

Нужна команда `weft` в `PATH` (или путь в настройке `weft.path`).

## AI-ассистенты (MCP)

`weft mcp` — сервер [Model Context Protocol](https://modelcontextprotocol.io). С ним
Claude Code, Cursor и другие ассистенты пишут на Weft сами: проверяют код,
смотрят на результат картинкой и нажимают кнопки.

Подключить к Claude Code:

```sh
claude mcp add weft -- weft mcp
```

Инструменты сервера:

| Инструмент | Что делает |
|---|---|
| `check` | ошибки с файлом, строкой, столбцом и подсказкой «did you mean» |
| `test` | запустить `*.test.weft`: что прошло, что упало и почему |
| `render` | PNG окна или одного компонента, в любой теме |
| `interact` | нажать кнопку (по `id` или тексту), ввести текст, клавиша, задать свойство → скриншот и значения свойств |
| `kit` | готовые компоненты Weft Kit: список, свойства и код |
| `fmt` | привести код к стилю; `lang` переписывает его по-английски, по-русски или по-узбекски |
| `schema` | все элементы, свойства, типы, сигналы, темы и таблицы слов языков |
| `components` | компоненты проекта и их файлы |
| `docs` | эта документация в Markdown |

Пример `interact`: `{"path": "counter.weft", "actions": [{"click": "+"}], "read": ["count"]}`
вернёт скриншот и `{"count": "1"}`.

Для моделей без MCP сайт документации содержит `llms.txt` (оглавление) и
`llms-full.txt` (вся документация одним файлом).
