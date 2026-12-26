# Til

## Fayl

Faylda bitta ildiz element (odatda `Window`) va, xohlasangiz, öz komponentlaringiz böladi: `component Name: Base { ... }`. Izohlar — `//` va `/* */`. Har bir xossa yangi qatordan yoziladi.

## Elementlar

Içki elementlar:

- joylaşuv: `Window`, `Rectangle`, `Row`, `Column`, `Grid`, `Spacer`, `Divider`, `ScrollView`, `ListView`, `TabView` + `Tab`, `Dialog`, `Navigator` + `Screen`;
- matn va kiritiş: `Text`, `TextInput`, `TextArea` (matnni siçqonça va klaviatura bilan tanlaş — Shift+strelkalar/Home/End, Ctrl bilan sözma-söz, Shift+bosiş, Ctrl/Cmd+A, Ctrl/Cmd+C/X/V bilan nusxa/kesiş/qöyiş; yoziş yoki Backspace tanlangan qismni almaştiradi);
- dastur matni: `CodeEditor` (qator raqamlari, töxtaş nuqtalari, tölqinli belgilar, bekor qiliş; ranglarni Rust'dagi `weft::code::set_highlighter` beradi; heç kim olmagan Ctrl'li va funksional tugmalar `Window.onShortcut(key)` ga keladi);
- tanlaş: `Button`, `Checkbox`, `RadioButton`, `Switch`, `ComboBox`, `Slider`, `ProgressBar`;
- grafika: `Image` (PNG, JPEG, WebP, SVG), `Svg`, `Icon`, `Canvas`, GPU bilan esa `Shader` va `Viewport3D`. Barça xossalar turlari va standart qiymatlari bilan [Elementlar](elements.html) sahifasida.
- ma'lumot va vaqt: `Http` (serverdan oliş), `WebSocket` (jonli ikki tomonlama ulaniş), `Timer` (davriy `onTick`);
- tizim: `FileDialog` (fayllarni tizimning öz oynasida tanlaş).

