# План версий

| Версия | Что входит |
|---|---|
| **0.1** | язык, компилятор в Rust, интерпретатор, hot reload, CPU-рисование, GPU: шейдеры и 3D |
| **0.2** | `import`, папка `components/`, шейдеры из файла, `weft fmt`, просмотр компонента (`preview`), VS Code, этот сайт |
| 0.3 | веб: `weft build --web` — HTML + CSS + небольшой JS (сайты, документация, формы; отладка в DevTools по строкам `.weft`), затем WASM-холст для тяжёлых приложений; код на узбекском (`Boşlaş … Tugaş`); логика в `*.logic.weft` (`controller`, `fn`, `async`, `import { Users } from "users.logic.weft"`, `import * as kit from ...`), стили `*.style.weft`, `native fn` на Rust, `dbg!`/`todo!`/`assert!`, `print`/`log`, `platform` и `@only`, макросы `macro`, `sql!`/`html!`/`regex!`, `native macro`, `weft expand`; `weft build` — компактный релиз по умолчанию (strip + LTO), опциональный `weft build --hardened` (шифрование строк); `weft::load("app.weft")` — запуск `.weft` во время работы (плагины, пользовательские темы, UI с сервера) без пересборки |
| 0.3–0.4 | **Weft Studio** — своя среда на Weft, как Конфигуратор и EDT: дерево проекта (окна, компоненты, модели, темы, ресурсы), инспектор свойств, визуальный редактор с перетаскиванием и двусторонней синхронизацией с `.weft`, предпросмотр сразу в нескольких размерах, темах и языках, инспектор запущенного приложения и hot reload, git и проверки с быстрыми исправлениями |
| 0.4 | `model` и `enum`, списки и словари, JSON, `http`, `fs`, `storage`, `timer`, `clipboard`, `try`/`catch`; база: `db.User.where(...)` (как Prisma), блок `Query { }` (язык как в 1С) для PostgreSQL / SQLite / MariaDB / ClickHouse, `weft db migrate`; backend: `server` (как Ktor, на axum): HTML, `static`, WebSocket, gRPC; `server fn` — один код для окна и сервера; `@derive(Form, Table, Json)`; потоки: `worker`, `parallel for`, `channel<T>` |
| 0.5 | `nav`, `dialog`, темы, переводы `tr()`, `WebView` (wry) и `Html` (без браузера), `weft new`, `weft build` (с Rust и без) |
| 0.6 | `ws`, анимации (`animate`, `enter`/`exit`, `timeline`, `scale`/`rotation`), `weft run --inspect`, `weft test` |

## Как будет выглядеть логика (0.3–0.4)

```weft
// models/user.model.weft
model User {
  id: int
  name: string
  email: string?
  role: Role = Role.user
}

enum Role {
  admin
  user
}
```

```weft
// users/users.logic.weft
controller Users {
  var items: list<User> = []
  var loading = false

  async fn load() {
    loading = true
    try {
      let res = await http.get("https://api.example.com/users")
      items = res.json<list<User>>()
    } catch error {
      log("cannot load users: {error}")
    }
    loading = false
  }
}
```

```weft
// users/users.weft
import { Users } from "users.logic.weft"

Column {
  onCreated: Users.load()

  for user in Users.items {
    Text {
      text: user.name
    }
  }
}
```

## Ошибки, отладка, платформы (0.3–0.4)

```
fn loadUser(id: int): User? {
  let text = fs.read("users/{id}.json")?      // ошибка уходит наверх, как `?` в Rust
  return json.parse<User>(text)?
}

try {
  user = loadUser(5)
} catch error {
  toast("Could not load: {error.message}")
}
```

- `dbg!(total * 2)` печатает `main.weft:14: total * 2 = 84` и возвращает значение; в release-сборке — предупреждение.
- `todo!("chart")` собирается с предупреждением; на месте элемента рисует полосатую заглушку «TODO: chart».
- `assert!(age >= 0, "negative age")`, `unreachable!()`, `panic!("...")`.
- `print("...")` для быстрых проверок; `log.debug/info/warn/error` с файлом и строкой. Вывод идёт туда, где его ищут: терминал и VS Code, Logcat на Android, консоль браузера, файл или journald на сервере.

Код под платформу, как `#[cfg]` в Rust:

```
platform windows {
  Button {
    text: "Open in Explorer"
  }
} else platform android or ios {
  Button {
    text: "Share"
  }
}

@only(server)
fn hashPassword(p: string): string { ... }
```

