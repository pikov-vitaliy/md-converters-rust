use super::{Cells, MAX_CELLS, MAX_MARKDOWN, Result, table, table_too_large};
use crate::locale::Topic;
use crate::locale::{Language, Message};
use encoding_rs::{Encoding, WINDOWS_1251};
use htmd::element_handler::{Context, HandlerResult, Handlers};
use htmd::{Element, node::Node, options::NestingDepthLimit};
use mailparse::{MailHeaderMap, MailParseError, ParsedMail};
use serde_json::Value;
use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicBool, Ordering};

/// Где формат файла позволяет назвать свою кодировку.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Declared {
    None,
    Html,
    Xml,
    Xhtml,
}

// Объявление HTML ищем только в начале файла, как это делают браузеры.
const META_PRESCAN: usize = 1024;

// Пробельные байты, которыми стандарт HTML разделяет атрибуты.
fn html_space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | 0x0C | b'\r' | b' ')
}

// Итог шага «get an attribute».
enum Attribute {
    // Имя и значение в нижнем регистре ASCII.
    Found(Vec<u8>, Vec<u8>),
    // Атрибутов больше нет: позиция на знаке «>».
    Missing,
    // Просматриваемая часть файла кончилась внутри тега.
    End,
}

// Шаг «get an attribute» алгоритма «prescan a byte stream to determine its encoding»
// (стандарт HTML, раздел 13.2.3.2). Если байты кончились внутри тега, стандарт прерывает
// поиск meta и берёт кодировку из объявления XML («get an XML encoding»): `End` ведёт туда
// через `prescan`.
fn get_attribute(bytes: &[u8], at: &mut usize) -> Attribute {
    let byte = |i: usize| bytes.get(i).copied();
    while let Some(b) = byte(*at) {
        if !(html_space(b) || b == b'/') {
            break;
        }
        *at += 1;
    }
    match byte(*at) {
        None => return Attribute::End,
        Some(b'>') => return Attribute::Missing,
        Some(_) => {}
    }
    let mut name = Vec::new();
    loop {
        let Some(b) = byte(*at) else {
            return Attribute::End;
        };
        match b {
            b'=' if !name.is_empty() => {
                *at += 1;
                break;
            }
            b if html_space(b) => {
                while byte(*at).is_some_and(html_space) {
                    *at += 1;
                }
                match byte(*at) {
                    None => return Attribute::End,
                    Some(b'=') => {
                        *at += 1;
                        break;
                    }
                    Some(_) => return Attribute::Found(name, Vec::new()),
                }
            }
            b'/' | b'>' => return Attribute::Found(name, Vec::new()),
            b => name.push(b.to_ascii_lowercase()),
        }
        *at += 1;
    }
    while byte(*at).is_some_and(html_space) {
        *at += 1;
    }
    let mut value = Vec::new();
    match byte(*at) {
        None => return Attribute::End,
        Some(quote @ (b'"' | b'\'')) => loop {
            *at += 1;
            match byte(*at) {
                None => return Attribute::End,
                Some(b) if b == quote => {
                    *at += 1;
                    return Attribute::Found(name, value);
                }
                Some(b) => value.push(b.to_ascii_lowercase()),
            }
        },
        Some(b'>') => return Attribute::Found(name, value),
        Some(b) => {
            value.push(b.to_ascii_lowercase());
            *at += 1;
        }
    }
    loop {
        match byte(*at) {
            None => return Attribute::End,
            Some(b) if html_space(b) || b == b'>' => return Attribute::Found(name, value),
            Some(b) => value.push(b.to_ascii_lowercase()),
        }
        *at += 1;
    }
}

// «Algorithm for extracting a character encoding from a meta element»: метка после слова
// charset в значении content.
fn charset_in_content(content: &[u8]) -> Option<&'static Encoding> {
    let mut at = 0;
    loop {
        at += content
            .get(at..)?
            .windows(7)
            .position(|word| word.eq_ignore_ascii_case(b"charset"))?
            + 7;
        while content.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        if content.get(at) != Some(&b'=') {
            continue;
        }
        at += 1;
        while content.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        let rest = &content[at..];
        return match rest.first()? {
            quote @ (b'"' | b'\'') => {
                let end = rest[1..].iter().position(|byte| byte == quote)?;
                Encoding::for_label(&rest[1..=end])
            }
            _ => {
                let end = rest
                    .iter()
                    .position(|byte| byte.is_ascii_whitespace() || *byte == b';')
                    .unwrap_or(rest.len());
                Encoding::for_label(&rest[..end])
            }
        };
    }
}

// Алгоритм «prescan a byte stream to determine its encoding» стандарта HTML
// (раздел 13.2.3.2) на первых 1024 байтах: объявление XML в UTF-16 по первым байтам,
// затем поиск meta, а если meta не нашлась – объявление XML в начале страницы.
fn prescan(bytes: &[u8]) -> Option<&'static Encoding> {
    let bytes = &bytes[..bytes.len().min(META_PRESCAN)];
    if let Some(encoding) = utf16_xml_declaration(bytes) {
        return Some(encoding);
    }
    meta_prescan(bytes).or_else(|| xml_encoding(bytes))
}

// «<?x» в UTF-16 без BOM.
fn utf16_xml_declaration(bytes: &[u8]) -> Option<&'static Encoding> {
    if bytes.starts_with(b"<\0?\0x\0") {
        Some(encoding_rs::UTF_16LE)
    } else if bytes.starts_with(b"\0<\0?\0x") {
        Some(encoding_rs::UTF_16BE)
    } else {
        None
    }
}

// «Get an XML encoding» стандарта HTML: метка после слова encoding в объявлении XML,
// с которого начинается страница. Пробелом здесь считается любой байт до 0x20.
// Слово и значение ищутся до конца объявления: стандарт ищет закрывающую кавычку и
// дальше «>», но метки со знаком «>» не бывает, так что итог тот же.
fn xml_encoding(bytes: &[u8]) -> Option<&'static Encoding> {
    let rest = bytes.strip_prefix(b"<?xml")?;
    let declaration = &rest[..rest.iter().position(|byte| *byte == b'>')?];
    let mut at = declaration
        .windows(8)
        .position(|word| word == b"encoding")?
        + 8;
    let skip = |at: &mut usize| {
        while declaration.get(*at).is_some_and(|byte| *byte <= 0x20) {
            *at += 1;
        }
    };
    skip(&mut at);
    if declaration.get(at) != Some(&b'=') {
        return None;
    }
    at += 1;
    skip(&mut at);
    let quote = *declaration.get(at).filter(|q| matches!(q, b'"' | b'\''))?;
    let value = &declaration[at + 1..];
    let label = &value[..value.iter().position(|byte| *byte == quote)?];
    // Метку с байтом до 0x20 стандарт не принимает, хотя `for_label` отбросил бы пробелы
    // по краям.
    if label.iter().any(|byte| *byte <= 0x20) {
        return None;
    }
    let encoding = Encoding::for_label(label)?;
    Some(
        if encoding == encoding_rs::UTF_16LE || encoding == encoding_rs::UTF_16BE {
            encoding_rs::UTF_8
        } else {
            encoding
        },
    )
}

// Шаги поиска meta. `None` – подходящего meta нет в просмотренных байтах.
fn meta_prescan(bytes: &[u8]) -> Option<&'static Encoding> {
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        if rest.starts_with(b"<!--") {
            // Конец – первый «>» после двух дефисов; дефисы могут быть теми же, что в «<!--».
            at += 4;
            while !(bytes.get(at)? == &b'>' && bytes[at - 2..at] == *b"--") {
                at += 1;
            }
        } else if rest.len() > 5
            && rest[..5].eq_ignore_ascii_case(b"<meta")
            && (html_space(rest[5]) || rest[5] == b'/')
        {
            at += 5;
            let mut names: Vec<Vec<u8>> = Vec::new();
            let mut got_pragma = false;
            let mut need_pragma = None;
            // None – метки ещё нет, Some(None) – метка неизвестна.
            let mut charset: Option<Option<&'static Encoding>> = None;
            loop {
                let (name, value) = match get_attribute(bytes, &mut at) {
                    Attribute::End => return None,
                    Attribute::Missing => break,
                    Attribute::Found(name, value) => (name, value),
                };
                if names.contains(&name) {
                    continue;
                }
                match name.as_slice() {
                    b"http-equiv" => got_pragma |= value == b"content-type",
                    b"content" if charset.is_none() => {
                        if let Some(encoding) = charset_in_content(&value) {
                            charset = Some(Some(encoding));
                            need_pragma = Some(true);
                        }
                    }
                    b"charset" => {
                        charset = Some(Encoding::for_label(&value));
                        need_pragma = Some(false);
                    }
                    _ => {}
                }
                names.push(name);
            }
            if let (Some(need_pragma), Some(Some(encoding))) = (need_pragma, charset)
                && (got_pragma || !need_pragma)
            {
                return Some(match encoding {
                    e if e == encoding_rs::UTF_16LE || e == encoding_rs::UTF_16BE => {
                        encoding_rs::UTF_8
                    }
                    e if e == encoding_rs::X_USER_DEFINED => encoding_rs::WINDOWS_1252,
                    e => e,
                });
            }
        } else if rest.len() > 1
            && rest[0] == b'<'
            && (rest[1].is_ascii_alphabetic()
                || (rest[1] == b'/' && rest.get(2).is_some_and(u8::is_ascii_alphabetic)))
        {
            while !bytes.get(at).is_some_and(|b| html_space(*b) || *b == b'>') {
                at += 1;
                if at >= bytes.len() {
                    return None;
                }
            }
            loop {
                match get_attribute(bytes, &mut at) {
                    Attribute::Found(..) => {}
                    Attribute::Missing => break,
                    Attribute::End => return None,
                }
            }
        } else if rest.starts_with(b"<!") || rest.starts_with(b"</") || rest.starts_with(b"<?") {
            at += 1 + rest[1..].iter().position(|byte| *byte == b'>')?;
        }
        at += 1;
    }
    None
}

