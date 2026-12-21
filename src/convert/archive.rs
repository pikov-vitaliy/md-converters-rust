//! Из архива читаем потоки в память. Имена его элементов не становятся путями на диске.
use super::{FORMATS, MAX_INPUT, MAX_MARKDOWN, Result, convert_with_language, extension};
use crate::locale::Topic;
use crate::locale::{Language, Message};
use std::io::{Cursor, Read};
use std::path::Path;

#[derive(Default)]
struct Bundle {
    markdown: String,
    files: usize,
    bytes: u64,
    skipped: usize,
    notes: Vec<Message>,
    language: Language,
}

impl Bundle {
    fn note(&mut self, name: &str, message: Message) {
        // Keep the worker response bounded even for long, repeated archive names.
        if self.notes.len() < 3 {
            self.notes
                .push(message.with_source(&name.chars().take(240).collect::<String>()));
        }
    }

    fn add(&mut self, name: &str, size: u64, stream: &mut dyn Read) -> Result<()> {
        self.files += 1;
        self.bytes = self.bytes.saturating_add(size);
        if self.files > 200 || self.bytes > 120 * 1024 * 1024 {
            return Err(Message::new(
                "This archive exceeds 200 files or 120 MiB of uncompressed data.",
                "В архиве больше 200 файлов или 120 МиБ распакованных данных.",
            )
            .help(Topic::Limits));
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
        stream.take(size + 1).read_to_end(&mut bytes).map_err(|_| {
            Message::new(
                "Could not read a file in the archive.",
                "Не удалось прочитать файл из архива.",
            )
        })?;
        if bytes.len() as u64 != size {
            return Err(Message::new(
                "A file in the archive is damaged.",
                "Повреждён файл внутри архива.",
            ));
        }
        let name = name.replace(['\r', '\n'], " ");
        match convert_with_language(&ext, &bytes, self.language) {
            Ok(doc) => {
                if !self.markdown.is_empty() {
                    self.markdown.push_str("\n\n---\n\n");
                }
                self.markdown
                    .push_str(&format!("# {name}\n\n{}", doc.markdown));
                for note in doc.notices {
                    self.note(&name, note);
                }
            }
            Err(reason) => {
                self.skipped += 1;
                self.note(&name, reason);
            }
        }
        if self.markdown.len() > MAX_MARKDOWN {
            return Err(Message::new(
                "The combined result exceeds 6 MiB.",
                "Общий результат больше 6 МиБ.",
            )
            .help(Topic::Limits));
        }
        Ok(())
    }
}

pub(super) fn documents(
    ext: &str,
    data: &[u8],
    notices: &mut Vec<Message>,
    language: Language,
) -> Result<String> {
    let mut bundle = Bundle {
        language,
        ..Default::default()
    };
    let cursor = Cursor::new(data);
    let invalid = || {
        Message::new(
            "Could not read the archive. Check the format and any password protection.",
            "Не удалось прочитать архив. Проверьте формат и пароль.",
        )
    };
    let mut same_names = false;
    match ext {
        "zip" => {
            let mut zip = zip::ZipArchive::new(cursor).map_err(|_| invalid())?;
            // The library keeps entries by name, so only one of several with the same name
            // is listed, and it does not tell how many were dropped.
            same_names = zip.has_duplicate_names();
            for i in 0..zip.len() {
                let mut file = zip.by_index(i).map_err(|_| invalid())?;
                if file.is_file() && !file.is_symlink() {
                    let name = file.name().map_err(|_| invalid())?.into_owned();
                    bundle.add(&name, file.size(), &mut file)?;
                }
            }
        }
        "tar" => {
            let mut tar = tar::Archive::new(cursor);
            for item in tar.entries().map_err(|_| invalid())? {
                let mut file = item.map_err(|_| invalid())?;
                if !file.header().entry_type().is_file() {
                    continue;
                }
                let name = file
                    .path()
                    .map_err(|_| invalid())?
                    .to_string_lossy()
                    .to_string();
                bundle.add(&name, file.size(), &mut file)?;
            }
        }
        "7z" => {
            let mut archive =
                sevenz_rust2::ArchiveReader::new(cursor, sevenz_rust2::Password::empty())
                    .map_err(|_| invalid())?;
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
            response.map_err(|_| invalid())?;
        }
        _ => return Err(invalid()),
    }
    if bundle.markdown.is_empty() {
        return Err(Message::new(
            "The archive contains no readable documents in a supported format.",
            "В архиве нет доступных документов поддерживаемых форматов.",
        ));
    }
    let included = bundle.files - bundle.skipped;
    let skipped = bundle.skipped;
    notices.push(Message::new(
        format!("Files combined: {included}. Skipped: {skipped}."),
        format!("В одном документе собрано файлов: {included}. Пропущено: {skipped}."),
    ));
    if same_names {
        notices.push(Message::new(
            "The archive has entries with the same name. Only one entry of each name was considered, so some data may be missing.",
            "В архиве есть записи с одинаковыми именами. Из одноимённых записей учтена только одна, часть данных могла быть пропущена.",
        ));
    }
    notices.extend(bundle.notes);
    Ok(bundle.markdown)
}
