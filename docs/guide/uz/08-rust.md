# Rust bilan boğlaniş

## Har bir signalga bitta funksiya

Interfeysni boğlaşning eng qisqa yöli: ildizdagi har bir `signal` uçun funksiyasi bor `impl` yoziş. `#[weft::app]` structni yaratadi va ularni ulaydi.

```rust
#[weft::app("ui/app.weft")]
impl App {
    fn add(&self, text: String) {
        self.tasks().push(text);
        self.set_draft("");
    }
    fn remove(&self, index: i64) {
        self.tasks().remove(index);
    }
}

fn main() {
    App::new().run();
}
```

```weft
Window {
  property list<string> tasks
  property string draft
  signal add(string text)
  signal remove(int index)
}
```

- Funksiya nomi signal nomi bilan bir xil, faqat Rust uslubida (`savedAs` — `fn saved_as`), parametrlar şu tartibda. Blokdagi boşqa funksiyalar oddiy funksiya.
- Funksiyasi yöq signal yiğiş xatosi böladi va qaysi qatorni qöşiş kerakligi körsatiladi.
- Handler closure bölib qolişi ham mumkin: `#[weft::app("ui/app.weft", manual(add))]`, keyin `ui.on_add(move |ui, text| ...)`.

### Öz ma'lumotlaringiz `self` içida

Funksiyalarga kerak narsalarni fayldan keyin `nom: Tur` körinişida yozing. `App::new` qiymatlarni qabul qiladi:

```rust
#[weft::app("ui/app.weft", db: Connection)]
impl App {
    fn add(&self, text: String) {
        self.db.insert(&text);
        self.tasks().push(text);
    }
}

fn main() {
    App::new(Connection::open("tasks.db")).run();
}
```

- Funksiyalar `&self` oladi, şuning uçun özgaradigan qiymat `Cell` yoki `RefCell` içiga qöyiladi: `count: Cell<u32>`.
- `run` tugaganda qiymatlar boşatiladi, demak ulaniş yoki fayl tögri yopiladi.
- Boşqa modullar maydonni faqat `pub db: Connection` deb yozilsa köradi.

Töliq misollar: `examples/apps/tasks` vazifalarni faylda, `examples/apps/tasks-sqlite` esa SQLite bazasida saqlaydi.

## Yaratiladigan API

`include_weft!("ui/app.weft")` `struct App` yaratadi. Ildizdagi har bir `property` uçun — `x()` va `set_x(v)`, har bir `signal` uçun — `on_x(...)` va `emit_x(...)`.

```weft
Window {
  property int count: 0
  signal reset()
}
```

```rust
weft::include_weft!("ui/app.weft");

fn main() {
    let ui = App::new();
    ui.set_count(5);
    ui.on_reset(|ui| ui.set_count(0));   // oğir işni Rust'da qilamiz
    ui.run();
}
```

`root()` butun daraxtga kiriş beradi: `find("id")`, istalgan xossani `get`/`set`. `include_weft!` `import`, `components/` va `file(...)`ni ham köradi: şu fayllardan biri özgarsa, cargo dasturni qayta yiğadi.

## Röyxatlar va modellar

Röyxat xossasi Rust'da `weft::List<T>` turida böladi. Har bir özgariş oynada darhol körinadi:

```weft
model Task { string title; bool done }

Window {
  property list<Task> tasks
  signal add(string text)
  signal remove(int index)
}
```

```rust
let ui = App::new();
ui.on_add(|ui, text| ui.tasks().push(AppTask { title: text, done: false }));
ui.on_remove(|ui, i| {
    ui.tasks().remove(i);
});
```

- `push`, `extend`, `insert`, `set`, `remove`, `clear` röyxatni özgartiradi; `len`, `is_empty`, `get`, `to_vec` uni öqiydi. Röyxatdan taşqaridagi örin heç narsani özgartirmaydi.
- `ui.set_tasks(...)` butun röyxatni almaştiradi va elementlarni birma-bir beradigan har narsani qabul qiladi: `list<string>` uçun `vec!["a", "b"]`, slice, iterator.
- `model` struct böladi, nomi interfeys va model nomidan yiğiladi: `App` + `Task` = `AppTask`. Signallar ham model va röyxatlarni Rust turlarida beradi (`AppTask`, `Vec<String>`).

## GPU'dagi öz elementingiz

`Viewport3D { renderer: "spin" }` sizning Rust kodingiz bilan çizadi: `weft::gpu::register_renderer("spin", MyRenderer)` va `impl Renderer3D` (wgpu, öz render pass'ingiz). Misol — `examples/apps/spin`.

## native funksiyalar (reja, 0.3)

Tilda biror narsa yetişmasa yoki joy sekin işlasa, funksiyani `.weft`da e'lon qilib, Rust'da yoziş mumkin:

```weft
controller Users {
  var items: list<User> = []

  native fn parseCsv(text: string): list<User>
}
```

```rust
#[weft::native]
fn parse_csv(text: &str) -> Vec<User> { /* ... */ }
```


## Kompakt, tez yiğiş

`cargo build --release` allaqaçon kiçik binar beradi (`tips` misoli — **6,6 MB**; GPU 3 MB atrofida qöşadi). Tavsiya etilgan release profili — standart holda kompakt va tez:

```toml
[profile.release]
opt-level = "z"     # eng kiçik kod
lto = true          # butun dastur optimizatsiyasi
codegen-units = 1
panic = "abort"     # unwind jadvallarisiz
strip = true        # simvollar jadvalini oçirib taşlaş

# Har kadrda işlaydigan qism: hajmdan köra tezlik muhim (kadrlar taxminan 25% tezroq, +0,35 MB).
[profile.release.package.weft-ui-runtime]
opt-level = 3
[profile.release.package.tiny-skia]
opt-level = 3
[profile.release.package.tiny-skia-path]
opt-level = 3
```

`strip = true` ham binarni kiçraytiradi, ham nomlarni oçiradi: komponent, xossa va funksiya nomlari native maşina kodiga baribir tuşmaydi, şuning uçun statik analiz uçun öqiladigan heç narsa qolmaydi. Yagona öqiladigan matn — interfeys satrlari, çunki ular ekranda körinişi kerak. Haqiqiy obfuskatsiya (control-flow flattening, satr şifrlaş) binarni kattalaştiradi va sekinlaştiradi, şuning uçun u heç qaçon standart emas; u alohida `weft build --hardened` (0.3) böladi. Standart — tezlik, hajm va optimallik.
