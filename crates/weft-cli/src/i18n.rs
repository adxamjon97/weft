//! Site languages: Uzbek, Russian and English. Every page of `weft docs` is built once per
//! language into `<out>/<lang>/`; guide pages come from `docs/guide/<lang>/`, the words of the
//! generated pages from the table below (keyed by the Russian text).

use std::cell::Cell;

/// (code, name in that language)
pub const LANGS: &[(&str, &str)] = &[("uz", "Özbekça"), ("ru", "Русский"), ("en", "English")];

thread_local! {
    static LANG: Cell<&'static str> = const { Cell::new("ru") };
}

pub fn set(lang: &'static str) {
    LANG.with(|l| l.set(lang));
}

pub fn lang() -> &'static str {
    LANG.with(|l| l.get())
}

/// The text in the current language (the Russian text itself when it has no translation).
pub fn t(ru: &str) -> String {
    let col = match lang() {
        "uz" => 1,
        "en" => 2,
        _ => return ru.to_string(),
    };
    TEXTS.iter().find(|r| r[0] == ru).map_or_else(|| ru.to_string(), |r| r[col].to_string())
}

/// [Русский, O'zbekcha, English]
const TEXTS: &[[&str; 3]] = &[
    ["Документация", "Hujjatlar", "Docs"],
    ["Обзор", "Umumiy köriniş", "Overview"],
    ["Компоненты", "Komponentlar", "Components"],
    ["Все компоненты", "Barça komponentlar", "All components"],
    ["Примеры", "Misollar", "Examples"],
    ["Все примеры", "Barça misollar", "All examples"],
    ["Поиск…", "Qidiriş…", "Search…"],
    ["Тема", "Mavzu", "Theme"],
    ["Язык", "Til", "Language"],
    ["Ничего не найдено", "Heç narsa topilmadi", "Nothing found"],
    ["Элементы", "Elementlar", "Elements"],
    ["Темы и каталог", "Mavzular va katalog", "Themes and catalog"],
    ["English, русский и o‘zbek", "English, русский va o‘zbek", "English, Russian and Uzbek"],
    ["Запуск с hot reload:", "Hot reload bilan işga tuşiriş:", "Run with hot reload:"],
    [
        "Каждый пример — настоящий файл из <code>examples/</code>; при сборке сайта он компилируется, а картинку рисует сам Weft.",
        "Har bir misol <code>examples/</code> papkasidagi haqiqiy fayl: sayt yiğilayotganda u kompilyatsiya qilinadi, rasmini esa Weft özi çizadi.",
        "Every example is a real file from <code>examples/</code>: it is compiled when the site is built, and Weft itself draws the picture.",
    ],
    ["Добавить в проект", "Loyihaga qöşiş", "Add to your project"],
    [
        "Файл появится в <code>components/{n}/{n}.weft</code> — код ваш, меняйте как нужно. Компонент сразу доступен по имени <code>{c}</code>.",
        "Fayl <code>components/{n}/{n}.weft</code> da paydo böladi. Kod endi sizniki, xohlagança özgartiring. Komponent darhol <code>{c}</code> nomi bilan işlatiladi.",
        "The file appears in <code>components/{n}/{n}.weft</code>: the code is yours, change it as you like. The component is available right away as <code>{c}</code>.",
    ],
    ["Свойства", "Xossalar", "Properties"],
    ["Свойство", "Xossa", "Property"],
    ["Тип", "Tur", "Type"],
    ["По умолчанию", "Standart qiymat", "Default"],
    ["Описание", "Tavsif", "Description"],
    ["Сигналы", "Signallar", "Signals"],
    ["Сигнал", "Signal", "Signal"],
    ["Сигналы: ", "Signallar: ", "Signals: "],
    ["Компоненты (Weft Kit)", "Komponentlar (Weft Kit)", "Components (Weft Kit)"],
    [
        "Готовые компоненты в духе shadcn/ui: это не библиотека, а код, который вы копируете в свой проект командой <code>weft add имя</code> и дальше меняете как хотите. Цвета и скругления берутся из темы (<code>theme.surface</code>, <code>theme.radius</code>…), поэтому компоненты сами подстраиваются под выбранную тему — переключите её вверху страницы. AI-ассистенты получают тот же список через инструмент <code>kit</code> сервера <code>weft mcp</code>. Код можно получить и по-русски: <code>weft add имя --lang ru</code>.",
        "shadcn/ui uslubidagi tayyor komponentlar. Bu kutubxona emas, balki kod: uni <code>weft add nomi</code> buyruği bilan loyihangizga köçirasiz va keyin xohlagança özgartirasiz. Ranglar va burçaklar mavzudan olinadi (<code>theme.surface</code>, <code>theme.radius</code>…), şuning uçun komponentlar tanlangan mavzuga özi moslaşadi. Mavzuni sahifaning yuqorisida almaştirib köring. AI-yordamçilar xuddi şu röyxatni <code>weft mcp</code> serverining <code>kit</code> vositasi orqali oladi. Kodni rusça ham oliş mumkin: <code>weft add nomi --lang ru</code>.",
        "Ready components in the spirit of shadcn/ui: not a library but code you copy into your project with <code>weft add name</code> and then change as you like. Colors and corner radii come from the theme (<code>theme.surface</code>, <code>theme.radius</code>…), so the components follow the selected theme: switch it at the top of the page. AI assistants get the same list through the <code>kit</code> tool of <code>weft mcp</code>. The code is also available in Russian: <code>weft add name --lang ru</code>.",
    ],
    ["авто", "avto", "auto"],
    ["По-русски", "Rusça", "In Russian"],
    ["(только чтение)", "(faqat öqiş)", "(read-only)"],
    ["Ключевые слова", "Kalit sözlar", "Keywords"],
    ["Типы", "Turlar", "Types"],
    ["Значения", "Qiymatlar", "Values"],
    ["Функции", "Funksiyalar", "Functions"],
    [
        "Значения темы (кроме совпадающих со свойствами)",
        "Mavzu qiymatlari (xossalar bilan bir xillaridan taşqari)",
        "Theme tokens (except those named like properties)",
    ],
    ["Обработчики", "Işlovçilar", "Handlers"],
    [
        "Код Weft можно писать на английском (по умолчанию), на русском, как в 1С, или на узбекском. Это один и тот же язык: каждое слово ниже значит одно и то же, а <code>weft fmt --lang en|ru|uz</code> переводит файл целиком. Строки, комментарии и ваши собственные имена остаются как есть. Подробнее — в разделе <a href=\"language.html\">Язык</a>.",
        "Weft kodini inglizça (standart), 1C kabi rusça yoki özbekça yoziş mumkin. Bu bitta til: quyidagi har bir söz uçala tilda bir xil ma'noni bildiradi, <code>weft fmt --lang en|ru|uz</code> esa faylni butunlay ögiradi. Satrlar, izohlar va özingiz bergan nomlar özgarmaydi. Batafsil — <a href=\"language.html\">Til</a> bölimida.",
        "Weft code can be written in English (the default), in Russian, like 1C, or in Uzbek. It is one language: every word below means the same, and <code>weft fmt --lang en|ru|uz</code> rewrites a whole file. Strings, comments and your own names stay as they are. More in <a href=\"language.html\">Language</a>.",
    ],
    [
        "Обработчики своих сигналов и изменений строятся по правилу: <code>onReset</code> → <code>приReset</code>, <code>onCountChanged</code> → <code>приИзмененииCount</code>; для своего свойства <code>счёт</code> — <code>приИзмененииСчёт</code>.",
        "Öz signallaringiz va özgarişlar uçun işlovçilar qoida böyiça tuziladi: <code>onReset</code> → <code>приReset</code>, <code>onCountChanged</code> → <code>приИзмененииCount</code>; özingizning <code>счёт</code> xossangiz uçun — <code>приИзмененииСчёт</code>.",
        "Handlers of your own signals and changes follow a rule: <code>onReset</code> → <code>приReset</code>, <code>onCountChanged</code> → <code>приИзмененииCount</code>; for your own property <code>счёт</code> it is <code>приИзмененииСчёт</code>.",
    ],
    [
        "Блок пишется несколькими способами, их можно смешивать: <code>{ … }</code>, <code>Начало … Конец</code> (или <code>начало … конец</code>), <code>Begin … End</code> и по-узбекски <code>Boşlaş … Tugaş</code>. <code>weft fmt --lang ru</code> пишет <code>Начало … Конец</code>, <code>--lang uz</code> — <code>Boşlaş … Tugaş</code>, <code>--lang en</code> — фигурные скобки.",
        "Blok bir neça xil yoziladi va ularni aralaştiriş mumkin: <code>{ … }</code>, <code>Начало … Конец</code> (yoki <code>начало … конец</code>), <code>Begin … End</code> va özbekça <code>Boşlaş … Tugaş</code>. <code>weft fmt --lang ru</code> <code>Начало … Конец</code> yozadi, <code>--lang uz</code> — <code>Boşlaş … Tugaş</code>, <code>--lang en</code> esa jingalak qavslar.",
        "A block is written in several ways, which can be mixed: <code>{ … }</code>, <code>Начало … Конец</code> (or <code>начало … конец</code>), <code>Begin … End</code> and in Uzbek <code>Boşlaş … Tugaş</code>. <code>weft fmt --lang ru</code> writes <code>Начало … Конец</code>, <code>--lang uz</code> writes <code>Boşlaş … Tugaş</code>, <code>--lang en</code> writes braces.",
    ],
    ["Русский", "Rusça", "Russian"],
    [
        "Эта страница собирается из описания элементов в самом движке (<code>weft-schema</code>), поэтому всегда совпадает с кодом.",
        "Bu sahifa dvigatelning özidagi elementlar tavsifidan (<code>weft-schema</code>) yiğiladi, şuning uçun har doim kod bilan mos keladi.",
        "This page is built from the element descriptions inside the engine (<code>weft-schema</code>), so it always matches the code.",
    ],
    ["Только общие свойства.", "Faqat umumiy xossalar.", "Common properties only."],
    [
        "Встроенные иконки (имя для <code>name</code>), цвет — <code>color</code> или цвет текста темы:",
        "Içki ikonkalar (<code>name</code> uçun nom), rangi — <code>color</code> yoki mavzu matnining rangi:",
        "Built-in icons (the name for <code>name</code>); the color is <code>color</code> or the theme's text color:",
    ],
    ["Общие свойства (у всех элементов)", "Umumiy xossalar (barça elementlarda)", "Common properties (every element)"],
    ["Встроенные функции", "Içki funksiyalar", "Built-in functions"],
    ["Темы и каталог элементов", "Mavzular va elementlar katalogi", "Themes and the element catalog"],
    [
        "Тема задаёт вид всех встроенных элементов: цвета, скругления, обводки. Выбирается у окна: <code>Window { theme: \"material\" }</code>, или при запуске: <code>weft run app.weft --theme fluent-dark</code>. Ниже — каталог (<code>examples/gallery</code>) в каждой встроенной теме; картинки рисует сам Weft при сборке сайта.",
        "Mavzu barça içki elementlarning körinişini belgilaydi: ranglar, burçaklar, çegaralar. U oynada tanlanadi: <code>Window { theme: \"material\" }</code>, yoki işga tuşirişda: <code>weft run app.weft --theme fluent-dark</code>. Quyida katalog (<code>examples/gallery</code>) har bir içki mavzuda; rasmlarni sayt yiğilayotganda Weft özi çizadi.",
        "A theme sets the look of every built-in element: colors, corner radii, outlines. Pick it on the window: <code>Window { theme: \"material\" }</code>, or when starting: <code>weft run app.weft --theme fluent-dark</code>. Below is the catalog (<code>examples/gallery</code>) in every built-in theme; Weft draws the pictures while the site is built.",
    ],
    [
        "Своя тема строится на встроенной и меняет только нужные значения:",
        "Öz mavzungiz içki mavzu asosida quriladi va faqat kerakli qiymatlarni özgartiradi:",
        "Your own theme builds on a built-in one and changes only the values it needs:",
    ],
    ["Значение", "Qiymat", "Token"],
    ["цвет", "rang", "color"],
    ["число", "son", "number"],
];

#[cfg(test)]
mod tests {
    #[test]
    fn every_row_is_translated() {
        for r in super::TEXTS {
            assert!(!r[1].is_empty() && !r[2].is_empty(), "{}", r[0]);
        }
    }
}
