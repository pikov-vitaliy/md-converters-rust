//! Документы Office и EPUB читаются в памяти, без запуска редакторов.
use super::{Cells, MAX_CELLS, MAX_MARKDOWN, Result, table, table_too_large, text};
use crate::locale::Topic;
use crate::locale::{Language, Message};
use calamine::{Data, Reader, open_workbook_auto_from_rs};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};
use pulldown_cmark::{Event, Parser, Tag};
use roxmltree::{Document, Node, NodeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use zip::ZipArchive;

type Package<'a> = ZipArchive<Cursor<&'a [u8]>>;
const MAX_PART: u64 = 32 * 1024 * 1024;

fn package(data: &[u8]) -> Result<Package<'_>> {
    let zip = ZipArchive::new(Cursor::new(data)).map_err(|_| {
        Message::new(
            "This document is damaged or password-protected.",
            "Файл повреждён или защищён паролем.",
        )
    })?;
    if zip.len() > 10_000
        || zip
            .decompressed_size()
            .is_some_and(|size| size > 320 * 1024 * 1024)
    {
        return Err(Message::new(
            "The document is too large after decompression.",
            "Документ слишком велик после распаковки.",
        )
        .help(Topic::Limits));
    }
    Ok(zip)
}

fn part(zip: &mut Package<'_>, name: &str) -> Result<String> {
    let file = zip.by_name(name).map_err(|_| {
        Message::new(
            format!("Could not open document part {name}."),
            format!("Не удалось открыть часть документа {name}."),
        )
    })?;
    if file.size() > MAX_PART {
        return Err(Message::new(
            "A section in the document is too large.",
            "В документе слишком большой раздел.",
        )
        .help(Topic::Limits));
    }
    let mut bytes = Vec::new();
    file.take(MAX_PART + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Message::new("Could not read the document.", "Ошибка чтения документа."))?;
    if bytes.len() as u64 > MAX_PART {
        return Err(Message::new(
            "A section exceeds 32 MiB.",
            "Раздел документа больше 32 МиБ.",
        )
        .help(Topic::Limits));
    }
    text::decode(&bytes, text::Declared::None, &mut Vec::new())
}

fn damaged_markup() -> Message {
    Message::new(
        "The internal document markup is damaged.",
        "Внутренняя разметка документа повреждена.",
    )
}

fn parse(xml: &str) -> Result<Document<'_>> {
    Document::parse(xml).map_err(|_| damaged_markup())
}

fn tag<'a>(n: Node<'a, '_>) -> &'a str {
    n.tag_name().name()
}

fn attr<'a>(n: Node<'a, '_>, key: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == key).map(|a| a.value())
}

/// Ветви `mc:AlternateContent`, которые не читаются: у каждого выбора остаётся одна ветвь.
#[derive(Default)]
struct Branches(HashSet<NodeId>);

impl Branches {
    fn of(doc: &Document<'_>) -> Self {
        let alternates: Vec<_> = doc
            .descendants()
            .filter(|n| tag(*n) == "AlternateContent")
            .collect();
        if alternates.is_empty() {
            return Self::default();
        }
        // Читаемая ветвь содержит непустой текст во фрагменте или в поле слайда:
        // фрагмент лежит внутри ветви либо сама ветвь лежит внутри фрагмента.
        // Отдельно отмечены ветви, где есть не только пробелы: абзац из одних
        // пробелов в результат не попадает.
        let mut readable = HashSet::new();
        let mut visible = HashSet::new();
        // Удалённый в режиме правок текст и текст удалённых строк таблицы не читается,
        // поэтому ветвь он читаемой не делает.
        let removed = |n: Node<'_, '_>| n.ancestors().any(|a| tag(a) == "del" || row_deleted(a));
        for t in doc
            .descendants()
            .filter(|n| tag(*n) == "t" && n.text().is_some_and(|s| !s.is_empty()) && !removed(*n))
        {
            let mut branches = Vec::new();
            let mut in_run = false;
            for a in t.ancestors().skip(1) {
                match tag(a) {
                    "Choice" | "Fallback" => branches.push(a.id()),
                    "r" | "fld" => in_run = true,
                    _ => {}
                }
            }
            if in_run {
                if t.text().is_some_and(|s| !s.trim().is_empty()) {
                    visible.extend(branches.iter().copied());
                }
                readable.extend(branches);
            }
        }
        let mut skipped = HashSet::new();
        for alternate in alternates {
            let branches = || {
                alternate
                    .children()
                    .filter(|n| matches!(tag(*n), "Choice" | "Fallback"))
            };
            let choice = |texts: &HashSet<NodeId>| {
                branches().find(|n| tag(*n) == "Choice" && texts.contains(&n.id()))
            };
            let fallback = || branches().find(|n| tag(*n) == "Fallback");
            // Первая Choice с видимым текстом, иначе Fallback с видимым текстом,
            // иначе первая Choice с пробелами (это может быть пробел между словами),
            // иначе Fallback, иначе первая Choice.
            let chosen = choice(&visible)
                .or_else(|| fallback().filter(|n| visible.contains(&n.id())))
                .or_else(|| choice(&readable))
                .or_else(fallback)
                .or_else(|| branches().next());
            skipped.extend(branches().filter(|n| Some(*n) != chosen).map(|n| n.id()));
        }
        Self(skipped)
    }

    /// Узел лежит в ветви, которая не выбрана для своего `AlternateContent`.
    fn skips(&self, n: Node<'_, '_>) -> bool {
        !self.0.is_empty() && n.ancestors().any(|a| self.0.contains(&a.id()))
    }
}

/// Знак, который даёт элемент текста внутри фрагмента.
fn text_piece<'a>(n: Node<'a, '_>) -> Option<&'a str> {
    Some(match tag(n) {
        "t" => n.text().unwrap_or_default(),
        "br" | "cr" => "\n",
        "tab" => "\t",
        // Word хранит неразрывный дефис отдельным элементом, а не символом.
        "noBreakHyphen" => "\u{2011}",
        _ => return None,
    })
}

/// Текст абзаца слайда: все фрагменты подряд, кроме невыбранных ветвей.
fn text_runs(p: Node<'_, '_>, skipped: &Branches) -> String {
    let mut out = String::new();
    for n in p.descendants().filter(Node::is_element) {
        if let Some(piece) = text_piece(n)
            && !skipped.skips(n)
        {
            out.push_str(piece);
        }
    }
    out
}

/// Ближайший предок с одним из названных имён. Сам узел не считается.
fn nearest<'a, 'i>(n: Node<'a, 'i>, names: &[&str]) -> Option<Node<'a, 'i>> {
    n.ancestors().skip(1).find(|a| names.contains(&tag(*a)))
}

/// Число из `w:val` у свойства строки или ячейки таблицы Word.
fn grid(node: Node<'_, '_>, properties: &str, name: &str) -> Option<usize> {
    node.children()
        .find(|n| tag(*n) == properties)?
        .children()
        .find(|n| tag(*n) == name)
        .and_then(|n| attr(n, "val"))?
        .parse()
        .ok()
}

