//! Из байтов документа получаем текст Markdown. Путей назначения здесь нет.
use crate::locale::Topic;
use crate::locale::{Language, Message};
mod archive;
mod delimited;
mod json;
mod office;
mod pdf;
mod text;

use serde::{Deserialize, Serialize};
use std::io::{ErrorKind, Read};
use std::path::Path;

pub const FORMATS: &[&str] = &[
    "pdf", "docx", "xlsx", "xlsm", "xls", "xlsb", "ods", "pptx", "odt", "epub", "html", "htm",
    "xhtml", "txt", "md", "markdown", "csv", "tsv", "json", "ipynb", "xml", "rss", "atom", "eml",
    "msg", "zip", "tar", "7z",
];

pub const MAX_INPUT: usize = 48 * 1024 * 1024;
pub const MAX_MARKDOWN: usize = 6 * 1024 * 1024;
const MAX_CELLS: usize = 250_000;

#[derive(Debug, Serialize, Deserialize)]
pub struct Document {
    pub markdown: String,
    pub notices: Vec<Message>,
}

type Result<T> = std::result::Result<T, Message>;

pub fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

pub fn read_document(path: &Path, language: Language) -> Result<Document> {
    let ext = extension(path);
    if !FORMATS.contains(&ext.as_str()) {
        return Err(Message::new(
            "This file type is not supported. See Help for the full list.",
            "Формат файла не поддерживается. Список форматов есть в справке.",
        ));
    }
    let file = std::fs::File::open(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => Message::new(
            "File not found. Check the name and location.",
            "Не удалось открыть файл. Файл не найден. Проверьте его имя и расположение.",
        ),
        ErrorKind::PermissionDenied => Message::new(
            "Access denied. Check that you have permission to read the file.",
            "Не удалось открыть файл. Проверьте, есть ли у вас право на чтение.",
        ),
        _ => Message::new(
            "Could not open this file. Check access and try again.",
            "Не удалось открыть файл. Проверьте доступ к нему и повторите попытку.",
        ),
    })?;
    let info = file.metadata().map_err(|_| {
        Message::new(
            "Could not check the file size. Check that the file is accessible.",
            "Не удалось узнать размер файла. Проверьте доступ к нему.",
        )
    })?;
    if !info.is_file() || info.len() > MAX_INPUT as u64 {
        return Err(Message::new(
            "Choose a regular file up to 48 MiB.",
            "Выберите обычный файл размером до 48 МиБ.",
        )
        .help(Topic::Limits));
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| {
            Message::new(
                "Could not read the entire file. Check access and try again.",
                "Не удалось прочитать файл до конца. Проверьте доступ к нему и повторите попытку.",
            )
        })?;
    convert_with_language(&ext, &bytes, language)
}

/// Единая точка входа для файлов, буфера обмена, примера и тестов.
pub fn convert(ext: &str, data: &[u8]) -> Result<Document> {
    convert_with_language(ext, data, Language::default())
}

/// The language only affects generated labels. Keep the source text intact.
pub fn convert_with_language(ext: &str, data: &[u8], language: Language) -> Result<Document> {
    if data.is_empty() {
        return Err(Message::new("This file is empty.", "Файл пуст."));
    }
    if data.len() > MAX_INPUT {
        return Err(Message::new(
            "This file exceeds 48 MiB.",
            "Размер файла превышает 48 МиБ.",
        )
        .help(Topic::Limits));
    }

    let mut notices = Vec::new();
    let output = match ext {
        "docx" => office::word(data)?,
        "pptx" => office::slides(data, language, &mut notices)?,
        "odt" => office::open_document(data)?,
        "xls" | "xlsb" | "xlsx" | "xlsm" | "ods" => office::workbook(data)?,
        "epub" => office::book(data, &mut notices)?,
        "pdf" => pdf::convert(data, &mut notices, language)?,
        "eml" => text::eml(data, language, &mut notices)?,
        "msg" => text::msg(data, language, &mut notices)?,
        "zip" | "tar" | "7z" => archive::documents(ext, data, &mut notices, language)?,
        "html" | "htm" | "xhtml" | "csv" | "tsv" | "json" | "ipynb" | "xml" | "rss" | "atom"
        | "txt" | "md" | "markdown" => {
            let declared = match ext {
                "html" | "htm" => text::Declared::Html,
                "xhtml" => text::Declared::Xhtml,
                "xml" | "rss" | "atom" => text::Declared::Xml,
                _ => text::Declared::None,
            };
            let input = text::decode(data, declared, &mut notices)?;
            match ext {
                "html" | "htm" => text::html(&input)?,
                "xhtml" => text::xhtml(&input)?,
                "csv" | "tsv" => delimited::convert(&input, ext == "tsv", &mut notices)?,
                "json" => text::json(&input)?,
                "ipynb" => text::notebook(&input)?,
                "xml" | "rss" | "atom" => text::xml(&input, language)?,
                _ => input,
            }
        }
        _ => {
            return Err(Message::new(
                "This format is not supported yet.",
                "Этот формат пока не поддерживается.",
            ));
        }
    };
    if output.trim().is_empty() {
        return Err(Message::new(
            "No text was found to convert.",
            "Не удалось найти текст для преобразования.",
        ));
    }
    if output.len() > MAX_MARKDOWN {
        return Err(Message::new(
            "The result exceeds 6 MiB. Split the document into smaller parts.",
            "Результат больше 6 МиБ. Разделите документ на части.",
        )
        .help(Topic::Limits));
    }
    // Отступ в начале строки может задавать блок кода Markdown.
    let mut markdown = output
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\0', "");
    if !markdown.ends_with('\n') {
        markdown.push('\n');
    }
    if markdown.len() > MAX_MARKDOWN {
        return Err(Message::new(
            "The result exceeds 6 MiB. Split the document into smaller parts.",
            "Результат больше 6 МиБ. Разделите документ на части.",
        )
        .help(Topic::Limits));
    }
    Ok(Document { markdown, notices })
}

