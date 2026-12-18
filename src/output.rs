//! Сохраняем только новые Markdown-файлы. Существующие файлы остаются на месте.
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub fn suggested_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Документ");
    format!("{stem}.md")
}

pub fn save_new(requested: &Path, content: &str) -> io::Result<PathBuf> {
    let name = requested.file_stem().ok_or(io::ErrorKind::InvalidInput)?;
    let parent = requested.parent().ok_or(io::ErrorKind::InvalidInput)?;
    for index in 1..=10_000 {
        let path = if index == 1 {
            requested.with_extension("md")
        } else {
            parent.join(format!("{} ({index}).md", name.to_string_lossy()))
        };
        // Атомарное создание защищает и от гонки при двух одновременных сохранениях.
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                let result = file
                    .write_all(content.as_bytes())
                    .and_then(|_| file.sync_all());
                if let Err(error) = result {
                    drop(file);
                    let _ = fs::remove_file(&path);
                    return Err(error);
                }
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Выберите другое имя",
    ))
}

pub fn add_metadata(name: &str, body: &str) -> String {
    let source = serde_json::to_string(name).expect("Имя сериализуется как строка JSON");
    format!("---\nsource: {source}\nconverter: Листок\n---\n\n{body}")
}
