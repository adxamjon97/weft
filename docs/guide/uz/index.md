# Weft

## Bu nima

**Weft** — interfeyslar uçun deklarativ til. QML'ga öxşaş `.weft` fayllarida ekranda *nima* bölişi kerakligini yozasiz: elementlar, xossalar, boğlanişlar, komponentlar. Ma'lumot özgarişini Weft özi kuzatadi va faqat unga boğliq joylarni qayta çizadi.

Yiğişda `.weft` oddiy Rust kodiga aylanadi va natijada bitta kiçik, tez işlaydigan dastur hosil böladi: içida Qt ham, brauzer ham, interpretator ham yöq. Işlab çiqiş paytida öşa fayl `weft run` bilan oçiladi: har saqlaşda oyna yangilanadi, kiritilgan ma'lumotlar yöqolmaydi.

Nomi inglizça *weft* sözidan olingan (rusça «уток», özbekça «arqoq»): bu matoning köndalang ipi, u böylama iplar orasidan ötib, ularni bitta matoga boğlaydi. Til ham xuddi şunday komponentlar, ma'lumot va mantiqni bitta interfeysga boğlaydi.

```weft
Window {
  title: "Counter"
  width: 320
  height: 200
  align: center

  property int count: 0

  Column {
    align: center
    spacing: 12

    Text {
      text: "Value: {count}"
      font.size: 20
    }
    Button {
      text: "+1"
      primary: true
      onClicked: count += 1
    }
  }
}
```

## Texnologiyalar

Weft turli tizimlarning eng yaxşi ğoyalari va sinalgan Rust kutubxonalaridan yiğilgan:

| Qism | Nima işlatiladi | Ğoya qayerdan |
|---|---|---|
| Sintaksis | özining `.weft` tili: elementlar, `property`, `signal`, boğlanişlar, `<=>` | QML |
| Reaktivlik | özining «ingiçka» signallari: faqat özgarişga boğliq narsa qayta hisoblanadi | SolidJS, Slint |
| Joylaşuv | **taffy** orqali Flexbox va Grid, tuşunarli sözlar: `Row`, `Column`, `align`, `grow` | CSS, SwiftUI |
| Matn | **cosmic-text**: şaping, qatorga böliş, kirill; Inter şrifti içida, boşqa yozuvlar va emoji tizim şriftlaridan | — |
| Çiziş | protsessorda **tiny-skia** (hamma joyda işlaydi) | — |
| GPU (ixtiyoriy) | **wgpu**: WGSL şeyderlari va interfeys içida öz 3D'ingiz | Godot, Bevy |
| Oyna va kiritiş | **winit** + softbuffer: Windows, Linux (X11/Wayland), macOS | — |
| Yiğiş | `.weft` kompilyatori → Rust (`include_weft!`), bitta binar fayl | Svelte, Slint |
| Işlab çiqiş | öşa kodning interpretatori, holatni saqlaydigan hot reload | Flutter |
| Loyiha tuzilişi | har komponentga papka, `components/` özi ulanadi, mantiq alohida | Flutter + GetX |
| Muharrir | VS Code: rang beriş, yozayotganda xatolar, takliflar, ▶ Preview | Slint, Flutter |

## Taqqoslaş

Ölçamlar — «tugmali oyna» dasturi, Linux x86_64, release.

| | Weft | Qt / QML | Slint | egui | Flutter | Electron |
|---|---|---|---|---|---|---|
| Interfeys tili | `.weft` (QML kabi) | QML | `.slint` | Rust kodi | Dart kodi | HTML/CSS/JS |
| Dastur hajmi | **6,5 MB** (GPU bilan 9,2 MB) | 30+ MB kutubxonalar | kiçik | 11,9 MB | ~20 MB va undan köp | 100+ MB |
| Yonida nima kerak | heç narsa | Qt kutubxonalari | heç narsa | heç narsa | Flutter dvigateli | içida Chromium |
| Hot reload | ha, holat saqlanadi | qisman | körib çiqiş | yöq | ha | ha |
| Interfeysda şeyderlar va 3D | ha (wgpu) | ha | çeklangan | öz kodingiz bilan | çeklangan | WebGL |
| Yiğişdagi xatolar | ha, cargo kabi | işga tuşganda | ha | ha (Rust) | ha | işga tuşganda |
| Litsenziya | MIT / Apache-2.0 / zlib — tanlov böyiça, bepul | LGPL / tijoriy | GPL / pullik / atributsiya bilan bepul | MIT / Apache | BSD | MIT |

Keyingi versiyalar: [Versiyalar rejasi](09-roadmap.md).

## Weft qayerda işlaydi

| Platforma | Holat |
|---|---|
| Linux (X11 + Wayland), Windows | ✅ native oyna |
| macOS | ⚙️ yiğiladi, bizning maşinada sinalmagan |
| Server / CLI, oynasiz | ✅ headless, Docker (~7 MB) |
| Brauzer (web) | ✅ ekran surati yoki işlaydigan sahifa, bitta HTML-fayl ([Maqsadlar](06-web.md)) |
| Android / iOS | ❌ hali yöq |
| Mikrokontroller / içki ekran | ❌ hali yöq |

Bitta IR'dan öşa kodning özi ikki yöl bilan işlaydi: işlab çiqişda **interpretator** (`weft run` — bir zumda, hot reload, holat saqlanadi) va release uçun **kompilyatsiya qilingan** kiçik binar.

## Statistika va arxitektura

| | |
|---|---|
| Kreytlar | 9 (`weft-schema` … `weft-cli`) |
| Rust kod | ~34 000 qator, testlar bilan |
| Testlar | 270 ga yaqin + `.test.weft` |
| Elementlar | 36 · Kit komponentlari 18 · temalar 4×2 |
| Sözlar (en / ru / uz) | 179 |
| Release binar | 6,5 MB (hisoblagiç) |

Tizim diagrammasi (kreytlar va ularning böğlanişi): [architecture.html](../../architecture.html).

## Misollar

Fayllar `examples` papkasida; istalgani şunday işga tuşadi: `weft run examples/counter.weft`.

<!-- examples -->

Bu qöllanma sayt körinişida ham bor: Weft papkasida `weft docs` uni `site/` ga yozadi. Dasturning özidan yiğiladigan sahifalar faqat öşa yerda: «Elementlar» (barça xossalar turi va standart qiymati bilan), «Komponentlar», «Mavzular» va sözlar jadvali.

Keyingisi: [Boşlaş](01-start.md) → [Qadamma-qadam](02-tutorial.md) → [Til](03-language.md) → [Bir neça fayldan iborat loyiha](04-project.md) → [Weft Studio](07-studio.md).
