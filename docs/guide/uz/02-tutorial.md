# Qadamma-qadam

Bu yerda bitta kiçik dastur böş papkadan tekşirilgan dasturgaça yiğiladi: çoyçaqa kalkulyatori. Har bir qadam tilning bitta ğoyasini qöşadi. Tayyor loyiha `examples/tips` da, uning testlari Weft'ning har bir tekşiruvida işga tuşadi, şuning uçun kod yozilganidek işlaydi.

Qöllanma ikki qismdan iborat. Birinçisi — tilning özida işlaş: fayllar, matn muharriri va `weft` buyruği. Ikkinçisi — keyingi qadam, muhitda işlaş: [Weft Studio](07-studio.md), u yerda öşa fayllar vizual va AI yordamçi bilan tahrirlanadi.

## Birinçi qism: til

### 1. Loyiha va oyna

Loyiha — bu `main.weft` bor papka. Uni yarating va jonli körinişni işga tuşiring:

```sh
mkdir tips && cd tips
weft run main.weft
```

`main.weft` hali yöq, köriniş ham şuni aytadi. Faylga oyna yozib saqlang, köriniş özi yangilanadi:

```weft
Window {
  title: "Tips"
  width: 420
  height: 320
  padding: 20
}
```

Element gapdagidek katta harf bilan boşlanadi. Har bir xossa öz qatorida, 2 böş joy çekiniş bilan.

### 2. Holat va boğlanişlar

Dastur uçta sonni eslab qoladi. `property` — holatning bir qismi, boğlaniş esa (satr içidagi `{...}` yoki istalgan ifoda) holat özgarganda özi qayta hisoblanadi:

```weft
Window {
  title: "Tips"
  width: 420
  height: 320
  padding: 20

  property real bill: 40
  property real percent: 10
  property int people: 2

  Column {
    spacing: 14

    Slider {
      max: 500
      value <=> bill
    }
    Text {
      text: "Each pays {round(bill * (1 + percent / 100) / people)}"
    }
  }
}
```

`value <=> bill` — ikki tomonlama boğlaniş: surgiç `bill` ni özgartiradi, `bill` özgarsa surgiç siljiydi.

### 3. Işlovçilar

Tugmalar holatni `onClicked` da özgartiradi. Bu qatorni `Column` içiga, `Slider` ostiga qöşing:

```weft
Row {
  spacing: 8
  align: center

  Text {
    text: "People: {people}"
    grow: 1
  }
  Button {
    text: "−"
    onClicked: people = people > 1 ? people - 1 : 1
  }
  Button {
    text: "+"
    primary: true
    onClicked: people += 1
  }
}
```

### 4. Öz komponentingiz

Summa qatori va çoyçaqa qatori bir xil: yozuv, surgiç va son. Takrorlanadigan tuzilma komponentga aylanadi. Uni `components/amount_row.weft` ga qöying. `components/` dagi fayllar `import` siz özi topiladi:

```weft
component AmountRow: Row {
  property string label
  property real value
  property real max: 100

  spacing: 12
  align: center

  Text {
    text: label
    width: 90
  }
  Slider {
    grow: 1
    max: max
    value <=> value
  }
  Text {
    text: "{round(value)}"
    width: 40
  }
}
```

Endi `main.weft` uni ikki marta işlatadi:

```weft
AmountRow {
  label: "Bill"
  max: 500
  value <=> bill
}
AmountRow {
  label: "Tip, %"
  max: 30
  value <=> percent
}
```

Komponentni alohida köriş: `weft run main.weft --component AmountRow`.

### 5. Kit'dan tayyor komponent

Natija kartoçkada çiroyliroq körinadi. Uni [Komponentlar](kit.html) dan oling:

```sh
weft add stat-card
```

Fayl `components/stat-card/` da paydo böladi. U sizniki, uni özgartiriş mumkin. Oynada işlating:

```weft
StatCard {
  label: "Each pays"
  value: "{round(bill * (1 + percent / 100) / people)}"
  change: percent >= 15 ? "generous" : ""
}
```