Имена: `windows`, `linux`, `macos`, `android`, `ios`, `web`, `embedded`; группы `desktop`, `mobile`, `server`, `client`. Ненужные ветки не попадают в бинарник; во время работы — `Platform.os`, `Platform.isMobile`, `Platform.isTouch`. В VS Code код чужой платформы показывается бледным.

## Потоки (0.3–0.4)

Код окна работает в одном UI-потоке (как в QML, Flutter, браузере). Для остального:

```
onClicked: {
  loading = true
  users = await http.get<list<User>>("/api/users")   // async/await на tokio, окно не замирает
  loading = false
}

worker resize(image: Image, width: int): Image {     // в отдельном потоке
  ...
}

thumb = await resize(photo, 200)

parallel for file in files {                          // на все ядра (как rayon)
  process(file)
}
```

Гонок данных нет, как в Rust: свойства окна нельзя передать в `worker` напрямую, данные копируются или перемещаются, результат возвращается через `await`. Обмен между потоками — `channel<T>`. `server` (axum/tokio) многопоточный с самого начала.

## Макросы (0.3–0.4)

Макросы раскрываются при сборке и ничего не стоят во время работы.

```
macro field(name: ident, label: string) {
  property string $name
  Field {
    label: label
    text <=> $name
  }
}

Column {
  field!(email, "Email")
  field!(password, "Password")
}
```

`@derive` строит окно, таблицу и JSON прямо из `model`:

```
@derive(Form, Table, Json)
model User {
  name: string        @label("Name")
  email: string       @email
  age: int            @range(18, 120)
}

UserForm { }          // готовая форма с проверками
UserTable { }         // готовая таблица
```

- `weft expand file.weft` показывает код после раскрытия (как `cargo expand`); в VS Code — подсказка при наведении.
- Ошибка указывает и место в макросе, и место вызова.
- Особые случаи — макросы Rust через `native`.

### Макросы с чужим синтаксисом (как procedural macros в Rust)

```
let users = sql! {
  select name, email from users
  where age > {minAge}
  order by name
}

let page = html! {
  <h1>Hello, {{ user.name }}</h1>
}

let phone = regex!("^\+998\d{9}$")
```

- Встроенные: `sql!`, `html!`, `css!`, `json!`, `regex!`, `wgsl!` — каждый проверяется при сборке.
- Свои: `native macro` на Rust получает текст макроса с позициями и возвращает код Weft; так в Weft встраивается любой язык (например, язык запросов 1С или свой DSL).

```
// macros/src/lib.rs
#[weft::macro_]
fn query(input: Tokens) -> Result<Weft, Error> { ... }
```

- Ошибка указывает точное место внутри макроса; в VS Code внутри `sql!` подсветка SQL, внутри `html!` — HTML.

## Анимации (0.6)

```
Rectangle {
  y: open ? 0 : 40
  opacity: open ? 1 : 0
  animate y, opacity: 300ms easeOut      // плавный переход при каждом изменении
  animate scale: spring
}

for item, index in items {
  Text {
    text: item
    enter: fade + slide(20), delay: index * 50ms
    exit: fade
  }
}

timeline intro {                         // как в GSAP
  0ms:   title.opacity 0 -> 1, 400ms easeOut
  200ms: card.y 40 -> 0, 500ms spring
}
onLoaded: intro.play()
```

## База данных (0.4)

Модели выравниваются по колонкам (`weft fmt`), как в Prisma:

```weft
model User {
  id         int          @id @auto
  email      string       @unique
  name       string
  posts      list<Post>
  createdAt  date         = now()
}
```

Простые операции — как в Prisma: `await db.User.where(user => user.name.contains("Ali")).all()`.
Отчёты и агрегаты — язык запросов как в 1С, один текст для любой СУБД:

```weft
Query salesByUser(from: date, to: date) {
  select
    post.author.name   as user,
    count(post)        as posts,
    sum(post.total)    as total
  from Post as post
  where post.createdAt between &from and &to
  group by post.author
  having sum(post.total) > 1000
  order by total desc
}
```

`post.author.name` сам добавляет соединение таблиц, `&from` — параметр, типы строк результата выводятся из запроса, ошибка в имени поля останавливает сборку. Внутри блока `Query { }` работает свой синтаксис (как внутри `Html { }`): подсветка в VS Code, подсказки полей из `model`, проверка при сборке. Запрос используется как функция: `for row in salesByUser(start, end) { ... }`.

СУБД выбирается в `weft.toml`: `db = "postgres://..."`, `"sqlite:data/app.db"`, `"mysql://..."` или `"clickhouse://..."`. Один `Query` компилируется в диалект каждой из них.

**ClickHouse** — для аналитики и графиков. Настройки таблицы пишутся у модели: `@engine(MergeTree, orderBy: [date])`. В ClickHouse нет транзакций, а `update` работает иначе, поэтому на такие запросы Weft выдаёт предупреждение.

