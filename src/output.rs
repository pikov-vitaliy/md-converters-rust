//! Create new Markdown files without overwriting existing documents.
use crate::{convert::MAX_MARKDOWN, locale::Language};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub fn suggested_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Document");
    format!("{stem}.md")
}

pub fn save_new(requested: &Path, content: &str) -> io::Result<PathBuf> {
    save_with(requested, |file| file.write_all(content.as_bytes()))
}

/// Picks a free name next to `requested` and fills the new file with `write`.
fn save_with(requested: &Path, write: impl Fn(&mut File) -> io::Result<()>) -> io::Result<PathBuf> {
    let name = requested.file_stem().ok_or(io::ErrorKind::InvalidInput)?;
    let parent = requested.parent().ok_or(io::ErrorKind::InvalidInput)?;
    for index in 1..=10_000 {
        let path = if index == 1 {
            requested.with_extension("md")
        } else {
            parent.join(format!("{} ({index}).md", name.to_string_lossy()))
        };
        match write_or_remove(&path, &write) {
            Ok(written) => return written.map(|()| path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Choose a different file name",
    ))
}

/// Creates a new file and fills it. The outer error means that the file was not created.
/// The inner one means that writing failed and the partial file has been removed.
fn write_or_remove(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<io::Result<()>> {
    // Exclusive creation also handles two saves racing for the same path.
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let result = write(&mut file).and_then(|_| file.sync_all());
    if result.is_err() {
        drop(file);
        let _ = fs::remove_file(path);
    }
    Ok(result)
}

fn metadata_header(name: &str) -> String {
    let source = serde_json::to_string(name).expect("strings are valid JSON");
    format!("---\nsource: {source}\nconverter: MD Converters Desktop\n---\n\n")
}

pub fn metadata_fits(name: &str, body_len: usize) -> bool {
    body_len.saturating_add(metadata_header(name).len()) <= MAX_MARKDOWN
}

pub fn add_metadata(name: &str, body: &str) -> Option<String> {
    let mut result = metadata_header(name);
    if body.len().saturating_add(result.len()) > MAX_MARKDOWN {
        return None;
    }
    result.push_str(body);
    Some(result)
}

#[derive(Debug, PartialEq, Eq)]
pub enum CombineError {
    TooFew,
    Incomplete,
    TooLarge,
}

impl CombineError {
    pub fn explanation(&self, language: Language) -> &'static str {
        match self {
            Self::TooFew => language.pick(
                "Add at least two documents to combine them.",
                "Для объединения добавьте хотя бы два документа.",
            ),
            Self::Incomplete => language.pick(
                "Wait for all documents to finish. Retry or remove any failed files.",
                "Дождитесь обработки всех документов. Исправьте ошибки или уберите проблемные файлы.",
            ),
            Self::TooLarge => language.pick(
                "The combined file would exceed 6 MiB. Save the documents in smaller groups.",
                "Общий файл получится больше 6 МиБ. Сохраните документы небольшими группами.",
            ),
        }
    }
}

fn display_name(name: &str) -> String {
    name.rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                ' '
            } else {
                ch
            }
        })
        .collect()
}

fn heading(name: &str) -> String {
    let mut escaped = String::new();
    for ch in name.chars() {
        if "\\`*_{}[]<>()#!|~&".contains(ch) {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

/// Combine the current bodies in queue order. A missing body represents a
/// failed or unfinished conversion. Never write a partial selection.
pub fn combine(items: &[(&str, Option<&str>)], metadata: bool) -> Result<String, CombineError> {
    let mut output = String::new();
    combined_parts(items, metadata, |part| output.push_str(part))?;
    Ok(output)
}

/// Recheck an oversized export after an edit without copying the document bodies.
/// The real export uses the same byte count, including escaped headings and LF.
pub fn check_combined(items: &[(&str, Option<&str>)], metadata: bool) -> Result<(), CombineError> {
    combined_parts(items, metadata, |_| {})
}

fn combined_parts(
    items: &[(&str, Option<&str>)],
    metadata: bool,
    mut write: impl FnMut(&str),
) -> Result<(), CombineError> {
    if items.iter().any(|(_, body)| body.is_none()) {
        return Err(CombineError::Incomplete);
    }
    if items.len() < 2 {
        return Err(CombineError::TooFew);
    }
    let names: Vec<_> = items.iter().map(|(name, _)| display_name(name)).collect();
    let mut remaining = MAX_MARKDOWN;
    let mut append = |text: &str| {
        remaining = remaining
            .checked_sub(text.len())
            .ok_or(CombineError::TooLarge)?;
        write(text);
        Ok(())
    };
    if metadata {
        let sources = serde_json::to_string(&names).expect("strings are valid JSON");
        append(&format!(
            "---\nsources: {sources}\nconverter: MD Converters Desktop\n---\n\n"
        ))?;
    }
    for (index, ((_, body), name)) in items.iter().zip(names).enumerate() {
        if index != 0 {
            append("\n---\n\n")?;
        }
        append(&format!("## {}. {}\n\n", index + 1, heading(&name)))?;
        let body = body.ok_or(CombineError::Incomplete)?;
        append(body)?;
        if !body.ends_with('\n') {
            append("\n")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_write_leaves_no_partial_file_and_keeps_the_old_one() {
        let dir = std::env::temp_dir().join(format!(
            "md-output-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let old = dir.join("report.md");
        fs::write(&old, "old text").unwrap();
        let new = dir.join("report (2).md");

        // Part of the text reaches the disk, then the write fails.
        let written = write_or_remove(&new, |file| {
            file.write_all(b"partial")?;
            file.sync_all()?;
            Err(io::Error::other("the disk is full"))
        })
        .unwrap();
        assert_eq!(written.unwrap_err().to_string(), "the disk is full");
        assert!(!new.exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(fs::read_to_string(&old).unwrap(), "old text");

        // A write that succeeds keeps the file.
        write_or_remove(&new, |file| file.write_all(b"whole"))
            .unwrap()
            .unwrap();
        assert_eq!(fs::read_to_string(&new).unwrap(), "whole");

        // An existing file is neither written to nor removed.
        let refused = write_or_remove(&old, |file| file.write_all(b"other")).unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&old).unwrap(), "old text");

        fs::remove_file(new).unwrap();
        fs::remove_file(old).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn saving_reports_a_failed_write_and_leaves_no_file() {
        let dir = std::env::temp_dir().join(format!(
            "md-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let requested = dir.join("report.md");
        let failing = |file: &mut File| {
            file.write_all(b"partial")?;
            file.sync_all()?;
            Err(io::Error::other("the disk is full"))
        };

        // The name is free: the file is created, the write fails, nothing is left.
        let error = save_with(&requested, failing).unwrap_err();
        assert_eq!(error.to_string(), "the disk is full");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

        // The name is taken: the next name is tried, and the existing file stays as it was.
        fs::write(&requested, "old text").unwrap();
        let error = save_with(&requested, failing).unwrap_err();
        assert_eq!(error.to_string(), "the disk is full");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(fs::read_to_string(&requested).unwrap(), "old text");

        // The same call with a write that succeeds returns the new name.
        let saved = save_new(&requested, "new text").unwrap();
        assert_eq!(saved, dir.join("report (2).md"));
        assert_eq!(fs::read_to_string(&saved).unwrap(), "new text");
        assert_eq!(fs::read_to_string(&requested).unwrap(), "old text");

        fs::remove_file(saved).unwrap();
        fs::remove_file(requested).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