// Объявление XML по спецификации XML 1.0 (правило XMLDecl): `<?xml` в самом начале,
// версия «1.» с цифрами, encoding, необязательный standalone со значением yes или no,
// пробелы и `?>`. Знак равенства с пробелами вокруг, значения в кавычках, имя кодировки
// начинается с латинской буквы и состоит из букв, цифр, «.», «_» и «-». Объявление,
// которое этому не отвечает, кодировку не задаёт.
fn xml_label(bytes: &[u8]) -> Option<&[u8]> {
    let mut rest = bytes.strip_prefix(b"<?xml")?;
    let version = pseudo_attribute(&mut rest, b"version")?;
    let digits = version.strip_prefix(b"1.")?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let label = pseudo_attribute(&mut rest, b"encoding")?;
    let valid = label.first().is_some_and(u8::is_ascii_alphabetic)
        && label
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    let mut after = rest;
    if let Some(standalone) = pseudo_attribute(&mut after, b"standalone") {
        if !matches!(standalone, b"yes" | b"no") {
            return None;
        }
        rest = after;
    }
    let end = rest[xml_spaces(rest)..].starts_with(b"?>");
    (valid && end).then_some(label)
}

// Число пробелов XML (пробел, табуляция, CR, LF) в начале.
fn xml_spaces(text: &[u8]) -> usize {
    text.iter()
        .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        .count()
}

// Обязательный пробел, имя, знак равенства и значение в кавычках из объявления XML.
fn pseudo_attribute<'a>(rest: &mut &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let text: &'a [u8] = rest;
    let spaces = xml_spaces(text);
    if spaces == 0 {
        return None;
    }
    let after = text[spaces..].strip_prefix(name)?;
    let after = &after[xml_spaces(after)..];
    let after = after.strip_prefix(b"=")?;
    let after = &after[xml_spaces(after)..];
    let quote = *after.first().filter(|q| matches!(q, b'"' | b'\''))?;
    let end = after[1..].iter().position(|byte| *byte == quote)?;
    *rest = &after[end + 2..];
    Some(&after[1..=end])
}

// Кодировка, которую файл называет сам. UTF-16 без BOM бывает только у страницы HTML,
// которая начинается с объявления XML в UTF-16: метку UTF-16 в тексте стандарт HTML
// читает как UTF-8, а в XML такой файл обязан начинаться с BOM.
fn declared_encoding(bytes: &[u8], declared: Declared) -> Option<&'static Encoding> {
    let encoding = match declared {
        Declared::None => None,
        Declared::Html => prescan(bytes),
        Declared::Xml | Declared::Xhtml => xml_label(bytes).and_then(Encoding::for_label),
    }?;
    let utf16 = [encoding_rs::UTF_16LE, encoding_rs::UTF_16BE];
    let unusable = [encoding_rs::REPLACEMENT, encoding_rs::X_USER_DEFINED];
    let usable =
        !unusable.contains(&encoding) && (!utf16.contains(&encoding) || declared == Declared::Html);
    usable.then_some(encoding)
}

// Однобайтовые кодировки латиницы. Текст в Windows-1251, прочитанный в них, даёт
// «кракозябры» вроде «Ïðèâåò».
const LATIN: [&Encoding; 14] = [
    encoding_rs::WINDOWS_1252,
    encoding_rs::ISO_8859_15,
    encoding_rs::WINDOWS_1250,
    encoding_rs::ISO_8859_2,
    encoding_rs::ISO_8859_3,
    encoding_rs::ISO_8859_4,
    encoding_rs::ISO_8859_10,
    encoding_rs::ISO_8859_13,
    encoding_rs::ISO_8859_14,
    encoding_rs::ISO_8859_16,
    encoding_rs::WINDOWS_1254,
    encoding_rs::WINDOWS_1257,
    encoding_rs::WINDOWS_1258,
    encoding_rs::MACINTOSH,
];

