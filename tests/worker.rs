//! Проверяем настоящий дочерний процесс и его ответ, не открывая окно.
use md_converters_rust::convert::{Document, MAX_INPUT};
use md_converters_rust::locale::Message;
use std::fs;
use std::path::Path;
use std::process::Command;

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
