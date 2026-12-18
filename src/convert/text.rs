use super::{MAX_CELLS, MAX_MARKDOWN, Result, table};
use encoding_rs::{Encoding, WINDOWS_1251};
use mailparse::{MailHeaderMap, ParsedMail};
use serde_json::Value;
use std::io::{Cursor, Read};

pub(super) fn decode(bytes: &[u8], notices: &mut Vec<String>) -> Result<String> {
    let result = if let Some((enc, size)) = Encoding::for_bom(bytes) {
        let (s, failed) = enc.decode_without_bom_handling(&bytes[size..]);
        if failed {
            return Err("Не удалось определить кодировку текста.".into());
        }
        s.into_owned()
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        s.to_owned()
    } else {
        notices.push("Текст прочитан как Windows-1251. Проверьте кириллицу.".into());
        WINDOWS_1251.decode(bytes).0.into_owned()
    };
    if result.contains('\0') {
        return Err("Вместо текста обнаружены двоичные данные.".into());
    }
    Ok(result)
}

pub(super) fn html(input: &str) -> Result<String> {
    // Загружаем только переданную строку. Внешние изображения и скрипты не нужны.
    let safe = ammonia::Builder::default()
        .rm_tags(&["img", "picture", "source", "video", "audio"])
        .link_rel(None)
        .clean(input)
        .to_string();
    htmd::convert(&safe).map_err(|_| "Не удалось преобразовать HTML.".into())
}

pub(super) fn delimited(input: &str, tsv: bool) -> Result<String> {
    // У некоторых экспортов Excel первая строка задаёт разделитель.
    // Обычные заголовки наподобие "sep=header" трогать нельзя.
    let directive = input.split_once('\n').and_then(|(first, rest)| {
        let line = first.trim_end_matches('\r').as_bytes();
        (line.len() == 5
            && line[..4].eq_ignore_ascii_case(b"sep=")
            && matches!(line[4], b',' | b';' | b'\t' | b'|')
            && !rest.trim().is_empty())
        .then(|| (line[4], rest))
    });
    let (sep, input) = if tsv {
        (b'\t', input)
    } else if let Some(pair) = directive {
        pair
    } else {
        let header = input.lines().next().unwrap_or_default();
        let mut quotes = false;
        let mut scores = [(b',', 0), (b';', 0), (b'\t', 0)];
        for ch in header.bytes() {
            if ch == b'"' {
                quotes = !quotes;
            }
            if !quotes {
                for (delim, n) in &mut scores {
                    if *delim == ch {
                        *n += 1;
                    }
                }
            }
        }
        (scores.into_iter().max_by_key(|t| t.1).unwrap().0, input)
    };
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(sep)
        .has_headers(false)
        .flexible(true)
        .from_reader(input.as_bytes());
    let mut rows = Vec::new();
    let mut cells = 0;
    for record in reader.records() {
        let row = record.map_err(|e| format!("Ошибка в таблице: {e}"))?;
        cells += row.len();
        if cells > MAX_CELLS {
            return Err("В таблице больше 250 000 ячеек.".into());
        }
        rows.push(row.iter().map(str::to_owned).collect());
    }
    table(&rows)
}

fn code(text: &str, language: &str) -> String {
    let run = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat((run + 1).max(3));
    format!(
        "{fence}{language}\n{}\n{fence}",
        text.trim_end_matches('\n')
    )
}

fn parse_json(input: &str, format: &str) -> Result<Value> {
    serde_json::from_str(input).map_err(|e| {
        let detail = if e.is_eof() {
            "файл обрывается"
        } else {
            "нарушена структура"
        };
        format!(
            "Ошибка {format}, {detail}. Проверьте строку {}, позицию {}.",
            e.line(),
            e.column().max(1)
        )
    })
}

pub(super) fn json(input: &str) -> Result<String> {
    let value = parse_json(input, "JSON")?;
    if let Some(items) = value
        .as_array()
        .filter(|a| !a.is_empty() && a.iter().all(Value::is_object))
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
            return table(&rows);
        }
    }
    Ok(code(
        &serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?,
        "json",
    ))
}