// Текст документа без разметки, каким его читает преобразование: у XML – текстовые узлы
// и секции CDATA, у HTML и XHTML – текст страницы без тегов, атрибутов, комментариев и
// содержимого script, style и title. Сущности &lt; &gt; &amp; &quot; &nbsp; возвращаются
// знаками, чтобы их буквы не считались латиницей.
fn document_text(text: &str, declared: Declared) -> String {
    if declared == Declared::Xml {
        let options = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        if let Ok(doc) = roxmltree::Document::parse_with_options(text, options) {
            return doc
                .descendants()
                .filter(|node| node.is_text())
                .filter_map(|node| node.text())
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
    let page = if declared == Declared::Xhtml {
        close_empty_elements(text)
    } else {
        text.to_owned()
    };
    // Граница тега разделяет слова: «<p>FAQ</p><p>Привет</p>» – два слова, а не одно.
    let page = page.replace('<', " <");
    ammonia::Builder::empty()
        .clean_content_tags(["script", "style", "title"].into_iter().collect())
        .clean(&page)
        .to_string()
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&nbsp;", "\u{a0}")
        .replace("&amp;", "&")
}

// Объявлена латиница, а текст – Windows-1251. Решает текст документа без разметки
// (`document_text`). Буквой слова считается латинская буква ASCII или знак, который в
// объявленной кодировке записан байтом выше 0x7F, а в Windows-1251 этот байт –
// кириллическая буква («буква 1251»); знаки, которыми становятся «ч» и «ё» в
// windows-1252 («÷», «¸»), тоже буквы. Все три условия вместе:
// 1. Букв 1251 не меньше, чем латинских, или в словах из одних букв 1251, похожих на
//    слова кириллицей (`word_like`), набралось не меньше `WORD_LIKE_EVIDENCE` букв (повторы
//    слова считаются). Западный текст – латиница с отдельными буквами с диакритикой
//    («Þú ert best», «ÄÖÜ und mehr»), в том числе выделенными тегом; русский текст бывает
//    с кодом или английскими словами, и латиницы в нём больше («Код на Python», «Цена
//    iPhone 15: $699. Цена iPhone 16: $799.»). Слово, где букв объявленной кодировки меньше
//    половины знаков, – это знаки препинания, как «…» и кавычки в macintosh, – не
//    считается. Короткое западное слово, которое читается как кириллическое и
//    повторяется («Čí je to kniha? Čí je to pero?»), переключает страницу на
//    Windows-1251 – так её читала и версия 1.0.3.
// 2. «Кракозябры»: не меньше 3/4 букв 1251 стоят в словах от двух букв без латиницы, как
//    «Ïðèâåò». В западных словах такие буквы стоят рядом с латинскими («Café», «Größe»)
//    или по одной («à»).
// 3. Доля 90%: не меньше 90% байтов выше 0x7F во всём файле – кириллица в Windows-1251
//    (одного этого мало: любой байт 0xC0–0xFF в Windows-1251 – русская буква). Или, если
//    в похожих словах набралось не меньше `WORD_LIKE_EVIDENCE` букв и букв 1251 не меньше,
//    чем латинских, та же доля без знаков, которые не буквы ни в объявленной кодировке,
//    ни в Windows-1251 (кавычки «», тире, №, неразрывный пробел): 1.0.3 читала «Он
//    сказал: «Да» — и ушёл.» верно. Байт, который буква в объявленной кодировке, идёт
//    против, даже если в Windows-1251 это знак («ą» – «№» в windows-1250). Вторая доля
//    только добавляет страницы к первой. Похожие слова нужны, чтобы знаки вроде «€»
//    («Ђ») с тире не переключали страницу без единой русской буквы, а перевес латиницы –
//    чтобы западное предложение с одним словом вроде «żółć» и тире оставалось западным.
fn looks_like_windows_1251(
    bytes: &[u8],
    encoding: &'static Encoding,
    text: &str,
    declared: Declared,
) -> bool {
    // Почти UTF-8 (`damaged_utf8`) – не Windows-1251: русский текст в Windows-1251 не
    // складывается в длинные верные последовательности UTF-8.
    if !LATIN.contains(&encoding) || damaged_utf8(bytes).is_some() {
        return false;
    }
    let is_cyrillic = |ch: char| matches!(ch, '\u{400}'..='\u{4FF}');
    let is_letter = |encoding: &'static Encoding, byte: u8| {
        encoding
            .decode_without_bom_handling(&[byte])
            .0
            .chars()
            .all(char::is_alphabetic)
    };
    // Для каждого байта выше 0x7F: кириллица ли он в Windows-1251 и буква ли он хотя бы
    // в одной из двух кодировок.
    let mut kinds = [(false, false); 0x80];
    for (byte, kind) in (0x80..=0xFFu8).zip(kinds.iter_mut()) {
        let one = [byte];
        let cyrillic = WINDOWS_1251
            .decode_without_bom_handling(&one)
            .0
            .chars()
            .all(is_cyrillic);
        *kind = (
            cyrillic,
            is_letter(encoding, byte) || is_letter(WINDOWS_1251, byte),
        );
    }
    let (mut high, mut cyrillic_bytes, mut letters) = (0usize, 0usize, 0usize);
    for byte in bytes.iter().filter(|byte| **byte > 0x7F) {
        let (cyrillic, letter) = kinds[usize::from(byte - 0x80)];
        high += 1;
        cyrillic_bytes += usize::from(cyrillic);
        letters += usize::from(letter);
    }
    let share = |whole: usize| {
        cyrillic_bytes > 0 && cyrillic_bytes.saturating_mul(10) >= whole.saturating_mul(9)
    };
    let (by_bytes, by_letters) = (share(high), share(letters));
    if !by_bytes && !by_letters {
        return false;
    }
    // Знак объявленной кодировки и кириллическая буква того же байта в Windows-1251.
    let mut cyrillic_signs = std::collections::HashMap::new();
    for byte in 0x80..=0xFFu8 {
        let one = [byte];
        let sign = encoding.decode_without_bom_handling(&one).0;
        let letter = WINDOWS_1251.decode_without_bom_handling(&one).0;
        if letter.chars().all(is_cyrillic)
            && let (Some(sign), Some(letter)) = (sign.chars().next(), letter.chars().next())
        {
            cyrillic_signs.insert(sign, letter);
        }
    }
    let (mut cyrillic_letters, mut latin_letters, mut in_pure_words) = (0usize, 0usize, 0usize);
    let mut in_word_like = 0usize;
    // Текущее слово: его буквы 1251 строчными, была ли в нём латиница и сколько среди его
    // знаков букв объявленной кодировки.
    let mut word: (Vec<char>, bool, usize) = (Vec::new(), false, 0);
    let mut end_word = |word: &mut (Vec<char>, bool, usize)| {
        if word.0.len() >= 2 && !word.1 {
            in_pure_words += word.0.len();
            if word.2.saturating_mul(2) >= word.0.len() && word_like(&word.0) {
                in_word_like += word.0.len();
            }
        }
        *word = (Vec::new(), false, 0);
    };
    for ch in document_text(text, declared).chars() {
        if ch.is_ascii_alphabetic() {
            latin_letters += 1;
            word.1 = true;
        } else if let Some(letter) = cyrillic_signs.get(&ch) {
            cyrillic_letters += 1;
            word.0.extend(letter.to_lowercase());
            word.2 += usize::from(ch.is_alphabetic());
        } else {
            end_word(&mut word);
        }
    }
    end_word(&mut word);
    cyrillic_letters > 0
        && (cyrillic_letters >= latin_letters || in_word_like >= WORD_LIKE_EVIDENCE)
        && in_pure_words.saturating_mul(4) >= cyrillic_letters.saturating_mul(3)
        && (by_bytes
            || (by_letters
                && in_word_like >= WORD_LIKE_EVIDENCE
                && cyrillic_letters >= latin_letters))
}

// Сколько букв в словах, похожих на кириллические (`word_like`), снимает условие 1
// правила `looks_like_windows_1251`: русский текст с латиницей кода или английских
// слов, которой больше, чем русских букв («Код на Python»).
const WORD_LIKE_EVIDENCE: usize = 4;

// Слово, прочитанное в Windows-1251 строчными буквами, похоже на слово кириллицей: все его
// буквы русские, украинские или белорусские, в нём есть гласная и оно не кончается на
// «ъ». Западные слова из одних букв с диакритикой так обычно не читаются: «ÄÖÜ» – «дць»,
// «Þú» – «юъ», а «šó» в windows-1250 – «љу» с сербской буквой.
fn word_like(letters: &[char]) -> bool {
    letters.iter().all(|ch| own_letter(*ch))
        && letters.iter().any(|ch| "аеёиоуыэюяіїє".contains(*ch))
        && letters.last() != Some(&'ъ')
}

// Буква русского, украинского или белорусского алфавита, любого регистра.
fn own_letter(ch: char) -> bool {
    ch.to_lowercase()
        .all(|ch| matches!(ch, 'а'..='я' | 'ё' | 'і' | 'ї' | 'є' | 'ґ' | 'ў'))
}

// На одно повреждённое место должно приходиться не меньше стольких корректных
// символов вне ASCII, чтобы текст считался UTF-8, а не другой кодировкой.
const UTF8_EVIDENCE: usize = 10;

// Число повреждённых мест, если остальной текст – UTF-8.
fn damaged_utf8(bytes: &[u8]) -> Option<usize> {
    let mut good = 0;
    let mut bad = 0;
    for chunk in bytes.utf8_chunks() {
        good += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        bad += usize::from(!chunk.invalid().is_empty());
    }
    (good >= UTF8_EVIDENCE * bad).then_some(bad)
}

pub(super) fn decode(
    bytes: &[u8],
    declared: Declared,
    notices: &mut Vec<Message>,
) -> Result<String> {
    let result = if let Some((enc, size)) = Encoding::for_bom(bytes) {
        let (s, failed) = enc.decode_without_bom_handling(&bytes[size..]);
        if failed {
            return Err(Message::new(
                "Could not decode the text.",
                "Не удалось определить кодировку текста.",
            ));
        }
        s.into_owned()
    } else if let Some(encoding) =
        utf16_xml_declaration(bytes).filter(|_| declared == Declared::Html)
    {
        let text = encoding
            .decode_without_bom_handling_and_without_replacement(bytes)
            .ok_or_else(|| {
                Message::new(
                    "Could not decode the text.",
                    "Не удалось определить кодировку текста.",
                )
            })?;
        let name = encoding.name();
        notices.push(Message::new(
            format!("The text was read as {name}, the encoding declared in the file."),
            format!("Текст прочитан в кодировке {name}, указанной в файле."),
        ));
        text.into_owned()
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        s.to_owned()
    } else if let Some((encoding, text)) = declared_encoding(bytes, declared).and_then(|encoding| {
        Some((
            encoding,
            encoding.decode_without_bom_handling_and_without_replacement(bytes)?,
        ))
    }) {
        let name = encoding.name();
        if looks_like_windows_1251(bytes, encoding, &text, declared) {
            notices.push(Message::new(
                format!(
                    "The file declares the encoding {name}, but the text looks like Windows-1251. It was read as Windows-1251."
                ),
                format!(
                    "Объявлена кодировка {name}, но текст похож на Windows-1251; прочитан как Windows-1251."
                ),
            ));
            WINDOWS_1251
                .decode_without_bom_handling(bytes)
                .0
                .into_owned()
        } else {
            notices.push(Message::new(
                format!("The text was read as {name}, the encoding declared in the file."),
                format!("Текст прочитан в кодировке {name}, указанной в файле."),
            ));
            text.into_owned()
        }
    } else if let Some(damaged) = damaged_utf8(bytes) {
        notices.push(Message::new(
            format!(
                "The UTF-8 text has damaged places: {damaged}. They were replaced with the \u{FFFD} character."
            ),
            format!(
                "В тексте UTF-8 есть повреждённые места: {damaged}. Они заменены знаком \u{FFFD}."
            ),
        ));
        String::from_utf8_lossy(bytes).into_owned()
    } else {
        notices.push(Message::new(
            "The text was read as Windows-1251. Check the Cyrillic characters.",
            "Текст прочитан как Windows-1251. Проверьте кириллицу.",
        ));
        WINDOWS_1251.decode(bytes).0.into_owned()
    };
    if result.contains('\0') {
        return Err(Message::new(
            "The file contains binary data instead of plain text.",
            "Вместо текста обнаружены двоичные данные.",
        ));
    }
    Ok(result)
}

// Пробелы, которые HTML не считает текстом.
fn trim_cell(text: &str) -> &str {
    text.trim_matches(['\t', '\n', '\r', ' '])
}

fn named(node: &Node<'_>, names: &[&str]) -> bool {
    node.tag_name().is_some_and(|tag| names.contains(&tag))
}

// Строки таблицы по порядку: из разделов и лежащие прямо в таблице.
// Второе значение – номер группы строк: раздела таблицы либо строк вне разделов.
fn table_rows(table: &Node<'_>, visit: &mut dyn FnMut(&Node<'_>, usize)) {
    for (index, child) in table.children().iter().enumerate() {
        if named(&child, &["thead", "tbody", "tfoot"]) {
            for row in child.children().iter().filter(|row| named(row, &["tr"])) {
                visit(&row, index + 1);
            }
        } else if named(&child, &["tr"]) {
            visit(&child, 0);
        }
    }
}

// Сколько ячеек запишет библиотека (htmd 0.8, обработчик таблиц), если таблица
// становится у неё таблицей Markdown. Строка заголовка – первая строка с <th> либо
// строка <thead>, остальные строки дают свои <td>, строка без них пропускается. Каждая
// строка дополняется до самой широкой, строка заголовка есть всегда. Таблица без <th>
// и <thead> выводится текстом, ячеек у неё нет. Считается до вывода: дополненная
// таблица бывает в тысячи раз больше страницы.
// Есть ли у таблицы <th> или <thead> вне вложенных таблиц: без них библиотека пишет
// таблицу текстом.
fn has_headers(node: &Node<'_>) -> bool {
    node.children().iter().any(|child| {
        named(&child, &["th", "thead"]) || (!named(&child, &["table"]) && has_headers(&child))
    })
}