### 6. Tema

Öz temangiz faqat keraklisini özgartiradi. Içki elementlar va Kit komponentlari unga ergaşadi:

```weft
theme Brand: weft {
  primary: "#0f766e"
  radius: 10
}

Window {
  theme: "Brand"
}
```

Boşqa temalar — kodni özgartirmasdan: `weft run main.weft --theme material-dark`.

### 7. Butun dastur

```weft
theme Brand: weft {
  primary: "#0f766e"
  radius: 10
}

Window {
  title: "Tips"
  width: 420
  height: 320
  padding: 20
  theme: "Brand"

  property real bill: 40
  property real percent: 10
  property int people: 2

  Column {
    spacing: 14

    AmountRow {
      label: "Bill"
      max: 500
      value <=> bill
    }
    AmountRow {
      label: "Tip, %"
      max: 30
      value <=> percent
    }
    Row {
      spacing: 8
      align: center

      Text {
        text: "People: {people}"
        grow: 1
      }
      Button {
        text: "−"
        onClicked: people = people > 1 ? people - 1 : 1
      }
      Button {
        text: "+"
        primary: true
        onClicked: people += 1
      }
    }
    StatCard {
      label: "Each pays"
      value: "{round(bill * (1 + percent / 100) / people)}"
      change: percent >= 15 ? "generous" : ""
    }
  }
}
```

### 8. Testlar

Test oynasiz tugmalarni bosadi va ekranda nima borligini tekşiradi. Uni `tips.test.weft` deb saqlang:

```weft-test
test "two people split the bill" {
  mount "main.weft"
  expect visible "Each pays"
  expect visible "22"
  click "+"
  expect people == 3
  expect visible "15"
}

test "a big tip is marked" {
  mount "main.weft"
  set percent = 20
  expect visible "generous"
}
```

```sh
weft test
weft fmt . --check
```

```out
running 2 test(s) in ./tips.test.weft
test two people split the bill ... ok
test a big tip is marked ... ok

test result: ok. 2 passed; 0 failed
```

### 9. Rusça yoki özbekça

Öşa dasturni boşqa tilda yoziş mumkin. `weft fmt --lang ru .` fayllarni rusçaga ögiradi (`Окно Начало … Конец`), `--lang en` — orqaga. Sizning nomlaringiz va satrlaringiz özgarmaydi. Qarang: [Til](03-language.md#inglizça-rusça-va-özbekça).

### 10. Dastur

`weft render main.weft -o tips.png` oynani rasmga çizadi. `weft build --native main.weft -o tips` şu fayl va u işlatadigan hamma narsadan dastur yasaydi: bitta kiçik bajariladigan fayl (Rust örnatilgan bölişi kerak; birinçi relizgaça `WEFT_PATH` Weft papkasi qayerdaligini aytadi, qarang: [Boşlaş](01-start.md#rustdagi-dastur)). Rustda öz kodingizni qöşiş uçun fayllarni Rust loyihasiga ulang (qarang: [Rust](08-rust.md)).

### 11. AI yordamçi bilan

`weft mcp` yordamçiga sizdagi asboblarning özini beradi: tekşiriş, çiziş, bosiş, testlar va Kit komponentlari. Bir marta ulang (`claude mcp add weft -- weft mcp`) va oddiy sözlar bilan sörang: «valyuta almaştirgiçi va unga test qöş». Qarang: [Vositalar](05-tools.md#ai-yordamçilar-mcp).

## Ikkinçi qism: muhit

1–11 qadamlar matn muharriri va terminaldan foydalanadi. [Weft Studio](07-studio.md) — keyingi qadam. U öşa papkani oçadi: 1C Konfiguratoridagi kabi loyiha daraxti, vizual muharrir, barça temalar va tillarda birdaniga köriniş va AI paneli. U yerda qilingan hamma narsa öşa `.weft` fayllarga yoziladi, şuning uçun Studio, VS Code va terminal örtasida istalgan payt ötiş mumkin.
