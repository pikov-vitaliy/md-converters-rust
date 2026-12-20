//! Документы Office и EPUB читаются в памяти, без запуска редакторов.
use super::{MAX_CELLS, MAX_MARKDOWN, Result, table, table_too_large, text};
use crate::locale::Topic;
use crate::locale::{Language, Message};
use calamine::{Data, Reader, open_workbook_auto_from_rs};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};
use roxmltree::{Document, Node};
use std::collections::HashMap;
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
    text::decode(&bytes, &mut Vec::new())
}

fn parse(xml: &str) -> Result<Document<'_>> {
    Document::parse(xml).map_err(|_| {
        Message::new(
            "The internal document markup is damaged.",
            "Внутренняя разметка документа повреждена.",
        )
    })
}

fn tag<'a>(n: Node<'a, '_>) -> &'a str {
    n.tag_name().name()
}

fn attr<'a>(n: Node<'a, '_>, key: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == key).map(|a| a.value())
}

fn text_runs(p: Node<'_, '_>) -> String {
    let mut out = String::new();
    for n in p.descendants().filter(Node::is_element) {
        match tag(n) {
            "t" => out.push_str(n.text().unwrap_or_default()),
            "br" | "cr" => out.push('\n'),
            "tab" => out.push('\t'),
            // Word хранит неразрывный дефис отдельным элементом, а не символом.
            "noBreakHyphen" => out.push('\u{2011}'),
            _ => {}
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

/// Поместится ли ещё одна строка шириной `width` в предел ячеек таблицы.
/// Проверяется до создания пустых ячеек объединения.
fn row_fits(max_width: usize, rows: usize, width: usize) -> bool {
    max_width.max(width).saturating_mul(rows.saturating_add(1)) <= MAX_CELLS
}

fn doc_table(node: Node<'_, '_>, word: Option<&WordInfo>) -> Result<String> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut max_width = 0usize;
    // Строка и ячейка могут лежать в элементе управления содержимым (w:sdt),
    // поэтому берём потомков, а вложенные таблицы отсекаем по ближайшему предку.
    for row in node
        .descendants()
        .filter(|n| tag(*n) == "tr" && nearest(*n, &["tbl"]) == Some(node))
    {
        let before = grid(row, "trPr", "gridBefore").unwrap_or(0);
        let after = grid(row, "trPr", "gridAfter").unwrap_or(0);
        let cells: Vec<_> = row
            .descendants()
            .filter(|n| tag(*n) == "tc" && nearest(*n, &["tr"]) == Some(row))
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
        if !row_fits(max_width, rows.len(), width) {
            return Err(table_too_large());
        }
        max_width = max_width.max(width);
        let mut line = vec![String::new(); before];
        for (cell, span) in cells {
            line.push(
                cell.descendants()
                    .filter(|n| tag(*n) == "p")
                    .map(|p| word.map_or_else(|| text_runs(p), |info| word_runs(p, info)))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            // Объединённая по горизонтали ячейка занимает несколько столбцов сетки.
            line.extend(std::iter::repeat_n(String::new(), span - 1));
        }
        line.extend(std::iter::repeat_n(String::new(), after));
        rows.push(line);
    }
    table(&rows)
}

#[derive(Default)]
struct WordInfo {
    styles: HashMap<String, String>,
    links: HashMap<String, String>,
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
    Ok(info)
}

fn word_runs(p: Node<'_, '_>, info: &WordInfo) -> String {
    let mut s = String::new();
    // Гиперссылка может содержать несколько фрагментов с разным начертанием.
    for r in p
        .descendants()
        .filter(|n| matches!(tag(*n), "r" | "hyperlink"))
    {
        if r.ancestors().any(|a| tag(a) == "del") {
            continue;
        }
        if tag(r) == "hyperlink" {
            let label = text_runs(r);
            if let Some(target) = attr(r, "id").and_then(|id| info.links.get(id)) {
                let label = label
                    .replace('\\', "\\\\")
                    .replace('[', "\\[")
                    .replace(']', "\\]");
                s.push_str(&format!("[{label}]({target})"));
            } else {
                s.push_str(&label);
            }
            continue;
        }
        if r.ancestors().any(|a| tag(a) == "hyperlink") {
            continue;
        }
        let run = text_runs(r);
        let style = |name| {
            r.descendants()
                .any(|n| tag(n) == name && !matches!(attr(n, "val"), Some("false" | "0" | "off")))
        };
        let marker = match (style("b"), style("i")) {
            (true, true) => "***",
            (true, false) => "**",
            (false, true) => "*",
            _ => "",
        };
        if marker.is_empty() || run.trim().is_empty() {
            s.push_str(&run);
        } else {
            s.push_str(&run[..run.len() - run.trim_start().len()]);
            s.push_str(marker);
            s.push_str(run.trim());
            s.push_str(marker);
            s.push_str(&run[run.trim_end().len()..]);
        }
    }
    s
}

fn word_paragraph(p: Node<'_, '_>, info: &WordInfo) -> String {
    let runs = word_runs(p, info);
    let text = runs.trim();
    if text.is_empty() {
        return String::new();
    }
    let style_id = p
        .descendants()
        .find(|n| tag(*n) == "pStyle")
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
        p.descendants()
            .find(|n| tag(*n) == "outlineLvl")
            .and_then(|n| attr(n, "val"))
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|&v| v < 6)
            .map(|v| v + 1)
    });
    if let Some(depth) = level {
        return format!("{} {text}", "#".repeat(depth.clamp(1, 6) as usize));
    }
    let numbered = id.starts_with("listnumber") || label.starts_with("listnumber");
    if id.starts_with("listbullet")
        || label.starts_with("listbullet")
        || numbered
        || p.descendants().any(|n| tag(n) == "numPr")
    {
        let marker = if numbered { "1." } else { "-" };
        return format!("{marker} {text}");
    }
    text.to_owned()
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
    let mut parts = Vec::new();
    for item in body.descendants().filter(Node::is_element) {
        if !matches!(tag(item), "p" | "tbl")
            || item
                .ancestors()
                .skip(1)
                .any(|p| matches!(tag(p), "tbl" | "p" | "del"))
        {
            continue;
        }
        let block = if tag(item) == "p" {
            word_paragraph(item, &info)
        } else {
            doc_table(item, Some(&info))?
        };
        if !block.trim().is_empty() {
            parts.push(block);
        }
    }
    Ok(parts.join("\n\n"))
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

pub(super) fn slides(data: &[u8], language: Language) -> Result<String> {
    let mut zip = package(data)?;
    let mut result = String::new();
    for (number, path) in slide_paths(&mut zip)?.iter().enumerate() {
        let src = part(&mut zip, path)?;
        let doc = parse(&src)?;
        let mut blocks = Vec::new();
        for n in doc.descendants().filter(Node::is_element) {
            match tag(n) {
                "p" if !n.ancestors().any(|a| tag(a) == "tbl") => {
                    let s = text_runs(n);
                    if !s.trim().is_empty() {
                        blocks.push(s.trim().to_owned());
                    }
                }
                "tbl" => blocks.push(doc_table(n, None)?.trim_end().to_owned()),
                _ => {}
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
        out.push_str(&format!("## {sheet}\n\n{}\n", table(&rows)?));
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

pub(super) fn open_document(data: &[u8]) -> Result<String> {
    let xml = part(&mut package(data)?, "content.xml")?;
    let doc = parse(&xml)?;
    let mut parts = Vec::new();
    let mut remaining = MAX_MARKDOWN;
    for p in doc.descendants().filter(|n| matches!(tag(*n), "p" | "h")) {
        let mut s = String::new();
        for n in p.descendants() {
            match tag(n) {
                "s" => {
                    let count = attr(n, "c").unwrap_or("1").parse::<usize>().map_err(|_| {
                        Message::new(
                            "Invalid space count in the ODT file.",
                            "Неверное количество пробелов в ODT.",
                        )
                    })?;
                    if count > remaining.saturating_sub(s.len()) {
                        return Err(Message::new(
                            "The ODT text exceeds 6 MiB.",
                            "Текст ODT больше 6 МиБ.",
                        )
                        .help(Topic::Limits));
                    }
                    s.extend(std::iter::repeat_n(' ', count));
                }
                _ => {
                    let fragment = match tag(n) {
                        "tab" => "\t",
                        "line-break" => "\n",
                        _ if n.is_text() => n.text().unwrap_or_default(),
                        _ => continue,
                    };
                    if fragment.len() > remaining.saturating_sub(s.len()) {
                        return Err(Message::new(
                            "The ODT text exceeds 6 MiB.",
                            "Текст ODT больше 6 МиБ.",
                        )
                        .help(Topic::Limits));
                    }
                    s.push_str(fragment);
                }
            }
        }
        remaining = remaining.checked_sub(s.len()).ok_or_else(|| {
            Message::new("The ODT text exceeds 6 MiB.", "Текст ODT больше 6 МиБ.")
                .help(Topic::Limits)
        })?;
        if s.trim().is_empty() {
            continue;
        }
        if tag(p) == "h" {
            let level = attr(p, "outline-level")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1)
                .clamp(1, 6);
            parts.push(format!("{} {s}", "#".repeat(level)));
        } else {
            parts.push(s);
        }
    }
    Ok(parts.join("\n\n"))
}

pub(super) fn book(data: &[u8]) -> Result<String> {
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
    for id in opf
        .descendants()
        .filter(|n| tag(*n) == "itemref")
        .filter_map(|n| attr(n, "idref"))
    {
        let Some(&href) = map.get(id) else {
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
        let chapter = text::html(&source)?;
        if !chapter.trim().is_empty() {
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