fn library_table_cells(table: &Node<'_>) -> usize {
    if !has_headers(table) {
        return 0;
    }
    let count = |row: &Node<'_>, name: &str| {
        row.children()
            .iter()
            .filter(|cell| named(cell, &[name]))
            .count()
    };
    let mut header: Option<usize> = None;
    let mut has_thead = false;
    let (mut rows, mut widest) = (0usize, 0usize);
    let mut body_row = |row: &Node<'_>, header: &mut Option<usize>, has_thead: &mut bool| {
        let headers = count(row, "th");
        if !*has_thead && header.is_none() && rows == 0 && headers > 0 {
            *header = Some(headers);
            *has_thead = true;
            return;
        }
        let cells = count(row, "td");
        if cells > 0 {
            rows += 1;
            widest = widest.max(cells);
        }
    };
    for child in table.children().iter() {
        if named(&child, &["thead"]) {
            has_thead = true;
            let rows_of_head = child.children();
            let first = rows_of_head.iter().find(|row| named(row, &["tr"]));
            let row = first.as_ref().unwrap_or(&child);
            let headers = count(row, "th");
            header = Some(if headers > 0 {
                headers
            } else {
                count(row, "td")
            });
        } else if named(&child, &["tbody", "tfoot"]) {
            for row in child.children().iter().filter(|row| named(row, &["tr"])) {
                body_row(&row, &mut header, &mut has_thead);
            }
        } else if named(&child, &["tr"]) {
            body_row(&child, &mut header, &mut has_thead);
        }
    }
    widest
        .max(header.unwrap_or(0))
        .saturating_mul(rows.saturating_add(1))
}

// Число из colspan или rowspan. Пустое и неверное значение – одна ячейка,
// нулевое – значение `zero`: rowspan="0" тянется до конца своей группы строк.
fn span(cell: &Node<'_>, name: &str, zero: usize, most: usize) -> usize {
    match cell
        .attr(name)
        .and_then(|value| value.trim().parse::<usize>().ok())
    {
        None => 1,
        Some(0) => zero,
        Some(count) => count.min(most),
    }
}

// До этого числа знаков таблица с заголовками строк выравнивается пробелами.
const ALIGNED_TABLE_CHARS: usize = 1 << 20;

// Сетка таблицы: в каждой строке тексты ячеек стоят в своих столбцах с учётом colspan
// и rowspan, занятые объединениями места пустые. `text` вызывается для каждой ячейки
// по порядку один раз. Сетка больше предела ячеек не строится: возвращается None.
fn table_grid(
    table: &Node<'_>,
    text: &mut dyn FnMut(&Node<'_>) -> String,
) -> Option<Vec<Vec<String>>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    // Для каждого столбца: номер строки раздела, с которой он снова свободен. Номер
    // считается и у пустых строк, поэтому пустая строка не обходит столбцы: тысячи пустых
    // строк под широкой строкой иначе стоили бы миллиарды шагов.
    let mut free_from: Vec<usize> = Vec::new();
    let mut row_number = 0usize;
    let mut group = 0;
    let mut widest = 0usize;
    let mut too_large = false;
    table_rows(table, &mut |row, section| {
        if too_large {
            return;
        }
        // Объединение по вертикали кончается вместе со своим разделом таблицы.
        if section != group {
            group = section;
            free_from.clear();
            row_number = 0;
        }
        // Пустая строка тоже занимает одну строку каждого объединения.
        let now = row_number;
        row_number += 1;
        let cells = row.children();
        let cells: Vec<_> = cells
            .iter()
            .filter(|cell| named(cell, &["td", "th"]))
            .collect();
        if cells.is_empty() {
            return;
        }
        let busy = |free_from: &Vec<usize>, column: usize| {
            free_from.get(column).is_some_and(|free| *free > now)
        };
        // Предел считается по прямоугольнику: самая широкая строка на число строк.
        // Проверяется до создания пустых ячеек.
        let fits = |width: usize, rows: &Vec<Vec<String>>| {
            widest.max(width).saturating_mul(rows.len() + 1) <= MAX_CELLS
        };
        let mut line: Vec<String> = Vec::new();
        for cell in cells {
            let value = text(&cell);
            // Столбцы, занятые ячейками сверху, остаются пустыми.
            while busy(&free_from, line.len()) {
                line.push(String::new());
            }
            let wide = span(&cell, "colspan", 1, 1000);
            // Нулевое значение не кончается раньше своей группы строк.
            let tall = span(&cell, "rowspan", usize::MAX, 65_534);
            if !fits(line.len() + wide, &rows) {
                too_large = true;
                return;
            }
            let column = line.len();
            line.push(value);
            // Объединённая по горизонтали ячейка занимает несколько столбцов.
            line.extend(std::iter::repeat_n(String::new(), wide - 1));
            if free_from.len() < line.len() {
                free_from.resize(line.len(), 0);
            }
            free_from[column..line.len()].fill(now.saturating_add(tall));
        }
        // Справа от последней ячейки строки тоже бывают столбцы, занятые сверху.
        let last = free_from
            .iter()
            .rposition(|free| *free > now)
            .map_or(0, |i| i + 1);
        if !fits(last, &rows) {
            too_large = true;
            return;
        }
        if line.len() < last {
            line.resize(last, String::new());
        }
        widest = widest.max(line.len());
        rows.push(line);
    });
    (!too_large).then_some(rows)
}

// Места ячеек в сетке таблицы без объединений, которые библиотека (htmd 0.8,
// extract_table_content) берёт в строку заголовка и в строки данных: номер строки сетки
// и номер ячейки в ней. Правила те же, что у неё. Заголовок – первая строка каждого
// <thead> (её <th>, а без них <td>; следующий непустой <thead> заменяет прежний), без
// <thead> – первая строка с <th>, если до неё не было строк данных. В строку данных идут
// только <td>, строка без них пропускается. Строки без ячеек в сетку не входят.
struct LibraryLayout {
    header: Vec<(usize, usize)>,
    body: Vec<Vec<(usize, usize)>>,
}

type Places = Vec<(usize, usize)>;

// Места <th> и места <td> строки. У строки без ячеек номера в сетке нет.
fn row_places(row: &Node<'_>, grid_row: &mut usize) -> Option<(Places, Places)> {
    let cells = row.children();
    let headers: Vec<bool> = cells
        .iter()
        .filter(|cell| named(cell, &["td", "th"]))
        .map(|cell| named(&cell, &["th"]))
        .collect();
    if headers.is_empty() {
        return None;
    }
    let index = *grid_row;
    *grid_row += 1;
    let of = |kind: bool| {
        headers
            .iter()
            .enumerate()
            .filter(|(_, header)| **header == kind)
            .map(|(column, _)| (index, column))
            .collect::<Places>()
    };
    Some((of(true), of(false)))
}

// Строка тела таблицы у библиотеки: первая строка с <th> до любой строки данных и без
// <thead> становится заголовком, иначе в строку данных идут её <td>.
fn layout_row(
    row: &Node<'_>,
    layout: &mut LibraryLayout,
    has_thead: &mut bool,
    grid_row: &mut usize,
) {
    let Some((headers, data)) = row_places(row, grid_row) else {
        return;
    };
    if !*has_thead && layout.header.is_empty() && layout.body.is_empty() && !headers.is_empty() {
        layout.header = headers;
        *has_thead = true;
    } else if !data.is_empty() {
        layout.body.push(data);
    }
}

fn library_layout(table: &Node<'_>) -> LibraryLayout {
    let mut layout = LibraryLayout {
        header: Vec::new(),
        body: Vec::new(),
    };
    let mut has_thead = false;
    let mut grid_row = 0usize;
    for child in table.children().iter() {
        if named(&child, &["thead"]) {
            has_thead = true;
            let mut header = Vec::new();
            let rows = child.children();
            for (number, row) in rows.iter().filter(|row| named(row, &["tr"])).enumerate() {
                let placed = row_places(&row, &mut grid_row);
                if number == 0
                    && let Some((headers, data)) = placed
                {
                    header = if headers.is_empty() { data } else { headers };
                }
            }
            // Библиотека заменила бы заголовок и пустым, потеряв его ячейки. Пустой <thead>
            // заголовок не заменяет: в остальном таблица записывается, как у неё.
            if !header.is_empty() {
                layout.header = header;
            }
        } else if named(&child, &["tbody", "tfoot"]) {
            for row in child.children().iter().filter(|row| named(row, &["tr"])) {
                layout_row(&row, &mut layout, &mut has_thead, &mut grid_row);
            }
        } else if named(&child, &["tr"]) {
            layout_row(&child, &mut layout, &mut has_thead, &mut grid_row);
        }
    }
    layout
}

// Знаков в строке таблицы, выровненной по столбцам такой ширины, на число строк вместе
// со строкой-разделителем.
fn aligned_table_chars(widths: &[usize], rows: usize) -> usize {
    widths
        .iter()
        .sum::<usize>()
        .saturating_add(3 * widths.len() + 2)
        .saturating_mul(rows + 1)
}

// Ширина каждого столбца: самая длинная ячейка в нём, но не меньше одного знака.
fn column_widths<S: AsRef<str>>(rows: &[Vec<S>]) -> Vec<usize> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut widths = vec![1; columns];
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.as_ref().chars().count());
        }
    }
    widths
}

// Строки таблицы Markdown: первая – заголовок, за ней разделитель. Выровненные столбцы
// дополняются пробелами до своей ширины, как у библиотеки.
fn push_table<S: AsRef<str>>(out: &mut String, rows: &[Vec<S>], widths: &[usize], aligned: bool) {
    for (index, row) in rows.iter().enumerate() {
        out.push('|');
        for (column, width) in widths.iter().enumerate() {
            let cell = row.get(column).map_or("", AsRef::as_ref);
            let pad = if aligned {
                width - cell.chars().count()
            } else {
                0
            };
            out.push_str(&format!(" {cell}{} |", " ".repeat(pad)));
        }
        out.push('\n');
        if index == 0 {
            out.push('|');
            for width in widths {
                out.push_str(&format!(
                    " {} |",
                    "-".repeat(if aligned { *width } else { 3 })
                ));
            }
            out.push('\n');
        }
    }
}

