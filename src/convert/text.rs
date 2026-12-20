use super::{Cells, MAX_CELLS, MAX_MARKDOWN, Result, table};
use crate::locale::Topic;
use crate::locale::{Language, Message};
use encoding_rs::{Encoding, WINDOWS_1251};
use mailparse::{MailHeaderMap, ParsedMail};
use serde_json::Value;
use std::io::{Cursor, Read};

pub(super) fn decode(bytes: &[u8], notices: &mut Vec<Message>) -> Result<String> {
    let result = if let Some((enc, size)) = Encoding::for_bom(bytes) {
        let (s, failed) = enc.decode_without_bom_handling(&bytes[size..]);
        if failed {
            return Err(Message::new(
                "Could not decode the text.",
                "Не удалось определить кодировку текста.",
            ));
        }
        s.into_owned()
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        s.to_owned()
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

pub(super) fn html(input: &str) -> Result<String> {
    // Загружаем только переданную строку. Внешние изображения и скрипты не нужны.
    let safe = ammonia::Builder::default()
        .add_clean_content_tags(&["title"])
        .rm_tags(&["img", "picture", "source", "video", "audio"])
        .link_rel(None)
        .clean(input)
        .to_string();
    htmd::convert(&safe)
        .map_err(|_| Message::new("Could not convert HTML.", "Не удалось преобразовать HTML."))
}

fn code(text: &str, language: &str) -> String {
    let run = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat((run + 1).max(3));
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

pub(super) fn xml(input: &str, language: Language) -> Result<String> {
    let doc = roxmltree::Document::parse(input).map_err(|e| {
        let pos = e.pos();
        Message::new(
            format!("Invalid XML. Check line {}, column {}.", pos.row, pos.col),
            format!(
                "Ошибка в структуре XML. Проверьте строку {}, позицию {}.",
                pos.row, pos.col
            ),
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
            .unwrap_or(language.pick("Post", "Публикация"))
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

pub(super) fn eml(data: &[u8], language: Language) -> Result<String> {
    let mail = mailparse::parse_mail(data)
        .map_err(|_| Message::new("Could not read the EML file.", "Ошибка чтения EML."))?;
    let get = |key| mail.headers.get_first_value(key).unwrap_or_default();
    letter(
        language,
        &get("Subject"),
        &get("From"),
        &get("Date"),
        &mail_body(&mail).unwrap_or_default(),
    )
}

pub(super) fn msg(data: &[u8], language: Language) -> Result<String> {
    let mut file = cfb::CompoundFile::open(Cursor::new(data))
        .map_err(|_| Message::new("Could not open the MSG file.", "Не удалось открыть MSG."))?;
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
    letter(language, &subject, &from, "", &body)
}
