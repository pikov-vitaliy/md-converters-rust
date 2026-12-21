//! Validate delimiter and quote boundaries before accepting rows.
use super::{Cells, MAX_CELLS, Result, table};
use crate::locale::Message;
use crate::locale::Topic;

pub(super) fn convert(input: &str, tsv: bool, notices: &mut Vec<Message>) -> Result<String> {
    let mut guessed = false;
    let (sep, data, first_line) = if tsv {
        (b'\t', input, 1)
    } else if let Some((sep, body)) = excel_separator(input) {
        (sep, body, 2)
    } else {
        let (sep, guess) = detect_separator(input);
        guessed = guess;
        (sep, input, 1)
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
    if guessed {
        notices.push(
            Message::new(
                "The CSV delimiter was guessed. If the columns look wrong, add `sep=;` or `sep=,` as the first line.",
                "Разделитель CSV определён неуверенно. Если столбцы разделены неверно, добавьте первой строкой `sep=;` или `sep=,`.",
            )
            .help(Topic::Table),
        );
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

const SEPARATORS: [char; 3] = [',', ';', '\t'];
// Сколько следующих записей с данными просматриваем, когда первая неоднозначна.
const SAMPLE: usize = 64;

// Одна запись CSV: число разделителей вне кавычек, сколько из них с пробелом после,
// есть ли данные, границы в тексте.
struct Record {
    counts: [usize; 3],
    spaced: [usize; 3],
    has_data: bool,
    start: usize,
    end: usize,
}

fn records(input: &str) -> impl Iterator<Item = Record> + '_ {
    let mut chars = input.char_indices().peekable();
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        let mut record = Record {
            counts: [0; 3],
            spaced: [0; 3],
            has_data: false,
            start: chars.peek().map_or(input.len(), |(at, _)| *at),
            end: input.len(),
        };
        let mut in_quotes = false;
        let mut start = true;
        loop {
            let Some((at, ch)) = chars.next() else {
                done = true;
                return Some(record);
            };
            if in_quotes {
                if ch == '"' && chars.next_if(|(_, c)| *c == '"').is_none() {
                    in_quotes = false;
                } else {
                    record.has_data |= !ch.is_whitespace();
                }
            } else if matches!(ch, '\r' | '\n') {
                record.end = at;
                return Some(record);
            } else if start && ch == '"' {
                in_quotes = true;
                start = false;
            } else if let Some(index) = SEPARATORS.iter().position(|sep| *sep == ch) {
                record.counts[index] += 1;
                record.spaced[index] += usize::from(chars.peek().is_some_and(|(_, c)| *c == ' '));
                start = true;
            } else {
                record.has_data |= !ch.is_whitespace();
                start = false;
            }
        }
    })
}

// None: запятых в поле нет. Some(true): число с десятичной запятой, например «-1,5» или «20,3%».
fn decimal_comma(field: &str) -> Option<bool> {
    if !field.contains(',') {
        return None;
    }
    let text = field.trim().trim_end_matches('%').trim_end();
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    Some(
        text.split_once(',')
            .is_some_and(|(whole, fraction)| digits(whole) && digits(fraction)),
    )
}

// Предпочитаем первую запись с данными и разделителем вне кавычек.
// Если все поля пусты или остальные строки одноколоночные, пригодится
// разделитель первой пустой записи. Если в первой записи кандидатов несколько,
// смотрим следующие. Второе значение: выбор сделан наугад, о нём нужно сказать.
// Все строки остаются во входном тексте.
fn detect_separator(input: &str) -> (u8, bool) {
    let most_frequent = |record: &Record| (0..3).max_by_key(|i| record.counts[*i]).unwrap();
    let mut fallback = None;
    let mut all = records(input);
    let first = loop {
        let Some(record) = all.next() else {
            return (fallback.unwrap_or(b','), false);
        };
        let best = most_frequent(&record);
        if record.counts[best] > 0 {
            if record.has_data {
                break record;
            }
            fallback.get_or_insert(SEPARATORS[best] as u8);
        }
    };
    let by_count = SEPARATORS[most_frequent(&first)] as u8;
    if first.counts.iter().filter(|count| **count > 0).count() < 2 {
        return (by_count, false);
    }
    let rest: Vec<Record> = all.filter(|record| record.has_data).take(SAMPLE).collect();
    if rest.is_empty() {
        return (by_count, false);
    }
    // Разделитель, которого нет ни в одной строке данных, был частью заголовка.
    let alive: Vec<usize> = (0..3)
        .filter(|i| first.counts[*i] > 0 && rest.iter().any(|r| r.counts[*i] > 0))
        .collect();
    let chosen = match alive.as_slice() {
        [only] => Some(SEPARATORS[*only] as u8),
        // Запятая и точка с запятой: так Excel сохраняет числа с десятичной запятой.
        // Запятая есть хотя бы в одной из этих записей, поэтому при успехе проверки
        // в них найдётся хотя бы одно такое число.
        [0, 1] => {
            // Решают все записи с данными, а не первые SAMPLE: запись после них может
            // опровергнуть выбор, а он делается без уведомления.
            let data =
                || records(input).filter(|record| record.has_data && record.start > first.start);
            let even = data().all(|record| record.counts[1] == first.counts[1]);
            let decimal = data().all(|record| {
                // Запятая внутри кавычек защищена ими при любом разделителе, поэтому
                // поле в кавычках против точки с запятой не свидетельствует.
                input[record.start..record.end].split(';').all(|field| {
                    let field = field.trim();
                    let quoted = field.len() > 1 && field.starts_with('"') && field.ends_with('"');
                    quoted || decimal_comma(field) != Some(false)
                })
            });
            // После каждой запятой пробел, после точки с запятой – нет: запятая здесь –
            // знак препинания в тексте («Иванов, Иван;инженер»). Правило только снимает
            // сомнение, когда точек с запятой в первой записи не меньше запятых: при
            // большем числе запятых («id, name, tags;codes») оно спорило бы со счётом.
            let prose_record =
                |record: &Record| record.spaced[0] == record.counts[0] && record.spaced[1] == 0;
            let prose = by_count == b';'
                && prose_record(&first)
                && data().all(|record| prose_record(&record));
            (even && (decimal || prose)).then_some(b';')
        }
        _ => None,
    };
    match chosen {
        // Новый выбор не должен превращать читаемый файл в ошибку кавычек.
        Some(sep) if sep == by_count || check_quotes(input, sep, 1).is_ok() => (sep, false),
        // Наугад – самый частый в первой записи, но такой, с которым кавычки читаются.
        _ => {
            let readable = |sep: u8| check_quotes(input, sep, 1).is_ok();
            let other = alive
                .iter()
                .map(|index| SEPARATORS[*index] as u8)
                .find(|sep| *sep != by_count && readable(*sep));
            match other {
                // Единственный разделитель, с которым кавычки читаются, – не догадка.
                Some(sep) if !readable(by_count) => (sep, false),
                _ => (by_count, true),
            }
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
