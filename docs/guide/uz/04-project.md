# Bir neça fayldan iborat loyiha

## Tuziliş

Flutter + GetX'dagi kabi: har bir komponentning öz papkasi bor, içida uning fayllari.

```
my-app/
  main.weft                  // ilova oynasi
  components/                // import'siz özi ulanadi
    stat_card/
      stat_card.weft         // komponent interfeysi
      stat_card.logic.weft   // mantiq (0.3 versiyadan)
      stat_card.style.weft   // uslublar (0.3 versiyadan)
    badge.weft               // kiçik komponent — şunçaki fayl
  widgets/
    header.weft              // import orqali ulanadi
    layout.weft
  shaders/
    plasma.wgsl
```

## components/ özi ulanadi

`main.weft` yonidagi `components/` papkasidagi barça komponentlar `import`siz mavjud. Komponent papkasida (`stat_card/`) xuddi şu nomdagi fayl (`stat_card.weft`) olinadi; `*.logic.weft` va `*.style.weft` fayllari interfeys hisoblanmaydi.

`components/` içidagi fayl ham loyihaning boşqa barça komponentlarini köradi, şuning uçun uni alohida tekşiriş va köriş mumkin.

## import

```weft
import "widgets/header.weft"                          // fayldagi hamma narsa
import { Toolbar, Footer } from "widgets/layout.weft" // faqat şu komponentlar
import { Sidebar as Menu } from "widgets/layout.weft"  // boşqa nom bilan
import "widgets"                                      // papka: pastga qarang
import "../shared/buttons.weft"                       // yöl — joriy fayldan

Window {
  Header {
    title: "Dashboard"
  }
}
```

Yöl `.weft` bilan töliq yoziladi: nima ulanayotgani darhol körinadi, VS Code'da esa Ctrl+bosiş faylning özini oçadi (`file("shaders/x.wgsl")` va `.json`, `.toml`, `.yaml`, rasmlarga yölli satrlar ham şunday işlaydi). Komponent nomiga (`StatCard`) Ctrl+bosiş uning e'loniga ötadi.

Papkadan nima olinadi:

- papkada uning nomi bilan fayl bölsa (`card/card.weft`) — faqat öşa: bu bitta komponent papkasi;
- aks holda — papkadagi har bir `*.weft` va har bir içki papka xuddi şu qoida böyiça;
- `*.logic.weft` va `*.style.weft` öz `*.weft`i bilan birga ulanadi (0.3 versiyadan), alohida interfeys sifatida olinmaydi.

`{ ... }` bilan fayldan faqat sanab ötilgan nomlar körinadi; öşa faylning boşqa komponentlari körinmaydi (lekin faylning özi ulardan odatdagidek foydalanadi). Bunday nom bölmasa — maslahatli yiğiş xatosi: ``error: `layout.weft` has no component `Tolbar` (did you mean `Toolbar`?)``. `components/`dagi komponentlar `import`siz hamma joyda körinadi. Loyihada bir xil nomli ikki komponent xato; `as` ulardan biriga boşqa nom beradi.

Alohida `use` sözi yöq: mantiq, modellar va funksiyalar (0.3 versiyadan) ham xuddi şunday ulanadi — `import { Users } from "users/users.logic.weft"`.

Import qilinadigan faylda faqat komponentlar bölişi kerak (ildiz elementsiz). Aylanma importlarga ruxsat bor. Import qilingan fayldagi xato öşa faylning nomi va qatori bilan körsatiladi.

## Şeyderlar fayldan

```weft
Shader {
  grow: 1
  p1: speed
  source: file("shaders/plasma.wgsl")
}
```

```wgsl
// shaders/plasma.wgsl
fn shade(in: ShadeIn) -> vec4<f32> {
    let t = in.time * in.params.x;      // in.uv, in.size, in.time, in.params = p1..p4
    let v = sin(in.uv.x * 10.0 + t) + sin(in.uv.y * 12.0 - t);
    return vec4<f32>(0.5 + 0.5 * cos(vec3<f32>(0.0, 2.1, 4.2) + v), 1.0);
}
```

`file("...")` yiğişda fayl matnini qöyadi: tayyor dasturga alohida fayl kerak emas. `weft run` `.wgsl`ni ham kuzatadi: saqlangandan keyin şeyder qayta kompilyatsiya qilinadi. Şeyderdagi xato oynada uning joyida körsatiladi: `line 5: invalid field accessor 'tme'`.

## Bitta komponentni köriş

```weft
// components/stat_card/stat_card.weft oxirida
preview StatCard {
  label: "Visits"
  value: "1280"
  width: 220
}
```

```sh
weft run components/stat_card/stat_card.weft --component StatCard
```

Komponent `preview` blokidagi ma'lumotlar bilan alohida oynada oçiladi va saqlanganda yangilanadi. Oddiy yiğişda `preview` bloklari qatnaşmaydi. VS Code'da har bir `component` va `preview` ustida «▶ Preview» tugmasi bor.
