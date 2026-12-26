# Связь с Rust

## Функция для каждого сигнала

Самый короткий способ связать интерфейс: `impl` с функцией для каждого `signal` корня. `#[weft::app]` создаёт структуру и подключает их.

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

- Функция называется как сигнал, но в стиле Rust (`savedAs` — `fn saved_as`), параметры идут в том же порядке. Остальные функции в блоке обычные.
- Сигнал без функции — ошибка сборки, в ней показано, какую строку добавить.
- Обработчик может остаться замыканием: `#[weft::app("ui/app.weft", manual(add))]`, затем `ui.on_add(move |ui, text| ...)`.

### Свои данные в `self`

Перечислите после файла то, что нужно функциям, в виде `имя: Тип`. `App::new` принимает значения:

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

- Функции получают `&self`, поэтому изменяемое значение кладут в `Cell` или `RefCell`: `count: Cell<u32>`.
- Значения освобождаются, когда возвращается `run`, так что соединение или файл закрываются как положено.
- Другим модулям поле видно, только если написать `pub db: Connection`.

Полные примеры: `examples/apps/tasks` хранит задачи в файле, `examples/apps/tasks-sqlite` — в базе SQLite.

## Сгенерированный API

`include_weft!("ui/app.weft")` создаёт `struct App`. Для каждого `property` корня — `x()` и `set_x(v)`, для каждого `signal` — `on_x(...)` и `emit_x(...)`.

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
    ui.on_reset(|ui| ui.set_count(0));   // тяжёлую работу делаем в Rust
    ui.run();
}
```

`root()` даёт доступ ко всему дереву: `find("id")`, `get`/`set` любого свойства. `include_weft!` подхватывает `import`, `components/` и `file(...)`: при изменении любого из этих файлов cargo пересобирает программу.

## Списки и модели

Свойство-список в Rust имеет тип `weft::List<T>`. Любое изменение сразу видно в окне:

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

- `push`, `extend`, `insert`, `set`, `remove`, `clear` меняют список; `len`, `is_empty`, `get`, `to_vec` читают его. Позиция вне списка ничего не меняет.
- `ui.set_tasks(...)` заменяет весь список и принимает всё, что перебирается: `vec!["a", "b"]` для `list<string>`, срез, итератор.
- `model` становится структурой с именем из интерфейса и модели: `App` + `Task` = `AppTask`. Сигналы тоже приносят модели и списки типами Rust (`AppTask`, `Vec<String>`).

## Свой элемент на GPU

`Viewport3D { renderer: "spin" }` рисует ваш Rust-код: `weft::gpu::register_renderer("spin", MyRenderer)` с `impl Renderer3D` (wgpu, свой render pass). Пример — `examples/apps/spin`.

## native-функции (план, 0.3)

Когда чего-то нет в языке или место медленное, функцию можно объявить в `.weft`, а написать на Rust:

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


## Компактная, быстрая сборка

`cargo build --release` уже даёт маленький бинарь (пример `tips` — **6,6 МБ**; GPU добавляет около 3 МБ). Рекомендуемый профиль релиза — компактный и быстрый по умолчанию:

```toml
[profile.release]
opt-level = "z"     # самый маленький код
lto = true          # оптимизация всей программы
codegen-units = 1
panic = "abort"     # без таблиц раскрутки
strip = true        # убрать таблицу символов

# То, что работает на каждом кадре: скорость важнее размера (кадры примерно на 25% быстрее за 0,35 МБ).
[profile.release.package.weft-ui-runtime]
opt-level = 3
[profile.release.package.tiny-skia]
opt-level = 3
[profile.release.package.tiny-skia-path]
opt-level = 3
```

`strip = true` и уменьшает бинарь, и убирает имена: имена компонентов, свойств и функций в нативный машинный код всё равно не попадают, поэтому для статического анализа читаемого ничего не остаётся. Единственный читаемый текст — строки интерфейса, они должны быть на экране. Настоящая обфускация (запутывание потока, шифрование строк) увеличивает и замедляет бинарь, поэтому по умолчанию её нет; она будет отдельным `weft build --hardened` (0.3). По умолчанию — скорость, размер и оптимизация.