/// Строка таблицы Word, удалённая в режиме правок: отметка `w:del` в её свойствах.
fn row_deleted(row: Node<'_, '_>) -> bool {
    // Имя проверяется первым: у других элементов детей бывает много.
    tag(row) == "tr"
        && row
            .children()
            .filter(|n| tag(*n) == "trPr")
            .flat_map(|n| n.children())
            .any(|n| tag(n) == "del")
}

/// Поместится ли ещё одна строка шириной `width` в предел ячеек таблицы.
/// Проверяется до создания пустых ячеек объединения.
fn row_fits(max_width: usize, rows: usize, width: usize) -> bool {
    max_width.max(width).saturating_mul(rows.saturating_add(1)) <= MAX_CELLS
}

/// Таблица Word или слайда. В ячейках Word – разметка документа, в таблице слайда –
/// простой текст: его знаки разметки Markdown выводятся буквально.
fn doc_table(
    node: Node<'_, '_>,
    skipped: &Branches,
    paragraph: &dyn Fn(Node<'_, '_>) -> String,
    cells: Cells,
) -> Result<String> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut max_width = 0usize;
    // Таблица в надписи – обычно вёрстка титульного листа: пустые строки там задают
    // отступы и в Markdown остались бы рядами пустых ячеек. В обычной таблице они остаются.
    let in_text_box = node.ancestors().any(|a| tag(a) == "txbxContent");
    // Строка и ячейка могут лежать в элементе управления содержимым (w:sdt),
    // поэтому берём потомков, а вложенные таблицы отсекаем по ближайшему предку.
    // Предел считает все прочитанные строки (`read_rows`), и пустые строки надписи,
    // которые не выводятся: их ячейки тоже создаются.
    let table_rows = node.descendants().filter(|n| {
        tag(*n) == "tr"
            && nearest(*n, &["tbl"]) == Some(node)
            && !skipped.skips(*n)
            && !row_deleted(*n)
    });
    for (read_rows, row) in table_rows.enumerate() {
        let before = grid(row, "trPr", "gridBefore").unwrap_or(0);
        let after = grid(row, "trPr", "gridAfter").unwrap_or(0);
        let cells: Vec<_> = row
            .descendants()
            .filter(|n| tag(*n) == "tc" && nearest(*n, &["tr"]) == Some(row) && !skipped.skips(*n))
            .map(|cell| {
                let span = grid(cell, "tcPr", "gridSpan").filter(|&n| n > 0);
                (cell, span.unwrap_or(1))
            })
            .collect();
        let width = cells
            .iter()
            .fold(before.saturating_add(after), |sum, (_, span)| {
                sum.saturating_add(*span)
            });
        if !row_fits(max_width, read_rows, width) {
            return Err(table_too_large());
        }
        max_width = max_width.max(width);
        let mut line = vec![String::new(); before];
        for (cell, span) in cells {
            line.push(
                cell.descendants()
                    .filter(|n| {
                        // Ячейка вложенной таблицы читается вместе с этой: её удалённые
                        // строки тоже не выводятся.
                        tag(*n) == "p"
                            && !skipped.skips(*n)
                            && !n.ancestors().take_while(|a| *a != cell).any(row_deleted)
                    })
                    .map(paragraph)
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            // Объединённая по горизонтали ячейка занимает несколько столбцов сетки.
            line.extend(std::iter::repeat_n(String::new(), span - 1));
        }
        line.extend(std::iter::repeat_n(String::new(), after));
        if in_text_box && line.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        rows.push(line);
    }
    table(&rows, cells)
}

/// Обычная и концевая сноска нумеруются в Word отдельно: их `w:id` совпадают.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Note {
    Foot,
    End,
}

type NoteKey = (Note, String);

#[derive(Default)]
struct WordInfo {
    styles: HashMap<String, String>,
    links: HashMap<String, String>,
    /// Блоки текста каждой сноски. Сноски без текста сюда не попадают.
    notes: HashMap<NoteKey, Vec<String>>,
    /// Для списка (`numId`) и уровня: пункты нумеруются, а не отмечаются маркером.
    numbering: HashMap<(String, usize), bool>,
}

fn word_info(zip: &mut Package<'_>) -> Result<WordInfo> {
    let mut info = WordInfo::default();
    if zip
        .file_names()
        .flatten()
        .any(|name| name == "word/styles.xml")
    {
        let styles = part(zip, "word/styles.xml")?;
        for style in parse(&styles)?.descendants().filter(|n| tag(*n) == "style") {
            let Some(id) = attr(style, "styleId") else {
                continue;
            };
            if let Some(name) = style
                .children()
                .find(|n| tag(*n) == "name")
                .and_then(|n| attr(n, "val"))
            {
                info.styles.insert(id.into(), name.into());
            }
        }
    }
    if zip
        .file_names()
        .flatten()
        .any(|name| name == "word/_rels/document.xml.rels")
    {
        let rels = part(zip, "word/_rels/document.xml.rels")?;
        for r in parse(&rels)?
            .descendants()
            .filter(|n| tag(*n) == "Relationship")
        {
            let (Some(id), Some(target)) = (attr(r, "Id"), attr(r, "Target")) else {
                continue;
            };
            if !attr(r, "Type").is_some_and(|s| s.ends_with("/hyperlink")) {
                continue;
            }
            if target.starts_with("https://")
                || target.starts_with("http://")
                || target.starts_with("mailto:")
            {
                const ESCAPE: &AsciiSet = &CONTROLS
                    .add(b' ')
                    .add(b'(')
                    .add(b')')
                    .add(b'<')
                    .add(b'>')
                    .add(b'\\');
                info.links
                    .insert(id.into(), utf8_percent_encode(target, ESCAPE).to_string());
            }
        }
    }
    if zip
        .file_names()
        .flatten()
        .any(|name| name == "word/numbering.xml")
    {
        let source = part(zip, "word/numbering.xml")?;
        let doc = parse(&source)?;
        let named = |name: &'static str| {
            doc.root_element()
                .children()
                .filter(move |n| tag(*n) == name)
        };
        let value = |n: Node<'_, '_>, name: &str| {
            n.children()
                .find(|c| tag(*c) == name)
                .and_then(|c| attr(c, "val"))
                .map(str::to_owned)
        };
        // Абзац называет numId, формат уровня записан в описании списка abstractNum.
        let mut formats: HashMap<&str, Vec<(usize, bool)>> = HashMap::new();
        for list in named("abstractNum") {
            let Some(id) = attr(list, "abstractNumId") else {
                continue;
            };
            for level in list.children().filter(|n| tag(*n) == "lvl") {
                let depth = attr(level, "ilvl").and_then(|v| v.parse().ok());
                if let (Some(depth), Some(format)) = (depth, value(level, "numFmt")) {
                    let ordered = !matches!(format.as_str(), "bullet" | "none");
                    formats.entry(id).or_default().push((depth, ordered));
                }
            }
        }
        for list in named("num") {
            let (Some(id), Some(source)) = (attr(list, "numId"), value(list, "abstractNumId"))
            else {
                continue;
            };
            for (depth, ordered) in formats.get(source.as_str()).into_iter().flatten() {
                info.numbering.insert((id.to_owned(), *depth), *ordered);
            }
        }
    }
    let mut notes = HashMap::new();
    for (kind, name, element) in [
        (Note::Foot, "word/footnotes.xml", "footnote"),
        (Note::End, "word/endnotes.xml", "endnote"),
    ] {
        if !zip.file_names().flatten().any(|n| n == name) {
            continue;
        }
        let source = part(zip, name)?;
        let doc = parse(&source)?;
        // У части сносок свои связи, поэтому адреса ссылок документа к ней не подходят.
        let reader = WordPart::new(&info, &doc, false);
        for note in doc.root_element().children().filter(|n| tag(*n) == element) {
            // Служебные записи: линии-разделители над сносками.
            if matches!(
                attr(note, "type"),
                Some("separator" | "continuationSeparator" | "continuationNotice")
            ) {
                continue;
            }
            let Some(id) = attr(note, "id") else {
                continue;
            };
            let blocks = word_blocks(note, &reader)?;
            if !blocks.is_empty() {
                notes.insert((kind, id.to_owned()), blocks);
            }
        }
    }
    info.notes = notes;
    Ok(info)
}

