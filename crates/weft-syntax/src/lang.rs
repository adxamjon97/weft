//! Two languages for the same code, like 1C: every keyword, element, property, signal handler,
//! enum value, function and theme token has an English and a Russian name.
//!
//! English is the default and the canonical form: the lexer turns Russian words into English
//! ones, so the rest of the compiler only ever sees English. `translate` goes both ways
//! (`weft fmt --lang ru|en`). The table is one-to-one, so a file survives a round trip.

/// (English, Russian). Case matters: `Text` is an element, `text` a property.
pub const WORDS: &[(&str, &str, &str)] = &[
    // keywords
    ("import", "импорт", "import"),
    ("from", "из", "dan"),
    ("as", "как", "sifatida"),
    ("component", "компонент", "komponent"),
    ("property", "свойство", "xossa"),
    ("signal", "сигнал", "signal"),
    ("preview", "просмотр", "namuna"),
    ("if", "если", "agar"),
    ("else", "иначе", "aks"),
    ("for", "для", "har"),
    ("in", "в", "in"),
    ("return", "возврат", "qaytar"),
    ("true", "истина", "rost"),
    ("false", "ложь", "yolğon"),
    ("self", "этот", "özi"),
    ("parent", "родитель", "ota"),
    ("model", "модель", "model"),
    ("fn", "функция", "funksiya"),
    ("theme", "тема", "tema"),
    ("length", "длина", "uzunlik"),
    ("id", "ид", "id"),
    // types
    ("int", "целое", "butun"),
    ("real", "число", "haqiqiy"),
    ("bool", "булево", "mantiq"),
    ("string", "строка", "satr"),
    ("color", "цвет", "rang"),
    ("list", "список", "röyxat"),
    // elements
    ("Window", "Окно", "Oyna"),
    ("Rectangle", "Прямоугольник", "Törtburçak"),
    ("Row", "Ряд", "Qator"),
    ("Column", "Колонка", "Ustun"),
    ("Grid", "Сетка", "Panjara"),
    ("Text", "Текст", "Matn"),
    ("Button", "Кнопка", "Tugma"),
    ("TextInput", "ПолеВвода", "MatnKiritiş"),
    ("Checkbox", "Флажок", "Belgi"),
    ("Slider", "Ползунок", "Surgiç"),
    ("TextArea", "ПолеТекста", "MatnMaydon"),
    ("CodeEditor", "РедакторКода", "KodMuharriri"),
    ("ComboBox", "ПолеВыбора", "TanlovRöyxat"),
    ("RadioButton", "Переключатель", "Tanlagiç"),
    ("Switch", "Тумблер", "Almaştirgiç"),
    ("ProgressBar", "Прогресс", "Jarayon"),
    ("ScrollView", "Прокрутка", "Aylantirgiç"),
    ("ListView", "Список", "Röyxat"),
    ("TabView", "Вкладки", "Varaqlar"),
    ("Tab", "Вкладка", "Varaq"),
    ("Image", "Картинка", "Rasm"),
    ("Svg", "Вектор", "Vektor"),
    ("Icon", "Значок", "Nişon"),
    ("Canvas", "Холст", "Tuval"),
    ("Shader", "Шейдер", "Şeyder"),
    ("Viewport3D", "Сцена3D", "Sahna3D"),
    // properties
    ("width", "ширина", "eni"),
    ("height", "высота", "böyi"),
    ("minWidth", "минШирина", "minEni"),
    ("minHeight", "минВысота", "minBöyi"),
    ("maxWidth", "максШирина", "maksEni"),
    ("maxHeight", "максВысота", "maksBöyi"),
    ("actualWidth", "фактШирина", "haqiqiyEni"),
    ("actualHeight", "фактВысота", "haqiqiyBöyi"),
    ("grow", "растяжение", "çöziliş"),
    ("margin", "отступ", "taşçeti"),
    ("padding", "поля", "iççeti"),
    ("visible", "видимость", "körinadi"),
    ("opacity", "непрозрачность", "şaffoflik"),
    ("enabled", "доступность", "faol"),
    ("hovered", "наведён", "ustida"),
    ("pressed", "нажат", "bosilgan"),
    ("focused", "вФокусе", "fokusda"),
    ("align", "выравнивание", "tekislaş"),
    ("justify", "распределение", "taqsimlaş"),
    ("spacing", "интервал", "oraliq"),
    ("columns", "колонки", "ustunlar"),
    ("animate", "анимация", "animatsiya"),
    ("animations", "анимации", "animatsiyalar"),
    ("tooltip", "всплывающаяПодсказка", "qalqibIzoh"),
    ("accessibleName", "озвучиваемоеИмя", "aytiladiganNom"),
    ("background", "фон", "fon"),
    ("border", "рамка", "ramka"),
    ("radius", "радиус", "radius"),
    ("font", "шрифт", "şrift"),
    ("size", "размер", "ölçam"),
    ("bold", "жирный", "qalin"),
    ("italic", "курсив", "qiyşiq"),
    ("mono", "моноширинный", "tengEnli"),
    ("text", "текст", "matn"),
    ("textAlign", "выравниваниеТекста", "matnTekislaş"),
    ("wrap", "перенос", "köçiriş"),
    ("selectable", "выделяемый", "tanlanadigan"),
    ("title", "заголовок", "sarlavha"),
    ("value", "значение", "qiymat"),
    ("min", "мин", "min"),
    ("max", "макс", "maks"),
    ("checked", "отмечен", "belgilangan"),
    ("group", "группа", "guruh"),
    ("placeholder", "подсказка", "izoh"),
    ("options", "варианты", "variantlar"),
    ("currentIndex", "текущийИндекс", "joriyIndeks"),
    ("currentText", "текущийТекст", "joriyMatn"),
    ("open", "открыт", "oçiq"),
    ("primary", "основной", "asosiy"),
    ("flat", "плоская", "yassi"),
    ("scrollY", "прокруткаY", "aylanişY"),
    ("separators", "разделители", "ajratgiçlar"),
    ("source", "источник", "manba"),
    ("fit", "масштаб", "moslaş"),
    ("name", "имя", "nom"),
    ("renderer", "отрисовка", "çizgiç"),
    // enum values
    ("start", "вНачале", "boşida"),
    ("center", "центр", "markaz"),
    ("end", "вКонце", "oxirida"),
    ("stretch", "растянуть", "çözilsin"),
    ("between", "между", "orasida"),
    ("around", "вокруг", "atrofida"),
    ("contain", "вместить", "siğsin"),
    ("cover", "покрыть", "qoplasin"),
    ("fill", "заполнить", "töldirsin"),
    ("none", "нет", "heç"),
    // functions
    ("abs", "абс", "absolyut"),
    ("round", "округл", "yaxlit"),
    ("floor", "целаяЧасть", "butunQism"),
    ("sqrt", "корень", "ildiz"),
    ("sin", "син", "sin"),
    ("cos", "кос", "kos"),
    ("log", "лог", "log"),
    ("line", "линия", "çiziq"),
    ("polyline", "ломаная", "siniqÇiziq"),
    ("rect", "прямоуг", "törtburç"),
    ("circle", "круг", "doira"),
    ("stroke", "обводка", "çizgi"),
    // theme tokens
    ("muted", "приглушённый", "xira"),
    ("primaryHover", "основнойНаведён", "asosiyUstida"),
    ("primaryPressed", "основнойНажат", "asosiyBosilgan"),
    ("onPrimary", "наОсновном", "asosiyda"),
    ("surface", "поверхность", "yuza"),
    ("surfaceHover", "поверхностьНаведён", "yuzaUstida"),
    ("surfacePressed", "поверхностьНажат", "yuzaBosilgan"),
    ("shadowLight", "теньСветлая", "soyaYorug"),
    ("shadowDark", "теньТёмная", "soyaToq"),
    ("checkRadius", "радиусФлажка", "belgiRadius"),
    // built-in signal handlers
    ("onClicked", "приНажатии", "bosilganda"),
    ("onToggled", "приПереключении", "almaşganda"),
    ("onEdited", "приРедактировании", "tahrirlanganda"),
    ("onAccepted", "приВводе", "tasdiqlanganda"),
    ("onActivated", "приВыборе", "tanlanganda"),
    ("onChanged", "приСмене", "özgarganda"),
    ("onMoved", "приПеремещении", "suriganda"),
    ("onCloseRequested", "приЗакрытии", "yopilganda"),
    ("onDraw", "приРисовании", "çizilganda"),
    // words of Weft Kit components
    ("Field", "Поле", "Maydon"),
    ("SearchBar", "Поиск", "QidiruvPanel"),
    ("Card", "Карточка", "Kartoçka"),
    ("MediaCard", "КарточкаСКартинкой", "RasmliKartoçka"),
    ("FeatureCard", "КарточкаВозможности", "ImkoniyatKartoçka"),
    ("StatCard", "КарточкаПоказателя", "KörsatkiçKartoçka"),
    ("Alert", "Сообщение", "Xabar"),
    ("Badge", "Метка", "Yorliq"),
    ("Avatar", "Аватар", "Avatar"),
    ("ListItem", "ЭлементСписка", "RöyxatBandi"),
    ("EmptyState", "ПустоеСостояние", "BöşHolat"),
    ("FormGroup", "ГруппаФормы", "FormaGuruhi"),
    ("LoginForm", "ФормаВхода", "KirişFormasi"),
    ("SettingsRow", "СтрокаНастройки", "SozlamaQatori"),
    ("label", "надпись", "yozuv"),
    ("hint", "пояснение", "tuşuntiriş"),
    ("description", "описание", "tavsif"),
    ("subtitle", "подзаголовок", "ostsarlavha"),
    ("icon", "значок", "nişon"),
    ("image", "картинка", "rasm"),
    ("query", "запрос", "sörov"),
    ("kind", "вид", "tur"),
    ("initials", "инициалы", "boşharflar"),
    ("trend", "тренд", "yönaliş"),
    ("email", "почта", "poçta"),
    ("password", "пароль", "parol"),
    ("remember", "запомнить", "eslab"),
    ("error", "ошибка", "xato"),
    ("action", "действие", "amal"),
];

