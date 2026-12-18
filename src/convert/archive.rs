//! Из архива читаем потоки в память. Имена его элементов не становятся путями на диске.
use super::{FORMATS, MAX_INPUT, MAX_MARKDOWN, Result, convert, extension};
use std::io::{Cursor, Read};
use std::path::Path;

#[derive(Default)]
struct Bundle {
    markdown: String,
    files: usize,
    bytes: u64,
    skipped: usize,
    notes: Vec<String>,
}

impl Bundle {
    fn add(&mut self, name: &str, size: u64, stream: &mut dyn Read) -> Result<()> {
        self.files += 1;
        self.bytes = self.bytes.saturating_add(size);
        if self.files > 200 || self.bytes > 120 * 1024 * 1024 {
            return Err("В архиве больше 200 файлов или 120 МиБ распакованных данных.".into());
        }
        let ext = extension(Path::new(name));
        if !FORMATS.contains(&ext.as_str())
            || matches!(ext.as_str(), "zip" | "tar" | "7z")
            || size > MAX_INPUT as u64
            || name.starts_with("__MACOSX/")
        {
            self.skipped += 1;
            return Ok(());
        }
        let mut bytes = Vec::new();
        stream
            .take(size + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Не удалось прочитать файл из архива.")?;
        if bytes.len() as u64 != size {
            return Err("Повреждён файл внутри архива.".into());
        }
        let name = name.replace(['\r', '\n'], " ");
        match convert(&ext, &bytes) {
            Ok(doc) => {
                if !self.markdown.is_empty() {
                    self.markdown.push_str("\n\n---\n\n");
                }
                self.markdown
                    .push_str(&format!("# {name}\n\n{}", doc.markdown));
                for note in doc.notices {
                    self.notes.push(format!("{name}: {note}"));
                }
            }
            Err(reason) => {
                self.skipped += 1;
                self.notes.push(format!("{name}: {reason}"));
            }
        }
        if self.markdown.len() > MAX_MARKDOWN {
            return Err("Общий результат больше 6 МиБ.".into());
        }
        Ok(())
    }
}

pub(super) fn documents(ext: &str, data: &[u8], notices: &mut Vec<String>) -> Result<String> {
    let mut bundle = Bundle::default();
    let cursor = Cursor::new(data);
    let invalid = "Не удалось прочитать архив. Проверьте формат и пароль.";
    match ext {
        "zip" => {
            let mut zip = zip::ZipArchive::new(cursor).map_err(|_| invalid)?;
            for i in 0..zip.len() {
                let mut file = zip.by_index(i).map_err(|_| invalid)?;
                if file.is_file() && !file.is_symlink() {
                    let name = file.name().map_err(|_| invalid)?.into_owned();
                    bundle.add(&name, file.size(), &mut file)?;
                }
            }
        }
        "tar" => {
            let mut tar = tar::Archive::new(cursor);
            for item in tar.entries().map_err(|_| invalid)? {
                let mut file = item.map_err(|_| invalid)?;
                if !file.header().entry_type().is_file() {
                    continue;
                }
                let name = file
                    .path()
                    .map_err(|_| invalid)?
                    .to_string_lossy()
                    .to_string();
                bundle.add(&name, file.size(), &mut file)?;
            }
        }
        "7z" => {
            let mut archive =
                sevenz_rust2::ArchiveReader::new(cursor, sevenz_rust2::Password::empty())
                    .map_err(|_| invalid)?;
            archive.set_thread_count(1);
            let mut problem = None;
            let response = archive.for_each_entries(|entry, stream| {
                if !entry.is_directory()
                    && let Err(e) = bundle.add(entry.name(), entry.size(), stream)
                {
                    problem = Some(e);
                    return Ok(false);
                }
                Ok(true)
            });
            if let Some(e) = problem {
                return Err(e);
            }
            response.map_err(|_| invalid)?;
        }
        _ => return Err(invalid.into()),
    }
    if bundle.markdown.is_empty() {
        return Err("В архиве нет доступных документов поддерживаемых форматов.".into());
    }
    notices.push(format!(
        "В одном документе собрано файлов: {}. Пропущено: {}.",
        bundle.files - bundle.skipped,
        bundle.skipped
    ));
    notices.extend(bundle.notes.into_iter().take(3));
    Ok(bundle.markdown)
}
