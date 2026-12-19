use md_converters_rust::output::{add_metadata, metadata_fits, save_new, suggested_name};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};

fn temporary() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "md-converters-test-{}-{}",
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
fn old_file_is_preserved_and_parallel_saves_are_distinct() {
    let dir = temporary();
    let name = dir.join("План.часть 1.md");
    fs::write(&name, "исходный текст").unwrap();
    let gate = Arc::new(Barrier::new(4));
    let threads: Vec<_> = (0..4)
        .map(|id| {
            let path = name.clone();
            let gate = gate.clone();
            std::thread::spawn(move || {
                gate.wait();
                let body = format!("Копия {id}");
                let actual = save_new(&path, &body).unwrap();
                assert_eq!(fs::read_to_string(&actual).unwrap(), body);
                actual
            })
        })
        .collect();
    let mut created: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    created.sort();
    let expected: Vec<_> = (2..=5)
        .map(|n| dir.join(format!("План.часть 1 ({n}).md")))
        .collect();
    assert_eq!(created, expected);
    assert_eq!(fs::read_to_string(&name).unwrap(), "исходный текст");
    for path in created {
        fs::remove_file(path).unwrap();
    }
    fs::remove_file(name).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn missing_directory_is_an_error_not_an_implicit_save_elsewhere() {
    let dir = temporary();
    assert!(save_new(&dir.join("absent/test.md"), "body").is_err());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    fs::remove_dir(dir).unwrap();
}

#[test]
fn suggested_names_do_not_leak_the_parent_path() {
    assert_eq!(
        suggested_name(Path::new("folder/Занятие.1.docx")),
        "Занятие.1.md"
    );
    assert_eq!(suggested_name(Path::new("folder/Занятие.md")), "Занятие.md");
}

#[test]
fn metadata_cannot_create_extra_fields_from_filename() {
    let result = add_metadata("Отчёт: \"А\"\nвторая строка", "Текст").unwrap();
    assert_eq!(
        result,
        "---\nsource: \"Отчёт: \\\"А\\\"\\nвторая строка\"\nconverter: MD Converters Desktop\n---\n\nТекст"
    );
}
#[test]
fn single_file_limit_includes_metadata() {
    use md_converters_rust::convert::MAX_MARKDOWN;
    for name in ["test.txt", "Отчёт \"Бета\"\n.pdf"] {
        let header = add_metadata(name, "").unwrap().len();
        let body = "a".repeat(MAX_MARKDOWN - header);
        assert!(metadata_fits(name, body.len()));
        assert_eq!(add_metadata(name, &body).unwrap().len(), MAX_MARKDOWN);
        assert!(!metadata_fits(name, body.len() + 1));
        assert!(add_metadata(name, &(body + "b")).is_none());
        assert!(!metadata_fits(name, usize::MAX));
    }
}