pub(super) fn notebook(input: &str) -> Result<String> {
    let value = parse_json(input, "IPYNB")?;
    let cells = value["cells"]
        .as_array()
        .ok_or("В блокноте не найден список ячеек.")?;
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
    for cell in cells {
        let text = match &cell["source"] {
            Value::String(s) => s.clone(),
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            _ => continue,
        };
        if cell["cell_type"] == "code" {
            parts.push(code(&text, lang));
        } else {
            parts.push(text);
        }
    }
    Ok(parts.join("\n\n"))
}

pub(super) fn xml(input: &str) -> Result<String> {
    let doc = roxmltree::Document::parse(input).map_err(|e| {
        let pos = e.pos();
        format!(
            "Ошибка в структуре XML. Проверьте строку {}, позицию {}.",
            pos.row, pos.col
        )
    })?;
    if !matches!(doc.root_element().tag_name().name(), "rss" | "feed" | "RDF") {
        return Ok(code(input, "xml"));
    }
    let mut parts = Vec::new();
    for item in doc
        .descendants()
        .filter(|n| matches!(n.tag_name().name(), "item" | "entry"))
    {
        let field = |names: &[&str]| {
            item.children()
                .find(|c| names.contains(&c.tag_name().name()))
        };
        let title = field(&["title"])
            .and_then(|n| n.text())
            .unwrap_or("Публикация")
            .trim();
        let address = field(&["link"])
            .and_then(|n| n.attribute("href").or_else(|| n.text()))
            .unwrap_or("")
            .trim();
        let desc = field(&["description", "content", "summary"])
            .and_then(|n| n.text())
            .unwrap_or("");
        parts.push(
            format!("## {title}\n\n{}\n\n{address}", html(desc)?)
                .trim_end()
                .to_owned(),
        );
    }
    if parts.is_empty() {
        return Ok(code(input, "xml"));
    }
    Ok(parts.join("\n\n"))
}

fn mail_body(mail: &ParsedMail<'_>) -> Option<String> {
    if mail.get_content_disposition().disposition == mailparse::DispositionType::Attachment {
        return None;
    }
    match mail.ctype.mimetype.as_str() {
        "text/plain" => mail.get_body().ok().filter(|s| !s.trim().is_empty()),
        "text/html" => mail.get_body().ok().and_then(|s| html(&s).ok()),
        _ => mail
            .subparts
            .iter()
            .filter(|p| p.ctype.mimetype == "text/plain")
            .find_map(mail_body)
            .or_else(|| mail.subparts.iter().find_map(mail_body)),
    }
}

fn letter(subject: &str, from: &str, date: &str, body: &str) -> Result<String> {
    if body.trim().is_empty() {
        return Err("Не удалось найти текст письма. Вложения не обрабатываются.".into());
    }
    let mut parts = vec![];
    if !subject.is_empty() {
        parts.push(format!("# {subject}"));
    }
    if !from.is_empty() {
        parts.push(format!("**От:** {from}"));
    }
    if !date.is_empty() {
        parts.push(format!("**Дата:** {date}"));
    }
    parts.push(body.trim().to_owned());
    Ok(parts.join("\n\n"))
}

pub(super) fn eml(data: &[u8]) -> Result<String> {
    let mail = mailparse::parse_mail(data).map_err(|_| "Ошибка чтения EML.")?;
    let get = |key| mail.headers.get_first_value(key).unwrap_or_default();
    letter(
        &get("Subject"),
        &get("From"),
        &get("Date"),
        &mail_body(&mail).unwrap_or_default(),
    )
}

pub(super) fn msg(data: &[u8]) -> Result<String> {
    let mut file =
        cfb::CompoundFile::open(Cursor::new(data)).map_err(|_| "Не удалось открыть MSG.")?;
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
                    WINDOWS_1251.decode(&raw).0.into_owned()
                };
                return s.trim_end_matches('\0').to_owned();
            }
        }
        String::new()
    };
    let subject = property("0037");
    let from = property("0C1A");
    let body = property("1000");
    letter(&subject, &from, "", &body)
}