## Интеграции (0.5+)

В порядке важности:

1. **1С**: OData и HTTP-сервисы, типы из метаданных конфигурации.
2. **AI/LLM**: `ai.ask(...)`, ответ сразу в `model` (структурированный вывод).
3. **Redis**: кэш, сессии, pub/sub.
4. **Файлы**: S3 / MinIO.
5. **Вход**: OAuth, JWT, Telegram Login.
6. Очереди (Kafka, NATS), поиск (Meilisearch, Elasticsearch), MongoDB, push-уведомления, OpenTelemetry, `weft build --docker`.

## Backend: `server` (0.4)

Сервер описывается так же, как окно, синтаксис похож на Ktor. Под капотом —
Rust-фреймворк [axum](https://github.com/tokio-rs/axum) на tokio, JSON через serde.

```
import { User } from "user.model.weft"

server Api {
  port: 8080

  get "/users" {
    respond(db.User.all())
  }

  get "/users/{id}" (id: int) {
    respond(db.User.find(id) ?? notFound())
  }

  post "/users" (user: User) {
    db.User.create(user)
    respond(201, user)
  }

  route "/admin" {
    auth: jwt
    get "/stats" {
      respond({ users: db.User.count() })
    }
  }
}
```

- Один `model` для окна, сервера и базы; тело запроса и ответ проверяются по нему.
- Параметры пути (`{id}`) сверяются со списком аргументов при сборке.
- Если в проекте только `server`, в бинарник не попадает GUI.
- `weft run api.weft` перезапускает сервер при сохранении; `weft check` ловит ошибки до запуска.
### HTML, CSS/JS, WebSocket, gRPC

```
import "pages/user.html" as UserPage
import { Greeter } from "proto/greeter.proto"

server Api {
  port: 8080

  static "/assets": "public/"          // css, js, картинки; embed "public/" — внутрь бинарника

  get "/users/{id}" (id: int) {
    respond(UserPage { user: db.User.find(id) })
  }

  ws "/chat" {
    onMessage(text): broadcast(text)
  }

  grpc Greeter {
    fn sayHello(request: HelloRequest): HelloReply {
      return HelloReply { message: "Hello, {request.name}" }
    }
  }
}
```

- **HTML** из `import` компилируется в бинарник, `{{ user.name }}` проверяется при сборке (тот же механизм, что у `Html` в окне).
- **CSS/JS**: `static` отдаёт папку с диска, `embed` — вшивает её в бинарник (деплой одним файлом).
- **WebSocket** — axum, **gRPC** — tonic: типы берутся из `.proto`, сборка проверяет, что все методы сервиса написаны.
- Ещё: CORS, лимиты, middleware.

### Один код для окна и сервера: `server fn`

```
// user.model.weft — общий: работает и в окне, и на сервере
model User {
  id: int
  name: string
}

server fn findUsers(text: string): list<User> {
  return db.User.where(name contains text)
}
```

```
// main.weft — окно
TextInput {
  onEdited(text): users = await findUsers(text)
}
```

- `model` и обычные `fn` работают на обеих сторонах (валидация пишется один раз).
- `server fn` выполняется только на сервере; окно вызывает её как обычную функцию, Weft сам делает HTTP-endpoint и клиентский вызов (как server actions в Next.js).
- `db`, `fs` и секреты в коде окна — ошибка сборки: доступ к базе не попадёт в клиент.
- `weft build` собирает из одного проекта два бинарника (клиент и сервер) или один, для настольного приложения.

## WebView и Html (0.5)

```weft
WebView {
  grow: 1
  source: file("pages/report.html")
  onMessage(data): Orders.select(data.id)
}

Html {
  source: file("help/about.html")
  onLinkClicked(url): open(url)
}
```

Два режима, как у шейдеров:

- `import "pages/report.html" as Report` и `page: Report { order: Orders.current }` — HTML (с CSS и JS) встраивается в бинарь при сборке и проверяется: нет файла, незакрытый тег или ошибка в `{{ order.total }}` останавливают сборку. Внутри `{{ ... }}` — выражения `.weft`, страница обновляется при изменении данных.
- `source: "pages/help.html"` или `url: "https://..."` — обычная строка: файл читается при запуске, его можно менять после сборки; проверки при сборке нет.

`WebView` — системный браузерный движок через wry (WebView2 / WebKit / WebKitGTK, около +1 МБ), только при включённой функции `web`. `Html` — простой HTML без браузера (заголовки, списки, таблицы, ссылки), рисует сам Weft.
