# Boşlaş

## Örnatiş

[Rust](https://rustup.rs) 1.92 yoki yangiroği kerak. Weft papkasida:

```sh
cargo install --path crates/weft-cli
```

Birinçi relizdan keyin papka kerak emas: `cargo install weft-ui-cli`. (crates.io'dagi `weft` va `weft-cli` nomlari boşqa loyihalarniki.)

`weft` buyruği paydo böladi. VS Code kengaytmasi: [Vositalar](05-tools.md#vs-code).

**Docker** — bitta kiçik obraz (≈7 MB, `scratch` ustidagi statik binar fayl, oynasiz va GPU'siz): `check`, `fmt`, `test`, `render`, `docs`, `mcp`.

```sh
docker build -f docker/Dockerfile -t weft .
docker run --rm -v "$PWD:/app" weft test
docker run --rm -i -v "$PWD:/app" weft mcp        # AI-agentlar uçun MCP-server
```

`docker/Dockerfile.dev` — öşa `weft` va qöşimça Rust, ilovalarni konteyner içida yiğiş uçun.

**NixOS / Nix** — ildizda `flake.nix`:

```sh
nix run .                     # oynali weft (Wayland, X11, Vulkan ulangan)
nix build .#headless          # oynasiz, serverlar va CI uçun
nix develop                   # Rust, rust-analyzer, Node va oyna kutubxonalari
```

Oynasiz (`cargo install --path crates/weft-cli --no-default-features`) `weft run`dan boşqa hamma buyruqlar işlaydi.

## Birinçi dastur

`hello.weft` yarating:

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

Jonli körişni işga tuşiring:

```sh
weft run hello.weft
```

Oyna darhol oçiladi. Faylni özgartirib saqlang: oyna bir neça millisekundda yangilanadi, kiritilgan matn saqlanib qoladi. Faylda xato bölsa, oynada uning matni qator raqami bilan çiqadi.

## Rust'dagi dastur

`weft new hello` tayyor loyiha yaratadi: `Cargo.toml`, `src/main.rs` va `ui/app.weft`. Birinçi relizgaça Weft papkasi qayerdaligini ayting, loyiha Weftni öşa yerdan oladi:

```sh
WEFT_PATH=/path/to/weft weft new hello
cd hello
cargo run
```

Öz loyihangizda:

```rust
// Cargo.toml: weft-ui = { path = ".../weft/crates/weft" }
weft::include_weft!("ui/hello.weft");   // -> struct Hello

fn main() {
    let ui = Hello::new();
    ui.set_name("Weft");
    ui.run();
}
```

Windows uçun `main.rs` boşiga `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` qatorini qöying, aks holda oyna yonida konsol oçiladi. `weft new` va `weft build` buni özi qiladi.

`cargo build --release` `.weft`ni Rust kodi kabi qattiq tekşiradi: interfeysdagi xato yiğişni töxtatadi va fayl, qator, ustun bilan körsatiladi.

## Kod uslubi

- Çekiniş — **2 böşliq**, tab işlatilmaydi.
- Har qatorda bitta xossa; qator oxirida `;` kerak emas.
- Nomlar töliq sözlar bilan: `u` emas, `user`; `c.items` emas, `Users.items`. Kod inglizça, rusça yoki özbekça yoziladi — qarang: [Til](03-language.md).
- `import` yöllari kengaytmasi bilan töliq yoziladi: `import { Header } from "widgets/header.weft"`.
- `weft fmt` fayllarni şu uslubga keltiradi, VS Code buni saqlaşda qiladi.
