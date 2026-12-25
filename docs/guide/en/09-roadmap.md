# Roadmap

| Version | What it brings |
|---|---|
| **0.1** | the language, the Rust compiler, the interpreter, hot reload, CPU drawing, GPU: shaders and 3D |
| **0.2** | `import`, the `components/` folder, shaders from a file, `weft fmt`, component preview (`preview`), VS Code, this site, Weft Kit, code in Russian |
| 0.3 | web: `weft build --web` — HTML + CSS + a little JS (sites, docs, forms; debugging in DevTools by `.weft` lines), then a WASM canvas for heavy apps; code in Uzbek (`Boşlaş … Tugaş`); logic in `*.logic.weft` (`controller`, `fn`, `async`, `import { Users } from "users.logic.weft"`, `import * as kit from ...`), styles in `*.style.weft`, `native fn` in Rust, `dbg!`/`todo!`/`assert!`, `print`/`log`, `platform` and `@only`, macros `macro`, `sql!`/`html!`/`regex!`, `native macro`, `weft expand`; `weft build` — compact release by default (strip + LTO), optional `weft build --hardened` (string encryption); `weft::load("app.weft")` — run `.weft` at runtime (plugins, user themes, server-driven UI) without recompiling |
| 0.3–0.4 | **Weft Studio** — its own IDE written in Weft, like 1C Configurator and EDT: project tree (windows, components, models, themes, resources), property inspector, drag-and-drop visual editor kept in two-way sync with `.weft`, previews in several sizes, themes and languages at once, a live app inspector and hot reload, git and checks with quick fixes |
| 0.4 | `model` and `enum`, lists and maps, JSON, `http`, `fs`, `storage`, `timer`, `clipboard`, `try`/`catch`; database: `db.User.where(...)` (like Prisma), a `Query { }` block (a query language like 1C's) for PostgreSQL / SQLite / MariaDB / ClickHouse, `weft db migrate`; backend: `server` (like Ktor, on axum): HTML, `static`, WebSocket, gRPC; `server fn` — one code for the window and the server; `@derive(Form, Table, Json)`; threads: `worker`, `parallel for`, `channel<T>` |
| 0.5 | `nav`, `dialog`, themes, translations `tr()`, `WebView` (wry) and `Html` (no browser), `weft new`, `weft build` (with and without Rust) |
| 0.6 | `ws`, animations (`animate`, `enter`/`exit`, `timeline`, `scale`/`rotation`), `weft run --inspect`, `weft test` |

## What logic will look like (0.3–0.4)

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

## Errors, debugging, platforms (0.3–0.4)

```
fn loadUser(id: int): User? {
  let text = fs.read("users/{id}.json")?      // the error goes up, like `?` in Rust
  return json.parse<User>(text)?
}

try {
  user = loadUser(5)
} catch error {
  toast("Could not load: {error.message}")
}
```

- `dbg!(total * 2)` prints `main.weft:14: total * 2 = 84` and returns the value; in a release build it is a warning.
- `todo!("chart")` builds with a warning and draws a striped "TODO: chart" placeholder in the element's place.
- `assert!(age >= 0, "negative age")`, `unreachable!()`, `panic!("...")`.
- `print("...")` for quick checks; `log.debug/info/warn/error` with file and line. Output goes where people look for it: the terminal and VS Code, Logcat on Android, the browser console, a file or journald on a server.

Platform code, like `#[cfg]` in Rust:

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

Names: `windows`, `linux`, `macos`, `android`, `ios`, `web`, `embedded`; groups `desktop`, `mobile`, `server`, `client`. Branches that are not needed never reach the binary; at run time there are `Platform.os`, `Platform.isMobile`, `Platform.isTouch`. VS Code shows another platform's code faded.

## Threads (0.3–0.4)

Window code runs on one UI thread (as in QML, Flutter, the browser). For everything else:

```
onClicked: {
  loading = true
  users = await http.get<list<User>>("/api/users")   // async/await on tokio, the window does not freeze
  loading = false
}

worker resize(image: Image, width: int): Image {     // on its own thread
  ...
}

thumb = await resize(photo, 200)

parallel for file in files {                          // on every core (like rayon)
  process(file)
}
```

No data races, as in Rust: window properties cannot be handed to a `worker` directly; data is copied or moved, and the result comes back through `await`. Threads talk through `channel<T>`. `server` (axum/tokio) is multi-threaded from the start.

## Macros (0.3–0.4)

Macros expand at build time and cost nothing at run time.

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

`@derive` builds a form, a table and JSON straight from a `model`:

```
@derive(Form, Table, Json)
model User {
  name: string        @label("Name")
  email: string       @email
  age: int            @range(18, 120)
}

UserForm { }          // a ready form with validation
UserTable { }         // a ready table
```

- `weft expand file.weft` shows the code after expansion (like `cargo expand`); in VS Code, on hover.
- An error points both into the macro and at the call.
- Special cases are Rust macros through `native`.

### Macros with a foreign syntax (like procedural macros in Rust)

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

- Built in: `sql!`, `html!`, `css!`, `json!`, `regex!`, `wgsl!`, each checked at build time.
- Your own: a `native macro` in Rust gets the macro's text with positions and returns Weft code; this way any language can live inside Weft (for example 1C's query language or your own DSL).

