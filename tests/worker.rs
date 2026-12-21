//! Проверяем настоящий дочерний процесс и его ответ, не открывая окно.
use md_converters_rust::convert::{Document, MAX_INPUT};
use md_converters_rust::locale::{Message, Topic};
use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;
use std::process::Command;
use zip::{ZipWriter, write::SimpleFileOptions};

fn run(path: &Path) -> Result<Document, Message> {
    let output = Command::new(env!("CARGO_BIN_EXE_md-converters-rust"))
        .env("MD_CONVERTERS_INTERNAL_DOCUMENT_PATH", path)
        .output()
        .unwrap();
    assert!(output.status.success());
    serde_json::from_slice(&output.stdout).unwrap()
}

fn directory(test: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "Листок {test} {}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn worker_preserves_unicode_and_original_bytes() {
    let dir = directory("документ");
    let file = dir.join("План занятия №1.MD");
    let source = "# Лекция\r\n\r\nПример **Rust** и λ.";
    fs::write(&file, source).unwrap();
    let result = run(&file).unwrap();
    assert_eq!(result.markdown, "# Лекция\n\nПример **Rust** и λ.\n");
    assert_eq!(fs::read_to_string(&file).unwrap(), source);
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn worker_reports_missing_and_unsupported_documents() {
    let dir = directory("ошибки");
    assert_eq!(
        run(&dir.join("нет.txt")).unwrap_err().ru,
        "Не удалось открыть файл. Файл не найден. Проверьте его имя и расположение."
    );
    assert!(
        run(&dir.join("нет.xyz"))
            .unwrap_err()
            .ru
            .contains("не поддерживается")
    );
    fs::remove_dir(dir).unwrap();
}

#[test]
fn worker_rejects_an_oversized_input_before_parsing() {
    let dir = directory("объём");
    let file = dir.join("книга.pdf");
    fs::File::create_new(&file)
        .unwrap()
        .set_len(MAX_INPUT as u64 + 1)
        .unwrap();
    assert!(run(&file).unwrap_err().ru.contains("48 МиБ"));
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn worker_reads_deeply_wrapped_word_paragraph() {
    let depth = 200_000;
    let xml = format!(
        r#"<w:document xmlns:w="w"><w:body>{}<w:p><w:r><w:t>дно</w:t></w:r></w:p>{}</w:body></w:document>"#,
        "<w:x>".repeat(depth),
        "</w:x>".repeat(depth)
    );
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let dir = directory("глубина");
    let file = dir.join("вложенность.docx");
    fs::write(&file, zip.finish().unwrap().into_inner()).unwrap();
    assert_eq!(run(&file).unwrap().markdown, "дно\n");
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

fn nested(open: &str, close: &str, depth: usize) -> String {
    format!("{}дно{}", open.repeat(depth), close.repeat(depth))
}

#[test]
fn worker_reports_deep_html_instead_of_crashing() {
    let dir = directory("вложенность HTML");
    let file = dir.join("страница.html");
    fs::write(&file, nested("<div>", "</div>", 2000)).unwrap();
    let error = run(&file).unwrap_err();
    assert_eq!(
        error.ru,
        // причина: требование изменилось. Предел 256 отклонял страницы, которые читала
        // версия 1.0.3 (до 525 уровней); теперь предел 1024.
        "Вложенность HTML больше 1024 уровней. Упростите разметку и повторите попытку."
    );
    assert_eq!(
        error.en,
        "The HTML is nested deeper than 1024 levels. Simplify the markup and try again."
    );
    assert_eq!(error.topic, Some(Topic::Limits));
    fs::write(&file, nested("<div>", "</div>", 250)).unwrap();
    assert_eq!(run(&file).unwrap().markdown, "дно\n");
    fs::write(&file, nested("<table><tr><td>", "</td></tr></table>", 60)).unwrap();
    assert_eq!(run(&file).unwrap().markdown, "дно\n");
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn worker_reads_html_nested_as_deep_as_version_1_0_3_did() {
    // Самая глубокая вложенность каждого вида, которую читала версия 1.0.3 (дальше её
    // процесс чтения падал), и её же результат. Отказ начинается глубже.
    let dir = directory("прежняя глубина HTML");
    let file = dir.join("страница.html");
    let page = |open: &str, close: &str, depth: usize| {
        format!("<html><body>{}</body></html>", nested(open, close, depth))
    };
    for (open, close, depth, expected) in [
        ("<div>", "</div>", 523, "дно\n".to_owned()),
        (
            "<table><tr><td>",
            "</td></tr></table>",
            116,
            "дно\n".to_owned(),
        ),
        (
            "<ul><li>",
            "</li></ul>",
            229,
            format!("{}дно\n", "*   ".repeat(229)),
        ),
        (
            "<blockquote>",
            "</blockquote>",
            490,
            format!("{}дно\n", "> ".repeat(490)),
        ),
        (
            "<b><i>",
            "</i></b>",
            241,
            format!("{0}дно{0}\n", "***".repeat(241)),
        ),
    ] {
        fs::write(&file, page(open, close, depth)).unwrap();
        let result = run(&file).unwrap_or_else(|error| panic!("{open} {depth}: {}", error.ru));
        assert_eq!(result.markdown, expected, "{open} {depth}");
    }
    // У самого предела в 1024 уровня процессу чтения хватает стека для каждого вида
    // вложенности: таблица занимает четыре уровня, пункт списка и пара выделений – два.
    for (open, close, depth, expected) in [
        ("<div>", "</div>", 1022, "дно\n".to_owned()),
        (
            "<table><tr><td>",
            "</td></tr></table>",
            255,
            "дно\n".to_owned(),
        ),
        (
            "<ul><li>",
            "</li></ul>",
            511,
            format!("{}дно\n", "*   ".repeat(511)),
        ),
        (
            "<blockquote>",
            "</blockquote>",
            1022,
            format!("{}дно\n", "> ".repeat(1022)),
        ),
        (
            "<b><i>",
            "</i></b>",
            511,
            format!("{0}дно{0}\n", "***".repeat(511)),
        ),
    ] {
        fs::write(&file, page(open, close, depth)).unwrap();
        let result = run(&file).unwrap_or_else(|error| panic!("{open} {depth}: {}", error.ru));
        assert_eq!(result.markdown, expected, "{open} {depth}");
    }
    // На шаг глубже предела каждый вид вложенности получает понятный отказ, а не падение.
    for (open, close, depth) in [
        ("<div>", "</div>", 1023),
        ("<table><tr><td>", "</td></tr></table>", 256),
        ("<ul><li>", "</li></ul>", 512),
        ("<blockquote>", "</blockquote>", 1023),
        ("<b><i>", "</i></b>", 512),
    ] {
        fs::write(&file, page(open, close, depth)).unwrap();
        let error = run(&file).expect_err(&format!("{open} {depth}"));
        assert_eq!(
            error.ru,
            "Вложенность HTML больше 1024 уровней. Упростите разметку и повторите попытку.",
            "{open} {depth}"
        );
        assert_eq!(
            error.en,
            "The HTML is nested deeper than 1024 levels. Simplify the markup and try again.",
            "{open} {depth}"
        );
        assert_eq!(error.topic, Some(Topic::Limits), "{open} {depth}");
    }
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn worker_checks_a_latin_declaration_on_deep_html_without_crashing() {
    // Текст Windows-1251 под объявлением windows-1252: проверка кодировки разбирает
    // страницу до преобразования. На глубине у предела страница читается, глубже –
    // понятный отказ, и страница в 5000 уровней не роняет процесс чтения.
    let dir = directory("глубина и кодировка");
    let file = dir.join("страница.html");
    let page = |depth: usize| {
        let mut bytes =
            format!("<meta charset=windows-1252>{}", "<div>".repeat(depth)).into_bytes();
        bytes.extend_from_slice(b"\xCF\xF0\xE8\xE2\xE5\xF2");
        bytes.extend_from_slice("</div>".repeat(depth).as_bytes());
        bytes
    };
    fs::write(&file, page(1021)).unwrap();
    let result = run(&file).unwrap_or_else(|error| panic!("1021: {}", error.ru));
    assert_eq!(result.markdown, "Привет\n");
    for depth in [1023, 5000] {
        fs::write(&file, page(depth)).unwrap();
        let error = run(&file).expect_err(&depth.to_string());
        assert_eq!(
            error.ru,
            "Вложенность HTML больше 1024 уровней. Упростите разметку и повторите попытку.",
            "{depth}"
        );
    }
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn worker_passes_on_every_notice_of_an_archive() {
    // Two entries are written as a.txt and b.txt, then the second name is changed in
    // place, so the archive holds two entries called a.txt.
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in [("a.txt", "One"), ("b.txt", "Two"), ("c.txt", "Three")] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    let mut bytes = zip.finish().unwrap().into_inner();
    let mut renamed = 0;
    let mut at = 0;
    while let Some(found) = bytes[at..].windows(5).position(|name| name == b"b.txt") {
        bytes[at + found] = b'a';
        at += found + 5;
        renamed += 1;
    }
    // Once in the entry itself and once in the list at the end of the archive.
    assert_eq!(renamed, 2);

    let dir = directory("архив");
    let file = dir.join("повторы.zip");
    fs::write(&file, bytes).unwrap();
    let doc = run(&file).unwrap();
    assert_eq!(
        doc.markdown,
        "# a.txt\n\nTwo\n\n\n---\n\n# c.txt\n\nThree\n"
    );
    assert_eq!(
        doc.notices,
        [
            Message::new(
                "Files combined: 2. Skipped: 0.",
                "В одном документе собрано файлов: 2. Пропущено: 0."
            ),
            Message::new(
                "The archive has entries with the same name. Only one entry of each name was considered, so some data may be missing.",
                "В архиве есть записи с одинаковыми именами. Из одноимённых записей учтена только одна, часть данных могла быть пропущена."
            ),
        ]
    );
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}
