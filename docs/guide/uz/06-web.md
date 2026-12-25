# Maqsadlar

Bitta `.weft` UI, uni yetkazişning uç yöli: native binar, statik veb-sahifa yoki
interaktiv veb-sahifa. Barçasini aynan şu bitta fayl beradi.

| Maqsad | Buyruq | Natija |
|---|---|---|
| Native ilova | `weft build --native app.weft` | kiçik, stripdagi ijroiy fayl |
| Statik veb | `weft build --web app.weft` | bitta mustaqil HTML-fayl (suratdek) |
| Jonli veb | `weft build --web --live app.weft` | brauzerda işlaydigan bitta HTML-fayl |

## Native yiğiş

`weft build --native app.weft` UIni haqiqiy renderer va oyna bilan bitta native
binarga kompilyatsiya qiladi. Release profili standart holda hajm böyiça
optimallaştirilgan: `opt-level = "z"` (layout va çizişda 3), linkovka bosqiçida optimizatsiya,
`panic = "abort"`, va binar stripdagi (strip qilingan).

```sh
weft build --native app.weft
# wrote app (5.2 MB, native release)
```

Opsiyalar:

| Bayroq | Nima qiladi |
|---|---|
| `-o <nom>` | çiqiş binarining nomi (standart — fayl nomining asosi) |
| `--no-svg` | SVG-backendni oliş — SVG va ikonkalar kerak bölmasa ~1 MB kiçikroq |
| `--features a,b` | feature röyxatini özingiz beriş (`window`, `dialogs`, `svg`, `gpu`, `net`, `svg-text`); bayroqsiz `gpu` va `net` dasturga kerak bölganda qöşiladi |
| `--no-build` | faqat cargo-loyihani `.weft-build/` ga yoziş, kompilyatsiya qilmaslik |

```sh
weft build --native app.weft --no-svg -o myapp
# wrote myapp (4.4 MB, native release)
```

Içida bu buyruq faylni va u import qiladigan hamma narsani kiçik cargo-kreytga
nusxalaydi (`.weft-build/` da, manba yonida), uning `main.rs`i bitta qator — `App::new().run()` — va
`cargo build --release` ni işga tuşiradi. Örnatilgan Rust kerak. `weft-ui` kreyti
hali publikatsiya qilinmagan ekan, kreyt topiliş uçun `WEFT_PATH` ni lokal
nusxaga körsating:

```sh
WEFT_PATH=/path/to/weft weft build --native app.weft
```

Siz yuritadigan loyiha uçun (öz `main.rs`i, öz mantiği) `weft new`
dan foydalaning va oddiy `cargo build --release` bilan yiğing — `--native`
`.weft`-fayllarni bir qadamda binarga aylantiriş uçun. `--no-build` esa şu loyihani
qölda davom ettiriş uçun beradi.

## Statik veb

`weft build --web app.weft` ekranni aynan native renderer kabi joylaştiradi va
uni hamma narsa içiga joylangan bitta HTML-fayl qilib yozadi — server ham,
asset ham, JavaScript ham yöq. Bu piksel-ba-piksel surat: previu, sahifadagi
skrinşot, xat yoki kiçik köriniş uçun yaxşi. Bosişlarga javob bermaydi.

```sh
weft build --web app.weft -o app.html
weft build --web app.weft --size 800x600   # oyna ölçamini özgartiriş
```

## Jonli veb

`weft build --web --live app.weft` UIni brauzer özi joylaştirib qayta çizadigan
HTML, CSS va JavaScriptga kompilyatsiya qiladi. Handlerlar, ikki tomonlama
bindinglar, `if` va `for`, öz komponentlari va ularning hosila xossalari
sahifada işlaydi. Joylaşuv — flexbox, şuning uçun oyna bilan birga oqadi.

```sh
weft build --web --live app.weft -o app.html
```

Sahifa faqat farq qilgan elementlarni özgartiradi, şuning uçun fokus, kursor va
ketayotgan ötişlar joyida qoladi. Klaviatura native yiğişdagidek işlaydi: `Tab`
boşqaruv elementlari va `onClicked` bor hamma narsadan ötadi, `Enter` va `Space`
bosadi, oçiq `Dialog` fokusni uşlab turadi va keyin qaytaradi, `Escape`,
funksional tugmalar va `Ctrl`li tugmalar `Window.onShortcut(key)` ga keladi.
Brauzer öz tugmalarini, masalan `Ctrl+R`ni, handler nomini aytmasa
(`key == "Ctrl+R"`), özi bajaradi; `Ctrl+T` va `Ctrl+W` kabilarini heç qaçon
bermaydi.

Element özi haqida aytadigan narsalar binding va handlerlarga native
yiğişdagidek yetib boradi, `for` içida har qatorniki öziniki: `hovered`,
`focused`, `pressed`, joylaşuvdan keyingi `width` va `height`, `scrollY`,
boşqaruv elementidagi matn yoki tanlov. Sahifa faqat dastur öqiydigan narsani
kuzatadi. Öziga bağliq ölçam (`width: width + 1`) bir neça aylanişdan keyin
konsolda ogohlantiriş bilan töxtaydi. Köriniş `Window.theme` dan olinadi; bu
yerda u konstanta bölişi kerak.

`for`ning har bir qatori öz holatiga ega: qator içida handler yoki `<=>`
özgartirgan narsa şu qatorda qoladi. Native yiğişdagidek, holat qiymatga emas,
röyxatdagi joyga tegişli va röyxat qisqarganda yöqoladi. `rowHeight` berilgan
`ListView` sahifada faqat körinib turgan qatorlarni saqlaydi, şartlari
[native](03-language.md) bilan bir xil; boşqa röyxatlarda faqat özgargan
qatorlar qayta çiziladi.

`on...Changed` işlovçilari xossani özgartirgan hodisadan keyin bajariladi, uning
örtasida emas. `CodeEditor`da qator raqamlari, töxtaş nuqtalari, belgilar, `Tab`,
`Enter` va `Ctrl+/` native yiğişdagidek işlaydi; kod ranglari faqat native
yiğişda bor. `ComboBox.open` uçun CSS'ning `:open` selektorini biladigan brauzer kerak.

Sahifa Chrome, Firefox va WebKitGTK'da (Safari dvijogining Linuxdagi körinişi)
sinalgan; Safarining özida sinalmagan.

Hamma narsa bitta faylda, şu bois uni tögridan-tögri oçiş yoki istalgan statik
xostingga qöyiş mumkin. Native backend talab qiladigan elementlar (`Viewport3D`
/ `gpu` va şeyderlar) veb-maqsadga kirmaydi.

## Qaysini tanlaş

- Maşinada işlaydigan ilovani yetkaziş → **native yiğiş** (`--native`, yoki
  haqiqiy loyiha uçun `weft new` + `cargo build --release`).
- Ekranning aniq surati, interaktivsiz → **statik veb**.
- Vebda örnatişsiz interaktiv UI → **jonli veb**.

Keyingisi: [Weft Studio](07-studio.md) → [Rust bilan işlaş](08-rust.md).