```
// macros/src/lib.rs
#[weft::macro_]
fn query(input: Tokens) -> Result<Weft, Error> { ... }
```

- An error points to the exact spot inside the macro; in VS Code `sql!` is highlighted as SQL and `html!` as HTML.

## Animations (0.6)

```
Rectangle {
  y: open ? 0 : 40
  opacity: open ? 1 : 0
  animate y, opacity: 300ms easeOut      // a smooth transition on every change
  animate scale: spring
}

for item, index in items {
  Text {
    text: item
    enter: fade + slide(20), delay: index * 50ms
    exit: fade
  }
}

timeline intro {                         // like GSAP
  0ms:   title.opacity 0 -> 1, 400ms easeOut
  200ms: card.y 40 -> 0, 500ms spring
}
onLoaded: intro.play()
```

## Database (0.4)

Models are aligned in columns (`weft fmt`), as in Prisma:

```weft
model User {
  id         int          @id @auto
  email      string       @unique
  name       string
  posts      list<Post>
  createdAt  date         = now()
}
```

Simple operations, as in Prisma: `await db.User.where(user => user.name.contains("Ali")).all()`.
Reports and aggregates use a query language like 1C's, one text for any database:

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

`post.author.name` adds the table join by itself, `&from` is a parameter, the types of the result rows come from the query, and a wrong field name stops the build. Inside a `Query { }` block its own syntax works (as inside `Html { }`): highlighting in VS Code, field completion from `model`, checks at build time. A query is used like a function: `for row in salesByUser(start, end) { ... }`.

The database is chosen in `weft.toml`: `db = "postgres://..."`, `"sqlite:data/app.db"`, `"mysql://..."` or `"clickhouse://..."`. One `Query` compiles to each of their dialects.

**ClickHouse** is for analytics and charts. Table settings go on the model: `@engine(MergeTree, orderBy: [date])`. ClickHouse has no transactions and `update` works differently, so Weft warns about such queries.

## Integrations (0.5+)

In order of importance:

1. **1C**: OData and HTTP services, types from the configuration metadata.
2. **AI/LLM**: `ai.ask(...)`, the answer straight into a `model` (structured output).
3. **Redis**: cache, sessions, pub/sub.
4. **Files**: S3 / MinIO.
5. **Sign-in**: OAuth, JWT, Telegram Login.
6. Queues (Kafka, NATS), search (Meilisearch, Elasticsearch), MongoDB, push notifications, OpenTelemetry, `weft build --docker`.

## Backend: `server` (0.4)

A server is described like a window, with a syntax close to Ktor. Under the hood is
the Rust framework [axum](https://github.com/tokio-rs/axum) on tokio, JSON through serde.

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

- One `model` for the window, the server and the database; request bodies and responses are checked against it.
- Path parameters (`{id}`) are matched with the argument list at build time.
- If a project has only a `server`, no GUI gets into the binary.
- `weft run api.weft` restarts the server on save; `weft check` catches errors before the start.

### HTML, CSS/JS, WebSocket, gRPC

```
import "pages/user.html" as UserPage
import { Greeter } from "proto/greeter.proto"

server Api {
  port: 8080

  static "/assets": "public/"          // css, js, pictures; embed "public/" puts them inside the binary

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

- **HTML** from `import` is compiled into the binary, `{{ user.name }}` is checked at build time (the same mechanism as `Html` in a window).
- **CSS/JS**: `static` serves a folder from disk, `embed` puts it into the binary (one-file deploys).
- **WebSocket** with axum, **gRPC** with tonic: types come from `.proto`, and the build checks that every service method is written.
- Also: CORS, limits, middleware.

### One code for the window and the server: `server fn`

```
// user.model.weft — shared: works in the window and on the server
model User {
  id: int
  name: string
}

server fn findUsers(text: string): list<User> {
  return db.User.where(name contains text)
}
```

```
// main.weft — the window
TextInput {
  onEdited(text): users = await findUsers(text)
}
```

- `model` and plain `fn` work on both sides (validation is written once).
- A `server fn` runs only on the server; the window calls it like a normal function, and Weft makes the HTTP endpoint and the client call by itself (like server actions in Next.js).
- `db`, `fs` and secrets in window code are a build error: database access never reaches the client.
- `weft build` makes two binaries from one project (client and server), or one for a desktop app.

## WebView and Html (0.5)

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

Two modes, as with shaders:

- `import "pages/report.html" as Report` and `page: Report { order: Orders.current }`: the HTML (with CSS and JS) is built into the binary and checked: a missing file, an unclosed tag or an error in `{{ order.total }}` stops the build. Inside `{{ ... }}` are `.weft` expressions, and the page updates when the data changes.
- `source: "pages/help.html"` or `url: "https://..."` is a plain string: the file is read at start and can change after the build; there is no check at build time.

`WebView` is the system browser engine through wry (WebView2 / WebKit / WebKitGTK, about +1 MB), only with the `web` feature on. `Html` is simple HTML without a browser (headings, lists, tables, links), drawn by Weft itself.
