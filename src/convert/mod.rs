//! Из байтов документа получаем текст Markdown. Путей назначения здесь нет.
mod archive;
mod delimited;
mod json;
mod office;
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
    pub notices: Vec<String>,
}

type Result<T> = std::result::Result<T, String>;

pub fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

pub fn read_document(path: &Path) -> Result<Document> {
    let ext = extension(path);
    if !FORMATS.contains(&ext.as_str()) {
        return Err("Формат файла не поддерживается. Список форматов есть в справке.".into());
    }
    let file = std::fs::File::open(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => {
            "Не удалось открыть файл. Файл не найден. Проверьте его имя и расположение."
        }
        ErrorKind::PermissionDenied => {
            "Не удалось открыть файл. Проверьте, есть ли у вас право на чтение."
        }
        _ => "Не удалось открыть файл. Проверьте доступ к нему и повторите попытку.",
    })?;
    let info = file
        .metadata()
        .map_err(|_| "Не удалось узнать размер файла. Проверьте доступ к нему.")?;
    if !info.is_file() || info.len() > MAX_INPUT as u64 {
        return Err("Выберите обычный файл размером до 48 МиБ.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(
            |_| "Не удалось прочитать файл до конца. Проверьте доступ к нему и повторите попытку.",
        )?;
    convert(&ext, &bytes)
}

/// Единая точка входа для файлов, буфера обмена, примера и тестов.
pub fn convert(ext: &str, data: &[u8]) -> Result<Document> {
    if data.is_empty() {
        return Err("Файл пуст.".into());
    }
    if data.len() > MAX_INPUT {
        return Err("Размер файла превышает 48 МиБ.".into());
    }

    let mut notices = Vec::new();
    let output = match ext {
        "docx" => office::word(data)?,
        "pptx" => office::slides(data)?,
        "odt" => office::open_document(data)?,
        "xls" | "xlsb" | "xlsx" | "xlsm" | "ods" => office::workbook(data)?,
        "epub" => office::book(data)?,
        "pdf" => pdf(data, &mut notices)?,
        "eml" => text::eml(data)?,
        "msg" => text::msg(data)?,
        "zip" | "tar" | "7z" => archive::documents(ext, data, &mut notices)?,
        "html" | "htm" | "xhtml" | "csv" | "tsv" | "json" | "ipynb" | "xml" | "rss" | "atom"
        | "txt" | "md" | "markdown" => {
            let input = text::decode(data, &mut notices)?;
            match ext {
                "html" | "htm" | "xhtml" => text::html(&input)?,
                "csv" | "tsv" => delimited::convert(&input, ext == "tsv", &mut notices)?,
                "json" => text::json(&input)?,
                "ipynb" => text::notebook(&input)?,
                "xml" | "rss" | "atom" => text::xml(&input)?,
                _ => input,
            }
        }
        _ => return Err("Этот формат пока не поддерживается.".into()),
    };
    if output.trim().is_empty() {
        return Err("Не удалось найти текст для преобразования.".into());
    }
    if output.len() > MAX_MARKDOWN {
        return Err("Результат больше 6 МиБ. Разделите документ на части.".into());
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
        return Err("Результат больше 6 МиБ. Разделите документ на части.".into());
    }
    Ok(Document { markdown, notices })
}

fn pdf(data: &[u8], notices: &mut Vec<String>) -> Result<String> {
    let pages = pdf_extract::extract_text_from_mem_by_pages(data)
        .map_err(|_| "Не удалось прочитать PDF. Проверьте целостность файла и пароль.")?;
    let mut content = Vec::new();
    let mut blank = 0;
    for (number, page) in pages.iter().enumerate() {
        if page.trim().is_empty() {
            blank += 1;
            continue;
        }
        let text = page.trim().replace('\u{c}', "\n\n");
        content.push(if pages.len() == 1 {
            text
        } else {
            format!("## Страница {}\n\n{text}", number + 1)
        });
    }
    if content.is_empty() {
        return Err("В PDF не найден текст. Для скана сначала распознайте текст (OCR).".into());
    }
    if blank > 0 {
        notices.push(format!(
            "Страниц без текста: {blank}. Для сканов требуется OCR."
        ));
    }
    notices.push("Проверьте порядок строк в колонках и таблицах PDF.".into());
    Ok(content.join("\n\n"))
}

/// Общий вывод для таблиц Word, Excel, CSV и JSON.
fn table(rows: &[Vec<String>]) -> Result<String> {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 {
        return Ok(String::new());
    }
    if cols.saturating_mul(rows.len()) > MAX_CELLS {
        return Err("Таблица слишком велика. Разделите её на несколько частей.".into());
    }
    let mut result = String::new();
    for (index, row) in rows.iter().enumerate() {
        result.push('|');
        for n in 0..cols {
            result.push(' ');
            if let Some(value) = row.get(n) {
                let value = value
                    .replace('\\', "\\\\")
                    .replace('|', "\\|")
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
            return Err("Таблица больше 6 МиБ.".into());
        }
    }
    Ok(result)
}