/// Сноски в порядке первого упоминания: по нему они получают номера.
#[derive(Default)]
struct Cited {
    order: Vec<NoteKey>,
    numbers: HashMap<NoteKey, usize>,
}

/// Часть документа Word вместе с тем, что нужно для чтения её абзацев.
struct WordPart<'a> {
    info: &'a WordInfo,
    skipped: Branches,
    /// Основной текст: только в нём действуют адреса ссылок документа.
    main: bool,
    cited: RefCell<Cited>,
}

impl<'a> WordPart<'a> {
    fn new(info: &'a WordInfo, doc: &Document<'_>, main: bool) -> Self {
        Self {
            info,
            skipped: Branches::of(doc),
            main,
            cited: RefCell::default(),
        }
    }

    /// Номер сноски для отметки. Ссылка на сноску, текста которой нет, номера не получает.
    /// Пока читаются сами сноски, их список ещё пуст, поэтому отметок в них не бывает.
    fn cite(&self, kind: Note, id: Option<&str>) -> Option<usize> {
        let key = (kind, id?.to_owned());
        if !self.info.notes.contains_key(&key) {
            return None;
        }
        let mut cited = self.cited.borrow_mut();
        if let Some(number) = cited.numbers.get(&key) {
            return Some(*number);
        }
        let number = cited.order.len() + 1;
        cited.order.push(key.clone());
        cited.numbers.insert(key, number);
        Some(number)
    }
}

/// Часть фрагмента: его текст или отметка сноски. Отметка начертания не получает.
enum Piece {
    Text(String),
    Mark(String),
}

/// Текст одного фрагмента по частям. Текст надписи, вложенной во фрагмент, сюда
/// не входит: у него свой фрагмент и свой абзац.
fn run_pieces(r: Node<'_, '_>, part: &WordPart<'_>) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for n in r.descendants().filter(Node::is_element) {
        let note = match tag(n) {
            "footnoteReference" => Some(Note::Foot),
            "endnoteReference" => Some(Note::End),
            _ => None,
        };
        let piece = text_piece(n);
        if (note.is_none() && piece.is_none())
            || nearest(n, &["r", "p"]) != Some(r)
            || part.skipped.skips(n)
        {
            continue;
        }
        if let Some(number) = note.and_then(|kind| part.cite(kind, attr(n, "id"))) {
            pieces.push(Piece::Mark(format!("[^{number}]")));
        }
        let Some(piece) = piece.filter(|text| !text.is_empty()) else {
            continue;
        };
        match pieces.last_mut() {
            Some(Piece::Text(text)) => text.push_str(piece),
            _ => pieces.push(Piece::Text(piece.to_owned())),
        }
    }
    pieces
}

/// Определение сноски в конце документа. Продолжение идёт с отступом в четыре
/// пробела: так Markdown относит его к той же сноске.
fn note_definition(number: usize, blocks: &[String]) -> String {
    let body = blocks
        .iter()
        .map(|block| block.trim_end())
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut out = format!("[^{number}]: ");
    for (index, line) in body.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
            if !line.is_empty() {
                out.push_str("    ");
            }
        }
        out.push_str(line);
    }
    out
}

/// Отрезок абзаца с одним начертанием. У готовой ссылки начертания нет.
struct Span {
    bold: bool,
    italic: bool,
    link: bool,
    text: String,
}

impl Span {
    fn marker(&self) -> &'static str {
        match (self.link, self.bold, self.italic) {
            (false, true, true) => "***",
            (false, true, false) => "**",
            (false, false, true) => "*",
            _ => "",
        }
    }

    /// Отрезок выводится без маркеров, как есть.
    fn plain(&self) -> bool {
        self.link || self.marker().is_empty() || self.text.trim().is_empty()
    }

    /// Вплотную к соседу стоит буква или цифра. У выделенного отрезка и у ссылки
    /// на краю стоит знак разметки.
    fn touches_with_letter(&self, end: bool) -> bool {
        let edge = if end {
            self.text.chars().next_back()
        } else {
            self.text.chars().next()
        };
        !self.link && self.plain() && edge.is_some_and(in_word)
    }
}

/// Буква, цифра или знак, который пишется поверх предыдущей буквы: ударение,
/// диакритика. Такой знак от своей буквы не отделяется.
fn in_word(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(c,
            '\u{300}'..='\u{36F}'
            | '\u{483}'..='\u{489}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}')
}

/// Делит текст по пустым строкам: пробельный отрезок с двумя переводами строки
/// начинает в Markdown новый абзац, и выделение через него не действует.
/// Чётные части – текст, нечётные – такие отрезки.
fn split_at_blank_lines(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    // Начало пробельного отрезка и число переводов строки в нём.
    let mut gap: Option<(usize, usize)> = None;
    // Конец текста закрывает отрезок так же, как любой знак, кроме пробельного.
    for (at, c) in text.char_indices().chain([(text.len(), '.')]) {
        if c.is_whitespace() {
            let (_, breaks) = gap.get_or_insert((at, 0));
            *breaks += usize::from(c == '\n');
        } else if let Some((from, breaks)) = gap.take()
            && breaks >= 2
        {
            parts.push(&text[start..from]);
            parts.push(&text[from..at]);
            start = at;
        }
    }
    parts.push(&text[start..]);
    parts
}

/// Word делит слово на фрагменты после правки и проверки орфографии. Соседние
/// фрагменты с одним начертанием склеиваются, чтобы маркеры не попали внутрь слова.
fn push_span(spans: &mut Vec<Span>, bold: bool, italic: bool, text: String) {
    if text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(last) if !last.link && (last.bold, last.italic) == (bold, italic) => {
            last.text.push_str(&text);
        }
        _ => spans.push(Span {
            bold,
            italic,
            link: false,
            text,
        }),
    }
}

