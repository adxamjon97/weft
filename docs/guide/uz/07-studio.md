# Weft Studio

> **0.3–0.4 versiyalarga rejalaştirilgan.** Bu sahifada Studio qanday bölişi yozilgan. Ungaça [VS Code va `weft` buyruğidan](05-tools.md) foydalaning.

Weft Studio — Weft'ning öz muhiti, 1C uçun Konfigurator va EDT kabi. U Weft'ning özida yozilgan, şuning uçun kiçik va tez dastur, web tayyor bölgaç brauzerda ham oçiladi. Studio VS Code va terminal bilan bir xil loyiha papkasida işlaydi: har bir özgariş öşa `.weft` fayllarga yoziladi, ular örtasida istalgan payt ötiş mumkin.

Studio boşqa platformalarning eng yaxşi ğoyalarini oladi:

| Qayerdan | Ğoya |
|---|---|
| 1C Konfigurator | loyiha daraxti: oynalar, komponentlar, modellar, temalar, resurslar; tanlanganining xossalari panelda |
| 1C EDT | yoziş paytida tekşiruv, tez tuzatişlar, loyiha böyiça qidiruv, git |
| Qt Designer, Figma | elementlarni kanvasga sudrab taşlaş, joylaşuv va çekinişlar inspektorda |
| Xcode SwiftUI previews | bitta oyna birdaniga bir neça ölçam, tema va tilda |
| Flutter DevTools | işlayotgan dasturda element tanlansa, koddagi qatori oçiladi; hot reload |
| Claude Code, Cursor | loyihani köradigan va uni öşa asboblar bilan özgartiradigan AI yordamçi |

## Oyna

- **Loyiha** çapda: oynalar, komponentlar (`components/`), temalar, rasmlar, şeyderlar va testlar daraxti. Xatolar töğridan-töğri daraxtda belgilanadi.
- **Kanvas** markazda: tanlangan oyna yoki komponent, jonli. Bosiş elementni tanlaydi, sudraş siljitadi.
- **Inspektor** öngda: tanlangan elementning xossalari turlari va standart qiymatlari bilan, tema tokenlari rang tanlagiçda, joylaşuv (`align`, `justify`, `spacing`, `padding`) tugmalar bilan.
- **Kod** kanvas ostida yoki yonida: öşa fayl matn körinişida. Kanvasda tanlaş qatorlarni belgilaydi, koddagi kursor elementni tanlaydi.
- **Körinişlar**: öşa ekran bir neça ölçam (telefon, planşet, kompyuter), tema (yoruğ va qoronği) va tilda.
- **AI**: tanlanganga boğlangan chat paneli.

## Vizual muharrir

- Elementni palitradan (içki elementlar va [Komponentlar](kit.html)) kanvasga yoki daraxtga sudrab taşlang.
- Siçqonça yoki tugmalar bilan siljiting, örang («Row içiga qöy»), oçing, nusxalang va öçiring.
- Inspektorda xossani özgartiring — koddagi qator ham özgaradi.
- **Ikki tomonlama sinxronlaş.** Studio kodni `weft fmt` kabi yozadi: 2 böş joy, har qatorda bitta xossa. U fayl tilini (inglizça, rusça yoki özbekça), siz tanlagan sözlarni (`ha`, `rost` yoki `töğri`) va izohlarni saqlaydi. Koddagi özgariş darhol kanvasda, kanvasdagisi kodda körinadi.
- **Komponentga çiqariş.** Daraxtning bir qismini belgilab «Komponent qiliş» ni tanlang: Studio `components/<nom>.weft` yaratadi, özgaruvçi qiymatlarni xossaga aylantiradi va komponentni joyiga qöyadi. Tuzilma takrorlansa yoki juda çuqur içma-iç bölsa, buni özi ham taklif qiladi — şu loyihada ham, fayllar orasida ham.
- Boğlanişlar va işlovçilar inspektorning özida matn sifatida, maslahatlar va xatolar bilan tahrirlanadi.

## AI bilan işlaş

AI paneli tanlangan narsa bilan işlaydi: element, komponent, fayl yoki butun loyiha. U `weft mcp` dagi asboblarning özidan foydalanadi (tekşiriş, çiziş, bosiş, testlar, Kit), şuning uçun natijani rasm sifatida köradi va öz işini tekşiradi.

- **Sözlardan ekran:** «poçta, parol va „Meni eslab qol“ almaştirgiçi bor kiriş formasi».
- **Rasmdan ekran:** eskiz yoki skrinşotni taşlang — Studio undan Kit komponentlari va tema tokenlari bilan Weft kodi yasaydi.
- **Tanlanganni özgartiriş:** «buni kartoçka qil», «öngga tekisla», «böş holat qöş».
- **Xatoni tuşuntiriş va tuzatiş:** daraxtdagi xato yordamçiga fayli va qatori bilan boradi.
- **Çiqariş va tartibga soliş:** takrorlanadigan kodni topib, undan komponentlar yasaş.
- **Tarjima:** kodni rusça yoki özbekçaga va orqaga, interfeys satrlarini uç tilga.
- **Test yoziş:** körinişda qölda qilganingizdan («testni yozib ol»).
- **Dizayn tekşiruvi:** kontrast, çekinişlar, bosiladigan joylar ölçami, barça temalarda bir xil köriniş — muammolar kanvasda belgilanadi.

AI'ning har bir özgarişi `.weft` fayllar diff'i sifatida keladi. Uni kanvasda köriş, qabul qiliş yoki git'dagi kabi bekor qiliş mumkin. Yordamçi — sizning tanlovingiz: Claude yoki MCP orqali boşqa istalgan model, yoki lokal model.

## Debug

- **Işlayotgan dastur inspektori:** işlab turgan oynada elementni tanlang va uning xossalarini, ular qaysi boğlanişdan kelişini va koddagi qatorini köring.
- Holatni saqlaydigan **hot reload**, hozir `weft run` dagi kabi.
- **Hodisalar:** qaysi signal işladi, qaysi işlovçi bajarildi va qaysi xossalar özgardi.
- Web versiyada har bir elementda `fayl:qator` bor, şuning uçun brauzer DevTools ham `.weft` kodiga olib boradi.

## Loyiha va jamoa

- Git: `.weft` fayllarning özgarişlari, tarixi va soliştiruvi, rasm körinişida ham (oldin va keyin).
- Butun loyiha böyiça tekşiruvlar va testlar, tez tuzatişlar bilan.
- Körib çiqiş uçun barça temalarda ekran suratlari.

Keyingisi: işlar tartibi — [Versiyalar rejasi](09-roadmap.md) da.