// Библиотека берёт в строку заголовка только <th>, а в строки данных только <td>.
// Таблицу с заголовками строк собираем сами: в каждой строке все ячейки по порядку.
// Таблицы, вложенные в ячейку, и таблицы без заголовков выводит библиотека. Остальные
// таблицы без объединений записываются по правилам библиотеки, но из ячеек, уже
// преобразованных для сетки: каждая ячейка и подпись разбираются один раз.
// Сетка больше предела ячеек не строится: обработчик поднимает `oversized`, и страница
// получает отказ по размеру таблицы. Запись такой таблицы без сетки сама выходила бы
// за предел, а разбор Markdown дополнял бы её строки до ширины первой.
fn row_header_table(
    handlers: &dyn Handlers,
    element: &Element,
    oversized: &AtomicBool,
) -> Option<HandlerResult> {
    // После отказа остальные таблицы страницы не нужны.
    if oversized.load(Ordering::Relaxed) {
        return Some(String::new().into());
    }
    let mut inside = element.node.parent();
    while let Some(node) = inside {
        if named(&node, &["td", "th"]) {
            return handlers.fallback(element);
        }
        inside = node.parent();
    }
    // Заголовок строки: <th> рядом с <td> либо <th> ниже первой строки.
    let mut seen = 0;
    let mut row_headers = false;
    table_rows(element.node, &mut |row, _| {
        let cells = row.children();
        let headers = cells.iter().any(|cell| named(&cell, &["th"]));
        let data = cells.iter().any(|cell| named(&cell, &["td"]));
        if headers || data {
            row_headers |= headers && (data || seen > 0);
            seen += 1;
        }
    });
    // Остальные таблицы пишет библиотека, но она ставит ячейки подряд без учёта colspan
    // и rowspan и выравнивает столбцы по самой длинной ячейке. Таблицы с объединениями
    // и слишком широкие для выравнивания собираются сеткой здесь же.
    // Библиотека берёт из <thead> только первую строку, поэтому таблица с несколькими
    // строками заголовка тоже собирается сеткой.
    let mut grid = row_headers;
    if !grid {
        if !has_headers(element.node) {
            return handlers.fallback(element);
        }
        // Строка <thead> после первой: библиотека её не видит.
        let mut later_head_row = false;
        // Строк <thead> с ячейками во всех разделах: из нескольких библиотека оставит одну.
        let mut head_rows = 0usize;
        let mut section_now = usize::MAX;
        let mut row_in_section = 0usize;
        table_rows(element.node, &mut |row, section| {
            if section == section_now {
                row_in_section += 1;
            } else {
                section_now = section;
                row_in_section = 0;
            }
            let cells = row.children();
            let has_cells = cells.iter().any(|cell| named(&cell, &["td", "th"]));
            let in_head = row
                .parent()
                .is_some_and(|parent| named(&parent, &["thead"]));
            head_rows += usize::from(has_cells && in_head);
            later_head_row |= has_cells && row_in_section > 0 && in_head;
            grid |= cells.iter().any(|cell| {
                named(&cell, &["td", "th"])
                    && (span(&cell, "colspan", 1, 1000) != 1
                        || span(&cell, "rowspan", usize::MAX, 65_534) != 1)
            });
        });
        grid |= later_head_row || head_rows > 1;
        // Таблица, из которой библиотека не извлечёт ни одной ячейки, выводит своих детей,
        // в том числе подпись, один раз. Библиотека разобрала бы подпись дважды, а с ней и
        // вложенные таблицы.
        if !grid && library_table_cells(element.node) == 0 {
            let content = handlers.walk_children_content(element.node, element.context);
            let content = content.trim_matches('\n');
            return (!content.is_empty()).then(|| format!("\n\n{content}\n\n").into());
        }
    }
    // Каждая ячейка и подпись преобразуются ровно один раз. Библиотеке таблица после этого
    // не передаётся: таблицу, которую выводила бы она, пишем по её правилам из уже
    // преобразованных ячеек. Иначе ячейки разбирались бы дважды, а таблица в подписи –
    // заново на каждом уровне вложенности.
    let Some(rows) = table_grid(element.node, &mut |cell| {
        let text = handlers
            .handle(cell, Context::BLOCK)
            .map(|result| result.content)
            .unwrap_or_default();
        let text = trim_cell(&text)
            .replace('\r', "")
            .replace('\n', " ")
            .replace('|', "\\|");
        trim_cell(&text).to_owned()
    }) else {
        oversized.store(true, Ordering::Relaxed);
        return Some(String::new().into());
    };
    let widths = column_widths(&rows);
    // Столбцы выравниваются пробелами, как у библиотеки. Одна длинная ячейка добавила бы
    // столько же пробелов каждой строке, поэтому большая таблица выводится без них.
    let aligned = aligned_table_chars(&widths, rows.len()) <= ALIGNED_TABLE_CHARS;
    let mut out = String::from("\n\n");
    // Подпись – абзац перед таблицей, как у библиотеки.
    for caption in element.node.children().iter() {
        if named(&caption, &["caption"])
            && let Some(result) = handlers.handle(&caption, Context::BLOCK)
        {
            out.push_str(trim_cell(&result.content));
            out.push_str("\n\n");
        }
    }
    // Предел библиотеки проверяется по её ячейкам; если она бы его превысила, а сетка нет,
    // выводится сетка. Сеткой выводится и таблица, в которой библиотека потеряла бы ячейку:
    // строку из <th> после пустой строки <thead>, заголовок, заменённый следующим <thead>.
    let cells = rows.iter().map(Vec::len).sum::<usize>();
    let library = (!grid && aligned && library_table_cells(element.node) <= MAX_CELLS)
        .then(|| library_layout(element.node))
        .filter(|layout| {
            layout.header.len() + layout.body.iter().map(Vec::len).sum::<usize>() == cells
        });
    if let Some(layout) = library {
        let cell = |(row, column): &(usize, usize)| rows[*row][*column].as_str();
        // Без строки заголовка библиотека ставит пустую: push_table дополняет короткие
        // строки пустыми ячейками, так что пустой заголовок становится строкой пустых ячеек.
        let mut lines: Vec<Vec<&str>> = vec![layout.header.iter().map(cell).collect()];
        lines.extend(
            layout
                .body
                .iter()
                .map(|places| places.iter().map(cell).collect()),
        );
        push_table(&mut out, &lines, &column_widths(&lines), true);
    } else {
        push_table(&mut out, &rows, &widths, aligned);
    }
    out.push('\n');
    Some(out.into())
}

// Текст узла и его потомков как есть; <br> даёт перевод строки.
fn listing_text(node: &Node<'_>, out: &mut String) {
    for child in node.children().iter() {
        if let Some(text) = child.text() {
            out.push_str(&text);
        } else if named(&child, &["br"]) {
            out.push('\n');
        } else {
            listing_text(&child, out);
        }
    }
}

// Листинг в <pre> без <code>. В ограждение идёт только текст: библиотека превратила бы
// вложенные теги (<b>, <i>, <a>) в знаки Markdown, и они попали бы в код.
// Остальные <pre> – с <code>, в ячейке таблицы, внутри другого <pre> – выводит библиотека.
fn bare_pre(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    #[cfg(test)]
    tests::PRE_SEEN.with(|seen| seen.set(seen.get() + 1));
    let mut inside = element.node.parent();
    while let Some(node) = inside {
        if named(&node, &["pre"]) {
            return handlers.fallback(element);
        }
        inside = node.parent();
    }
    let code_block = |node: &Node<'_>| {
        named(node, &["code"]) && node.parent().is_some_and(|parent| named(&parent, &["pre"]))
    };
    if !element.context.is_block()
        || element.context.literal
        || element.node.find(code_block).is_some()
    {
        return handlers.fallback(element);
    }
    let mut text = String::new();
    listing_text(element.node, &mut text);
    let class = element.node.attr("class");
    let language = class
        .as_deref()
        .into_iter()
        .flat_map(str::split_ascii_whitespace)
        .find_map(|name| name.strip_prefix("language-"))
        .filter(|name| {
            name.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '#'))
        })
        .unwrap_or("");
    // Пустые строки в конце листинга – его часть, поэтому текст не обрезается.
    let fence = fence(&text);
    let end = if text.ends_with('\n') { "" } else { "\n" };
    Some(format!("\n\n{fence}{language}\n{text}{end}{fence}\n\n").into())
}

// Элементы, содержимое которых разбор HTML читает как сырой текст или отдельное дерево.
// Пустой элемент такого вида в записи XML (`<title/>`) HTML принимает за открывающий тег
// и забирает в него остаток страницы.
const RAW_TEXT_ELEMENTS: [&str; 10] = [
    "title", "script", "style", "template", "noscript", "textarea", "iframe", "xmp", "noembed",
    "noframes",
];