/// Расставляет маркеры начертания. Пробелы по краям выносятся за маркеры. Знаки
/// препинания тоже, если вплотную к ним стоит буква или цифра: иначе по правилам
/// CommonMark маркер не сработает и в тексте останутся звёздочки.
fn emphasize(spans: &[Span]) -> String {
    // Выделение закрывается перед пустой строкой и открывается после неё заново.
    let mut parts: Vec<Span> = Vec::new();
    for span in spans {
        let pieces = if span.plain() {
            vec![span.text.as_str()]
        } else {
            split_at_blank_lines(&span.text)
        };
        parts.extend(
            pieces
                .into_iter()
                .filter(|text| !text.is_empty())
                .map(|text| Span {
                    text: text.to_owned(),
                    ..*span
                }),
        );
    }
    let spans = parts.as_slice();
    let mut out = String::new();
    for (index, span) in spans.iter().enumerate() {
        if span.plain() {
            out.push_str(&span.text);
            continue;
        }
        let text = span.text.as_str();
        let lead = &text[..text.len() - text.trim_start().len()];
        let trail = &text[text.trim_end().len()..];
        let mut core = text.trim();
        let (mut before, mut after) = ("", "");
        if core.chars().any(in_word) {
            let previous = index.checked_sub(1).and_then(|i| spans.get(i));
            if lead.is_empty() && previous.is_some_and(|s| s.touches_with_letter(true)) {
                let cut = core.find(in_word).unwrap_or(0);
                (before, core) = core.split_at(cut);
            }
            let next = spans.get(index + 1);
            if trail.is_empty() && next.is_some_and(|s| s.touches_with_letter(false)) {
                let cut = core
                    .char_indices()
                    .rfind(|(_, c)| in_word(*c))
                    .map_or(core.len(), |(i, c)| i + c.len_utf8());
                (core, after) = core.split_at(cut);
            }
        }
        let marker = span.marker();
        for piece in [lead, before, marker, core, marker, after, trail] {
            out.push_str(piece);
        }
    }
    out
}

/// Знак на месте обратной косой черты, пока документ собирается. В тексте XML его
/// не бывает, поэтому с текстом документа он не совпадёт.
const GUARD: char = '\u{1}';

/// Строку, которая начинается с отметки сноски и двоеточия, Markdown прочитал бы
/// как определение этой сноски. Обратная косая черта перед двоеточием оставляет
/// его текстом. Проверяется каждая строка: внутри абзаца бывают переносы и пустые строки.
/// Сначала на её месте ставится [`GUARD`]: нужна ли черта, видно только в готовом
/// документе, это решает [`settle_guards`].
fn guard_note_start(text: &str) -> String {
    // Возврат каретки позже становится переводом строки.
    text.split_inclusive(['\n', '\r']).map(guard_line).collect()
}

fn guard_line(text: &str) -> String {
    let body = text.trim_start();
    let marked = body
        .strip_prefix("[^")
        .and_then(|rest| rest.split_once(']'))
        .filter(|(label, tail)| {
            !label.is_empty() && label.bytes().all(|b| b.is_ascii_digit()) && tail.starts_with(':')
        });
    match marked {
        Some((label, tail)) => {
            let lead = &text[..text.len() - body.len()];
            format!("{lead}[^{label}]{GUARD}{tail}")
        }
        None => text.to_owned(),
    }
}

/// Обратная косая черта нужна только там, где без неё строка стала бы определением
/// сноски. В блоке кода она была бы видна, а строка продолжения абзаца с отступом
/// определением не становится. Где начнётся определение, знает только разбор Markdown:
/// тот же отступ в пункте списка даёт абзац, а не код. Чем станет строка, решают только
/// строки до неё, поэтому защиты решаются по порядку: прежние – как уже решено, текущая –
/// без черты, следующие – с чертой. Черта ставится, если разбор находит на её месте начало
/// определения. Документ разбирается на каждую защиту, поэтому при числе защит больше
/// [`GUARD_LIMIT`] черта ставится у всех, кроме стоящих в блоках кода одного разбора со
/// всеми чертами: определение не начнётся нигде, а в коде черты не будет видно.
fn settle_guards(markdown: String) -> String {
    if !markdown.contains(GUARD) {
        return markdown;
    }
    // Начало «[^» перед каждой защитой: там начиналось бы определение.
    let guards: Vec<(usize, usize)> = markdown
        .match_indices(GUARD)
        .map(|(at, _)| (at, markdown[..at].rfind("[^").unwrap_or(at)))
        .collect();
    let build = |escaped: &[bool]| {
        let mut text = String::with_capacity(markdown.len());
        let mut starts = Vec::with_capacity(guards.len());
        let mut last = 0;
        let mut removed = 0;
        for (index, &(at, label)) in guards.iter().enumerate() {
            text.push_str(&markdown[last..at]);
            starts.push(label - removed);
            if escaped[index] {
                text.push('\\');
            } else {
                removed += GUARD.len_utf8();
            }
            last = at + GUARD.len_utf8();
        }
        text.push_str(&markdown[last..]);
        (text, starts)
    };
    let mut escaped = vec![true; guards.len()];
    if guards.len() > GUARD_LIMIT {
        let (text, starts) = build(&escaped);
        let code: Vec<std::ops::Range<usize>> = Parser::new_ext(&text, crate::preview::dialect())
            .into_offset_iter()
            .filter(|(event, _)| matches!(event, Event::Start(Tag::CodeBlock(_))))
            .map(|(_, range)| range)
            .collect();
        // Начала защит и блоки кода идут по порядку: один проход по обоим.
        let mut blocks = code.iter().peekable();
        for (index, start) in starts.iter().enumerate() {
            while blocks.next_if(|range| range.end <= *start).is_some() {}
            escaped[index] = !blocks.peek().is_some_and(|range| range.contains(start));
        }
    } else {
        for index in 0..guards.len() {
            escaped[index] = false;
            let (text, starts) = build(&escaped);
            // Чем станет строка, решает текст до её конца.
            let line_end = text[starts[index]..]
                .find('\n')
                .map_or(text.len(), |end| starts[index] + end);
            escaped[index] = Parser::new_ext(&text[..line_end], crate::preview::dialect())
                .into_offset_iter()
                .any(|(event, range)| {
                    matches!(event, Event::Start(Tag::FootnoteDefinition(_)))
                        && range.start == starts[index]
                });
        }
    }
    build(&escaped).0
}

/// Больше стольких защит черта ставится у всех без разбора.
const GUARD_LIMIT: usize = 64;