Ifodada `width`/`height`ni öqiş joylaşuvdan keyingi haqiqiy ölçamni beradi (QML'dagi kabi).

**Klaviatura bilan navigatsiya.** `Tab` / `Shift+Tab` interaktiv elementlar (matn maydonlari, `Button`, `Checkbox`, `Switch`, `RadioButton`, `ComboBox`) örtasida öqiş tartibida, aylanma ravişda fokusni köçiradi; öçirilgan (`enabled: false`) va yaşirin elementlar ötkazib yuboriladi. Matn maydoni bölmagan elementda `Space` yoki `Enter` uning amalini bajaradi (tugmani bosiş, bayroqça yoki svitçni almaştiriş, radiotugmani tanlaş, ComboBox röyxatini oçiş), `Escape` esa fokusni oladi. Siçqonça bosişi ham elementni fokuslaydi. Har bir elementda read-only `focused` xossasi bor, va klaviatura bilan fokuslangan element fokus halqasini çizadi — siçqonça bosişi esa yöq, CSS `:focus-visible` kabi.

## Joylaşuv

Flexbox va Grid ustidan tuşunarli sözlar:

- `Column` — yuqoridan pastga, `Row` — çapdan öngga, `Grid { columns: 3 }` — tör;
- `Window` va `Rectangle` bolalarini yuqoridan pastga teradi, ularda `align: center` ikkala öq böyiça markazlaydi;
- `align` (yönalişga köndalang): `start`, `center`, `end`, `stretch`;
- `justify` (yönaliş böylab): `start`, `center`, `end`, `between`, `around`;
- `grow: 1` — böş joyni egallaş, `spacing` — oraliq, `padding` va `margin` — çekinişlar;
- `wrap: true` — `Row`/`Column` da joy yetmasa bolalar keyingi qatorga ötadi (tugmalar guruhi, teg bulutlari);
- `aspectRatio` eni/böyi nisbatini belgilaydi (masalan 16:9 uçun `1.777`); bitta tomonni bersangiz, ikkinçisi hisoblanadi;
- `clip: true` bolalarni element çegarasiga kesadi (`radius` bölsa — yumaloq) — rasmli kartoçka, avatar.

```weft
Row {
  spacing: 12
  align: center

  Text {
    text: "Speed"
  }
  Slider {
    grow: 1
  }
}
```

## Röyxatlar, tablar, tanlaş

```weft
Window {
  property list<string> people: ["Ann", "Bob", "Carol"]
  property string city

  TabView {
    grow: 1

    Tab {
      title: "People"

      ListView {
        grow: 1                    // uzun röyxat ğildirakça bilan aylantiriladi
        spacing: 8

        for person in people: Text {
          text: person
        }
      }
    }

    Tab {
      title: "Settings"
      spacing: 10

      ComboBox {
        options: ["Tashkent", "Samarkand", "Bukhara"]
        placeholder: "City"
        onActivated(index, text): city = text
      }
      RadioButton {
        text: "Light"
        checked: true
      }
      RadioButton {
        text: "Dark"                 // bitta ota-ona (yoki bitta `group`) tugmalari bir-birini istisno qiladi
      }
      Switch {
        text: "Notifications"
      }
      ProgressBar {
        value: 0.4
      }
      TextArea {
        placeholder: "Notes"         // bir neça qator: Enter — yangi qator
      }
    }
  }
}
```

`ScrollView` — aylantiriladigan `Column`; `ListView` elementlar orasiga ingiçka çiziqlar qöşadi (`separators: false` — çiziqsiz). `grow`li element siqila ham oladi, şuning uçun içidagi uzun röyxat oynani kengaytirmaydi, balki aylantiriladi.

Juda uzun `ListView` uçun `rowHeight` ni bering — virtualizatsiya yoqiladi: har bir qator şu balandlikda böladi va faqat köringan qatorlar quriladi hamda çiziladi, şuning uçun minglab qatorli röyxat tez işlaydi. `rowHeight = 0` (standart) — qatorlar tabiiy balandligini saqlaydi. Röyxatda faqat bitta `for` va uning içida bitta element bölsa, qator birinçi marta köringanda yaratiladi va keyin saqlanadi. Qatorda `visible`, `exit`, `onReady`, `on...Changed`, `@persist` xossasi, `Timer`, `Http`, `WebSocket` yoki `Dialog` bölsa, yoki `for` da `if` filtri bölsa, hamma qatorlar birdan yaratiladi.

## Dialoglar

`Dialog` — oyna ustidagi modal qatlam. `open` rost bölsa, oynani skrim bilan qoraytiradi va mazmunini hammaning ustida markazga joylaydi; skrimga bosişlar yutiladi, şuning uçun ostidagi heç narsa işlamaydi. `open` yolğon bölsa — çizilmaydi va joy egallamaydi.

```weft
Window {
  property bool confirmOpen: false
  Button { text: "Delete…"; onClicked: confirmOpen = true }

  Dialog {
    open: confirmOpen
    Rectangle {
      width: 260; height: 140; color: "#ffffff"; radius: 12
      Column {
        padding: 18; spacing: 14
        Text { text: "This cannot be undone." }
        Row {
          spacing: 8; justify: "end"
          Button { text: "Cancel"; onClicked: confirmOpen = false }
          Button { text: "Delete"; primary: true; onClicked: confirmOpen = false }
        }
      }
    }
  }
}
```

- Dialog kartasini (`Rectangle`/`Column`) `Dialog` içiga qöyiladi; u avtomatik markazlaşadi.
- `open: false` qiluvçi tugma bilan yopiladi. `scrim` qatlam rangini belgilaydi.

## Fayl tanlaş

`FileDialog` fayl tanlaş uçun tizimning öz oynasini oçadi. Özi heç narsa çizmaydi: oynani körsatiş uçun `open`ni bering.

```weft
Window {
  property string chosen

  FileDialog {
    id: picker
    title: "Rasmlarni tanlang"
    extensions: ["png", "jpg"]
    multiple: true
    onAccepted(path): chosen = path      // hammasi: picker.paths
  }

  Button { text: "Oçiş…"; onClicked: picker.open = true }
  Text { text: chosen }
}
```

- `mode`: `"open"` (standart), `"save"` yoki `"folder"`. `fileName` saqlaşda nom taklif qiladi, `directory` qaysi papkadan boşlaşni aytadi, `extensions` nuqtasiz yoziladi.
- Tanlangaç `path` va `paths` özgaradi va `onAccepted(path)` çaqiriladi, bekor qilinsa `onCancelled`. Ikkala holda ham `open` yana yolğon böladi. Bu vaqtda dastur işlaşda davom etadi.
- Weft yöllarni beradi; fayllarni öqiş va yoziş Rust kodingizning işi.
- Linux'da oynani iş stoli portali (`xdg-desktop-portal`), u bölmasa `zenity` körsatadi. Ikkalasi ham bölmasa, `onCancelled` çaqiriladi. Telefonlarda va jonli vebda element heç narsa qilmaydi; brauzerdagi dastur haqida [Maqsadlar](06-web.md#dastur-brauzerda) sahifasiga qarang.
- Rust testlarida tizim örniga `weft::dialogs::answer_with(|request| vec!["/a.png".into()])` javob beradi, keyin `weft::dialogs::pump(app.root())` kerak.
- Bu oynaning kodi, 95 KB atrofida, faqat şu element bor dasturlarga qöşiladi.

## Almaşiş buferi

Matn maydonlari va `CodeEditor` tizim buferi orqali nusxa oladi, kesadi va qöyadi, şuning uçun matn boşqa dasturlarga ötadi va qaytadi. Bir qatorli maydonda qöyilgan matndagi qator uzilişlari böşliqqa aylanadi. Ctrl+Z özgarişni bekor qiladi, Ctrl+Shift+Z yoki Ctrl+Y uni qaytaradi (macOS'da — Cmd); terilgan söz — bitta qadam. Ikki marta bosiş sözni tanlaydi va keyin surilsa, tanlov sözma-söz davom etadi; uç marta bosiş `TextInput` içidagi hamma matnni yoki `TextArea` dagi abzatsni tanlaydi. Tanlovni maydon çetidan taşqariga sursangiz, matn özi aylanadi: siçqonça qança uzoq bölsa, şunça tez; `TextArea` ğildirak bilan ham aylanadi. Home va End qator çetlariga, Ctrl/Cmd bilan esa matn çetlariga olib boradi. Dastur maydonga boşqa matn yozsa, tarix yangidan boşlanadi. `copyText(text)` istalgan işlovçidan nusxa oladi; Rust'da `weft::clipboard::set` va `weft::clipboard::get` bor.

```weft
Button { text: "Yölni nusxalaş"; onClicked: copyText(chosen) }
```

Oyna yöq joyda, ya'ni testlarda va `weft render`da, bufer dastur içida qoladi.

## Navigatsiya

`Navigator` bir vaqtda bitta `Screen` körsatadi. U `name`i `route` bilan mos keladigan ekranni çizadi (mos kelmasa — birinçi ekranni). Ötiş uçun `route`ni özgartiriladi.

```weft
Window {
  property string page: "home"
  Navigator {
    route: page
    Screen {
      name: "home"
      Column { padding: 18; spacing: 12
        Text { text: "Home" }
        Button { text: "Open settings"; onClicked: page = "settings" }
      }
    }
    Screen {
      name: "settings"
      Column { padding: 18; spacing: 12
        Text { text: "Settings" }
        Button { text: "Back"; onClicked: page = "home" }
      }
    }
  }
}
```

- Joriy marşrutni `string` xususiyatida saqlanadi va ekranlarni almaştiriş uçun unga qiymat beriladi.
- «Orqaga» tugmasi uçun oldingi marşrutni boşqa xususiyatda saqlab, uni tiklang.

## Soyalar

`Rectangle`da ikkita soya böla oladi: `shadow` va `shadow2`, har birida `color`, `blur`, `x` va `y` bor. `shadow.inset: true` ikkalasini içkariga buradi, element botiq körinadi. Bir tomondan yoruğlik, ikkinçi tomondan soya yumşoq relyef beradi:

```weft
Rectangle {
  width: 120; height: 60; radius: 14
  color: "#e3e7f1"
  shadow.inset: sunk    // börtgan yoki botiq, bosilsa almaşadi
  shadow.color: "#b4bed2"; shadow.blur: 10; shadow.x: 4; shadow.y: 4
  shadow2.color: "#ffffff"; shadow2.blur: 8; shadow2.x: -3; shadow2.y: -3
  property bool sunk: false
  onClicked: sunk = !sunk
}
```

- `blur` (200 gaça) CSS `box-shadow`dagi bilan bir xil. Soya faqat element atrofida yoki faqat içida çiziladi, tagida emas: şaffof element ortidan körinmaydi.
- Soya juda xira, u tugma yoki maydonning yagona çegarasi böla olmaydi: `border` yoki öz rangini qöşing. Butun oyna: `examples/neumorphism_demo.weft`.
- Bu körinişning tayyor qismlari: `weft add soft-card soft-button soft-field soft-stat`. Ikkala rangni mavzudan oladi: `theme.shadowLight` va `theme.shadowDark` uning fonidan çiqadi, yoki öz `theme`ingizda bering.
- `Button` va `TextInput`dagi `flat: true` ularning foni va ramkasini olib taşlaydi: tagidagi şakl körinadi.

## Animatsiya

`animate <xususiyat>: <ms>` vizual xususiyatni berilgan millisekundlar davomida yangi qiymatiga silliq ötkazadi. Xususiyat qiymati özgargan zahoti element sakrab emas, silliq ötadi.

```weft
Rectangle {
  property bool on: false

  width: 120; height: 70; radius: 10
  color: on ? "#2563eb" : "#e5e7eb"
  opacity: on ? 1.0 : 0.4
  animate color: 300
  animate opacity: 300 easeOut
  onClicked: on = !on
}
```

- Animatsiya qilinadi (joylaşuvga ta'sir qilmaydi): `opacity`, `color`, `background`, `border.color`, `border.width`, `gradient.from`, `gradient.to`, `shadow.color`, `shadow2.color`, `radius`.
- Davomiylik — millisekundlardagi konstanta. Vebda CSS ötişiga aylanadi; statik veb-eksport oxirgi qiymatni körsatadi.
- Davomiylikdan keyin xuddi şu qatorda easing egri çiziğini körsatiş mumkin: `linear` (standart), `easeIn`, `easeOut`, `easeInOut`. U qiymat qanday tezlaşişini belgilaydi. Vebda mos CSS egri çiziğiga aylanadi.

### Enter / exit ötişlari

`enter: <tur> <ms>` element paydo bölganda uni animatsiya qiladi; `exit: <tur> <ms>` esa dinamik `if`/`for` slotidan olib taşlanganda. Tur — `fade`, `slide` (söniş va qisqa vertikal siljiş) yoki `scale` (söniş va biroz kiçikdan kattalaşiş). Ikkalasi ham `animate` kabi ixtiyoriy easing qabul qiladi.

```weft
for item in items: Card {
  enter: fade 250 easeOut
  exit: fade 250 easeIn
}
```

- Çiqişda native renderer elementni daraxtda uşlab turadi (u hamon joylaştiriladi va çiziladi), söniş tugagunça, keyin uni taşlab yuboradi. Söniş tugaşidan oldin qaytib kelsa, çiqiş bekor qilinadi.
- `weft render --time <ms>` soatni körsatilgan millisekundda muzlatadi, bu `enter` örtasidagi kadrni oliş uçun; oddiy `render` esa barqaror (töliq kirib kelgan) holatni körsatadi.
- `Window`dagi `animations: false` bularning hammasini öçiradi: `animate`, `enter` va `exit` natijani darrov körsatadi. Uni dastur sozlamasiga bağlaş mumkin. Agar öquvçining tizimi kamroq harakat söragan bölsa, veb-sahifa buni özi qiladi.
- Vebda (`--web`) `enter` — sahifa yuklanganda CSS animatsiyasi (fade, slide yoki scale). Jonli veb (`--live`) `enter`ni ham, `exit`ni ham körsatadi; tizimida harakatni kamaytirişni söragan odamga ikkalasi ham körsatilmaydi.

### Qalqib çiquvçi izohlar

Har qanday elementda `tooltip` bor: körsatkiç element ustida yarim soniya tursa, yonida qisqa matn paydo böladi. Bosiş, tugma yoki ğildirak uni yaşiradi.

```weft
Button {
  text: "Yuboriş"
  tooltip: "Ctrl+Enter"
}
```

Eng içki elementning izohi körsatiladi, `\n` yangi qator boşlaydi, böş satr esa izoh yöqligini bildiradi. Vebda bu brauzerning oddiy `title`i.

### Ekran öquvçi dasturlar

Ekran öquvçi dastur elementni öz matni bilan ataydi; matni yöq bölsa `tooltip`, maydonni esa `placeholder` bilan ham. `accessibleName` bularning hammasidan ustun: uni faqat ikonkali tugmalarga, surgiçlarga, rasm va grafiklarga, şuningdek matnning özi kam narsa aytadigan joylarga bering.

```weft
Slider {
  accessibleName: "Ovoz balandligi"
}
```

U odam işlatadigan yoki qaraydigan elementlarda bor: tugmalar, maydonlar, almaştirgiçlar, `Image`, `Icon`, `Canvas`, `Rectangle`, `ListView` va boşqalarda, lekin `Text`, `Row` va `Column`da yöq. U ekranda körinmaydi, şuning uçun uni ham tarjima qilişni unutmang. Böş satr öz nomi yöqligini bildiradi.

Sahifalar bu nomlarni özi biladi. Oynadagi dastur ularni tizimga (UI Automation, NSAccessibility, AT-SPI) `accessibility` feature bilan yiğilganda aytadi: `weft-ui = { version = "0.2", features = ["accessibility"] }`. U odatda öçiq, çunki dasturni kattalaştiradi: Linuxda taxminan 1,5 MB, Windowsda 230 KB. U faqat ekran öquvçi dastur söragandan keyin işlaydi. Röyxatning körinmayotgan qatorlari röyxat aylantirilmagunça aytilmaydi.

## Rasmlar va ikonkalar

```weft
Row {
  spacing: 12
  align: center

  Svg {
    source: "images/logo.svg"     // vektor: har qanday ölçam va ekran masştabida tiniq
    width: 48
    height: 48
  }
  Image {
    source: "images/photo.jpg"    // PNG, JPEG, WebP; .svg ham vektor sifatida çiziladi
    width: 120
    height: 80
    fit: cover
    radius: 8                      // yumaloqlaş; radius ≥ yarmi bölsa — doira
  }                                // radius.topLeft/… burçak böyiça ham işlaydi
  Icon {
    name: "search"                // ikonkalar röyxati «Elementlar» sahifasida
    size: 20                      // rangi — mavzu matni rangi yoki `color`
  }
}
```

SVG'dagi `currentColor` `color`dan olinadi, şuning uçun bir rangli SVG-ikonkalar mavzuga özi moslaşadi. Noma'lum ikonka nomi — maslahatli yiğiş xatosi. `svg` funksiyasisiz (kiçik qurilmalar uçun) faqat PNG qoladi. SVG içidagi matn (`<text>`) `svg-text` funksiyasi bilan çiziladi (+≈1 MB); ikonkalar va oddiy rasmlarga u kerak emas.

## Inglizça, rusça va özbekça

Kodni inglizça (standart), 1C kabi rusça yoki özbekça yoziş mumkin. Bu bitta til: har bir kalit söz, element, xossa, işlovçi, mavzu qiymati va funksiyaning har bir tilda nomi bor.

```weft
Окно Начало
  заголовок: "Счётчик"
  свойство целое счёт: 0

  Кнопка Начало
    текст: "Счёт: {счёт}"
    основной: истина
    приНажатии: счёт += 1
  Конец
Конец
```

Blok `{`, `Начало` (`начало`) yoki `Begin` bilan oçiladi va `}`, `Конец` (`конец`) yoki `End` bilan yopiladi — rusça klaviaturada qavslar uçun tilni almaştiriş şart emas. Satrlar içida `{счёт}` avvalgidek qiymat qöyadi.

Özbekçada (yangi lotin alifbosi: `Ö Ğ Ş Ç`), `Boşlaş … Tugaş` bloklari bilan:

```weft
Oyna Boşlaş
  sarlavha: "Hisoblagiç"
  xossa butun hisob: 0

  Tugma Boşlaş
    matn: "Hisob: {hisob}"
    asosiy: ha
    bosilganda: hisob += 1
  Tugaş
Tugaş
```

Bloklar `Boşlaş` bilan oçilib `Tugaş` bilan yopiladi. Özbek işlovçilari qöşimça bilan: `bosilganda` = `onClicked`, öz `onReset` = `resetDa`, `hisob` özgarişi = `hisobÖzgarganda`.

Kod mantiqan tabiiy öqilişi uçun bir neça söz sinonimga ega va siz yozganiça saqlanadi: `true` = `ha` / `rost` / `töğri`, `false` = `yöq` / `yolğon` / `notöğri`, `if` = `agar` / `qaçon` (rusçada `истина` / `да` / `верно`, `если` / `когда`). `weft fmt` siz tanlagan sinonimni saqlaydi; `weft fmt --lang uz` kanonik sözni yozadi.

- `weft fmt --lang uz` faylni özbekçaga (`Boşlaş … Tugaş`), `--lang ru` rusçaga, `--lang en` orqaga qavslarga ögiradi. Satrlar, izohlar va öz nomlaringiz özgarmaydi.
- `weft add card --lang ru` Kit komponentini rusça joylaydi; bayroqsiz — `main.weft` tilida.
- Özbek faylidagi xatolar özbekça: «`Tugma` xossasi yöq `tekst` (balki, `matn`?)»; rus faylida — rusça.
- VS Code faylning tilida taklif qiladi, ustiga kelganda ikkala nomni körsatadi.
- Öz signallaringiz işlovçilari: `приСброс` = `onСброс`, öz xossangiz özgarişi: `приИзмененииСчёт`.
- Sözlarning töliq jadvali — [English, русский va özbek](words.html) sahifasida.

## Xossalar va boğlanişlar

```weft
Window {
  property int count: 0          // int, real, bool, string, color, list<T>
  property string name: "Ann"
  property real volume: 0.5

  Text {
    width: parent.width / 2      // boğlaniş: özi qayta hisoblanadi
    text: "Hello, {name}!"       // satrga qöyiş; \{ — oddiy qavs
    color: #2563eb               // #rgb, #rrggbb, #rrggbbaa, Color.red yoki "white"
  }
  Slider {
    value <=> volume             // ikki tomonlama boğlaniş
  }
}
```

`color` `#rgb`, `#rgba`, `#rrggbb` yoki `#rrggbbaa` (`#` qöştirnoqsiz), nom bilan (`Color.red`
yoki satrda `"white"`), yoki `rgb(…)` / `rgba(…)` bilan yoziladi. `Json { }` içida rang
`"#rrggbbaa"` satri sifatida seriyalanadi. Bir rangdan boşqasini `lighten(c, amt)`,
`darken(c, amt)`, `alpha(c, a)` va `mix(c1, c2, t)` yasaydi (sonlar 0 dan 1 gaça): siçqonça ustiga kelgandagi rang va mavzular uçun qulay.

`Text` `font.size`, `font.bold`, `font.italic`, `font.mono` (harf va raqamlar bir xil enli, JetBrains Mono; qalini yöq), `font.letterSpacing` (harflar orasidagi oraliq, px) va `font.lineHeight` (qator balandligi, px; 0 — ölçamga qarab standart), şuningdek `wrap: true`, `maxLines` (N qatorga qisqartiriş, "…" bilan) va `textAlign` ni qabul qiladi.

`selectable: true` bölsa, matnni siçqonça bilan tanlab, nusxalaş mumkin: suriş, ikki marta bosiş — söz (keyin surilsa, tanlov sözma-söz davom etadi), uç marta bosiş — butun matn, Ctrl/Cmd+A va Ctrl/Cmd+C. Shift+bosiş va Shift+strelkalar/Home/End mavjud tanlovni özgartiradi. Tanlovni `ScrollView` yoki `ListView` çetidan taşqariga sursangiz, içidagi özi aylanadi: siçqonça qança uzoq bölsa, şunça tez. Escape yoki boşqa joyni bosiş tanlovni olib taşlaydi. Tanlov bitta `Text` içida qoladi, Tab unda töxtamaydi, atrofidagi `onClicked` li kartoçka esa avvalgidek bosiladi.

`Rectangle` burçaklarni `radius` bilan yumaloqlaydi; har bir burçakni alohida beriş mumkin — `radius.topLeft`, `radius.topRight`, `radius.bottomLeft`, `radius.bottomRight` (berilmagan burçak `radius` ni meros oladi) — chat pufaklari, segmentlar va kartoçkalar uçun. Çegara — `border.width` + `border.color`, yoki tomon böyiça: `border.top`, `border.right`, `border.bottom`, `border.left` (berilmagan tomon `border.width` ni meros oladi) — jadval va underline input uçun.

Boğlaniş faqat u boğliq narsa özgarganda qayta hisoblanadi. Işlovçidagi tayinlaş (`count = 5`) boğlanişni olib taşlaydi, QML'dagi kabi. Foydalanuvçi özgartirgan element (belgi, slider, yozilgan matn) boğlanişini saqlaydi: `checked: task.done` `task` keyingi marta özgarganda yana ma'lumotga ergaşadi.

## Signallar va işlovçilar

```weft
Window {
  id: root

  property string name
  property int count: 0
  signal saved(string who, int times)

  onCountChanged: root.saved(name, count)   // xossa özgarişiga javob

  Button {
    text: "Save"
    onClicked: root.saved(name, 1)
  }
  TextInput {
    onEdited(text): {
      if text.length > 3 {
        root.name = text
      }
    }
  }
}
```

`onReady` element qurib bölingaç bir marta işlaydi — boşlanğiç holatni sozlaş uçun joy. Istalgan elementda işlaydi va parametr olmaydi.

```weft
Window {
  property int count: 0
  onReady: count = 10             // işga tuşganda bir marta bajariladi
}
```

Operatorlar: `+ - * / %`, `== != < > <= >=`, `&& || !`, `?:`, `.length`, `list[i]`. Funksiyalar: `min`, `max`, `abs`, `round`, `floor`, `ceil`, `sqrt`, `sin`, `cos`, `tan`, `pow`, `atan2`, `sign`, `clamp`, `lerp`, `upper`, `lower`, `trim`, `contains`, `startsWith`, `endsWith`, `indexOf`, `replace`, `repeat`, `substring`, `split`, `fixed`, `range`, `sum`, `avg`, `sorted`, `reversed`, `append`, `without`, `join`, `len`, `first`, `last`, `print`, `log`, `copyText`, `dbg`, `rgb`, `rgba`, `lighten`, `darken`, `alpha`, `mix`; `Canvas`ning `onDraw`ida: `line`, `polyline`, `rect`, `circle`, `fill`, `stroke`.

`contains(list, x)` va `indexOf(list, x)` endi röyxat uçun ham işlaydi (a'zolik va örin), nafaqat matn uçun. `append(list, x)` va `without(list, x)` — elementi qöşilgan/olib taşlangan yangi röyxat qaytaradi; bu bilan töplamni (masalan, `TreeView`ning oçiq papkalari) joyida özgartirmasdan xossada saqlaş mumkin: `open = contains(open, id) ? without(open, id) : append(open, id)`.

## Debug qiliş

Yoziş paytida ikkita element-blok yordam beradi. Ikkalasi ham, har qanday element kabi, katta harf bilan boşlanadi va ikkalasi ham tayyor ilovada körinmaydi:

```weft
Column {
  Assert { count >= 0 }                 // faqat dev'dagi tekşiruv; yolğon bölsa ogohlantiradi
  Debug {                               // faqat debug / dev yiğilişida çiziladi
    Text { text: "count = {count}" }    // satr çop etiş, özgaruvçilarni körsatiş, komponent qöyiş
  }
}
```

- `Debug { … }` öz bolalarini faqat jonli preview'da va debug yiğilişida çizadi; reliz binardan ular butunlay olib taşlanadi. Içiga `Text` yoki butun komponentlarni qöying — işlayotganda satr çop etiş va jonli qiymatlarni kuzatiş uçun.
- `Assert { cond }` / `Assert { cond, "msg" }` şartni dev'da tekşiradi va u yolğon bölsa ogohlantiradi (desktopda terminalga, webda brauzer konsoliga). Heç narsa çizmaydi.
- `// TODO:` komment build vaqtida ogohlantiriş sifatida körsatiladi, şunda tugallanmagan iş körinib turadi. Bu oddiy komment — olib taşlasangiz, eslatma yöqoladi.

## Şartlar va sikllar

```weft
Column {
  if count > 10 {
    Text {
      text: "Big!"
    }
  } else {
    Text {
      text: "small"
    }
  }

  for name, index in names: Text {
    text: "{index}: {name}"
  }
}
```

`for` röyxat yoki son qabul qiladi (`for i in 5`). `if`/`for` içidagi `id` taşqaridan körinmaydi.

Tanasi bitta element bölsa, `:` qavslar örnini bosadi: `for item in items: Text { text: item }` va `if ok: Text { text: "ha" }`. Ikki yoki undan köp bola uçun `{ }` işlating.

`for` oxirida `if` filtri bölişi mumkin — faqat şart rost bölgan elementlar körsatiladi, har bir qolgan element öz asl indeksini saqlaydi:

```weft
for t in todos if t.done: Text { text: t.title }
```

`if` içida aniq bitta bola bölsa, `:` qavslarni olib taşlaydi:

```weft
if description != "": Text {
  text: description
  color: theme.muted
}
```

`else` şu şaklga ergaşadi (`if a: A else: B`, `else if` ham). Öşa `:` handler içidagi bitta
amrli `if` uçun ham işlaydi: `onClicked: if count < 10: count += 1`.

## Qiymat tanlaş: switch

`switch` bir qiymatni variantlar töplamiga soliştirib qiymat tanlaydi. Bu ifoda, şuning
uçun töğridan-töğri boğlanişga tuşadi — `? :` zanjiridan qisqa va ravşanroq:

```weft
color: switch(kind) {
  error:   "#fef2f2"
  warning: "#fffbeb"
  success: "#f0fdf4"
  else:    "#eff6ff"
}
```

- `{ }` ob'ekt kabi `kalit: qiymat` şakli; `weft fmt` qiymatlarni tekislaydi.
- Yalanğoç kalit — enum varianti yoki — `string` qiymat uçun — öşa matn (`error` = `"error"`).
- `else:` — standart qiymat. «Pastga tüşiş» va `break` yöq: har variant bitta qiymat beradi.
- Bitta şox bir neça kalitni qamray oladi: `0, 1, 2: "baby"`.
- `enum` uçun variantlar yiğişda **töliqlik**ka tekşiriladi — kompilyator esdan çiqqan
  variantni aytadi, barça variant qamralganda `else:` şart emas.

```weft
label: switch(justify) {
  start:  "left"
  center: "middle"
  end:    "right"
  between, around: "spread"   // bu qatorsiz yiğiş töxtaydi va nima yetişmasligini aytadi
}
```

## Enumlar

`enum` — nomlangan variantlar töplami: holatni bir neçta ma'lum qiymatdan biri sifatida saqlaşning toza usuli:

```weft
enum Status { todo doing done }

Window {
  property Status state: doing          // tip — enum nomi

  Text {
    text: "{state}"
    color: switch(state) {
      Status.todo:  theme.muted
      Status.doing: theme.primary
      Status.done:  "#16a34a"
    }
  }
  Button { onClicked: state = Status.done }
}
```

- Variantlar nomi böyiça böşliq, yangi satr yoki vergul bilan sanaladi.
- Qiymat `Status.done` deb yoziladi; şu enum ustidan `switch` içida qisqa nom (`done:`) ham işlaydi.
- Enum ustidan `switch` barça variantlarni qamraşi kerak (yoki `else:` qöşiladi) — kompilyator qolib ketganlarini aytadi.

## Mapalar (map)

`map<V>` — satrli kalitlar va `V` turidagi qiymatlar töplami:

```weft
property map<int> scores: { ann: 10, bob: 7 }

property int annScore: scores["ann"]   // 10 — kalit böyiça izlaş
property int howMany:  scores.length   // 2
```

- `{ kalit: qiymat, ... }` şaklida yoziladi; bu map ekanini (JSON matni emas) kontekst turi hal qiladi.
- Qiymat `map[key]` orqali öqiladi; kalit — satr va özgaruvçi bölişi mumkin: `scores[who]`.
- `.length` — yozuvlar soni.

(Öşa `{ ... }` `string` kutilgan joyda JSON satrini beradi — pastga qarang.)

## Modellar (model)

`model` — nomlangan yozuv: turlangan maydonlarning qat'iy töplami.

```weft
model User {
  string name
  int age
  bool admin
}

Window {
  property User u: { name: "Ann", age: 30, admin: true }

  Text { text: "{u.name}, {u.age}" }
  Text { text: u.admin ? "admin" : "user" }
}
```

- Fayl boşida e'lon qilinadi: `model Name { tur maydon ... }` (har bir maydon alohida satrda).
- Qiymat obyekt literali bilan yoziladi; **barça** maydonlar bölişi şart va har biri tur böyiça tekşiriladi. Noma'lum va takroriy maydonlar — xatolik.
- Maydon `u.field` orqali öqiladi, uning turi e'lon qilingani (`u.age` — `int`, `u.name` — `string`). Noma'lum maydon kompilyatsiya vaqtida uşlanadi.
- Model maydoni sifatida oldin e'lon qilingan `model` yoki `enum` işlatilişi mumkin.
- Maydonlar faqat öqiş uçun; birini özgartiriş uçun modelni qayta quring (`u = { ...yangi qiymatlar... }`).

Modellar butun loyiha böylab körinadi (importlar ham), xuddi enumlar kabi.

## JSON

Ikki funksiya qiymatlarni JSON matniga va orqaga ötkazadi — model, map yoki röyxatni saqlaş, `http` orqali yuboriş yoki turlangan holda qayta öqiş uçun:

```weft
model User { string name  int age  bool admin }

Window {
  property User src: { name: "Ann", age: 30, admin: true }
  property string json: toJson(src)          // {"name":"Ann","age":30,"admin":true}
  property User back: fromJson(json)          // User ga qayta öqildi

  Text { text: "{back.name}, {back.age}" }
}
```

- `toJson(qiymat)` har qanday qiymatni (model, map, röyxat, son, bool, satr) JSON satriga aylantiradi.
- `fromJson(matn)` JSON satrini kontekst talab qilgan turga öqiydi — `model`, `map` yoki `list`. Boşqa joyda bu xatolik, aks holda natija turlanmagan bölardi. Notöğri satr böş qiymat beradi.

(Oddiy `string` kutilgan joydagi — model/map emas — obyekt literali töğridan-töğri JSON matni sifatida yoziladi: `property string j: { a: 1 }`.)

## HTTP

`Http` serverdan ma'lumot oladi. Unga `url` bering (ixtiyoriy `method` va `body` ham); u sörovni özi boşlaydi va natijani çiqişlar hamda signallar orqali qaytaradi, şuning uçun interfeys qotib qolmaydi.

```weft
model Repo { string name  int stargazers_count }

Window {
  property Repo repo: { name: "—", stargazers_count: 0 }

  Http {
    id: api
    url: "https://api.github.com/repos/rust-lang/rust"
    onLoaded(body): repo = fromJson(body)   // töğridan-töğri model ga
    onFailed(err):  { }
  }

  Text { text: api.loading ? "yuklanmoqda…" : repo.name }
  Text { text: "★ {repo.stargazers_count}" }
}
```

Kiritişlar: `url`, `method` (standart `"GET"`), `body`, `headers`.
`headers` — `"Kalit: qiymat"` satrlari röyxati; auth tokeni yoki kontent turi uçun:

```weft
Http {
  url: "https://api.example.com/me"
  headers: ["Authorization: Bearer {token}", "Accept: application/json"]
}
```

Boğlaş mumkin bölgan çiqişlar: `loading` (bool, sörov davomida rost), `status` (int HTTP kodi), `response` (javob matni), `ok` (bool, 2xx uçun rost).
Signallar: muvaffaqiyatda `onLoaded(response)`, tarmoq xatosida `onFailed(error)`. `onLoaded` ni `fromJson` bilan juftlang — javobni `model`, `map` yoki `list` ga öqiş uçun. JSON massivi `list<Model>` ga öqiladi va `for` bilan çiziladi — `examples/http_list.weft` ga qarang.

`url` özgarganda sörov qayta işga tuşadi, şuning uçun `url` ni holatga boğlab boşqaring. Mahalliy quriliş fonda, veb esa brauzerning `fetch` orqali oladi.

Rust loyihasida `Http` va `WebSocket` uçun `net` feature kerak: `cargo add weft-ui --features net`. Usiz ular heç narsa qilmaydi. `weft run` va `weft build --native` uni özi yoqadi.

## WebSocket

`WebSocket` jonli ikki tomonlama ulanişni uşlab turadi. Ulaniş uçun `url` bering (`ws://` yoki `wss://`); matn xabar yuboriş uçun `send` ga yangi qiymat bering; `connected` va `message` ni öqing.

```weft
Window {
  property string log
  property string draft

  WebSocket {
    id: sock
    url: "wss://echo.websocket.org"
    onOpened:        log = "ulandi"
    onMessage(text): log = "{log}\n← {text}"
    onClosed:        log = "{log}\nuzildi"
    onError(e):      log = "{log}\nxato: {e}"
  }

  TextInput { text <=> draft; placeholder: "Xabar" }
  Button { text: "Yuboriş"; onClicked: sock.send = draft }
  Text { text: sock.connected ? "onlayn" : "oflayn" }
  Text { text: log }
}
```

Kirişlar: `url`, `send` (qiymat beriş yuboradi; har özgargan qiymat jönatiladi). Çiqişlar: `connected` (bool), `message` (oxirgi kelgan matn). Signallar: `onOpened()`, `onMessage(text)`, `onClosed()`, `onError(error)`. Native quriliş soketni (tungstenite) fon oqimida yuritadi, veb esa brauzerning `WebSocket` dan foydalanadi. Misol `examples/websocket_demo.weft`. Bir xil matnni ketma-ket ikki marta yuboriş uçun uni özgartiring (yuboriş `send` özgarganda işlaydi).

## Timer

`Timer` `running` rost bölsa, har `interval` millisekundda `onTick` ni çaqiradi — soat, polling yoki animatsiya qadamlari uçun.

```weft
Window {
  property int seconds: 0
  property bool running: true

  Timer {
    interval: 1000
    running: running
    onTick(n): seconds = n      // n — tiklar soni
  }

  Text { text: "{seconds}s" }
  Button { text: running ? "Pause" : "Resume"; onClicked: running = !running }
}
```

Kiritişlar: `interval` (ms, standart 1000), `running` (standart true). Çiqiş: `ticks` (int, jami tiklar). Signal: `onTick(count)`. `running` ni false qilsak töxtaydi; true qilsak interval yangidan boşlanadi. Native oyna siklidan, veb esa `setInterval` dan boşqaradi.

## Saqlaş (persistence)

Xossani `@persist` bilan belgilasangiz, uning qiymati saqlanadi va ilova keyingi marta oçilganda tiklanadi:

```weft
Window {
  @persist property int count: 0
  @persist property string name: "friend"

  Text { text: "{count} marta oçildi" }
  Button { text: "+1"; onClicked: count += 1 }
}
```

Qiymat özgarganda saqlanadi va işga tuşganda yuklanadi (saqlangan qiymat bölsa, standart qiymat örniga işlatiladi). Har qanday tur saqlanadi — son, satr, `bool`, `model`, `map` yoki `list` — çunki `toJson`/`fromJson` dagi kabi JSON orqali ötadi. Native quriliş ilova yonida `.weft-state.json` faylini saqlaydi, veb esa brauzerning `localStorage` dan foydalanadi. Har bir xossa öz nomi bilan kalitlanadi, şuning uçun `@persist` xossalariga har xil nom bering.

## Komponentlar

```weft
component Card: Rectangle {
  property string title

  radius: 8
  padding: 12

  Text {
    text: title
    font.bold: true
  }
}

Window {
  Card {
    title: "Hi"
    radius: 4                    // nusxa xossalari komponentnikini almaştiradi
  }
}
```

Komponent içidagi nomlar taşqaridan körinmaydi. Katta komponentlar öz fayl va papkalariga çiqariladi — qarang: [Bir neça fayldan iborat loyiha](04-project.md).

### Içki elementlar örni (`Slot`)

Komponent nusxasi içida yozilgan elementlar odatda uning öz elementlaridan keyin turadi. Ular boşqa joyda turişi uçun öşa yerga `Slot {}` qöying, istalgan çuqurlikda:

```weft
component Card: Column {
  Rectangle { height: 40; /* tepa qism */ }
  Slot {}                               // nusxaning içidagilar şu yerga tuşadi
  Rectangle { height: 30; /* pastki qism */ }
}

Card {
  Text { text: "tepa va pastki qism orasida" }
}
```

`Slot` `if` yoki `for` içida bölişi mumkin emas. `Slot`ga tuşgan element uçun `parent` avvalgidek nusxaning özi.

## Platforma şartlari

`platform` faqat yiğilayotgan platformaning tarmoğini qoldiradi; qolganlari kompilyatsiyada butunlay olib taşlanadi (Rust'dagi `#[cfg]` kabi), şuning uçun boşqa platformalarning kodi dasturga tuşmaydi:

```weft
platform windows {
  Button { text: "Explorer'da oçiş" }
} else platform android or ios {
  Button { text: "Ulaşiş" }
} else platform desktop {
  Button { text: "Papkani oçiş" }
} else {
  Text { text: "—" }
}
```

Nomlar: `windows`, `linux`, `macos`, `android`, `ios`, `web`, `embedded`; guruhlar: `desktop` (windows/linux/macos), `mobile` (android/ios), `client` (serverdan boşqa hammasi). Platformani `weft build --target <name>` yoki `--web` belgilaydi; `include_weft!` uni Cargo maqsadidan oladi. Jonli köriniş va `weft render` şu kompyuterni (desktop) işlatadi.

## Omborlar (umumiy holat)

`store` — butun dastur uçun bitta holat ombori: uni yuqori darajada bir marta e'lon qiling, keyin xossalarini istalgan joydan `Name.prop` deb öqing va özgartiring. Holatni komponentlar xossalari orqali pastga uzatiş kerak bölmaydi.

```weft
store Cart {
  property int items: 0
  property real price: 4.50
}

component Badge: Text {
  text: "{Cart.items} ta — {fixed(Cart.items * Cart.price, 2)}"   // ombordan öqiydi
}

Window {
  Badge {}
  Button { text: "Qöşiş"; onClicked: Cart.items += 1 }              // omborni özgartiradi
}
```

Omborda faqat `property` e'lonlari böladi. Uning xossasini öqiydigan har bir boğlaniş, özgariş qayerda bölişidan qat'i nazar, yangilanadi. Omborlar interpretatorda, native yiğilişda va vebda bir xil işlaydi.

## Oldin köriş (preview)

`@preview` bezaklari komponent ustida turadi va uning nomli misollarini beradi — avval misollar
öqiladi, xuddi spetsifikatsiya kabi. `weft run --component Alert` (va Weft Studio) ularning
hammasini birdan, har biri yorliq bilan körsatadi; ular faqat işlab çiqiş uçun, reliz
yiğilişiga tuşmaydi.

```weft
@preview "Error"   { kind: "error",   title: "Something broke" }
@preview "Warning" { kind: "warning", title: "Careful" }
@preview "Success" { kind: "success", title: "Saved" }
component Alert: Rectangle {
  property string kind: "info"
  property string title: "Note"
  // …
}
```

- Yalanğoç `@preview { … }` (nomsiz) — yagona standart misol.
- `@preview each k in ["error", "warning", "success"] { title: "Alert" }` bitta parametrni bir
  neça qiymat böylab yoyadi — har qiymatga bitta karta.
- Köp variant yoki toza komponent fayli yonidagi `alert.preview.weft`'da turişi mumkin, u yerda
  har biri öz komponentini nomlaydi: `@preview "Error" Alert { kind: "error" }`.

## Mavzular

Barça içki elementlarning körinişini oynaning mavzusi belgilaydi: `weft` (standart), `material`, `fluent`, `cupertino`, har biri `-dark` bilan ham.

```weft
theme Brand: material {
  primary: "#0f766e"
  radius: 6
}

Window {
  theme: Brand             // yalanğoç nom; şuningdek material, fluent, cupertino, …
}
```

Mavzu töğridan-töğri nomlanadi — `theme: Brand`, `theme: material` — qöştirnoqsiz (`"fluent-dark"`
kabi satr ham işlaydi va `-dark` variantni tanlaş uçun kerak). Öz mavzungiz içki mavzu (yoki
özingizning boşqa mavzungiz) asosida quriladi va faqat kerakli qiymatlarni özgartiradi. Mavzu nomi yoki qiymatidagi xato yiğişni maslahat bilan töxtatadi. Elementlar katalogi bilan barça mavzular [Mavzular va katalog](themes.html) sahifasida; işga tuşirişda mavzuni almaştiriş mumkin: `weft run app.weft --theme cupertino-dark`.

Mavzu qiymatlarini öz komponentlaringizda oliş mumkin — `theme.primary`, `theme.surface`, `theme.border`, `theme.muted`, `theme.text`, `theme.radius` va boşqalar. Ular çiziş paytida olinadi, şuning uçun mavzu almaşganda komponent özi qayta böyaladi:

```weft
Rectangle {
  color: theme.surface
  border.width: 1
  border.color: theme.border
  radius: theme.radius
}
```

Imlo xatosi — yiğiş xatosi: «unknown theme token `primry` (did you mean `primary`?)». Şu qiymatlardagi tayyor komponentlar [Komponentlar](kit.html) bölimida, loyihaga qöşiş: `weft add card`.

## Şeyderlar

WGSL şeyderini öz faylida saqlagan ma'qul — qarang: [Şeyderlar fayldan](04-project.md#şeyderlar-fayldan). Qisqasini töğridan-töğri `.weft` içida `"""..."""`da yoziş mumkin (qöyişlar va ekranlaşsiz):

```weft
Shader {
  grow: 1
  p1: speed
  source: """
    fn shade(in: ShadeIn) -> vec4<f32> {
      return vec4<f32>(in.uv, 0.5 + 0.5 * sin(in.time * in.params.x), 1.0);
    }
  """
}
```

## Xatolar

Xatolar yiğişda (`cargo build`), `weft check`da, `weft run` oynasida va VS Code'da — fayl, qator, ustun va maslahat bilan körsatiladi:

```
error: `Text` has no property `txt` (did you mean `text`?)
  --> ui/app.weft:6:5
  |
6 |     txt: "Hi"
  |     ^^^
```