const HANDLER_RU: &str = "при";
const CHANGED_RU: &str = "приИзменении";
// Uzbek handlers are suffix-based: `saqla` + `Da` = `onSave`, `...Özgarganda` = `...Changed`.
const HANDLER_UZ: &str = "Da";
const CHANGED_UZ: &str = "Özgarganda";

/// Synonyms: several words mean the same keyword. They are accepted on input and kept by
/// `weft fmt` (it does not normalize), but `weft fmt --lang` writes the canonical word from WORDS.
/// Each row is (surface, English).
pub const ALIASES: &[(&str, &str)] = &[
    // Uzbek: true / false / if
    ("ha", "true"),
    ("töğri", "true"),
    ("yöq", "false"),
    ("notöğri", "false"),
    ("qaçon", "if"),
    // Russian: true / false / if
    ("да", "true"),
    ("верно", "true"),
    ("неверно", "false"),
    ("когда", "if"),
];

/// Which language a file is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Ru,
    Uz,
}

impl Lang {
    pub fn parse(s: &str) -> Option<Lang> {
        match s {
            "en" | "english" => Some(Lang::En),
            "ru" | "russian" | "рус" => Some(Lang::Ru),
            "uz" | "uzbek" | "o'zbek" | "ozbek" => Some(Lang::Uz),
            _ => None,
        }
    }