/// Содержимое абзаца без содержимого вложенных в него абзацев надписи.
fn word_inline(p: Node<'_, '_>, part: &WordPart<'_>) -> String {
    let own = |n: Node<'_, '_>| {
        nearest(n, &["p"]) == Some(p)
            && !n.ancestors().any(|a| tag(a) == "del")
            && !part.skipped.skips(n)
    };
    let mut spans: Vec<Span> = Vec::new();
    // Гиперссылка может содержать несколько фрагментов с разным начертанием.
    for r in p
        .descendants()
        .filter(|n| matches!(tag(*n), "r" | "hyperlink"))
    {
        if !own(r) {
            continue;
        }
        if tag(r) == "hyperlink" {
            // Отметки сносок идут после подписи ссылки.
            let mut marks = String::new();
            let mut label = String::new();
            for run in r.descendants().filter(|n| tag(*n) == "r" && own(*n)) {
                for piece in run_pieces(run, part) {
                    match piece {
                        Piece::Text(text) => label.push_str(&text),
                        Piece::Mark(mark) => marks.push_str(&mark),
                    }
                }
            }
            let target = attr(r, "id")
                .filter(|_| part.main)
                .and_then(|id| part.info.links.get(id));
            if let Some(target) = target {
                let label = label
                    .replace('\\', "\\\\")
                    .replace('[', "\\[")
                    .replace(']', "\\]");
                spans.push(Span {
                    bold: false,
                    italic: false,
                    link: true,
                    text: format!("[{label}]({target})"),
                });
            } else {
                push_span(&mut spans, false, false, label);
            }
            push_span(&mut spans, false, false, marks);
            continue;
        }
        if nearest(r, &["hyperlink", "p"]).is_some_and(|a| tag(a) == "hyperlink") {
            continue;
        }
        let style = |name| {
            r.children()
                .filter(|n| tag(*n) == "rPr")
                .flat_map(|n| n.descendants())
                .any(|n| tag(n) == name && !matches!(attr(n, "val"), Some("false" | "0" | "off")))
        };
        let (bold, italic) = (style("b"), style("i"));
        for piece in run_pieces(r, part) {
            match piece {
                Piece::Text(text) => push_span(&mut spans, bold, italic, text),
                Piece::Mark(mark) => push_span(&mut spans, false, false, mark),
            }
        }
    }
    emphasize(&spans)
}

/// Свойство абзаца лежит прямо в нём или в его `pPr`. Во всех потомках искать нельзя:
/// там есть абзацы надписи со своими свойствами.
fn paragraph_property<'a, 'i>(p: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    let direct = |n: Node<'a, 'i>| n.children().find(|c| tag(*c) == name);
    direct(p).or_else(|| p.children().find(|c| tag(*c) == "pPr").and_then(direct))
}

/// Состояние списков, пока блоки идут подряд.
#[derive(Default)]
struct Lists {
    /// Последний номер для списка (`numId`) и уровня.
    counters: HashMap<(String, usize), usize>,
    /// Открытые пункты от верхнего к вложенным: уровень в Word и позиция текста.
    /// Пусто после блока, который пунктом списка не является.
    open: Vec<(usize, usize)>,
}

impl Lists {
    /// Список и уровень, названные в `numPr` абзаца.
    fn key(num_pr: Node<'_, '_>) -> (String, usize) {
        let value = |name: &str| {
            num_pr
                .children()
                .find(|n| tag(*n) == name)
                .and_then(|n| attr(n, "val"))
        };
        let depth = value("ilvl").and_then(|v| v.parse().ok()).unwrap_or(0);
        (value("numId").unwrap_or_default().to_owned(), depth)
    }

    /// Абзац уровня L начинает заново нумерацию более глубоких уровней своего списка.
    fn restart_below(&mut self, key: &(String, usize)) {
        self.counters
            .retain(|(id, level), _| *id != key.0 || *level <= key.1);
    }

    /// Маркер и отступ пункта, заданного в абзаце через `numPr`.
    fn item(&mut self, info: &WordInfo, num_pr: Node<'_, '_>, fallback: &str) -> String {
        let key = Self::key(num_pr);
        let depth = key.1;
        // Пункт начинает заново нумерацию подпунктов, даже когда его собственный
        // уровень в части нумерации не описан.
        self.restart_below(&key);
        let marker = match info.numbering.get(&key) {
            Some(ordered) => {
                if *ordered {
                    let number = self.counters.entry(key).or_insert(0);
                    *number += 1;
                    format!("{number}.")
                } else {
                    "-".to_owned()
                }
            }
            // Списка нет в части нумерации: остаётся прежний маркер.
            None => fallback.to_owned(),
        };
        // Пункт вложен в ближайший открытый пункт с меньшим уровнем и начинается там,
        // где начинается текст родителя. Пропущенные уровни отступа не добавляют:
        // лишний отступ стал бы блоком кода.
        while self.open.last().is_some_and(|(open, _)| *open >= depth) {
            self.open.pop();
        }
        let indent = self.open.last().map_or(0, |(_, start)| *start);
        self.open.push((depth, indent + marker.len() + 1));
        format!("{}{marker} ", " ".repeat(indent))
    }
}

fn word_paragraph(p: Node<'_, '_>, part: &WordPart<'_>, lists: &mut Lists) -> String {
    let info = part.info;
    let runs = word_inline(p, part);
    let text = runs.trim();
    if text.is_empty() {
        return String::new();
    }
    let text = guard_note_start(text);
    let text = text.as_str();
    let style_id = paragraph_property(p, "pStyle")
        .and_then(|n| attr(n, "val"))
        .unwrap_or("");
    let normalize = |name: &str| name.to_lowercase().replace(' ', "");
    let id = normalize(style_id);
    let label = normalize(info.styles.get(style_id).map_or("", String::as_str));
    let heading = |style: &str| match style {
        "title" | "название" => Some(1),
        s if s.starts_with("heading") || s.starts_with("заголовок") => {
            s.chars().last().and_then(|c| c.to_digit(10))
        }
        _ => None,
    };
    let level = heading(&id).or_else(|| heading(&label)).or_else(|| {
        paragraph_property(p, "outlineLvl")
            .and_then(|n| attr(n, "val"))
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|&v| v < 6)
            .map(|v| v + 1)
    });
    if let Some(depth) = level {
        // Нумерованный заголовок открывает новый раздел своего списка.
        if let Some(num_pr) = paragraph_property(p, "numPr") {
            lists.restart_below(&Lists::key(num_pr));
        }
        lists.open.clear();
        return format!("{} {text}", "#".repeat(depth.clamp(1, 6) as usize));
    }
    let numbered = id.starts_with("listnumber") || label.starts_with("listnumber");
    let marker = if numbered { "1." } else { "-" };
    if let Some(num_pr) = paragraph_property(p, "numPr") {
        return lists.item(info, num_pr, marker) + text;
    }
    lists.open.clear();
    if id.starts_with("listbullet") || label.starts_with("listbullet") || numbered {
        return format!("{marker} {text}");
    }
    text.to_owned()
}

/// Блоки части документа по порядку: абзацы и таблицы. Абзац надписи – отдельный блок
/// сразу после абзаца, к которому надпись привязана.
fn word_blocks(root: Node<'_, '_>, part: &WordPart<'_>) -> Result<Vec<String>> {
    let mut blocks = Vec::new();
    let mut lists = Lists::default();
    for item in root.descendants().filter(Node::is_element) {
        if !matches!(tag(item), "p" | "tbl")
            || item
                .ancestors()
                .skip(1)
                .any(|a| matches!(tag(a), "tbl" | "del"))
            || part.skipped.skips(item)
        {
            continue;
        }
        let block = if tag(item) == "p" {
            word_paragraph(item, part, &mut lists)
        } else {
            lists.open.clear();
            doc_table(
                item,
                &part.skipped,
                &|p| word_inline(p, part),
                Cells::Markdown,
            )?
        };
        if !block.trim().is_empty() {
            blocks.push(block);
        }
    }
    Ok(blocks)
}

