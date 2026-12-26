# Vositalar

## weft buyruqlari

| Buyruq | Nima qiladi |
|---|---|
| `weft run app.weft` | hot reload'li oyna: loyihaning istalgan fayli saqlanganda qayta yuklanadi, holat saqlanadi |
| `weft run app.weft --component Card` | faqat `Card` komponenti (`preview Card` ma'lumotlari bilan) |
| `weft check app.weft` | işga tuşirmasdan tekşiriş |
| `weft fmt <fayl yoki papka>` | yagona uslubga keltiriş (2 böşliq, qatorda bitta xossa); 120 belgidan uzun qatorlar haqida ogohlantiradi (maslahat, xato emas); `--check` — faqat tekşiriş; `--lang en\|ru\|uz` — kodni şu tilga ögiriş |
| `weft render app.weft -o app.png --scale 2` | oynasiz PNG'ga çiziş; `--size 800x600`, `--time <ms>` — `enter` ötişining bir lahzasi |
| `weft build --native app.weft` | kiçik, stripdagi native binarga kompilyatsiya (qarang [Maqsadlar](06-web.md)) |
| `weft build --native --debug app.weft` | tezkor preview binar: oddiy debug profil (LTO'siz), qayta build ança tez; nightly toolchain'da bölsa Cranelift backend'dan foydalanadi |
| `weft build --web app.weft -o app.html` | ekranni mustaqil statik HTML sahifaga eksport qiladi |
| `weft build --web --live app.weft` | interaktiv sahifa: handlerlar, bindinglar, `if`/`for` brauzerda işlaydi |
| `weft build --browser <folder>` | butun dastur Rust kodi bilan sahifa körinişida, WebAssembly (qarang [Maqsadlar](06-web.md)) |
| `weft gen app.weft App` | yaratilgan Rust kodini körsatiş |
| `weft docs [papka]` | şu saytni yiğiş |
| `weft schema` | elementlar tavsifi JSON'da (muharrirlar uçun) |
| `weft test [papka] [--update] [nom]` | `*.test.weft` fayllaridagi UI-testlar, oynasiz |
| `weft new <name>` | boşlanğiç ilova yaratadi (Cargo loyiha + `ui/app.weft`) |
| `weft add [nom ...] [--force] [--lang en\|ru\|uz]` | tayyor Weft Kit komponentini `components/`ga köçiriş (nomsiz — röyxat) |
| `weft build --target <name> app.weft` | platforma uçun yiğiş (pastdagi «Platformalar»ga qarang) |
| `weft serve app.weft [--port N]` | işlab çiqiş serveri: jonli veb-sahifani beradi, saqlanganda brauzerni yangilaydi |
| `weft targets` | barça yiğiş maqsadlari va ularga nima kerakligi |
| `weft cross-init app.weft` | boşqa tizimlar uçun yiğişga `Dockerfile.cross` va skript yozadi |
| `weft licenses [papka]` | dastur bilan birga beriladigan litsenziya matnlarini yiğiş (pastga qarang) |
| `weft mcp` | AI-yordamçilar uçun MCP-server (pastga qarang) |

## Platformalar

Bitta ilova — hamma platforma. `weft build --target <name> app.weft` `.weft`-faylni quyidagilar uçun yiğadi:

| Maqsad | Natija | Nima kerak |
| --- | --- | --- |
| `desktop` | şu kompyuter uçun dastur | heç narsa |
| `linux` | ELF dastur | `cross` (Docker) yoki rustup maqsadi |
| `windows` | `.exe` | `cross` yoki rustup maqsadi + mingw |
| `macos` | `.app` | Xcode'li Mac (bölmasa faqat tayyorlama) |
| `ios` | statik kutubxona + Xcode loyihasi | Xcode'li Mac (bölmasa faqat tayyorlama) |
| `android` | har ABI uçun `.so` → `.apk`/`.aab` | Android NDK + `cargo-ndk` + Gradle (faqat loyiha fayllari: oyna hali işga tuşmaydi) |
| `web` | mustaqil `.html` | heç narsa (`--web --live` bilan bir xil) |
| `lib` | `cdylib` + `staticlib` + `weft.h` | heç narsa: **Weft istalgan C/C++/Swift/Kotlin ilovasi içida** |
| `all` | `desktop` va `lib`: ular istalgan kompyuterda yiğiladi | heç narsa |

`--target lib` dinamik va statik kutubxona hamda C sarlavha faylini beradi; ilova ularni ulab, `weft_run()`ni çaqiradi. Boşqa tizimlar uçun, örnatilgan bölsa, [`cross`](https://github.com/cross-rs/cross) (Docker) işlatiladi; `weft cross-init` Linux, Windows va Androidni bitta obrazda yiğadigan `Dockerfile.cross` va `weft-cross.sh`ni yozadi. Apple uçun keyingi qadam yozilgan `APPLE.md` bilan tayyorlama yaratiladi: Xcode'li Mac kerak.

## Tayyor dasturning litsenziyalari

Weft va u işlatadigan deyarli hamma narsani sotiladigan yoki yopiq dasturga qöşiş mumkin. Buning evaziga köpçilik litsenziyalar bitta narsani söraydi: ularning matni dastur bilan birga borsin. `weft licenses` dasturga haqiqatan kirgan barça kutubxonalar va iç şriftlar matnlarini yiğadi:

```sh
weft licenses                                   # şu papkadagi Cargo loyihasi
weft licenses app --target x86_64-pc-windows-msvc -o LICENSES.txt
```

`LICENSES.txt`ni dastur yoniga qöying yoki «Dastur haqida» oynasida körsating. `weft build --native ui/app.weft` bilan yiğilgan dasturning loyihasi `ui/.weft-build/app` içida. Litsenziya matni yöq kutubxona ogohlantiriş bilan aytiladi.

## Testlar

Testlar `*.test.weft` fayllarida turadi va oynasiz işlaydi (CI'da ham):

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

| Buyruq | Nima qiladi |
|---|---|
| `mount Name` / `mount "file.weft"` | komponentni (`preview` ma'lumotlari bilan) yoki oynani oçiş; `theme "x"`, `size 400x300` |
| `click "matn"` / `click id` | bosiş: `id` yoki körinib turgan matn böyiça (tugmalar, tablar, röyxat bandlari, `placeholder`) |
| `type "matn"`, `key Enter` | fokusdagi maydonga yoziş; tugmalar `Enter Tab Escape Backspace Delete Left Right Up Down Home End` |
| `scroll "matn" 300` | röyxatni ğildirakça bilan aylantiriş |
| `set count = 5` | xossani beriş (`prop` yoki `id.prop`) |
| `expect count == 2` | xossani tekşiriş: `== != < <= > >=` |
| `expect visible "matn"`, `expect hidden "matn"` | matn ekranda bormi |
| `snapshot "nom"` | rasmni `__snapshots__/nom.png` bilan soliştiriş; farq bölsa yonida `nom.new.png` paydo böladi, qabul qiliş — `weft test --update` |

Natija `cargo test`dagi kabi: `test plus twice makes two ... ok`, ötmagan test uçun esa fayl, qator va sabab. VS Code'da har bir test ustida «▶ Run test» bor, buyruqlardagi xatolar darhol belgilanadi. AI-yordamçilar testlarni `weft mcp` serverining `test` vositasi orqali işga tuşiradi.

## VS Code

Kengaytma `editors/vscode` papkasida. Örnatiş:

```sh
python3 scripts/package-vscode.py
code --install-extension target/weft-*.vsix
```

Nima beradi:

- `.weft` va `.wgsl`ga rang beriş, `"""..."""` içidagi WGSL ham;
- yoziş paytida xatolar, import qilingan fayllarda ham;
- takliflar: elementlar, loyiha komponentlari, joriy element xossalari, `align`/`justify` qiymatlari, funksiyalar;
- ustiga kelganda xossa turlari;
- yölga Ctrl+bosiş (`import "x.weft"`, `file("x.wgsl")`, `"data.json"`) faylni oçadi, komponent nomiga — e'loniga ötadi;
- saqlaşda formatlaş (`weft fmt`), 2 böşliqli çekiniş;
- `Window {` ustida «▶ Run», har bir `component` va `preview` ustida «▶ Preview Card».

`PATH`da `weft` buyruği (yoki `weft.path` sozlamasida uning yöli) bölişi kerak.

## AI-yordamçilar (MCP)

`weft mcp` — [Model Context Protocol](https://modelcontextprotocol.io) serveri. U bilan
Claude Code, Cursor va boşqa yordamçilar Weft'da özlari yozadi: kodni tekşiradi,
natijani rasm sifatida köradi va tugmalarni bosadi.

Claude Code'ga ulaş:

```sh
claude mcp add weft -- weft mcp
```

Server vositalari:

| Vosita | Nima qiladi |
|---|---|
| `check` | fayl, qator, ustun va «did you mean» maslahati bilan xatolar |
| `test` | `*.test.weft`ni işga tuşiriş: nima ötdi, nima ötmadi va nima uçun |
| `render` | oyna yoki bitta komponentning PNG'si, istalgan mavzuda |
| `interact` | tugmani bosiş (`id` yoki matn böyiça), matn yoziş, tugma, xossa beriş → skrinşot va xossa qiymatlari |
| `kit` | tayyor Weft Kit komponentlari: röyxat, xossalar va kod |
| `fmt` | kodni uslubga keltiriş; `lang` — inglizça, rusça yoki özbekçaga ögiriş |
| `schema` | barça elementlar, xossalar, turlar, signallar, mavzular va tillarning sözlar jadvallari |
| `components` | loyiha komponentlari va ularning fayllari |
| `docs` | şu hujjatlar Markdown'da |

`interact` misoli: `{"path": "counter.weft", "actions": [{"click": "+"}], "read": ["count"]}`
skrinşot va `{"count": "1"}` qaytaradi.

MCP'siz modellar uçun hujjatlar saytida `llms.txt` (mundarija) va
`llms-full.txt` (barça hujjatlar bitta faylda) bor.
