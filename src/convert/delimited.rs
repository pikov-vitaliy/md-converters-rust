//! Validate delimiter and quote boundaries before accepting rows.
use super::{Cells, MAX_CELLS, Result, table};
use crate::locale::Message;
use crate::locale::Topic;

pub(super) fn convert(input: &str, tsv: bool, notices: &mut Vec<Message>) -> Result<String> {
    let (sep, data, first_line) = if tsv {
        (b'\t', input, 1)
    } else if let Some((sep, body)) = excel_separator(input) {
        (sep, body, 2)
    } else {
        (detect_separator(input), input, 1)
    };
    check_quotes(data, sep, first_line)?;

    let mut reader = csv::ReaderBuilder::new()
        .delimiter(sep)
        .has_headers(false)
        .flexible(true)
        .from_reader(data.as_bytes());
    let mut rows = Vec::new();
    let mut cells = 0;
    let mut has_data = false;
    let mut possible_merge = None;
    for record in reader.records() {
        let row = record.map_err(|_| {
            Message::new(
                "Could not read the table. Check delimiters and quotes.",
                "Не удалось прочитать таблицу. Проверьте разделители и кавычки.",
            )
            .help(Topic::Table)
        })?;
        cells += row.len();
        if cells > MAX_CELLS {
            return Err(Message::new(
                "The table exceeds 250,000 cells.",
                "В таблице больше 250 000 ячеек.",
            )
            .help(Topic::Limits));
        }
        has_data = has_data || row.iter().any(|value| !value.trim().is_empty());
        if possible_merge.is_none() && !rows.is_empty() && looks_like_extra_row(&row, sep) {
            // Первая запись становится заголовком. Номер считаем по строкам данных.
            possible_merge = Some(rows.len());
        }
        rows.push(row.iter().map(str::to_owned).collect());
    }
    if !has_data {
        return Err(Message::new(
            "All cells are empty. Add some data and try again.",
            "В таблице нет непустых ячеек. Добавьте данные и повторите попытку.",
        )
        .help(Topic::Table));
    }
    if let Some(number) = possible_merge {
        notices.push(Message::new(format!("Check the quotes in data row {number}. Part of the last cell looks like a separate row."),format!("Проверьте кавычки в строке данных №{number}. Часть последней ячейки похожа на отдельную строку таблицы.")).help(Topic::Table));
    }
    table(&rows, Cells::Literal)
}

// Перенос в кавычках допустим. Если за ним видна ещё одна строка
// той же ширины, подсказываем, куда посмотреть, сохраняя значение целиком.
fn looks_like_extra_row(row: &csv::StringRecord, sep: u8) -> bool {
    if row.len() < 2 {
        return false;
    }
    row.get(row.len() - 1)
        .and_then(|last| last.rsplit_once(['\r', '\n']))
        .is_some_and(|(_, tail)| tail.bytes().filter(|&b| b == sep).count() == row.len() - 1)
}

// Только отдельная строка sep=… без кавычек, в том числе в файле без данных.
fn excel_separator(input: &str) -> Option<(u8, &str)> {
    let (line, body) = input.split_once(['\r', '\n']).unwrap_or((input, ""));
    let bytes = line.as_bytes();
    if bytes.len() == 5
        && bytes[..4].eq_ignore_ascii_case(b"sep=")
        && matches!(bytes[4], b',' | b';' | b'\t' | b'|')
    {
        let body = if input.as_bytes().get(5) == Some(&b'\r') {
            body.strip_prefix('\n').unwrap_or(body)
        } else {
            body
        };
        return Some((bytes[4], body));
    }
    None
}

// Предпочитаем первую запись с данными и разделителем вне кавычек.
// Если все поля пусты или остальные строки одноколоночные, пригодится
// разделитель первой пустой записи. Все строки остаются во входном тексте.
fn detect_separator(input: &str) -> u8 {
    const INITIAL: [(char, usize); 3] = [(',', 0), (';', 0), ('\t', 0)];
    let mut scores = INITIAL;
    let mut fallback = None;
    let mut has_data = false;
    let mut in_quotes = false;
    let mut start = true;
    let mut chars = input.chars().peekable();
    loop {
        let next = chars.next();
        if next.is_none() || (!in_quotes && matches!(next, Some('\r' | '\n'))) {
            let (sep, count) = scores.into_iter().max_by_key(|t| t.1).unwrap();
            if count > 0 {
                if has_data {
                    return sep as u8;
                }
                fallback.get_or_insert(sep as u8);
            }
            if next.is_none() {
                return fallback.unwrap_or(b',');
            }
            scores = INITIAL;
            has_data = false;
            start = true;
            continue;
        }
        let ch = next.unwrap();
        if in_quotes {
            if ch == '"' && chars.next_if_eq(&'"').is_none() {
                in_quotes = false;
            } else {
                has_data |= !ch.is_whitespace();
            }
        } else if start && ch == '"' {
            in_quotes = true;
            start = false;
        } else if let Some((_, count)) = scores.iter_mut().find(|(sep, _)| ch == *sep) {
            *count += 1;
            start = true;
        } else {
            has_data |= !ch.is_whitespace();
            start = false;
        }
    }
}

fn check_quotes(data: &str, sep: u8, mut line: usize) -> Result<()> {
    enum Field {
        Start,
        Plain,
        Quoted(usize),
        Closed(usize),
    }
    let mut state = Field::Start;
    let mut bytes = data.bytes().peekable();
    while let Some(byte) = bytes.next() {
        let newline = matches!(byte, b'\r' | b'\n');
        if newline {
            if byte == b'\r' {
                bytes.next_if_eq(&b'\n');
            }
            line += 1;
        }
        state = match state {
            Field::Quoted(open) => {
                if byte == b'"' && bytes.next_if_eq(&b'"').is_none() {
                    Field::Closed(open)
                } else {
                    Field::Quoted(open)
                }
            }
            _ if newline || byte == sep => Field::Start,
            Field::Start if byte == b'"' => Field::Quoted(line),
            Field::Closed(open) if matches!(byte, b' ' | b'\t') => Field::Closed(open),
            Field::Closed(open) if open != line => {
                return Err(Message::new(
                    format!(
                        "Check the quotes in the cell starting on line {open}. There is extra text after the closing quote on line {line}."
                    ),
                    format!(
                        "Проверьте кавычки в ячейке, которая начинается в строке {open}. После закрывающей кавычки в строке {line} найден лишний текст."
                    ),
                ).help(Topic::Table));
            }
            Field::Closed(_) => {
                return Err(Message::new(
                    format!(
                        "Expected a delimiter or the end of the line after the closing quote on line {line}."
                    ),
                    format!(
                        "После закрывающей кавычки в строке {line} нужен разделитель или конец строки."
                    ),
                ).help(Topic::Table));
            }
            // Кавычка внутри обычного текста (например, 15") остаётся частью значения.
            _ => Field::Plain,
        };
    }
    if let Field::Quoted(open) = state {
        return Err(Message::new(
            format!("Unclosed quote on line {open}. Add a closing quote at the end of the cell."),
            format!(
                "Не закрыта кавычка в строке {open}. Поставьте закрывающую кавычку в конце ячейки."
            ),
        )
        .help(Topic::Table));
    }
    Ok(())
}