    /// The column of WORDS this language uses (English is the key, not a translation).
    fn col(self) -> usize {
        match self {
            Lang::En => 0,
            Lang::Ru => 1,
            Lang::Uz => 2,
        }
    }
}

/// English → the word in `lang` (from WORDS), or `None` if the English word is not in the table.
fn to_lang(word: &str, lang: Lang) -> Option<&'static str> {
    WORDS.iter().find(|w| w.0 == word).map(|w| [w.0, w.1, w.2][lang.col()])
}

/// A non-English word → English: look in the given language's column, then the synonyms.
fn to_en_in(word: &str, lang: Lang) -> Option<&'static str> {
    let c = lang.col();
    WORDS
        .iter()
        .find(|w| [w.0, w.1, w.2][c] == word)
        .map(|w| w.0)
        .or_else(|| ALIASES.iter().find(|(s, _)| *s == word).map(|(_, en)| *en))
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default()
}

fn starts_upper(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_uppercase)
}

/// A name inside a handler (`Count` of `onCountChanged`), translated into English from `lang`.
fn inner_en(name: &str, lang: Lang) -> String {
    let low = lower_first(name);
    upper_first(to_en_in(&low, lang).unwrap_or(&low))
}

/// A name inside a handler, translated from English into `lang`.
fn inner_lang(name: &str, lang: Lang) -> String {
    let low = lower_first(name);
    upper_first(to_lang(&low, lang).unwrap_or(&low))
}