pub(super) fn word(data: &[u8]) -> Result<String> {
    let mut zip = package(data)?;
    let info = word_info(&mut zip)?;
    let source = part(&mut zip, "word/document.xml")?;
    let doc = parse(&source)?;
    let body = doc
        .descendants()
        .find(|n| tag(*n) == "body")
        .ok_or_else(|| {
            Message::new(
                "The main body of the Word document is missing.",
                "В Word не найден основной текст.",
            )
        })?;
    let part = WordPart::new(&info, &doc, true);
    let mut blocks = word_blocks(body, &part)?;
    for (index, key) in part.cited.borrow().order.iter().enumerate() {
        blocks.push(note_definition(index + 1, &info.notes[key]));
    }
    Ok(settle_guards(blocks.join("\n\n")))
}

fn slide_paths(zip: &mut Package<'_>) -> Result<Vec<String>> {
    let meta = part(zip, "ppt/presentation.xml")?;
    let rels = part(zip, "ppt/_rels/presentation.xml.rels")?;
    let links = parse(&rels)?;
    let by_id: HashMap<_, _> = links
        .descendants()
        .filter(|n| tag(*n) == "Relationship")
        .filter_map(|n| Some((attr(n, "Id")?, attr(n, "Target")?)))
        .collect();
    let doc = parse(&meta)?;
    let mut paths = Vec::new();
    // Секции PowerPoint тоже содержат sldId, но это повторные ссылки без r:id.
    let list = doc
        .root_element()
        .children()
        .find(|n| tag(*n) == "sldIdLst")
        .ok_or_else(|| {
            Message::new(
                "The presentation is missing its slide list.",
                "В презентации нет списка слайдов.",
            )
        })?;
    for n in list.children().filter(|n| tag(*n) == "sldId") {
        let id = n
            .attributes()
            .find(|a| a.name() == "id" && a.namespace().is_some())
            .ok_or_else(|| Message::new("A slide ID is missing.", "Не указан номер слайда."))?
            .value();
        let target = *by_id.get(id).ok_or_else(|| {
            Message::new(
                "Could not find a slide in this presentation.",
                "Не найден слайд презентации.",
            )
        })?;
        paths.push(if let Some(absolute) = target.strip_prefix('/') {
            absolute.to_string()
        } else {
            format!("ppt/{target}")
        });
    }
    Ok(paths)
}

/// Часть с заметками докладчика, с которой связан слайд. Имя берётся только из связи:
/// номера частей заметок не совпадают с номерами слайдов.
fn notes_path(zip: &mut Package<'_>, slide: &str) -> Result<Option<String>> {
    let (folder, name) = slide.rsplit_once('/').unwrap_or(("", slide));
    let rels = format!("{folder}/_rels/{name}.rels");
    let rels = rels.trim_start_matches('/');
    if zip.index_for_name(rels).is_none() {
        return Ok(None);
    }
    let source = part(zip, rels)?;
    let doc = parse(&source)?;
    let Some(target) = doc
        .descendants()
        .filter(|n| tag(*n) == "Relationship")
        .find(|n| attr(*n, "Type").is_some_and(|kind| kind.ends_with("/notesSlide")))
        .and_then(|n| attr(n, "Target"))
    else {
        return Ok(None);
    };
    // Путь в связи задан от папки слайда либо от корня пакета.
    let mut names: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        folder.split('/').filter(|s| !s.is_empty()).collect()
    };
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                names.pop().ok_or_else(damaged_markup)?;
            }
            _ => names.push(segment),
        }
    }
    Ok(Some(names.join("/")))
}

/// Абзацы заметок докладчика. Картинка слайда, номер и дата лежат в той же части
/// в других заполнителях и в текст не идут.
fn slide_notes(zip: &mut Package<'_>, path: &str) -> Result<Vec<String>> {
    let source = part(zip, path)?;
    let doc = parse(&source)?;
    let skipped = Branches::of(&doc);
    let mut notes = Vec::new();
    for shape in doc.descendants().filter(|n| tag(*n) == "sp") {
        if !shape
            .descendants()
            .any(|n| tag(n) == "ph" && attr(n, "type") == Some("body"))
        {
            continue;
        }
        for p in shape
            .descendants()
            .filter(|n| tag(*n) == "p" && !skipped.skips(*n))
        {
            let text = text_runs(p, &skipped);
            if !text.trim().is_empty() {
                notes.push(text.trim().to_owned());
            }
        }
    }
    Ok(notes)
}

pub(super) fn slides(
    data: &[u8],
    language: Language,
    notices: &mut Vec<Message>,
) -> Result<String> {
    let mut zip = package(data)?;
    let mut result = String::new();
    // Слайды, чья часть заметок названа в связи, но в файле её нет.
    let mut without_notes = Vec::new();
    for (number, path) in slide_paths(&mut zip)?.iter().enumerate() {
        let src = part(&mut zip, path)?;
        let doc = parse(&src)?;
        let skipped = Branches::of(&doc);
        let mut blocks = Vec::new();
        for n in doc.descendants().filter(Node::is_element) {
            match tag(n) {
                "p" if !n.ancestors().any(|a| tag(a) == "tbl") && !skipped.skips(n) => {
                    let s = text_runs(n, &skipped);
                    if !s.trim().is_empty() {
                        blocks.push(s.trim().to_owned());
                    }
                }
                "tbl" if !skipped.skips(n) => blocks.push(
                    doc_table(n, &skipped, &|p| text_runs(p, &skipped), Cells::Literal)?
                        .trim_end()
                        .to_owned(),
                ),
                _ => {}
            }
        }
        if let Some(notes) = notes_path(&mut zip, path)? {
            // Без заметок слайд читается: его текст важнее отказа из-за вспомогательной части.
            if zip.index_for_name(&notes).is_none() {
                without_notes.push(number + 1);
            } else {
                let notes = slide_notes(&mut zip, &notes)?;
                if !notes.is_empty() {
                    blocks.push(format!("### {}", language.pick("Notes", "Заметки")));
                    blocks.extend(notes);
                }
            }
        }
        if !blocks.is_empty() {
            if !result.is_empty() {
                result.push_str("\n\n");
            }
            result.push_str(&format!(
                "## {} {}\n\n{}",
                language.pick("Slide", "Слайд"),
                number + 1,
                blocks.join("\n\n")
            ));
        }
        if result.len() > MAX_MARKDOWN {
            return Err(Message::new(
                "The slides contain too much text.",
                "Слишком много текста на слайдах.",
            )
            .help(Topic::Limits));
        }
    }
    if let Some(first) = without_notes.first() {
        let count = without_notes.len();
        notices.push(Message::new(
            format!(
                "Speaker notes are missing from the file and were skipped. Slides without their notes: {count}. First: {first}."
            ),
            format!(
                "Заметки докладчика не найдены в файле и пропущены. Слайдов без заметок: {count}. Первый: {first}."
            ),
        ));
    }
    Ok(result)
}