// XHTML разбирается как HTML, поэтому пустые элементы из списка получают закрывающий тег.
// Комментарий XML убирается, а секция CDATA становится текстом: разбор HTML не знает
// их внутри заголовка или сценария и вне них, и их части попадали бы в документ.
// Значения атрибутов не меняются.
fn close_empty_elements(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    'scan: while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        for (open, close) in [("<!--", "-->"), ("<![CDATA[", "]]>")] {
            if let Some(body) = rest.strip_prefix(open) {
                let end = body.find(close).unwrap_or(body.len());
                if open == "<![CDATA[" {
                    out.push_str(
                        &body[..end]
                            .replace('&', "&amp;")
                            .replace('<', "&lt;")
                            .replace('>', "&gt;"),
                    );
                }
                rest = &body[(end + close.len()).min(body.len())..];
                continue 'scan;
            }
        }
        // Конец тега ищем вне кавычек: знак «>» бывает и в значении атрибута.
        let mut quote = None;
        let end = rest.bytes().enumerate().skip(1).find_map(|(at, byte)| {
            match (quote, byte) {
                (None, b'"' | b'\'') => quote = Some(byte),
                (Some(open), _) if open == byte => quote = None,
                (None, b'>') => return Some(at),
                _ => {}
            }
            None
        });
        let Some(end) = end else {
            break;
        };
        let tag = &rest[..=end];
        let name = tag[1..]
            .split(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>'))
            .next()
            .unwrap_or_default();
        match tag.strip_suffix("/>") {
            Some(open)
                if RAW_TEXT_ELEMENTS
                    .iter()
                    .any(|raw| name.eq_ignore_ascii_case(raw)) =>
            {
                out.push_str(open.trim_end());
                out.push_str("></");
                out.push_str(name);
                out.push('>');
            }
            _ => out.push_str(tag),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

pub(super) fn xhtml(input: &str) -> Result<String> {
    html(&close_empty_elements(input))
}

// Глубже этого уровня разметку не разбираем. В счёт входят <html> и <body>.
// Версия 1.0.3 предела не имела и читала до 525 уровней, глубже её процесс чтения падал;
// предел должен оставаться выше, чтобы прежде читавшиеся страницы не получали отказ.
const MAX_HTML_DEPTH: usize = 1024;
// Разбор рекурсивный. По замеру отладочная сборка с таким стеком читает 2046 уровней
// блоков, списков, цитат, таблиц и выделений и падает на 4000.
const HTML_STACK: usize = 16 * 1024 * 1024;

pub(super) fn html(input: &str) -> Result<String> {
    let failed = || Message::new("Could not convert HTML.", "Не удалось преобразовать HTML.");
    // Свой поток даёт запас стека, которого нет у вызывающего.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(HTML_STACK)
            .spawn_scoped(scope, || markdown_from_html(input))
            .map_err(|_| failed())?
            .join()
            .map_err(|_| failed())?
    })
}

fn markdown_from_html(input: &str) -> Result<String> {
    // Загружаем только переданную строку. Внешние изображения и скрипты не нужны.
    let safe = ammonia::Builder::default()
        .add_clean_content_tags(&["title"])
        .rm_tags(&["img", "picture", "source", "video", "audio"])
        .link_rel(None)
        .clean(input)
        .to_string();
    let options = htmd::options::Options {
        // Текст в <pre> без <code> – такой же листинг: ограждение не даёт ему стать разметкой.
        bare_pre_as_code_block: true,
        // Библиотека проверяет глубину до обхода дерева.
        nesting_depth_limit: NestingDepthLimit::Error(MAX_HTML_DEPTH),
        ..Default::default()
    };
    let oversized = std::sync::Arc::new(AtomicBool::new(false));
    let flag = std::sync::Arc::clone(&oversized);
    let converted = htmd::HtmlToMarkdown::builder()
        .options(options)
        .add_handler(
            vec!["table"],
            move |handlers: &dyn Handlers, element: &Element| {
                row_header_table(handlers, element, &flag)
            },
        )
        .add_handler(vec!["pre"], bare_pre)
        .build()
        .convert(&safe);
    if oversized.load(Ordering::Relaxed) {
        return Err(table_too_large());
    }
    converted
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::InvalidData {
                Message::new(
                    format!(
                        "The HTML is nested deeper than {MAX_HTML_DEPTH} levels. Simplify the markup and try again."
                    ),
                    format!(
                        "Вложенность HTML больше {MAX_HTML_DEPTH} уровней. Упростите разметку и повторите попытку."
                    ),
                )
                .help(Topic::Limits)
            } else {
                Message::new("Could not convert HTML.", "Не удалось преобразовать HTML.")
            }
        })
}

// Ограждение блока кода: длиннее самой длинной цепочки обратных кавычек в тексте.
fn fence(text: &str) -> String {
    let run = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat((run + 1).max(3))
}

fn code(text: &str, language: &str) -> String {
    let fence = fence(text);
    format!(
        "{fence}{language}\n{}\n{fence}",
        text.trim_end_matches('\n')
    )
}

pub(super) fn json(input: &str) -> Result<String> {
    let value = super::json::parse(input, "JSON")?;
    // В ячейке таблицы нулевой символ записать нечем: строки «a\0b» и «ab» совпали бы.
    let has_nul = |row: &Value| {
        row.as_object().is_some_and(|fields| {
            fields.iter().any(|(name, value)| {
                name.contains('\0') || value.as_str().is_some_and(|s| s.contains('\0'))
            })
        })
    };
    if let Some(items) = value
        .as_array()
        .filter(|a| !a.is_empty() && a.iter().all(Value::is_object) && !a.iter().any(has_nul))
    {
        let mut keys = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for row in items {
            for name in row.as_object().unwrap().keys() {
                if seen.insert(name) {
                    keys.push(name.clone());
                }
            }
        }
        if !keys.is_empty() && keys.len().saturating_mul(items.len() + 1) <= MAX_CELLS {
            let mut rows = vec![keys.clone()];
            for item in items {
                rows.push(
                    keys.iter()
                        .map(|k| match item.get(k) {
                            None => String::new(),
                            Some(Value::String(s)) => s.clone(),
                            Some(v) => v.to_string(),
                        })
                        .collect(),
                );
            }
            return table(&rows, Cells::Literal);
        }
    }
    Ok(code(
        &serde_json::to_string_pretty(&value).map_err(|_| {
            Message::new(
                "Could not turn the JSON into text.",
                "Не удалось преобразовать JSON в текст.",
            )
        })?,
        "json",
    ))
}

// Сколько нарушений в ячейках блокнота называет одно сообщение.
const NOTEBOOK_PROBLEMS: usize = 5;

pub(super) fn notebook(input: &str) -> Result<String> {
    let value = super::json::parse(input, "IPYNB")?;
    let cells = value["cells"].as_array().ok_or_else(|| {
        Message::new(
            "No cells array was found in the notebook.",
            "В блокноте не найден список ячеек.",
        )
        .help(Topic::Json)
    })?;
    let lang = value["metadata"]["language_info"]["name"]
        .as_str()
        .unwrap_or("");
    let lang = if lang
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        lang
    } else {
        ""
    };
    let mut parts = Vec::new();
    // Ячейку с неверным полем source нельзя молча пропустить: называем первые нарушения.
    let mut problems = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        let number = index + 1;
        let lines = match cell.get("source") {
            Some(Value::String(text)) => Ok(text.clone()),
            Some(Value::Array(items)) => match items.iter().position(|item| !item.is_string()) {
                None => Ok(items.iter().filter_map(Value::as_str).collect()),
                Some(at) => Err((
                    format!("Cell {number}: item {} of source is not a string.", at + 1),
                    format!(
                        "Ячейка {number}: элемент {} поля source не является строкой.",
                        at + 1
                    ),
                )),
            },
            Some(_) => Err((
                format!("Cell {number}: source must be a string or a list of strings."),
                format!("Ячейка {number}: поле source должно быть строкой или списком строк."),
            )),
            None => Err((
                format!("Cell {number}: source is missing."),
                format!("Ячейка {number}: нет поля source."),
            )),
        };
        let text = match lines {
            Ok(text) => text,
            Err(problem) => {
                if problems.len() < NOTEBOOK_PROBLEMS {
                    problems.push(problem);
                }
                continue;
            }
        };
        if cell["cell_type"] == "code" {
            parts.push(code(&text, lang));
        } else {
            parts.push(text);
        }
    }
    if !problems.is_empty() {
        let list = |pick: fn(&(String, String)) -> &str| {
            problems.iter().map(pick).collect::<Vec<_>>().join(" ")
        };
        return Err(Message::new(
            format!("Invalid IPYNB. {}", list(|problem| &problem.0)),
            format!("Ошибка в IPYNB. {}", list(|problem| &problem.1)),
        )
        .help(Topic::Json));
    }
    Ok(parts.join("\n\n"))
}

// Atom 1.0 и Atom 0.3.
const ATOM: [&str; 2] = ["http://www.w3.org/2005/Atom", "http://purl.org/atom/ns#"];
const XHTML: &str = "http://www.w3.org/1999/xhtml";
// Полный текст записи в лентах RSS.
const RSS_CONTENT: &str = "http://purl.org/rss/1.0/modules/content/";