/// Russian word → English; `None` when the word is not Russian Weft (a user's own name).
pub fn to_en(word: &str) -> Option<String> {
    if !word.is_ascii()
        && let Some(en) = ru_to_en(word)
    {
        return Some(en);
    }
    uz_to_en(word)
}

fn ru_to_en(word: &str) -> Option<String> {
    if let Some(en) = to_en_in(word, Lang::Ru) {
        return Some(en.into());
    }
    if let Some(rest) = word.strip_prefix(CHANGED_RU).filter(|r| starts_upper(r)) {
        return Some(format!("on{}Changed", inner_en(rest, Lang::Ru)));
    }
    if let Some(rest) = word.strip_prefix(HANDLER_RU).filter(|r| starts_upper(r)) {
        return Some(format!("on{}", inner_en(rest, Lang::Ru)));
    }
    None
}

fn uz_to_en(word: &str) -> Option<String> {
    if let Some(en) = to_en_in(word, Lang::Uz) {
        return Some(en.into());
    }
    if let Some(rest) = word.strip_suffix(CHANGED_UZ).filter(|r| !r.is_empty()) {
        return Some(format!("on{}Changed", inner_en(rest, Lang::Uz)));
    }
    if let Some(rest) = word.strip_suffix(HANDLER_UZ).filter(|r| !r.is_empty()) {
        return Some(format!("on{}", inner_en(rest, Lang::Uz)));
    }
    None
}

/// English word → Russian; `None` when there is no Russian name for it.
pub fn to_ru(word: &str) -> Option<String> {
    if let Some(ru) = to_lang(word, Lang::Ru) {
        return Some(ru.into());
    }
    let handler = word.strip_prefix("on").filter(|r| starts_upper(r))?;
    if let Some(prop) = handler.strip_suffix("Changed").filter(|p| !p.is_empty()) {
        return Some(format!("{CHANGED_RU}{}", inner_lang(prop, Lang::Ru)));
    }
    Some(format!("{HANDLER_RU}{}", inner_lang(handler, Lang::Ru)))
}

/// English word → Uzbek; `None` when there is no Uzbek name for it.
pub fn to_uz(word: &str) -> Option<String> {
    if let Some(uz) = to_lang(word, Lang::Uz) {
        return Some(uz.into());
    }
    let handler = word.strip_prefix("on").filter(|r| starts_upper(r))?;
    if let Some(prop) = handler.strip_suffix("Changed").filter(|p| !p.is_empty()) {
        return Some(format!("{}{CHANGED_UZ}", lower_first(&inner_lang(prop, Lang::Uz))));
    }
    Some(format!("{}{HANDLER_UZ}", lower_first(&inner_lang(handler, Lang::Uz))))
}

/// The word in the given language (unchanged when it has no name there).
pub fn word_in(word: &str, lang: Lang) -> String {
    match lang {
        Lang::En => to_en(word),
        Lang::Ru => to_ru(word),
        Lang::Uz => to_uz(word),
    }
    .unwrap_or_else(|| word.to_string())
}