// Calamine decodes both Excel epochs without the optional chrono feature.
// A duration can exceed one day and must not turn into a calendar date.
fn excel_time(value: &calamine::ExcelDateTime) -> String {
    let serial = value.as_f64();
    if !serial.is_finite() || serial.abs() >= 2_958_466.0 {
        return value.to_string();
    }
    if value.is_duration() {
        let total = (serial.abs() * 86_400_000.0).round() as u64;
        let sign = if serial < 0.0 && total > 0 { "-" } else { "" };
        let hours = total / 3_600_000;
        let minutes = total / 60_000 % 60;
        let seconds = total / 1000 % 60;
        let mut time = format!("{sign}{hours:02}:{minutes:02}:{seconds:02}");
        if !total.is_multiple_of(1000) {
            time.push_str(&format!(".{:03}", total % 1000));
        }
        return time;
    }
    // Calamine clamps negative serial dates to the epoch for both date systems.
    // Preserve the actual number instead of inventing a day. Durations are handled above.
    if serial < 0.0 {
        return value.to_string();
    }
    let (year, month, day, hour, minute, second, ms) = value.to_ymd_hms_milli();
    let clock_only = (year, month, day) == (1899, 12, 31) || day == 0;
    let mut date = format!("{year:04}-{month:02}-{day:02}");
    if (hour, minute, second, ms) != (0, 0, 0, 0) || clock_only {
        if clock_only {
            date.clear();
        } else {
            date.push(' ');
        }
        date.push_str(&format!("{hour:02}:{minute:02}:{second:02}"));
        if ms != 0 {
            date.push_str(&format!(".{ms:03}"));
        }
    }
    date
}

pub(super) fn workbook(data: &[u8]) -> Result<String> {
    if data.starts_with(b"PK") {
        package(data)?;
    }
    let mut book = open_workbook_auto_from_rs(Cursor::new(data)).map_err(|_| {
        Message::new(
            "Could not open the spreadsheet. Check the format and password protection.",
            "Не удалось открыть таблицу. Проверьте формат и пароль.",
        )
    })?;
    let mut out = String::new();
    for sheet in book.sheet_names() {
        let range = book.worksheet_range(&sheet).map_err(|_| {
            Message::new(
                format!("Could not read the sheet “{sheet}”."),
                format!("Не удалось прочитать лист «{sheet}»."),
            )
        })?;
        if range.is_empty() {
            continue;
        }
        if range.width().saturating_mul(range.height()) > MAX_CELLS {
            return Err(Message::new(
                format!("The sheet “{sheet}” exceeds 250,000 cells."),
                format!("На листе «{sheet}» больше 250 000 ячеек."),
            )
            .help(Topic::Limits));
        }
        let mut rows: Vec<Vec<String>> = Vec::new();
        for row in range.rows() {
            let cells = row
                .iter()
                .map(|cell| match cell {
                    Data::DateTime(value) => excel_time(value),
                    _ => cell.to_string(),
                })
                .collect();
            rows.push(cells);
        }
        out.push_str(&format!(
            "## {sheet}\n\n{}\n",
            // Значения ячеек – данные, как в CSV: знаки разметки выводятся буквально.
            table(&rows, Cells::Literal)?
        ));
        if out.len() > MAX_MARKDOWN {
            return Err(Message::new(
                "The spreadsheet is too large. Split it into smaller parts.",
                "Таблица очень большая. Разделите её на части.",
            )
            .help(Topic::Limits));
        }
    }
    Ok(out)
}

fn odt_too_large() -> Message {
    Message::new("The ODT text exceeds 6 MiB.", "Текст ODT больше 6 МиБ.").help(Topic::Limits)
}

/// Сколько текста ODT ещё можно прочитать и какие сноски уже встретились.
struct OpenText {
    remaining: usize,
    notes: Vec<Vec<String>>,
}

impl OpenText {
    fn push(&mut self, out: &mut String, fragment: &str) -> Result<()> {
        self.remaining = self
            .remaining
            .checked_sub(fragment.len())
            .ok_or_else(odt_too_large)?;
        out.push_str(fragment);
        Ok(())
    }

    /// Текст абзаца без текста вложенных в него сносок, примечаний и рамок. Сноска
    /// оставляет на своём месте отметку, её текст уходит в конец документа.
    fn paragraph(&mut self, p: Node<'_, '_>, in_note: bool) -> Result<String> {
        let mut s = String::new();
        for n in p.descendants() {
            let kind = tag(n);
            if !n.is_text() && !matches!(kind, "s" | "tab" | "line-break" | "note") {
                continue;
            }
            // Узел принадлежит абзацу, если ближайший абзац над ним – этот и по пути
            // нет сноски или примечания.
            let own = n
                .ancestors()
                .skip(1)
                .find(|a| matches!(tag(*a), "p" | "h" | "note" | "annotation"))
                == Some(p);
            if !own {
                continue;
            }
            match kind {
                // Сноска внутри сноски не читается: формат их не допускает.
                "note" if in_note => {}
                "note" => {
                    let mut blocks = Vec::new();
                    for inner in n.descendants().filter(|c| {
                        matches!(tag(*c), "p" | "h")
                            && nearest(*c, &["note", "annotation"]) == Some(n)
                    }) {
                        let text = self.paragraph(inner, true)?;
                        if !text.trim().is_empty() {
                            blocks.push(text.trim().to_owned());
                        }
                    }
                    if !blocks.is_empty() {
                        self.notes.push(blocks);
                        let mark = format!("[^{}]", self.notes.len());
                        self.push(&mut s, &mark)?;
                    }
                }
                "s" => {
                    let count = attr(n, "c").unwrap_or("1").parse::<usize>().map_err(|_| {
                        Message::new(
                            "Invalid space count in the ODT file.",
                            "Неверное количество пробелов в ODT.",
                        )
                    })?;
                    self.remaining = self
                        .remaining
                        .checked_sub(count)
                        .ok_or_else(odt_too_large)?;
                    s.extend(std::iter::repeat_n(' ', count));
                }
                "tab" => self.push(&mut s, "\t")?,
                "line-break" => self.push(&mut s, "\n")?,
                _ => self.push(&mut s, n.text().unwrap_or_default())?,
            }
        }
        Ok(s)
    }
}

pub(super) fn open_document(data: &[u8]) -> Result<String> {
    let xml = part(&mut package(data)?, "content.xml")?;
    let doc = parse(&xml)?;
    let mut parts = Vec::new();
    let mut text = OpenText {
        remaining: MAX_MARKDOWN,
        notes: Vec::new(),
    };
    for p in doc.descendants().filter(|n| matches!(tag(*n), "p" | "h")) {
        // Удалённый в режиме правок текст хранится в начале документа, а абзацы
        // сносок и примечаний выводятся не как самостоятельные блоки.
        if p.ancestors()
            .skip(1)
            .any(|a| matches!(tag(a), "tracked-changes" | "annotation" | "note"))
        {
            continue;
        }
        let s = text.paragraph(p, false)?;
        if s.trim().is_empty() {
            continue;
        }
        if tag(p) == "h" {
            let level = attr(p, "outline-level")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1)
                .clamp(1, 6);
            parts.push(format!("{} {}", "#".repeat(level), guard_note_start(&s)));
        } else {
            parts.push(guard_note_start(&s));
        }
    }
    for (index, blocks) in text.notes.iter().enumerate() {
        parts.push(note_definition(index + 1, blocks));
    }
    Ok(settle_guards(parts.join("\n\n")))
}