fn table_too_large() -> Message {
    Message::new(
        "The table is too large. Split it into smaller parts.",
        "Таблица слишком велика. Разделите её на несколько частей.",
    )
    .help(Topic::Limits)
}

/// Что лежит в ячейках: готовая разметка документа или данные, которые нужно показать буквально.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cells {
    Markdown,
    Literal,
}

// Самое длинное имя сущности HTML – 31 знак, числовая запись короче.
const ENTITY_NAME: usize = 40;

// `&` начинает сущность, только если дальше идёт её полная запись. Точку с запятой
// ищем рядом: поиск по всей ячейке повторялся бы для каждого знака `&`.
fn starts_entity(rest: &str) -> bool {
    let head = &rest.as_bytes()[..rest.len().min(ENTITY_NAME)];
    let Some(end) = head.iter().position(|byte| *byte == b';') else {
        return false;
    };
    let name = &rest[..end];
    let all = |text: &str, allowed: fn(&char) -> bool| {
        !text.is_empty() && text.chars().all(|c| allowed(&c))
    };
    match name.strip_prefix('#') {
        None => all(name, char::is_ascii_alphanumeric),
        Some(code) => match code.strip_prefix(['x', 'X']) {
            None => all(code, char::is_ascii_digit),
            Some(hex) => all(hex, char::is_ascii_hexdigit),
        },
    }
}

// Знаки, которые Markdown прочитал бы как разметку, получают обратную косую черту.
fn literal(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut previous = None;
    let mut rest = value.chars();
    while let Some(ch) = rest.next() {
        let after = rest.as_str();
        let escape = match ch {
            '\\' | '|' | '*' | '`' | '[' | '<' | '~' => true,
            // Подчёркивание между буквами и цифрами выделения не начинает.
            '_' => {
                !(previous.is_some_and(char::is_alphanumeric)
                    && after.chars().next().is_some_and(char::is_alphanumeric))
            }
            '&' => starts_entity(after),
            _ => false,
        };
        if escape {
            result.push('\\');
        }
        result.push(ch);
        previous = Some(ch);
    }
    result
}

/// Общий вывод для таблиц Word, Excel, CSV и JSON.
fn table(rows: &[Vec<String>], cells: Cells) -> Result<String> {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 {
        return Ok(String::new());
    }
    if cols.saturating_mul(rows.len()) > MAX_CELLS {
        return Err(table_too_large());
    }
    let mut result = String::new();
    for (index, row) in rows.iter().enumerate() {
        result.push('|');
        for n in 0..cols {
            result.push(' ');
            if let Some(value) = row.get(n) {
                let value = match cells {
                    Cells::Markdown => value.replace('\\', "\\\\").replace('|', "\\|"),
                    Cells::Literal => literal(value),
                }
                .replace("\r\n", "\n")
                .replace(['\n', '\r'], "<br>");
                result.push_str(&value);
            }
            result.push_str(" |");
        }
        result.push('\n');
        if index == 0 {
            result.push('|');
            result.push_str(&" --- |".repeat(cols));
            result.push('\n');
        }
        if result.len() > MAX_MARKDOWN {
            return Err(
                Message::new("The table exceeds 6 MiB.", "Таблица больше 6 МиБ.")
                    .help(Topic::Limits),
            );
        }
    }
    Ok(result)
}