/// `{` and `}` written as words, 1C/Pascal style: `Button Begin … End`, `Кнопка Начало … Конец`,
/// `Tugma Boşlaş … Tugaş`. `fmt --lang` writes each language's own block words; English uses braces.
pub const OPEN_WORDS: &[&str] = &["Начало", "начало", "Begin", "Boşlaş", "boşlaş"];
pub const CLOSE_WORDS: &[&str] = &["Конец", "конец", "End", "Tugaş", "tugaş"];

/// The block-open and block-close words of a language (English uses `{` `}`, handled elsewhere).
fn block_words(lang: Lang) -> (&'static str, &'static str) {
    match lang {
        Lang::En => ("{", "}"),
        Lang::Ru => ("Начало", "Конец"),
        Lang::Uz => ("Boşlaş", "Tugaş"),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Piece {
    Word,
    Open,
    Close,
    /// The braces of `import { A } from`, which stay braces.
    ImportBrace,
}

/// Rewrite every Weft word of `src` in `lang`; strings and comments stay as they are.
/// In Russian, blocks are written `начало … конец`; in English, `{ … }`.
pub fn translate(src: &str, lang: Lang) -> Result<String, crate::Diagnostic> {
    let mut pieces = Vec::new();
    collect(src, 0, src.len(), &mut pieces)?;
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for (s, e, kind) in pieces {
        out.push_str(&src[at..s]);
        let text = &src[s..e];
        match (kind, lang) {
            (Piece::Word, _) => out.push_str(&word_in(text, lang)),
            (Piece::Open, Lang::En) => out.push('{'),
            (Piece::Close, Lang::En) => out.push('}'),
            (Piece::Open | Piece::Close, _) => {
                let (open, close) = block_words(lang);
                let word = if kind == Piece::Open { open } else { close };
                if !out.is_empty() && !out.ends_with(char::is_whitespace) {
                    out.push(' ');
                }
                out.push_str(word);
                if src[e..].starts_with(|c: char| !c.is_whitespace()) {
                    out.push(' ');
                }
            }
            (Piece::ImportBrace, _) => out.push_str(text),
        }
        at = e;
    }
    out.push_str(&src[at..]);
    Ok(out)
}

fn collect_idents(src: &str, start: usize, end: usize, out: &mut Vec<(usize, usize)>) -> Result<(), crate::Diagnostic> {
    let mut pieces = Vec::new();
    collect(src, start, end, &mut pieces)?;
    out.extend(pieces.into_iter().filter(|p| p.2 == Piece::Word).map(|(s, e, _)| (s, e)));
    Ok(())
}

fn collect(src: &str, start: usize, end: usize, out: &mut Vec<(usize, usize, Piece)>) -> Result<(), crate::Diagnostic> {
    use crate::lexer::{StrPiece, Tok, lex_range};
    let toks = lex_range(src, start, end)?;
    let mut in_import = false;
    for (i, t) in toks.iter().enumerate() {
        let (s, e) = (t.span.start as usize, t.span.end as usize);
        match &t.tok {
            Tok::Ident(w) => {
                if w == "import" {
                    in_import = true;
                }
                out.push((s, e, Piece::Word));
            }
            Tok::LBrace | Tok::RBrace if in_import => {
                out.push((s, e, Piece::ImportBrace));
                if t.tok == Tok::RBrace {
                    in_import = false;
                }
            }
            Tok::LBrace => out.push((s, e, Piece::Open)),
            Tok::RBrace => out.push((s, e, Piece::Close)),
            Tok::Str(pieces) => {
                if in_import && !toks[..i].iter().any(|t| t.tok == Tok::LBrace) {
                    in_import = false; // `import "x.weft"`
                }
                for p in pieces {
                    if let StrPiece::Expr(sp) = p {
                        collect(src, sp.start as usize, sp.end as usize, out)?;
                    }
                }
            }
            _ => {}
        }
    }
    out.sort_by_key(|p| p.0);
    Ok(())
}

/// The language a file is written in: Russian when any Weft word in it is Russian.
pub fn detect(src: &str) -> Lang {
    let mut words = Vec::new();
    if collect_idents(src, 0, src.len(), &mut words).is_err() {
        return Lang::En;
    }
    let is_uz_block = |w: &str| matches!(w, "Boşlaş" | "boşlaş" | "Tugaş" | "tugaş");
    let is_ru_block = |w: &str| matches!(w, "Начало" | "начало" | "Конец" | "конец");
    // A Uzbek signal is a word that cannot be mistaken for English: a block word, a synonym,
    // or a table word whose Uzbek form differs from its English key (so `radius`, `id` don't count).
    let is_uz_word = |w: &str| {
        is_uz_block(w)
            || ALIASES.iter().any(|(s, en)| *s == w && is_uz_alias(s, en))
            || WORDS.iter().any(|r| r.2 == w && r.2 != r.0)
    };
    let (mut ru, mut uz) = (0u32, 0u32);
    for &(s, e) in &words {
        let w = &src[s..e];
        if is_ru_block(w) || (!w.is_ascii() && ru_to_en(w).is_some()) {
            ru += 1;
        }
        if is_uz_word(w) {
            uz += 1;
        }
    }
    if uz > 0 && uz >= ru {
        Lang::Uz
    } else if ru > 0 {
        Lang::Ru
    } else {
        Lang::En
    }
}

/// Is this alias one of the Uzbek synonyms (not a Russian one)?
fn is_uz_alias(surface: &str, _en: &str) -> bool {
    matches!(surface, "ha" | "töğri" | "yöq" | "notöğri" | "qaçon")
}

/// A compiler message for a Russian file: names in backticks are shown in Russian and the most
/// common phrases are translated.
pub fn localize(message: &str, lang: Lang) -> String {
    if lang == Lang::En {
        return message.to_string();
    }
    let mut out = String::new();
    for (i, part) in message.split('`').enumerate() {
        if i % 2 == 1 {
            out.push('`');
            let names: Vec<String> = part
                .split('.')
                .map(|w| if w.chars().all(|c| c.is_alphanumeric() || c == '_') { word_in(w, lang) } else { w.into() })
                .collect();
            out.push_str(&names.join("."));
            out.push('`');
        } else {
            out.push_str(&phrases(part, lang));
        }
    }
    out
}

const PHRASES: &[(&str, &str, &str)] = &[
    ("did you mean", "может быть,", "balki,"),
    ("unknown theme token", "неизвестное значение темы", "notaniş tema qiymati"),
    ("unknown base theme", "неизвестная базовая тема", "notaniş asosiy tema"),
    ("unknown theme", "неизвестная тема", "notaniş tema"),
    ("unknown function or signal", "неизвестная функция или сигнал", "notaniş funksiya yoki signal"),
    ("unknown property", "неизвестное свойство", "notaniş xossa"),
    ("unknown element", "неизвестный элемент", "notaniş element"),
    ("unknown name", "неизвестное имя", "notaniş nom"),
    ("unknown signal", "неизвестный сигнал", "notaniş signal"),
    ("unknown icon", "неизвестный значок", "notaniş nişon"),
    ("unknown type", "неизвестный тип", "notaniş tur"),
    ("the built-in types are", "встроенные типы:", "içki turlar:"),
    ("this block is never closed; add", "этот блок не закрыт; добавьте", "bu blok yopilmagan; qöşing:"),
    (
        "every block is closed already; remove the extra",
        "все блоки уже закрыты; уберите лишнюю",
        "hamma bloklar yopilgan; ortiqçasini olib taşlang:",
    ),
    ("unexpected character", "неожиданный символ", "kutilmagan belgi"),
    ("a string is written in double quotes", "строка пишется в двойных кавычках", "satr qöş qöştirnoqda yoziladi"),
    ("text is written in quotes:", "текст пишется в кавычках:", "matn qöştirnoqda yoziladi:"),
    ("write it without quotes", "пишите без кавычек", "qöştirnoqsiz yozing"),
    ("has no property", "не имеет свойства", "xossasi yöq"),
    ("has no signal", "не имеет сигнала", "signali yöq"),
    ("has no component", "не имеет компонента", "komponenti yöq"),
    ("has no member", "не имеет члена", "a'zosi yöq"),
    ("is read-only", "только для чтения", "faqat öqiş uçun"),
    ("cannot be inside", "не может быть внутри", "içida bölişi mumkin emas:"),
    ("is set twice", "задано дважды", "ikki marta berilgan"),
    ("is used twice", "используется дважды", "ikki marta işlatilgan"),
    ("is declared twice", "объявлен дважды", "ikki marta e'lon qilingan"),
    ("is reserved", "зарезервировано", "band qilingan"),
    ("is a built-in element name", "— имя встроенного элемента", "— içki element nomi"),
    ("cannot have child elements", "не может содержать элементы", "element saqlay olmaydi"),
    ("takes a number", "принимает число", "son qabul qiladi"),
    ("is not a color", "не цвет", "rang emas"),
    ("argument(s)", "аргумент(ов)", "argument"),
    ("takes", "принимает", "qabul qiladi"),
    ("expected one of:", "ожидается одно из:", "kutilgani:"),
    ("expected", "ожидается", "kutilgani"),
    ("found", "найдено", "topildi"),
    (
        "both branches must have the same type",
        "обе ветви должны быть одного типа",
        "ikki tarmoq bir xil turda böliş kerak",
    ),
    ("cannot apply arithmetic to", "нельзя считать с", "bilan hisoblab bölmaydi"),
    ("cannot compare", "нельзя сравнить", "solıştirib bölmaydi"),
    ("cannot put", "нельзя вставить", "qöyib bölmaydi"),
    ("into text", "в текст", "matnga"),
    ("only a property can be assigned", "присвоить можно только свойство", "faqat xossaga qiymat berib böladi"),
    (
        "only signals and built-in functions can be called",
        "вызвать можно только сигнал или встроенную функцию",
        "faqat signal yoki içki funksiyani çaqirib böladi",
    ),
    (
        "an element is not a value; use one of its properties",
        "элемент — не значение; используйте его свойство",
        "element qiymat emas; uning xossasidan foydalaning",
    ),
    ("handlers do not return values", "обработчики не возвращают значения", "işlovçilar qiymat qaytarmaydi"),
    ("contains itself", "содержит сам себя", "özini özi saqlaydi"),
    ("the file has no root element", "в файле нет корневого элемента", "faylda ildiz element yöq"),
    ("must be inside a", "должна быть внутри", "içida böliş kerak:"),
    ("holds only", "содержит только", "faqat saqlaydi:"),
    ("elements, not", "элементы, а не", "elementlar, emas"),
    (
        "component names start with an uppercase letter",
        "имя компонента начинается с заглавной буквы",
        "komponent nomi katta harf bilan boşlanadi",
    ),
    (
        "element types start with an uppercase letter:",
        "тип элемента начинается с заглавной буквы:",
        "element turi katta harf bilan boşlanadi:",
    ),
    ("is not imported in this file", "не импортирован в этот файл", "bu faylga import qilinmagan"),
    ("add it to", "добавьте в", "qöşing:"),
    ("component", "компонент", "komponent"),
    ("property", "свойство", "xossa"),
    ("already exists on this element", "уже есть у этого элемента", "bu elementda allaqaçon bor"),
    ("links properties of the same type", "связывает свойства одного типа", "bir xil turdagi xossalarni boğlaydi"),
    (" vs ", " и ", " va "),
];

fn phrases(s: &str, lang: Lang) -> String {
    let col = match lang {
        Lang::Ru => 1,
        _ => 2,
    };
    let mut s = s.to_string();
    for row in PHRASES {
        s = s.replace(row.0, [row.0, row.1, row.2][col]);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_one_to_one() {
        for (i, (en, ru, uz)) in WORDS.iter().enumerate() {
            for (en2, ru2, uz2) in &WORDS[i + 1..] {
                assert_ne!(en, en2, "English `{en}` twice");
                assert_ne!(ru, ru2, "Russian `{ru}` twice");
                assert_ne!(uz, uz2, "Uzbek `{uz}` twice");
            }
        }
    }

    #[test]
    fn uzbek() {
        let en = "Window {\n  property int count: 0\n  Button {\n    text: \"+\"\n    primary: true\n    onClicked: count += 1\n  }\n  onCountChanged: log(count)\n}\n";
        let uz = translate(en, Lang::Uz).unwrap();
        assert!(uz.contains("Oyna Boşlaş"), "{uz}");
        assert!(uz.contains("xossa butun count: 0"), "{uz}");
        assert!(uz.contains("asosiy: rost"), "{uz}");
        assert!(uz.contains("bosilganda: count += 1"), "{uz}");
        assert!(uz.contains("countÖzgarganda: "), "{uz}");
        assert_eq!(detect(&uz), Lang::Uz);
        assert_eq!(translate(&uz, Lang::En).unwrap(), en);
        // synonyms map to the same keyword
        assert_eq!(to_en("ha"), Some("true".into()));
        assert_eq!(to_en("töğri"), Some("true".into()));
        assert_eq!(to_en("yöq"), Some("false".into()));
        assert_eq!(to_en("qaçon"), Some("if".into()));
        assert_eq!(to_en("да"), Some("true".into()));
    }

    #[test]
    fn handlers() {
        assert_eq!(to_ru("onClicked").unwrap(), "приНажатии");
        assert_eq!(to_ru("onTextChanged").unwrap(), "приИзмененииТекст");
        assert_eq!(to_en("приИзмененииТекст").unwrap(), "onTextChanged");
        assert_eq!(to_en("приИзмененииСчёт").unwrap(), "onСчётChanged");
        assert_eq!(to_ru("onСчётChanged").unwrap(), "приИзмененииСчёт");
        assert_eq!(to_en("приСброс").unwrap(), "onСброс");
        assert_eq!(to_en("приглушённый").unwrap(), "muted");
        assert_eq!(to_en("счёт"), None);
    }

    #[test]
    fn round_trip() {
        let en = "Window {\n  title: \"Hi {count}\"\n  property int count: 0\n  Button {\n    text: \"+\"\n    onClicked: count += 1\n  }\n  onCountChanged: log(count)\n}\n";
        let ru = translate(en, Lang::Ru).unwrap();
        assert!(ru.contains("Окно Начало"), "{ru}");
        assert!(ru.contains("свойство целое count: 0"), "{ru}");
        assert!(ru.contains("приНажатии: count += 1"), "{ru}");
        assert!(ru.contains("\"Hi {count}\""), "{ru}");
        assert_eq!(detect(&ru), Lang::Ru);
        assert_eq!(translate(&ru, Lang::En).unwrap(), en);
    }

    #[test]
    fn block_words() {
        let a = crate::parse("Window Begin\n  Text Начало text: \"a\" Конец\nEnd\n").unwrap();
        let b = crate::parse("Window {\n  Text { text: \"a\" }\n}\n").unwrap();
        assert_eq!(format!("{a:?}").len(), format!("{b:?}").len());
        let ru = translate("import { A } from \"a.weft\"\nWindow { A {} }\n", Lang::Ru).unwrap();
        assert_eq!(ru, "импорт { A } из \"a.weft\"\nОкно Начало A Начало Конец Конец\n");
    }

    #[test]
    fn messages() {
        let m = localize("unknown property `textt` (did you mean `text`?)", Lang::Ru);
        assert_eq!(localize("`Button` has no property `x`", Lang::Ru), "`Кнопка` не имеет свойства `x`");
        assert_eq!(m, "неизвестное свойство `textt` (может быть, `текст`?)");
    }
}