// Имя главы или её идентификатор в уведомлении: не длиннее этого числа знаков.
const NAME_IN_NOTICE: usize = 80;

// Метка для ссылки порядка чтения, у которой нет самого идентификатора.
const NO_IDREF: &str = "";

// Как назвать в сообщении ссылку порядка чтения на двух языках.
fn idref_label(first: &str) -> (&str, &str) {
    match first {
        NO_IDREF => ("(no idref)", "(без idref)"),
        id => (id, id),
    }
}

fn short(name: &str) -> String {
    name.chars().take(NAME_IN_NOTICE).collect()
}

pub(super) fn book(data: &[u8], notices: &mut Vec<Message>) -> Result<String> {
    let mut zip = package(data)?;
    let xml = part(&mut zip, "META-INF/container.xml")?;
    let meta = parse(&xml)?;
    let root = meta
        .descendants()
        .find(|n| tag(*n) == "rootfile")
        .and_then(|n| attr(n, "full-path"))
        .ok_or_else(|| Message::new("The EPUB has no reading order.", "В EPUB нет оглавления."))?;
    let base = root.rsplit_once('/').map_or("", |(folder, _)| folder);
    let src = part(&mut zip, root)?;
    let opf = parse(&src)?;
    let map: HashMap<_, _> = opf
        .descendants()
        .filter(|n| tag(*n) == "item")
        .filter_map(|n| Some((attr(n, "id")?, attr(n, "href")?)))
        .collect();
    let mut out = String::new();
    // Считаем пропуски, а называем только первый: число уведомлений не растёт с книгой.
    let mut missing = (0, String::new());
    let mut empty = (0, String::new());
    for item in opf.descendants().filter(|n| tag(*n) == "itemref") {
        let id = attr(item, "idref");
        let Some(&href) = id.and_then(|id| map.get(id)) else {
            if missing.0 == 0 {
                missing.1 = id.map_or_else(|| NO_IDREF.to_owned(), short);
            }
            missing.0 += 1;
            continue;
        };
        let href = href.split(['#', '?']).next().unwrap_or_default();
        let mut names: Vec<_> = if href.starts_with('/') || base.is_empty() {
            Vec::new()
        } else {
            base.split('/').map(str::to_owned).collect()
        };
        let mut literal = names.clone();
        // Сначала разделяем путь. Экранированный символ не должен менять дерево книги.
        for segment in href.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    names.pop().ok_or_else(|| {
                        Message::new(
                            "A chapter path leads outside the EPUB.",
                            "Путь к главе выходит за границы EPUB.",
                        )
                    })?;
                    literal.pop();
                }
                _ => {
                    let decoded = percent_decode_str(segment).decode_utf8().map_err(|_| {
                        Message::new(
                            "Could not decode an EPUB chapter name.",
                            "Не удалось прочитать имя главы EPUB.",
                        )
                    })?;
                    if matches!(decoded.as_ref(), "." | "..") || decoded.contains(['/', '\\', '\0'])
                    {
                        return Err(Message::new(
                            "Invalid chapter name in the EPUB.",
                            "Недопустимое имя главы в EPUB.",
                        ));
                    }
                    names.push(decoded.into_owned());
                    literal.push(segment.to_owned());
                }
            }
        }
        // Некоторые редакторы сохраняют в ZIP само имя из href, включая %XX.
        // Альтернативу ищем только при отсутствии основной записи, не при ошибке чтения.
        let mut name = names.join("/");
        if names != literal && zip.index_for_name(&name).is_none() {
            name = literal.join("/");
        }
        let source = part(&mut zip, &name)?;
        let chapter = text::xhtml(&source)?;
        if chapter.trim().is_empty() {
            if empty.0 == 0 {
                empty.1 = short(&name);
            }
            empty.0 += 1;
        } else {
            out.push_str(&chapter);
            out.push_str("\n\n");
        }
        if out.len() > MAX_MARKDOWN {
            return Err(Message::new(
                "This book is too large to process in one piece.",
                "Книга слишком велика для обработки целиком.",
            )
            .help(Topic::Limits));
        }
    }
    if out.is_empty() && (missing.0 > 0 || empty.0 > 0) {
        let mut en = String::from("No text was found in the book.");
        let mut ru = String::from("В книге не найден текст.");
        if let (count @ 1.., first) = &missing {
            let (first_en, first_ru) = idref_label(first);
            en.push_str(&format!(
                " Chapters missing from the book's file list: {count}. First: {first_en}."
            ));
            ru.push_str(&format!(
                " Глав, которых нет в списке файлов книги: {count}. Первая: {first_ru}."
            ));
        }
        if let (count @ 1.., first) = &empty {
            en.push_str(&format!(" Chapters without text: {count}. First: {first}."));
            ru.push_str(&format!(" Глав без текста: {count}. Первая: {first}."));
        }
        return Err(Message::new(en, ru));
    }
    if let (count @ 1.., first) = &missing {
        let (first_en, first_ru) = idref_label(first);
        notices.push(Message::new(
            format!(
                "The reading order lists chapters that are missing from the book's file list: {count}. First: {first_en}."
            ),
            format!(
                "В порядке чтения есть главы, которых нет в списке файлов книги: {count}. Первая: {first_ru}."
            ),
        ));
    }
    let (count, first) = &empty;
    if *count > 0 {
        notices.push(Message::new(
            format!(
                "Chapters without text: {count}. First: {first}. A chapter that holds only images looks like this."
            ),
            format!(
                "Глав без текста: {count}. Первая: {first}. Такой бывает глава из одних изображений."
            ),
        ));
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::{excel_time, row_fits};
    use calamine::{
        ExcelDateTime,
        ExcelDateTimeType::{DateTime, TimeDelta},
    };

    #[test]
    fn row_limit_counts_the_widest_row_and_the_new_one() {
        assert!(!row_fits(100_000, 2, 100_000));
        assert!(row_fits(2, 124_999, 2));
        assert!(!row_fits(2, 125_000, 2));
        assert!(!row_fits(2, 1, 125_001));
        assert!(!row_fits(125_001, 1, 2));
        assert!(!row_fits(usize::MAX, usize::MAX, usize::MAX));
    }

    #[test]
    fn excel_epochs_fractional_seconds_and_elapsed_hours_are_distinct() {
        for (serial, kind, is_1904, expected) in [
            (1.0, DateTime, false, "1900-01-01"),
            (1.0, DateTime, true, "1904-01-02"),
            (25569.5, DateTime, false, "1970-01-01 12:00:00"),
            (
                25569.0 + 1.123 / 86400.0,
                DateTime,
                false,
                "1970-01-01 00:00:01.123",
            ),
            (1.5, TimeDelta, false, "36:00:00"),
            (-0.5, TimeDelta, false, "-12:00:00"),
            (0.25, TimeDelta, true, "06:00:00"),
            (0.5, DateTime, false, "12:00:00"),
            (-5.0, DateTime, false, "-5"),
            (-1.5, DateTime, true, "-1.5"),
        ] {
            assert_eq!(
                excel_time(&ExcelDateTime::new(serial, kind, is_1904)),
                expected,
                "{serial}"
            );
        }
    }
}
