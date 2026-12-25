# Versiyalar rejasi

| Versiya | Nima kiradi |
|---|---|
| **0.1** | til, Rust'ga kompilyator, interpretator, hot reload, CPU'da çiziş, GPU: şeyderlar va 3D |
| **0.2** | `import`, `components/` papkasi, fayldan şeyderlar, `weft fmt`, komponentni köriş (`preview`), VS Code, şu sayt, Weft Kit, rusça kod |
| 0.3 | web: `weft build --web` — HTML + CSS + ozgina JS (saytlar, hujjatlar, formalar; DevTools'da `.weft` qatorlari böyiça nosozliklarni tuzatiş), keyin oğir ilovalar uçun WASM-kanvas; özbekça kod (`Boşlaş … Tugaş`); `*.logic.weft`da mantiq (`controller`, `fn`, `async`, `import { Users } from "users.logic.weft"`, `import * as kit from ...`), `*.style.weft`da uslublar, Rust'da `native fn`, `dbg!`/`todo!`/`assert!`, `print`/`log`, `platform` va `@only`, `macro` makroslari, `sql!`/`html!`/`regex!`, `native macro`, `weft expand`; `weft build` — standart kompakt release (strip + LTO), ixtiyoriy `weft build --hardened` (satr şifrlaş); `weft::load("app.weft")` — `.weft`ni işlaş paytida yuklaş (plaginlar, foydalanuvçi temalari, serverdan kelgan UI) qayta yiğmasdan |
| 0.3–0.4 | **Weft Studio** — Weft'da yozilgan öz muhiti, Konfigurator va EDT kabi: loyiha daraxti (oynalar, komponentlar, modellar, temalar, resurslar), xossalar inspektori, `.weft` bilan ikki tomonlama sinxron sudrab-taşlaş muharriri, bir neçta ölçam, tema va tilda birdaniga preview, işlayotgan dastur inspektori va hot reload, git va tez tuzatişli tekşiruvlar |
| 0.4 | `model` va `enum`, röyxatlar va luğatlar, JSON, `http`, `fs`, `storage`, `timer`, `clipboard`, `try`/`catch`; baza: `db.User.where(...)` (Prisma kabi), PostgreSQL / SQLite / MariaDB / ClickHouse uçun `Query { }` bloki (1C'dagi kabi sörovlar tili), `weft db migrate`; backend: `server` (Ktor kabi, axum ustida): HTML, `static`, WebSocket, gRPC; `server fn` — oyna va server uçun bitta kod; `@derive(Form, Table, Json)`; oqimlar: `worker`, `parallel for`, `channel<T>` |
| 0.5 | `nav`, `dialog`, mavzular, `tr()` tarjimalari, `WebView` (wry) va `Html` (brauzersiz), `weft new`, `weft build` (Rust bilan va Rust'siz) |
| 0.6 | `ws`, animatsiyalar (`animate`, `enter`/`exit`, `timeline`, `scale`/`rotation`), `weft run --inspect`, `weft test` |

## Mantiq qanday körinadi (0.3–0.4)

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

## Xatolar, nosozliklarni tuzatiş, platformalar (0.3–0.4)

```
fn loadUser(id: int): User? {
  let text = fs.read("users/{id}.json")?      // xato yuqoriga ketadi, Rust'dagi `?` kabi
  return json.parse<User>(text)?
}

try {
  user = loadUser(5)
} catch error {
  toast("Could not load: {error.message}")
}
```

- `dbg!(total * 2)` `main.weft:14: total * 2 = 84` deb çiqaradi va qiymatni qaytaradi; release yiğişda — ogohlantiriş.
- `todo!("chart")` ogohlantiriş bilan yiğiladi; element örnida «TODO: chart» degan yöl-yöl örinbosar çizadi.
- `assert!(age >= 0, "negative age")`, `unreachable!()`, `panic!("...")`.
- tez tekşiriş uçun `print("...")`; fayl va qator bilan `log.debug/info/warn/error`. Natija uni izlaydigan joyga boradi: terminal va VS Code, Android'da Logcat, brauzer konsoli, serverda fayl yoki journald.

Platformaga xos kod, Rust'dagi `#[cfg]` kabi:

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

Nomlar: `windows`, `linux`, `macos`, `android`, `ios`, `web`, `embedded`; guruhlar `desktop`, `mobile`, `server`, `client`. Keraksiz tarmoqlar binar faylga tuşmaydi; işlaş paytida — `Platform.os`, `Platform.isMobile`, `Platform.isTouch`. VS Code'da boşqa platformaning kodi xira körinadi.

## Oqimlar (0.3–0.4)

Oyna kodi bitta UI oqimida işlaydi (QML, Flutter, brauzerdagi kabi). Qolganlari uçun:

```
onClicked: {
  loading = true
  users = await http.get<list<User>>("/api/users")   // tokio'da async/await, oyna qotmaydi
  loading = false
}

worker resize(image: Image, width: int): Image {     // alohida oqimda
  ...
}

thumb = await resize(photo, 200)

parallel for file in files {                          // barcha yadrolarda (rayon kabi)
  process(file)
}
```

Rust'dagi kabi ma'lumotlar poygasi yöq: oyna xossalarini `worker`ga töğridan-töğri berib bölmaydi, ma'lumot nusxalanadi yoki köçiriladi, natija `await` orqali qaytadi. Oqimlar orasida almaşiş — `channel<T>`. `server` (axum/tokio) boşidanoq köp oqimli.

## Makroslar (0.3–0.4)

Makroslar yiğişda oçiladi va işlaş paytida heç narsaga tuşmaydi.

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

`@derive` oynani, jadvalni va JSON'ni töğridan-töğri `model`dan quradi:

```
@derive(Form, Table, Json)
model User {
  name: string        @label("Name")
  email: string       @email
  age: int            @range(18, 120)
}

UserForm { }          // tekshiruvli tayyor forma
UserTable { }         // tayyor jadval
```

- `weft expand file.weft` oçilgandan keyingi kodni körsatadi (`cargo expand` kabi); VS Code'da — ustiga kelganda.
- Xato makrosdagi joyni ham, çaqiruv joyini ham körsatadi.
- Maxsus holatlar — `native` orqali Rust makroslari.

### Begona sintaksisli makroslar (Rust'dagi procedural macros kabi)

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

- Içki: `sql!`, `html!`, `css!`, `json!`, `regex!`, `wgsl!` — har biri yiğişda tekşiriladi.
- Özingizniki: Rust'dagi `native macro` makros matnini pozitsiyalari bilan oladi va Weft kodini qaytaradi; şunday qilib Weft içiga istalgan til kiritiladi (masalan, 1C sörovlar tili yoki öz DSL'ingiz).

```
// macros/src/lib.rs
#[weft::macro_]
fn query(input: Tokens) -> Result<Weft, Error> { ... }
```

- Xato makros içidagi aniq joyni körsatadi; VS Code'da `sql!` içida SQL, `html!` içida HTML rang beriladi.

## Animatsiyalar (0.6)

```
Rectangle {
  y: open ? 0 : 40
  opacity: open ? 1 : 0
  animate y, opacity: 300ms easeOut      // har o'zgarishda silliq o'tish
  animate scale: spring
}

for item, index in items {
  Text {
    text: item
    enter: fade + slide(20), delay: index * 50ms
    exit: fade
  }
}

timeline intro {                         // GSAP'dagi kabi
  0ms:   title.opacity 0 -> 1, 400ms easeOut
  200ms: card.y 40 -> 0, 500ms spring
}
onLoaded: intro.play()
```

## Ma'lumotlar bazasi (0.4)

Modellar ustunlar böyiça tekislanadi (`weft fmt`), Prisma'dagi kabi:

```weft
model User {
  id         int          @id @auto
  email      string       @unique
  name       string
  posts      list<Post>
  createdAt  date         = now()
}
```

Oddiy amallar — Prisma'dagi kabi: `await db.User.where(user => user.name.contains("Ali")).all()`.
Hisobotlar va agregatlar — 1C'dagi kabi sörovlar tili, istalgan MBBT uçun bitta matn:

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

`post.author.name` jadvallarni ulaşni özi qöşadi, `&from` — parametr, natija qatorlarining turlari sörovdan çiqariladi, maydon nomidagi xato yiğişni töxtatadi. `Query { }` bloki içida öz sintaksisi işlaydi (`Html { }` içidagi kabi): VS Code'da rang beriş, `model`dan maydon takliflari, yiğişda tekşiruv. Sörov funksiya kabi işlatiladi: `for row in salesByUser(start, end) { ... }`.

MBBT `weft.toml`da tanlanadi: `db = "postgres://..."`, `"sqlite:data/app.db"`, `"mysql://..."` yoki `"clickhouse://..."`. Bitta `Query` ularning har birining dialektiga kompilyatsiya qilinadi.

**ClickHouse** — tahlil va grafiklar uçun. Jadval sozlamalari modelda yoziladi: `@engine(MergeTree, orderBy: [date])`. ClickHouse'da tranzaksiyalar yöq, `update` esa boşqaça işlaydi, şuning uçun bunday sörovlarga Weft ogohlantiriş beradi.

## Integratsiyalar (0.5+)

Muhimlik tartibida:

1. **1C**: OData va HTTP-servislar, konfiguratsiya metama'lumotlaridan turlar.
2. **AI/LLM**: `ai.ask(...)`, javob töğridan-töğri `model`ga (tuzilmali çiqiş).
3. **Redis**: keş, sessiyalar, pub/sub.
4. **Fayllar**: S3 / MinIO.
5. **Kiriş**: OAuth, JWT, Telegram Login.
6. Navbatlar (Kafka, NATS), qidiruv (Meilisearç, Elasticsearç), MongoDB, push-bildirişnomalar, OpenTelemetry, `weft build --docker`.

## Backend: `server` (0.4)

Server oyna kabi yoziladi, sintaksisi Ktor'ga öxşaş. Içida —
tokio ustidagi Rust freymvorki [axum](https://github.com/tokio-rs/axum), JSON serde orqali.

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

- Oyna, server va baza uçun bitta `model`; sörov tanasi va javob u böyiça tekşiriladi.
- Yöl parametrlari (`{id}`) yiğişda argumentlar röyxati bilan soliştiriladi.
- Loyihada faqat `server` bölsa, binar faylga GUI tuşmaydi.
- `weft run api.weft` saqlanganda serverni qayta işga tuşiradi; `weft check` xatolarni işga tuşirişdan oldin uşlaydi.

### HTML, CSS/JS, WebSocket, gRPC

```
import "pages/user.html" as UserPage
import { Greeter } from "proto/greeter.proto"

server Api {
  port: 8080

  static "/assets": "public/"          // css, js, rasmlar; embed "public/" — binar fayl ichiga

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

- `import`dagi **HTML** binar faylga kompilyatsiya qilinadi, `{{ user.name }}` yiğişda tekşiriladi (oynadagi `Html` bilan bir xil mexanizm).
- **CSS/JS**: `static` papkani diskdan beradi, `embed` — uni binar faylga tikadi (bitta fayl bilan joylaş).
- **WebSocket** — axum, **gRPC** — tonic: turlar `.proto`dan olinadi, yiğiş servisning barça metodlari yozilganini tekşiradi.
- Yana: CORS, limitlar, middleware.

### Oyna va server uçun bitta kod: `server fn`

```
// user.model.weft — umumiy: oynada ham, serverda ham ishlaydi
model User {
  id: int
  name: string
}

server fn findUsers(text: string): list<User> {
  return db.User.where(name contains text)
}
```

```
// main.weft — oyna
TextInput {
  onEdited(text): users = await findUsers(text)
}
```

- `model` va oddiy `fn` ikkala tomonda işlaydi (tekşiruv bir marta yoziladi).
- `server fn` faqat serverda bajariladi; oyna uni oddiy funksiya kabi çaqiradi, Weft HTTP-endpoint va mijoz çaqiruvini özi yasaydi (Next.js'dagi server actions kabi).
- Oyna kodidagi `db`, `fs` va maxfiy kalitlar — yiğiş xatosi: bazaga kiriş mijozga tuşmaydi.
- `weft build` bitta loyihadan ikkita binar fayl (mijoz va server) yoki iş stoli ilovasi uçun bittasini yiğadi.

## WebView va Html (0.5)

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

Şeyderlardagi kabi ikki rejim:

- `import "pages/report.html" as Report` va `page: Report { order: Orders.current }` — HTML (CSS va JS bilan) yiğişda binar faylga qöşiladi va tekşiriladi: fayl yöqligi, yopilmagan teg yoki `{{ order.total }}`dagi xato yiğişni töxtatadi. `{{ ... }}` içida — `.weft` ifodalari, ma'lumot özgarganda sahifa yangilanadi.
- `source: "pages/help.html"` yoki `url: "https://..."` — oddiy satr: fayl işga tuşganda öqiladi, uni yiğişdan keyin ham özgartiriş mumkin; yiğişda tekşiruv yöq.

`WebView` — wry orqali tizim brauzer dvigateli (WebView2 / WebKit / WebKitGTK, taxminan +1 MB), faqat `web` funksiyasi yoqilganda. `Html` — brauzersiz oddiy HTML (sarlavhalar, röyxatlar, jadvallar, havolalar), uni Weft özi çizadi.