fn in_atom(space: &str) -> bool {
    ATOM.contains(&space)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// Элементы HTML без содержимого: закрывающего тега у них нет.
const VOID_ELEMENTS: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

// Разметка HTML из разобранного дерева XHTML. Теги пишутся по именам без префикса,
// текст и секции CDATA – с заменой знаков разметки, пустой элемент получает
// закрывающий тег. Обход без рекурсии: глубина вложенности XML не ограничена.
fn xhtml_markup(root: roxmltree::Node<'_, '_>) -> String {
    enum Step<'a, 'input> {
        Open(roxmltree::Node<'a, 'input>),
        Close(&'a str),
    }
    let plain = |name: &str| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    // Разметкой становятся элементы XHTML и элементы без своего пространства имён:
    // в лентах встречается содержимое, где его забыли объявить, и такие элементы
    // наследуют пространство имён самого поля. Элемент другого словаря даёт только текст.
    let host = root.tag_name().namespace();
    let markup = |node: roxmltree::Node<'_, '_>| {
        let space = node.tag_name().namespace();
        space.is_none() || space == Some(XHTML) || space == host
    };
    let mut out = String::new();
    let mut steps: Vec<Step<'_, '_>> = root.children().rev().map(Step::Open).collect();
    while let Some(step) = steps.pop() {
        let node = match step {
            Step::Close(name) => {
                out.push_str("</");
                out.push_str(name);
                out.push('>');
                continue;
            }
            Step::Open(node) => node,
        };
        if node.is_text() {
            out.push_str(&escaped(node.text().unwrap_or_default()));
            continue;
        }
        if !node.is_element() {
            continue;
        }
        let name = node.tag_name().name();
        if plain(name) && markup(node) {
            out.push('<');
            out.push_str(name);
            // Атрибут с префиксом относится к другому словарю: `extra:href` – не адрес ссылки.
            for attribute in node
                .attributes()
                .filter(|a| a.namespace().is_none() && plain(a.name()))
            {
                out.push_str(&format!(
                    " {}=\"{}\"",
                    attribute.name(),
                    escaped(attribute.value()).replace('"', "&quot;")
                ));
            }
            out.push('>');
            if VOID_ELEMENTS.contains(&name) {
                continue;
            }
            steps.push(Step::Close(name));
        }
        steps.extend(node.children().rev().map(Step::Open));
    }
    out
}

// Весь текст, лежащий прямо в поле. Комментарий делит его на несколько узлов.
fn direct_text(node: roxmltree::Node<'_, '_>) -> String {
    node.children()
        .filter(|child| child.is_text())
        .filter_map(|child| child.text())
        .collect()
}

// Видимый знак: не пробел и не невидимый знак форматирования (мягкий перенос, пробел
// нулевой ширины, знаки и изоляторы направления, соединитель слов, BOM). Поле из одних невидимых
// знаков текстом не считается.
fn visible(c: char) -> bool {
    !c.is_whitespace()
        && !matches!(
            c,
            '\u{AD}'
                | '\u{61C}'
                | '\u{180E}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

// Видимый текст разметки HTML: есть ли в ней что-то, кроме пробелов.
fn html_has_text(markup: &str) -> bool {
    document_text(markup, Declared::Html).chars().any(visible)
}

// Текст поля записи и есть ли в поле текст. У полей Atom вид содержимого задаёт
// атрибут type, остальные поля лент по обычаю несут HTML. Текст решается по самому
// полю, а не по Markdown: пустой пункт списка или черта дают в Markdown знаки, но не
// текст, а знаки препинания в обычном тексте – текст. Картинки преобразование HTML не
// выводит, поэтому и текстом их не считаем.
fn feed_text(node: roxmltree::Node<'_, '_>) -> Result<(String, bool)> {
    let text = direct_text(node);
    // Тип MIME сравнивается без параметров и без учёта регистра.
    let kind = match node.tag_name().namespace() {
        Some(space) if in_atom(space) => node.attribute("type").unwrap_or("text"),
        _ => "html",
    };
    let kind = kind
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let kind = kind.as_str();
    // Содержимое Atom с типом, который не текст и не XML, записано в Base64 (RFC 4287,
    // раздел 4.1.3.3): текста в нём нет.
    let binary = kind.contains('/')
        && !kind.starts_with("text/")
        && !kind.ends_with("/xml")
        && !kind.ends_with("+xml");
    if binary {
        return Ok((String::new(), false));
    }
    let (markdown, has_text) = match kind {
        "html" | "text/html" => (html(&text)?, html_has_text(&text)),
        "xhtml" | "application/xhtml+xml" => {
            let markup = xhtml_markup(node);
            (html(&markup)?, html_has_text(&markup))
        }
        // Содержимое другого типа XML – вложенные элементы: нужен весь их текст.
        // Границы элементов разделяют текст, комментарий – нет.
        _ if kind.ends_with("/xml") || kind.ends_with("+xml") => {
            let mut text = String::new();
            // Обход без рекурсии: вложенность XML бывает большой. None – конец элемента.
            let mut stack: Vec<Option<roxmltree::Node<'_, '_>>> =
                node.children().rev().map(Some).collect();
            while let Some(step) = stack.pop() {
                match step {
                    None => text.push('\n'),
                    Some(child) if child.is_text() => {
                        text.push_str(child.text().unwrap_or_default());
                    }
                    Some(child) if child.is_element() => {
                        text.push('\n');
                        stack.push(None);
                        stack.extend(child.children().rev().map(Some));
                    }
                    Some(_) => {}
                }
            }
            let has_text = text.chars().any(visible);
            (html(&escaped(&text))?, has_text)
        }
        // Буквальные угловые скобки должны дойти до результата текстом.
        _ => (html(&escaped(&text))?, text.chars().any(visible)),
    };
    Ok((markdown.trim().to_owned(), has_text))
}

pub(super) fn xml(input: &str, language: Language) -> Result<String> {
    // DOCTYPE есть в plist, DocBook и старых лентах. Внешние определения библиотека
    // не загружает, а лавину вложенных сущностей останавливает ошибкой.
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(input, options).map_err(|e| {
        let pos = e.pos();
        Message::new(
            format!("Invalid XML. Check line {}, column {}.", pos.row, pos.col),
            format!(
                "Ошибка в структуре XML. Проверьте строку {}, позицию {}.",
                pos.row, pos.col
            ),
        )
    })?;
    // Корень feed бывает и в обычных данных, поэтому лента Atom узнаётся по пространству имён.
    let root = doc.root_element().tag_name();
    let is_feed = match root.name() {
        "rss" | "RDF" => true,
        "feed" => root.namespace().is_some_and(|space| ATOM.contains(&space)),
        _ => false,
    };
    if !is_feed {
        return Ok(code(input, "xml"));
    }
    let atom = root.name() == "feed";
    let mut parts = Vec::new();
    // Записи – дети корня ленты либо её channel, а не элементы внутри содержимого записей.
    let feed_root = doc.root_element();
    let in_feed = |item: &roxmltree::Node<'_, '_>| {
        item.parent_element().is_some_and(|parent| {
            parent == feed_root
                || (parent.tag_name().name() == "channel"
                    && parent.parent_element() == Some(feed_root))
        })
    };
    for item in doc.descendants().filter(|n| {
        // У Atom запись – entry в пространстве имён Atom, у RSS – item.
        let entry = if atom {
            n.tag_name().name() == "entry" && n.tag_name().namespace().is_some_and(in_atom)
        } else {
            n.tag_name().name() == "item"
        };
        entry && in_feed(n)
    }) {
        let field = |names: &[&str]| {
            item.children()
                .find(|c| names.contains(&c.tag_name().name()))
        };
        let title = field(&["title"]).map(direct_text).unwrap_or_default();
        let title = match title.trim() {
            "" => language.pick("Post", "Публикация"),
            title => title,
        };
        // В Atom у записи бывает несколько ссылок: нужна страница записи, а не адрес ленты.
        let links = || item.children().filter(|c| c.tag_name().name() == "link");
        let link = links()
            .find(|link| atom && matches!(link.attribute("rel"), None | Some("alternate")))
            .or_else(|| links().next());
        let address = link
            .and_then(|n| n.attribute("href").or_else(|| n.text()))
            .unwrap_or("")
            .trim();
        // Полный текст записи, а если его нет – аннотация. У Atom главнее своё поле
        // content, у остальных лент – content:encoded. Аннотация читается, только когда
        // она нужна: её ошибка не должна мешать полному тексту.
        let own = |c: &roxmltree::Node<'_, '_>| {
            c.tag_name().name() == "content" && c.tag_name().namespace().is_none_or(in_atom)
        };
        let encoded = |c: &roxmltree::Node<'_, '_>| {
            c.tag_name().name() == "encoded" && c.tag_name().namespace() == Some(RSS_CONTENT)
        };
        let order: [&dyn Fn(&roxmltree::Node<'_, '_>) -> bool; 2] = if atom {
            [&own, &encoded]
        } else {
            [&encoded, &own]
        };
        // Поле из одной разметки без текста (черта, пустой листинг, пустой пункт списка)
        // полным текстом не считается, но выводится, если больше ничего нет.
        let mut full = String::new();
        let mut full_has_text = false;
        for wanted in order {
            if let Some(node) = item.children().find(|c| wanted(c)) {
                let (text, has_text) = feed_text(node)?;
                if has_text {
                    full = text;
                    full_has_text = true;
                    break;
                }
                if full.is_empty() {
                    full = text;
                }
            }
        }
        let body = match field(&["description", "summary"]) {
            Some(node) if !full_has_text => {
                let (summary, _) = feed_text(node)?;
                if summary.is_empty() { full } else { summary }
            }
            _ => full,
        };
        parts.push(
            format!("## {title}\n\n{body}\n\n{address}")
                .trim_end()
                .to_owned(),
        );
    }
    if parts.is_empty() {
        return Ok(code(input, "xml"));
    }
    Ok(parts.join("\n\n"))
}

// Почему текстовую часть письма не удалось прочитать.
enum Undecoded {
    Base64,
    QuotedPrintable,
    Other,
}

fn part_text(part: &ParsedMail<'_>, failures: &mut Vec<Undecoded>) -> Option<String> {
    match part.get_body() {
        Ok(text) => Some(text),
        Err(error) => {
            failures.push(match error {
                MailParseError::Base64DecodeError(_) => Undecoded::Base64,
                MailParseError::QuotedPrintableDecodeError(_) => Undecoded::QuotedPrintable,
                _ => Undecoded::Other,
            });
            None
        }
    }
}

// Текст письма без вложений. Части, которые не удалось декодировать, попадают в `failures`.
fn mail_body(part: &ParsedMail<'_>, failures: &mut Vec<Undecoded>) -> Result<String> {
    if part.get_content_disposition().disposition == mailparse::DispositionType::Attachment {
        return Ok(String::new());
    }
    match part.ctype.mimetype.as_str() {
        "text/plain" => Ok(part_text(part, failures)
            .unwrap_or_default()
            .trim()
            .to_owned()),
        "text/html" => match part_text(part, failures) {
            Some(source) => Ok(html(&source)?.trim().to_owned()),
            None => Ok(String::new()),
        },
        // Одно и то же письмо в нескольких видах: берём один, сначала обычный текст.
        // Нечитаемый вид не мешает, если читается другой.
        "multipart/alternative" => {
            let mut unread = Vec::new();
            let kinds: [fn(&ParsedMail<'_>) -> bool; 3] = [
                |p| p.ctype.mimetype == "text/plain",
                |p| p.ctype.mimetype == "text/html",
                |p| !p.subparts.is_empty(),
            ];
            for kind in kinds {
                for version in part.subparts.iter().filter(|p| kind(p)) {
                    // Потери выбранной версии – потери письма; потери отвергнутых
                    // версий важны, только если не прочитана ни одна.
                    let mut own = Vec::new();
                    let text = mail_body(version, &mut own)?;
                    if !text.is_empty() {
                        failures.append(&mut own);
                        return Ok(text);
                    }
                    unread.append(&mut own);
                }
            }
            failures.append(&mut unread);
            Ok(String::new())
        }
        // Остальные составные части: тексты по порядку, картинки и файлы пропускаются.
        _ => {
            let mut texts = Vec::new();
            for inner in &part.subparts {
                let text = mail_body(inner, failures)?;
                if !text.is_empty() {
                    texts.push(text);
                }
            }
            Ok(texts.join("\n\n"))
        }
    }
}

fn letter(language: Language, subject: &str, from: &str, date: &str, body: &str) -> Result<String> {
    if body.trim().is_empty() {
        return Err(Message::new(
            "The message has no readable body. Attachments are skipped.",
            "Не удалось найти текст письма. Вложения не обрабатываются.",
        ));
    }
    let mut parts = vec![];
    if !subject.is_empty() {
        parts.push(format!("# {subject}"));
    }
    if !from.is_empty() {
        parts.push(format!("**{}:** {from}", language.pick("From", "От")));
    }
    if !date.is_empty() {
        parts.push(format!("**{}:** {date}", language.pick("Date", "Дата")));
    }
    parts.push(body.trim().to_owned());
    Ok(parts.join("\n\n"))
}

pub(super) fn eml(data: &[u8], language: Language, notices: &mut Vec<Message>) -> Result<String> {
    let mail = mailparse::parse_mail(data)
        .map_err(|_| Message::new("Could not read the EML file.", "Ошибка чтения EML."))?;
    let mut failures = Vec::new();
    let body = mail_body(&mail, &mut failures)?;
    if let Some(first) = failures.first() {
        if body.is_empty() {
            let (en, ru) = match first {
                Undecoded::Base64 => ("the Base64 data is damaged", "повреждены данные Base64"),
                Undecoded::QuotedPrintable => (
                    "the quoted-printable data is damaged",
                    "повреждены данные quoted-printable",
                ),
                Undecoded::Other => (
                    "check whether the file is damaged",
                    "проверьте, не повреждён ли файл",
                ),
            };
            return Err(Message::new(
                format!("Could not decode the message text: {en}."),
                format!("Не удалось декодировать текст письма: {ru}."),
            ));
        }
        notices.push(Message::new(
            "Part of the message text could not be decoded and was skipped.",
            "Часть текста письма не удалось декодировать, она пропущена.",
        ));
    }
    let get = |key| mail.headers.get_first_value(key).unwrap_or_default();
    letter(language, &get("Subject"), &get("From"), &get("Date"), &body)
}

// Кодировка однобайтовых строк письма по номеру кодовой страницы Windows.
fn code_page(number: u32) -> Option<&'static Encoding> {
    let label = match number {
        1250..=1258 => format!("windows-{number}"),
        866 => "ibm866".to_owned(),
        20866 => "koi8-r".to_owned(),
        21866 => "koi8-u".to_owned(),
        28591 => "windows-1252".to_owned(),
        28592..=28606 => format!("iso-8859-{}", number - 28590),
        65001 => "utf-8".to_owned(),
        932 => "shift_jis".to_owned(),
        936 => "gbk".to_owned(),
        949 => "euc-kr".to_owned(),
        950 => "big5".to_owned(),
        _ => return None,
    };
    Encoding::for_label(label.as_bytes())
}

// Кодовая страница сообщения из потока свойств: заголовок, затем записи по 16 байт
// (вид и номер свойства, флаги, значение). Сначала PidTagMessageCodepage,
// при его отсутствии PidTagInternetCodepage.
fn message_code_page(properties: &[u8]) -> Option<u32> {
    const HEADER: usize = 32;
    let (records, _) = properties.get(HEADER..)?.as_chunks::<16>();
    [0x3FFD_0003_u32, 0x3FDE_0003].into_iter().find_map(|tag| {
        let record = records
            .iter()
            .find(|record| record[..4] == tag.to_le_bytes())?;
        Some(u32::from_le_bytes([
            record[8], record[9], record[10], record[11],
        ]))
    })
}

pub(super) fn msg(data: &[u8], language: Language, notices: &mut Vec<Message>) -> Result<String> {
    let mut file = cfb::CompoundFile::open(Cursor::new(data))
        .map_err(|_| Message::new("Could not open the MSG file.", "Не удалось открыть MSG."))?;
    let mut properties = Vec::new();
    if let Ok(stream) = file.open_stream("/__properties_version1.0") {
        // Нечитаемый поток свойств – то же, что его отсутствие.
        if stream
            .take(MAX_MARKDOWN as u64)
            .read_to_end(&mut properties)
            .is_err()
        {
            properties.clear();
        }
    }
    let declared = message_code_page(&properties).and_then(code_page);
    let mut guessed = false;
    let mut property = |id: &str| -> String {
        for encoding in ["001F", "001E"] {
            let path = format!("/__substg1.0_{id}{encoding}");
            if let Ok(stream) = file.open_stream(path) {
                let mut raw = Vec::new();
                if stream
                    .take(MAX_MARKDOWN as u64 + 1)
                    .read_to_end(&mut raw)
                    .is_err()
                {
                    continue;
                }
                let s = if encoding == "001F" {
                    let (pairs, rest) = raw.as_chunks::<2>();
                    if !rest.is_empty() {
                        continue;
                    }
                    let wide: Vec<_> = pairs.iter().copied().map(u16::from_le_bytes).collect();
                    String::from_utf16_lossy(&wide)
                } else {
                    // Латиница во всех этих кодировках одна: гадать приходится о прочем.
                    guessed |= declared.is_none() && !raw.is_ascii();
                    declared
                        .unwrap_or(WINDOWS_1251)
                        .decode_without_bom_handling(&raw)
                        .0
                        .into_owned()
                };
                return s.trim_end_matches('\0').to_owned();
            }
        }
        String::new()
    };
    let subject = property("0037");
    let from = property("0C1A");
    let body = property("1000");
    if guessed {
        notices.push(Message::new(
            "The message text was read as Windows-1251. Check the Cyrillic characters.",
            "Текст письма прочитан как Windows-1251. Проверьте кириллицу.",
        ));
    }
    letter(language, &subject, &from, "", &body)
}

#[cfg(test)]
mod tests {
    use super::markdown_from_html;
    use std::cell::Cell;

    thread_local! {
        // Сколько раз разбирался элемент <pre>: по нему видно, сколько раз преобразовалась
        // ячейка или подпись, в которой он лежит.
        pub(super) static PRE_SEEN: Cell<usize> = const { Cell::new(0) };
    }

    fn pre_conversions(page: &str) -> usize {
        PRE_SEEN.with(|seen| seen.set(0));
        markdown_from_html(page).unwrap();
        PRE_SEEN.with(Cell::get)
    }

    #[test]
    fn every_table_cell_and_caption_is_converted_once() {
        let cases = [
            // Обычная таблица: её записывают по правилам библиотеки.
            (
                "<table><tr><th><pre>a</pre></th></tr><tr><td><pre>b</pre></td></tr></table>",
                2,
            ),
            // Таблица с заголовками строк и таблица с объединением: сетка.
            (
                "<table><tr><th><pre>a</pre></th><td><pre>b</pre></td></tr></table>",
                2,
            ),
            (
                r#"<table><tr><th>h</th><th>g</th></tr><tr><td colspan="2"><pre>b</pre></td></tr></table>"#,
                1,
            ),
            // Подпись и таблица в подписи.
            (
                "<table><caption><pre>c</pre><table><tr><th><pre>a</pre></th></tr><tr><td><pre>b</pre></td></tr></table></caption><tr><th><pre>d</pre></th></tr><tr><td>v</td></tr></table>",
                4,
            ),
            // Таблица в ячейке: её пишет библиотека внутри ячейки.
            (
                "<table><tr><th>h</th></tr><tr><td><table><tr><th><pre>a</pre></th></tr><tr><td><pre>b</pre></td></tr></table></td></tr></table>",
                2,
            ),
            // Таблица без ячеек для библиотеки выводит подпись один раз.
            (
                "<table><caption><pre>c</pre></caption><thead><tr></tr></thead></table>",
                1,
            ),
            // Пустая строка заголовка, которую ставит библиотека, и та же таблица в подписи.
            (
                "<table><thead><tr></tr></thead><tbody><tr><td><pre>x</pre></td></tr></tbody></table>",
                1,
            ),
            (
                "<table><caption><table><thead><tr></tr></thead><tbody><tr><td><pre>x</pre></td></tr></tbody></table></caption><thead><tr></tr></thead><tbody><tr><td><pre>y</pre></td></tr></tbody></table>",
                2,
            ),
        ];
        for (page, expected) in cases {
            assert_eq!(pre_conversions(page), expected, "{page}");
        }
    }
}
