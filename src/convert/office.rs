//! Документы Office и EPUB читаются в памяти, без запуска редакторов.
use super::{MAX_CELLS, MAX_MARKDOWN, Result, table, text};
use calamine::{Data, Reader, open_workbook_auto_from_rs};
use roxmltree::{Document, Node};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use zip::ZipArchive;

type Package<'a> = ZipArchive<Cursor<&'a [u8]>>;
const MAX_PART: u64 = 32 * 1024 * 1024;

fn package(data: &[u8]) -> Result<Package<'_>> {
    let zip =
        ZipArchive::new(Cursor::new(data)).map_err(|_| "Файл повреждён или защищён паролем.")?;
    if zip.len() > 10_000
        || zip
            .decompressed_size()
            .is_some_and(|size| size > 320 * 1024 * 1024)
    {
        return Err("Документ слишком велик после распаковки.".into());
    }
    Ok(zip)
}

fn part(zip: &mut Package<'_>, name: &str) -> Result<String> {
    let file = zip
        .by_name(name)
        .map_err(|_| format!("Не удалось открыть часть документа {name}."))?;
    if file.size() > MAX_PART {
        return Err("В документе слишком большой раздел.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_PART + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Ошибка чтения документа.")?;
    if bytes.len() as u64 > MAX_PART {
        return Err("Раздел документа больше 32 МиБ.".into());
    }
    text::decode(&bytes, &mut Vec::new())
}

fn parse(xml: &str) -> Result<Document<'_>> {
    Document::parse(xml).map_err(|_| "Внутренняя разметка документа повреждена.".to_owned())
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
            _ => {}
        }
    }
    out
}

fn doc_table(node: Node<'_, '_>) -> Result<String> {
    let mut rows = Vec::new();
    for row in node.children().filter(|n| tag(*n) == "tr") {
        let cells = row
            .children()
            .filter(|n| tag(*n) == "tc")
            .map(|cell| {
                cell.descendants()
                    .filter(|n| tag(*n) == "p")
                    .map(text_runs)
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect();
        rows.push(cells);
    }
    table(&rows)
}

fn word_paragraph(p: Node<'_, '_>) -> String {
    let mut s = String::new();
    for r in p.descendants().filter(|n| tag(*n) == "r") {
        if r.ancestors().any(|a| tag(a) == "del") {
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
    let text = s.trim();
    if text.is_empty() {
        return String::new();
    }
    let style = p
        .descendants()
        .find(|n| tag(*n) == "pStyle")
        .and_then(|n| attr(n, "val"))
        .unwrap_or("")
        .to_lowercase();
    let level = if style == "title" || style == "название" {
        Some(1)
    } else if style.starts_with("heading") || style.starts_with("заголовок") {
        style.chars().last().and_then(|c| c.to_digit(10))
    } else {
        p.descendants()
            .find(|n| tag(*n) == "outlineLvl")
            .and_then(|n| attr(n, "val"))
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|&v| v < 6)
            .map(|v| v + 1)
    };
    if let Some(depth) = level {
        return format!("{} {text}", "#".repeat(depth.clamp(1, 6) as usize));
    }
    if style.starts_with("listbullet")
        || style.starts_with("listnumber")
        || p.descendants().any(|n| tag(n) == "numPr")
    {
        let marker = if style.starts_with("listnumber") {
            "1."
        } else {
            "-"
        };
        return format!("{marker} {text}");
    }
    text.to_owned()
}

pub(super) fn word(data: &[u8]) -> Result<String> {
    let mut zip = package(data)?;
    let source = part(&mut zip, "word/document.xml")?;
    let doc = parse(&source)?;
    let body = doc
        .descendants()
        .find(|n| tag(*n) == "body")
        .ok_or("В Word не найден основной текст.")?;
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
            word_paragraph(item)
        } else {
            doc_table(item)?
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
    for n in doc.descendants().filter(|n| tag(*n) == "sldId") {
        let id = n
            .attributes()
            .find(|a| a.name() == "id" && a.namespace().is_some())
            .ok_or("Не указан номер слайда.")?
            .value();
        let target = *by_id.get(id).ok_or("Не найден слайд презентации.")?;
        paths.push(if target.starts_with('/') {
            target[1..].to_string()
        } else {
            format!("ppt/{target}")
        });
    }
    Ok(paths)
}

pub(super) fn slides(data: &[u8]) -> Result<String> {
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
                "tbl" => blocks.push(doc_table(n)?),
                _ => {}
            }
        }
        if !blocks.is_empty() {
            result.push_str(&format!(
                "## Слайд {}\n\n{}\n\n",
                number + 1,
                blocks.join("\n\n")
            ));
        }
        if result.len() > MAX_MARKDOWN {
            return Err("Слишком много текста на слайдах.".into());
        }
    }
    Ok(result)
}

pub(super) fn workbook(data: &[u8]) -> Result<String> {
    if data.starts_with(b"PK") {
        package(data)?;
    }
    let mut book = open_workbook_auto_from_rs(Cursor::new(data))
        .map_err(|_| "Не удалось открыть таблицу. Проверьте формат и пароль.")?;
    let mut out = String::new();
    for sheet in book.sheet_names() {
        let range = book
            .worksheet_range(&sheet)
            .map_err(|_| format!("Не удалось прочитать лист «{sheet}»."))?;
        if range.is_empty() {
            continue;
        }
        if range.width().saturating_mul(range.height()) > MAX_CELLS {
            return Err(format!("На листе «{sheet}» больше 250 000 ячеек."));
        }
        let mut rows: Vec<Vec<String>> = Vec::new();
        for row in range.rows() {
            let cells = row
                .iter()
                .map(|cell| match cell {
                    Data::DateTime(value) => value
                        .as_datetime()
                        .map(|date| {
                            if date.time() == Default::default() {
                                date.date().to_string()
                            } else {
                                date.to_string()
                            }
                        })
                        .unwrap_or_else(|| value.to_string()),
                    _ => cell.to_string(),
                })
                .collect();
            rows.push(cells);
        }
        out.push_str(&format!("## {sheet}\n\n{}\n", table(&rows)?));
        if out.len() > MAX_MARKDOWN {
            return Err("Таблица очень большая. Разделите её на части.".into());
        }
    }
    Ok(out)
}

pub(super) fn open_document(data: &[u8]) -> Result<String> {
    let xml = part(&mut package(data)?, "content.xml")?;
    let doc = parse(&xml)?;
    let mut parts = Vec::new();
    for p in doc.descendants().filter(|n| matches!(tag(*n), "p" | "h")) {
        let s = p
            .descendants()
            .filter(Node::is_text)
            .filter_map(|t| t.text())
            .collect::<String>();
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
        .ok_or("В EPUB нет оглавления.")?;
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
        let href = href
            .split('#')
            .next()
            .unwrap_or_default()
            .replace("%20", " ");
        let mut names = Vec::new();
        for segment in base.split('/').chain(href.split('/')) {
            match segment {
                "" | "." => {}
                ".." => {
                    names.pop();
                }
                _ => names.push(segment),
            }
        }
        let source = part(&mut zip, &names.join("/"))?;
        let chapter = text::html(&source)?;
        if !chapter.trim().is_empty() {
            out.push_str(&chapter);
            out.push_str("\n\n");
        }
        if out.len() > MAX_MARKDOWN {
            return Err("Книга слишком велика для обработки целиком.".into());
        }
    }
    Ok(out)
}
