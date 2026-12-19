//! Команды из окна. Пути к файлам приходят от Windows, а не из разметки документа.
use crate::{Event, worker::Task};
use md_converters_rust::{
    convert::{self, Document, FORMATS, extension},
    locale::{Language, Message},
    output::{self, save_new, suggested_name},
    preview,
};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
};
use tao::window::Window;
use wry::WebView;

const MAX_FILES: usize = 100;
const MAX_QUEUE_BYTES: usize = 96 * 1024 * 1024;
const EXAMPLE_EN: &[u8] = include_bytes!("../examples/practice.html");
const EXAMPLE_RU: &[u8] = include_bytes!("../examples/practice.ru.html");

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
pub enum Request {
    Ready,
    Painted,
    PickFiles,
    PickFolder,
    PickOutput,
    ResetOutput,
    Example,
    Components,
    Text { body: String },
    Draft { dirty: bool },
    Language { language: Language },
    Theme { dark: bool },
    Metadata { enabled: bool },
    Select { id: u32 },
    Edit { id: u32, body: String },
    Render { id: u32 },
    Retry { id: u32 },
    Remove { id: u32 },
    Clear,
    Copy { id: u32 },
    Save { id: u32, ask: bool },
    SaveAll,
    Combine,
    Reveal { id: u32 },
}

// A document can be saved both with and without a metadata header.
// Keep the two destinations together so undo restores exactly the right copy.
#[derive(Default)]
struct Exports {
    plain: Option<PathBuf>,
    annotated: Option<PathBuf>,
}

impl Exports {
    fn path(&self, metadata: bool) -> Option<&Path> {
        if metadata {
            self.annotated.as_deref()
        } else {
            self.plain.as_deref()
        }
    }

    fn remember(&mut self, metadata: bool, path: PathBuf) {
        if metadata {
            self.annotated = Some(path);
        } else {
            self.plain = Some(path);
        }
    }
}

struct Entry {
    name: String,
    original: Option<PathBuf>,
    result: Option<Document>,
    saved: Exports,
    edited: bool,
    // До первой правки запоминаем текст и место экспорта. У новой заметки
    // такого состояния нет, пока пользователь впервые её не сохранит.
    before_edit: Option<(String, Exports)>,
    failed: bool,
    cancel: Arc<AtomicBool>,
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum CombineIssue {
    Limit,
    Write,
}

pub struct App {
    data: PathBuf,
    sender: Sender<Task>,
    files: BTreeMap<u32, Entry>,
    counter: u32,
    selected: Option<u32>,
    destination: Option<PathBuf>,
    combine_issue: Option<CombineIssue>,
    metadata: bool,
    dark: bool,
    language: Language,
    initialized: bool,
    draft: bool,
}

fn example_document(language: Language, used: usize) -> Result<(u64, Document), Message> {
    let source = language.pick(EXAMPLE_EN, EXAMPLE_RU);
    let doc = convert::convert("html", source)?;
    if used.saturating_add(doc.markdown.len()) > MAX_QUEUE_BYTES {
        return Err(Message::new(
            "The queue is full. Remove some files, then open the example again.",
            "Очередь заполнена. Уберите часть файлов, затем снова откройте пример.",
        ));
    }
    Ok((source.len() as u64, doc))
}

fn emit(web: &WebView, message: Value) {
    let _ = web.evaluate_script(&format!("window.mdConverters({message})"));
}

fn toast(web: &WebView, text: impl AsRef<str>) {
    emit(web, json!({"event":"toast","text":text.as_ref()}));
}

fn confirm(window: &Window, text: &str) -> bool {
    MessageDialog::new()
        .set_title("MD Converters Desktop")
        .set_description(text)
        .set_parent(window)
        .set_buttons(MessageButtons::YesNo)
        .show()
        == MessageDialogResult::Yes
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Preferences {
    dark: bool,
    metadata: bool,
    pub language: Language,
}

impl Preferences {
    pub fn read(data: &Path) -> Self {
        let settings: Value = fs::read(data.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            metadata: settings["metadata"].as_bool().unwrap_or(false),
            dark: settings["dark"].as_bool().unwrap_or(false),
            language: Language::from_code(settings["language"].as_str().unwrap_or_default()),
        }
    }
}

impl App {
    pub fn new(data: PathBuf, sender: Sender<Task>, settings: Preferences) -> Self {
        Self {
            data,
            sender,
            files: BTreeMap::new(),
            counter: 0,
            selected: None,
            destination: None,
            combine_issue: None,
            metadata: settings.metadata,
            dark: settings.dark,
            language: settings.language,
            initialized: false,
            draft: false,
        }
    }

    fn settings(&self, web: &WebView, persist: bool) {
        if persist {
            let prefs = json!(Preferences {
                dark: self.dark,
                metadata: self.metadata,
                language: self.language
            });
            if fs::write(self.data.join("settings.json"), prefs.to_string()).is_err() {
                toast(
                    web,
                    self.language.pick(
                        "Settings are available only until this window closes.",
                        "Настройки сохранятся только до закрытия окна.",
                    ),
                );
            }
        }
        let saved: BTreeMap<_, _> = self
            .files
            .iter()
            .filter_map(|(&id, entry)| {
                entry
                    .saved
                    .path(self.metadata)
                    .map(|p| (id, p.to_string_lossy()))
            })
            .collect();
        emit(
            web,
            json!({"event":"settings","saved":saved,"language":self.language,"dark":self.dark,"metadata":self.metadata,
            "folder":self.destination.as_ref().map(|p|p.to_string_lossy()),"formats":FORMATS,
            "version":env!("CARGO_PKG_VERSION"),"runtime":wry::webview_version().ok(),
            "maxPreview":preview::MAX_PREVIEW,"maxFiles":MAX_FILES}),
        );
    }

    pub fn can_close(&self, window: &Window) -> bool {
        !(self.draft || self.files.values().any(|e| e.edited))
            || confirm(
                window,
                self.language.pick(
                    "You have unsaved notes or edits. Close the window and discard them?",
                    "Остались несохранённые заметки или правки. Закрыть окно и потерять их?",
                ),
            )
    }

    pub fn handle(&mut self, action: Event, window: &Window, web: &WebView) {
        match action {
            Event::Drop(paths) => {
                emit(web, json!({"event":"hover","value":false}));
                self.add_paths(web, paths);
            }
            Event::Hover(value) => emit(web, json!({"event":"hover","value":value})),
            Event::Starting(id) => emit(web, json!({"event":"state","id":id,"status":"working"})),
            Event::Finished(id, result) => self.finish(web, id, result),
            Event::StartupTimeout => {}
            Event::Command(cmd) => self.command(cmd, window, web),
        }
    }

    fn update_title(&self, window: &Window) {
        window.set_title(self.language.pick(
            "MD Converters Desktop · Documents to Markdown",
            "MD Converters Desktop · Документы в Markdown",
        ));
    }

    fn command(&mut self, cmd: Request, window: &Window, web: &WebView) {
        match cmd {
            Request::Painted => self.update_title(window),
            Request::Language { language } => {
                self.language = language;
                self.update_title(window);
                self.settings(web, true);
            }
            Request::Ready => {
                self.settings(web, false);
                if !self.initialized {
                    self.initialized = true;
                    let args = std::env::args_os()
                        .skip(1)
                        .map(PathBuf::from)
                        .filter(|p| p.is_absolute())
                        .collect::<Vec<_>>();
                    if !args.is_empty() {
                        self.add_paths(web, args);
                    }
                }
            }
            Request::PickFiles => {
                if let Some(paths) = FileDialog::new()
                    .set_parent(window)
                    .set_title(self.language.pick("Choose documents", "Выберите документы"))
                    .add_filter(
                        self.language
                            .pick("All supported formats", "Все поддерживаемые форматы"),
                        FORMATS,
                    )
                    .add_filter(
                        self.language.pick("Documents", "Документы"),
                        &["docx", "pdf", "pptx", "odt", "epub"],
                    )
                    .add_filter(
                        self.language.pick("Spreadsheets", "Таблицы"),
                        &["xlsx", "xls", "xlsm", "xlsb", "ods", "csv", "tsv"],
                    )
                    .add_filter(self.language.pick("All files", "Все файлы"), &["*"])
                    .pick_files()
                {
                    self.add_paths(web, paths);
                }
            }
            Request::PickFolder => {
                if let Some(path) = FileDialog::new()
                    .set_parent(window)
                    .set_title(
                        self.language
                            .pick("Add documents from a folder", "Добавьте документы из папки"),
                    )
                    .pick_folder()
                {
                    self.add_paths(web, vec![path]);
                }
            }
            Request::PickOutput => {
                if let Some(folder) = self.output_dialog(window) {
                    self.change_destination(web, Some(folder));
                }
            }
            Request::ResetOutput => self.change_destination(web, None),
            Request::Example => {
                let (size, doc) = match example_document(self.language, self.queue_bytes()) {
                    Ok(value) => value,
                    Err(why) => {
                        toast(web, why.for_language(self.language));
                        return;
                    }
                };
                if let Some(id) = self.add(
                    web,
                    self.language
                        .pick("Rust workshop.html", "Практикум по Rust.html")
                        .into(),
                    None,
                    size,
                ) {
                    self.finish(web, id, Ok(doc));
                }
            }
            Request::Components => {
                emit(
                    web,
                    json!({"event":"components","content":include_str!("../assets/components.json")}),
                );
            }
            Request::Draft { dirty } => self.draft = dirty,
            Request::Text { body } => match self.add_note(web, &body) {
                Ok(()) => {
                    self.draft = false;
                    emit(web, json!({"event":"accepted"}));
                }
                Err(text) => emit(web, json!({"event":"rejected","text":text})),
            },
            Request::Theme { dark } => {
                self.dark = dark;
                self.settings(web, true);
            }
            Request::Metadata { enabled } => {
                self.metadata = enabled;
                self.recheck_combine_issue(web);
                self.settings(web, true);
            }
            Request::Select { id } => {
                if self.files.contains_key(&id) {
                    self.selected = Some(id);
                    self.preview(web, id);
                }
            }
            Request::Render { id } => {
                // Обновляем только просмотр. Ответ не должен сбрасывать курсор редактора.
                if self.selected == Some(id)
                    && let Some(doc) = self.files.get(&id).and_then(|e| e.result.as_ref())
                {
                    emit(
                        web,
                        json!({"event":"render","id":id,"html":preview::render(&doc.markdown)}),
                    );
                }
            }
            Request::Retry { id } => {
                if let Some(entry) = self.files.get(&id)
                    && entry.result.is_none()
                    && entry.failed
                    && let Some(path) = entry.original.clone()
                {
                    self.enqueue(web, id, path);
                }
            }
            Request::Edit { id, body } => {
                let used = self.queue_bytes();
                if let Some(entry) = self.files.get_mut(&id)
                    && let Some(doc) = entry.result.as_mut()
                {
                    if body.len() > preview::MAX_PREVIEW
                        || doc.markdown.len() > preview::MAX_PREVIEW
                        || used - doc.markdown.len() + body.len() > MAX_QUEUE_BYTES
                    {
                        toast(
                            web,
                            self.language.pick("The last edit was undone. The editor or queue is full.", "Недостаточно места в редакторе или очереди. Последнее изменение отменено."),
                        );
                        self.preview(web, id);
                        return;
                    }
                    if doc.markdown != body {
                        if !entry.edited {
                            entry.before_edit = Some((
                                std::mem::take(&mut doc.markdown),
                                std::mem::take(&mut entry.saved),
                            ));
                        }
                        doc.markdown = body;
                        if let Some((_, saved)) =
                            entry.before_edit.take_if(|(text, _)| *text == doc.markdown)
                        {
                            entry.saved = saved;
                            entry.edited = false;
                        } else {
                            entry.edited = true;
                        }
                        emit(
                            web,
                            json!({"event":"edited","id":id,"dirty":entry.edited,
                            "tooLargeWithMetadata":!output::metadata_fits(&entry.name, doc.markdown.len()),
                            "path":entry.saved.path(self.metadata).map(|p|p.to_string_lossy())}),
                        );
                        self.recheck_combine_issue(web);
                    }
                }
            }
            Request::Remove { id } => {
                if self.files.get(&id).is_some_and(|e| e.edited)
                    && !confirm(
                        window,
                        self.language.pick(
                            "Remove this file and discard unsaved changes?",
                            "Убрать файл и потерять несохранённые правки?",
                        ),
                    )
                {
                    return;
                }
                if let Some(entry) = self.files.remove(&id) {
                    entry.cancel.store(true, Ordering::Relaxed);
                    self.recheck_combine_issue(web);
                }
                let was_selected = self.selected == Some(id);
                if was_selected {
                    self.selected = self
                        .files
                        .range(id..)
                        .next()
                        .or_else(|| self.files.last_key_value())
                        .map(|(&key, _)| key);
                }
                emit(
                    web,
                    json!({"event":"removed","id":id,"selected":self.selected}),
                );
                if was_selected && let Some(next) = self.selected {
                    self.preview(web, next);
                }
            }
            Request::Clear => {
                if self.files.values().any(|e| e.edited)
                    && !confirm(
                        window,
                        self.language.pick(
                            "Clear the queue and discard unsaved changes?",
                            "Очистить список и потерять несохранённые правки?",
                        ),
                    )
                {
                    return;
                }
                for f in self.files.values() {
                    f.cancel.store(true, Ordering::Relaxed);
                }
                self.files.clear();
                self.combine_issue = None;
                self.selected = None;
                emit(web, json!({"event":"clear"}));
            }
            Request::Copy { id } => match self.content(id) {
                Err(why) => toast(web, why),
                Ok(doc) => {
                    let result = arboard::Clipboard::new().and_then(|mut c| c.set_text(doc));
                    toast(
                        web,
                        if result.is_ok() {
                            self.language.pick("Markdown copied", "Markdown скопирован")
                        } else {
                            self.language.pick(
                                "Could not access the clipboard.",
                                "Не удалось открыть буфер обмена.",
                            )
                        },
                    );
                }
            },
            Request::Save { id, ask } => self.save_one(web, window, id, ask),
            Request::SaveAll => {
                self.save_all(web, window);
                emit(web, json!({"event": "batchFinished"}));
            }
            Request::Combine => self.combine(web, window),
            Request::Reveal { id } => {
                if let Some(file) = self
                    .files
                    .get(&id)
                    .and_then(|e| e.saved.path(self.metadata))
                    && let Some(dir) = file.parent()
                    && (!dir.is_dir() || crate::open_explorer(dir.as_os_str()).is_err())
                {
                    toast(
                        web,
                        self.language
                            .pick("Could not open the folder.", "Не удалось открыть папку."),
                    );
                }
            }
        }
    }

    fn queue_bytes(&self) -> usize {
        self.files
            .values()
            .filter_map(|e| e.result.as_ref())
            .map(|doc| doc.markdown.len())
            .sum()
    }

    fn add_note(&mut self, web: &WebView, body: &str) -> Result<(), String> {
        if body.trim().is_empty() {
            return Err(self
                .language
                .pick("Type or paste some text.", "Напишите или вставьте текст.")
                .into());
        }
        let doc = convert::convert("txt", body.as_bytes())
            .map_err(|why| why.for_language(self.language).to_owned())?;
        if doc.markdown.len() > preview::MAX_PREVIEW {
            return Err(self
                .language
                .pick(
                    "The note is too long. Save it as a TXT file and open it.",
                    "Заметка слишком длинная. Сохраните её в файле TXT и откройте его.",
                )
                .into());
        }
        if self.files.len() >= MAX_FILES
            || self.queue_bytes() + doc.markdown.len() > MAX_QUEUE_BYTES
        {
            return Err(self
                .language
                .pick(
                    "The queue is full. Remove some files and try pasting again.",
                    "Очередь заполнена. Освободите место и снова откройте «Вставить текст».",
                )
                .into());
        }
        let id = self
            .add(
                web,
                self.language.pick("Note.txt", "Заметка.txt").into(),
                None,
                body.len() as u64,
            )
            .ok_or(
                self.language
                    .pick("Make room in the queue.", "Освободите место в очереди."),
            )?;
        // У заметки нет оригинала на диске. Защита действует с первого добавления.
        self.finish(web, id, Ok(doc));
        if let Some(entry) = self.files.get_mut(&id) {
            entry.edited = true;
            emit(web, json!({"event":"edited","id":id,"dirty":true}));
        }
        Ok(())
    }

    fn invalidate_exports(&mut self) {
        for entry in self.files.values_mut() {
            entry.saved = Exports::default();
            if let Some((_, saved)) = &mut entry.before_edit {
                *saved = Exports::default();
            }
        }
    }

    fn change_destination(&mut self, web: &WebView, folder: Option<PathBuf>) {
        if self.destination != folder {
            self.destination = folder;
            self.invalidate_exports();
            self.settings(web, false);
        }
    }

    fn enqueue(&mut self, web: &WebView, id: u32, path: PathBuf) {
        let Some(entry) = self.files.get_mut(&id) else {
            return;
        };
        if entry.failed {
            entry.failed = false;
            let size = fs::metadata(&path).map_or(0, |m| m.len());
            emit(
                web,
                json!({"event":"state","id":id,"status":"queued","size":size}),
            );
        }
        let cancel = entry.cancel.clone();
        if self
            .sender
            .send(Task {
                id,
                path,
                cancel,
                language: self.language,
            })
            .is_err()
        {
            self.finish(
                web,
                id,
                Err(Message::new(
                    "Could not start the document reader.",
                    "Не удалось запустить обработку.",
                )),
            );
        }
    }

    fn add_paths(&mut self, web: &WebView, paths: Vec<PathBuf>) {
        let mut files = Vec::new();
        let mut failed = false;
        for path in paths {
            if path.is_dir() {
                let Ok(list) = fs::read_dir(path) else {
                    failed = true;
                    continue;
                };
                let mut items = Vec::new();
                for item in list {
                    let Ok(item) = item else {
                        failed = true;
                        continue;
                    };
                    if !item.file_type().is_ok_and(|t| t.is_file()) {
                        continue;
                    }
                    let p = item.path();
                    if FORMATS.contains(&extension(&p).as_str())
                        && !item.file_name().to_string_lossy().starts_with("~$")
                    {
                        items.push(p);
                    }
                    if items.len() > MAX_FILES {
                        break;
                    }
                }
                items.sort();
                files.extend(items);
            } else {
                files.push(path);
            }
            if files.len() > MAX_FILES {
                break;
            }
        }
        if files.is_empty() {
            toast(
                web,
                if failed {
                    self.language
                        .pick("Could not access this folder.", "Нет доступа к папке.")
                } else {
                    self.language.pick(
                        "No supported files in this folder. Subfolders are skipped.",
                        "В папке нет поддерживаемых файлов. Подпапки не просматриваются.",
                    )
                },
            );
            return;
        }
        let mut duplicates = 0;
        for path in files {
            if self.files.len() >= MAX_FILES {
                toast(
                    web,
                    self.language.pick(
                        "The queue holds up to 100 entries, including notes and examples.",
                        "В очереди может быть до 100 элементов, включая заметки и примеры.",
                    ),
                );
                return;
            }
            if self
                .files
                .values()
                .any(|e| e.original.as_ref() == Some(&path))
            {
                duplicates += 1;
                continue;
            }
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let size = fs::metadata(&path).map_or(0, |m| m.len());
            if let Some(id) = self.add(web, name, Some(path.clone()), size) {
                self.enqueue(web, id, path);
            }
        }
        if duplicates > 0 {
            toast(
                web,
                self.language.pick(
                    format!("Already in the queue: {duplicates}"),
                    format!("Уже в списке: {duplicates}"),
                ),
            );
        }
        if failed {
            toast(
                web,
                self.language.pick(
                    "Some files could not be accessed.",
                    "Часть файлов недоступна.",
                ),
            );
        }
    }

    fn add(
        &mut self,
        web: &WebView,
        name: String,
        original: Option<PathBuf>,
        size: u64,
    ) -> Option<u32> {
        if self.files.len() >= MAX_FILES {
            toast(
                web,
                self.language.pick(
                    "Make room in the queue before adding more files.",
                    "Очистите список, чтобы добавить больше файлов.",
                ),
            );
            return None;
        }
        self.counter += 1;
        let id = self.counter;
        let ext = extension(Path::new(&name));
        self.selected = Some(id);
        emit(
            web,
            json!({"event":"add","name":name,"id":id,"size":size,"ext":ext,
            "source":original.as_ref().map(|p|p.to_string_lossy())}),
        );
        self.files.insert(
            id,
            Entry {
                name,
                original,
                result: None,
                saved: Exports::default(),
                edited: false,
                before_edit: None,
                failed: false,
                cancel: Arc::default(),
            },
        );
        Some(id)
    }

    fn finish(&mut self, web: &WebView, id: u32, result: Result<Document, Message>) {
        let used = self.queue_bytes();
        let Some(entry) = self.files.get_mut(&id) else {
            return;
        };
        let result = result.and_then(|doc| {
            if used + doc.markdown.len() > MAX_QUEUE_BYTES {
                Err(Message::new("The queue is full. Save your results and remove some files, then select Retry.", "Очередь заполнена. Сохраните нужные результаты и уберите часть файлов из списка. Затем нажмите «Повторить»."))
            } else {
                Ok(doc)
            }
        });
        entry.failed = result.is_err();
        match result {
            Ok(doc) => {
                let fits = output::metadata_fits(&entry.name, doc.markdown.len());
                entry.result = Some(doc);
                self.recheck_combine_issue(web);
                emit(
                    web,
                    json!({"event":"state","id":id,"status":"ready","tooLargeWithMetadata":!fits}),
                );
                if self.selected == Some(id) {
                    self.preview(web, id);
                }
            }
            Err(reason) => emit(
                web,
                json!({"event":"state","id":id,"status":"error","message":reason}),
            ),
        }
    }

    fn preview(&self, web: &WebView, id: u32) {
        if let Some(doc) = self.files.get(&id).and_then(|e| e.result.as_ref()) {
            let text = preview::excerpt(&doc.markdown);
            emit(
                web,
                json!({"event":"preview","id":id,"body":text,"html":preview::render(text),
                "notices":doc.notices,"partial":text.len()!=doc.markdown.len(),"chars":doc.markdown.chars().count()}),
            );
        }
    }

    fn output_dialog(&self, window: &Window) -> Option<PathBuf> {
        let mut dialog = FileDialog::new()
            .set_parent(window)
            .set_title(self.language.pick(
                "Where should Markdown files be saved?",
                "Куда сохранить Markdown?",
            ));
        if let Some(dir) = &self.destination {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_folder()
    }

    fn content(&self, id: u32) -> Result<String, &'static str> {
        let (entry, doc) = self
            .files
            .get(&id)
            .and_then(|entry| entry.result.as_ref().map(|doc| (entry, doc)))
            .ok_or(self.language.pick(
                "The document is still being processed.",
                "Документ ещё не готов.",
            ))?;
        if self.metadata {
            output::add_metadata(&entry.name, &doc.markdown).ok_or(self.language.pick(
                "Metadata would put this file over 6 MiB. Turn off Metadata and try again.",
                "С метаданными файл превысит 6 МиБ. Отключите метаданные и повторите попытку.",
            ))
        } else {
            Ok(doc.markdown.clone())
        }
    }

    #[cfg(windows)]
    fn save_path_too_long(path: &Path, error: &std::io::Error) -> bool {
        use std::os::windows::ffi::OsStrExt;
        const ERROR_FILENAME_EXCED_RANGE: i32 = 206;
        const ERROR_INVALID_NAME: i32 = 123;
        match error.raw_os_error() {
            Some(ERROR_FILENAME_EXCED_RANGE) => true,
            // Windows can also reject a 255-unit name after .x becomes .md.
            Some(ERROR_INVALID_NAME) => path
                .with_extension("md")
                .file_name()
                .is_some_and(|name| name.encode_wide().count() > 255),
            _ => false,
        }
    }

    fn write_file(path: &Path, body: &str, combined: bool) -> Result<PathBuf, Message> {
        save_new(path, body).map_err(|error| {
            use std::io::ErrorKind;
            let (en, ru) = match error.kind() {
                #[cfg(windows)]
                _ if Self::save_path_too_long(path, &error) => (
                    "The file name or path is too long. Try a shorter name or another folder.",
                    "Слишком длинное имя файла или путь. Сократите имя или выберите другую папку.",
                ),
                ErrorKind::NotFound => (
                    "Folder not found. Choose another folder.",
                    "Папка не найдена. Выберите другую папку.",
                ),
                ErrorKind::PermissionDenied => (
                    "Choose a folder where you can write files.",
                    "Выберите папку, в которую можно записывать файлы.",
                ),
                ErrorKind::StorageFull => (
                    "Free up some space or choose another drive.",
                    "Освободите место на диске или выберите другой диск.",
                ),
                ErrorKind::AlreadyExists | ErrorKind::InvalidInput => {
                    ("Choose a different file name.", "Выберите другое имя.")
                }
                _ => (
                    "Check the available space and your access to this folder.",
                    "Проверьте свободное место и доступ к папке.",
                ),
            };
            if combined {
                Message::new(
                    format!("Could not save the combined file. {en}"),
                    format!("Не удалось сохранить общий файл. {ru}"),
                )
            } else {
                Message::new(
                    format!("Could not save this file. {en}"),
                    format!("Не удалось сохранить файл. {ru}"),
                )
            }
        })
    }

    fn saved_message(&self, path: &Path) -> String {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        format!("{} {name}", self.language.pick("Saved:", "Сохранено:"))
    }

    fn combine_items(&self) -> Vec<(&str, Option<&str>)> {
        // IDs increase on insertion. BTreeMap keeps queue order even after removals.
        self.files
            .values()
            .map(|entry| {
                (
                    entry.name.as_str(),
                    entry.result.as_ref().map(|doc| doc.markdown.as_str()),
                )
            })
            .collect()
    }

    fn combine_failed(&mut self, web: &WebView, kind: CombineIssue, message: Message) {
        self.combine_issue = Some(kind);
        emit(
            web,
            json!({"event":"combineFailed","kind":kind,"message":message}),
        );
    }

    fn recheck_combine_issue(&mut self, web: &WebView) {
        let Some(issue) = self.combine_issue else {
            return;
        };
        // A different folder for individual exports says nothing about the path
        // chosen in the combined Save dialog. Only a successful retry proves it works.
        if self.files.len() < 2
            || (issue == CombineIssue::Limit
                && output::check_combined(&self.combine_items(), self.metadata).is_ok())
        {
            self.combine_issue = None;
            emit(web, json!({"event":"combineCleared"}));
        }
    }

    fn combine(&mut self, web: &WebView, window: &Window) {
        let body = match output::combine(&self.combine_items(), self.metadata) {
            Ok(body) => body,
            Err(error @ output::CombineError::TooLarge) => {
                let message = Message::new(
                    error.explanation(Language::En),
                    error.explanation(Language::Ru),
                );
                self.combine_failed(web, CombineIssue::Limit, message);
                return;
            }
            Err(error) => {
                toast(web, error.explanation(self.language));
                return;
            }
        };
        let mut dialog = FileDialog::new()
            .set_parent(window)
            .set_title(
                self.language
                    .pick("Save combined Markdown", "Сохранить общий Markdown"),
            )
            .add_filter("Markdown", &["md"])
            .set_file_name(self.language.pick("Combined.md", "Сборник.md"));
        if let Some(dir) = &self.destination {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        match Self::write_file(&path, &body, true) {
            Ok(actual) => {
                self.combine_issue = None;
                emit(web, json!({"event":"combined"}));
                toast(web, self.saved_message(&actual));
            }
            Err(error) => self.combine_failed(web, CombineIssue::Write, error),
        }
    }

    fn write(&mut self, web: &WebView, id: u32, path: &Path) -> Result<PathBuf, String> {
        let body = self.content(id)?;
        let actual = Self::write_file(path, &body, false).map_err(|why| {
            // Keep the reason on this row after the temporary notification disappears.
            emit(web, json!({"event":"saveFailed","id":id,"message":why}));
            why.for_language(self.language).to_owned()
        })?;
        if let Some(entry) = self.files.get_mut(&id) {
            entry.saved.remember(self.metadata, actual.clone());
            entry.edited = false;
            entry.before_edit = None;
        }
        emit(
            web,
            json!({"event":"saved","id":id,"path":actual.to_string_lossy()}),
        );
        Ok(actual)
    }

    fn save_one(&mut self, web: &WebView, window: &Window, id: u32, ask: bool) {
        let Some(entry) = self.files.get(&id) else {
            return;
        };
        if entry.result.is_none() {
            return;
        }
        if !ask && entry.saved.path(self.metadata).is_some_and(Path::is_file) {
            toast(
                web,
                self.language.pick(
                    "Already saved. Press Ctrl+Shift+S to make another copy.",
                    "Файл уже сохранён. Для новой копии нажмите Ctrl+Shift+S.",
                ),
            );
            return;
        }
        let name = suggested_name(Path::new(&entry.name));
        let base = self
            .destination
            .as_deref()
            .or_else(|| entry.original.as_deref().and_then(Path::parent));
        let path = match (base, ask) {
            (Some(dir), false) => dir.join(&name),
            _ => {
                let mut dialog = FileDialog::new()
                    .set_parent(window)
                    .set_title(
                        self.language
                            .pick("Save a new Markdown file", "Сохранить новый файл Markdown"),
                    )
                    .add_filter("Markdown", &["md"])
                    .set_file_name(name);
                if let Some(dir) = base {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.save_file() else {
                    return;
                };
                path
            }
        };
        match self.write(web, id, &path) {
            Ok(actual) => toast(web, self.saved_message(&actual)),
            Err(error) => toast(web, error),
        }
    }

    fn pending_exports(&self) -> Vec<u32> {
        self.files
            .iter()
            .filter(|(_, e)| {
                e.saved.path(self.metadata).is_none()
                    && e.result.as_ref().is_some_and(|doc| {
                        !self.metadata || output::metadata_fits(&e.name, doc.markdown.len())
                    })
            })
            .map(|(&id, _)| id)
            .collect()
    }

    fn save_all(&mut self, web: &WebView, window: &Window) {
        let pending = self.pending_exports();
        if pending.is_empty() {
            toast(
                web,
                self.language.pick(
                    "There are no new documents to save.",
                    "Нет новых документов для сохранения.",
                ),
            );
            return;
        }
        if self.destination.is_none() && pending.iter().any(|id| self.files[id].original.is_none())
        {
            let Some(folder) = self.output_dialog(window) else {
                return;
            };
            // Changing the destination can bring back previously saved files.
            // Show the revised count before a second, explicit save.
            self.change_destination(web, Some(folder));
            return;
        }
        let mut done = 0;
        let mut errors = Vec::new();
        for id in pending {
            let entry = &self.files[&id];
            let Some(dir) = self
                .destination
                .as_deref()
                .or_else(|| entry.original.as_deref().and_then(Path::parent))
            else {
                errors.push(format!(
                    "{} · {}",
                    entry.name,
                    self.language
                        .pick("Choose an output folder.", "Выберите папку сохранения.")
                ));
                continue;
            };
            let path = dir.join(suggested_name(Path::new(&entry.name)));
            match self.write(web, id, &path) {
                Ok(_) => done += 1,
                Err(why) => errors.push(format!("{} · {why}", self.files[&id].name)),
            }
        }
        if errors.is_empty() {
            toast(
                web,
                self.language.pick(
                    format!("Files saved: {done}"),
                    format!("Сохранено файлов: {done}"),
                ),
            );
        } else {
            let failed = errors.len();
            let first = &errors[0];
            toast(
                web,
                self.language.pick(
                    format!("Saved: {done}. Failed: {failed}. {first}"),
                    format!("Сохранено: {done}. Ошибок: {failed}. {first}"),
                ),
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn long_markdown_names_get_specific_advice_only_for_length_errors() {
        use std::io::Error;
        let invalid = Error::from_raw_os_error(123);
        let too_long = Error::from_raw_os_error(206);
        let denied = Error::from_raw_os_error(5);
        let fits = PathBuf::from(format!("{}.x", "я".repeat(252)));
        let long = PathBuf::from(format!("{}.x", "я".repeat(253)));
        assert!(!App::save_path_too_long(&fits, &invalid));
        assert!(App::save_path_too_long(&long, &invalid));
        assert!(App::save_path_too_long(&fits, &too_long));
        assert!(!App::save_path_too_long(&long, &denied));
        let file = std::env::temp_dir().join(long);
        let message = App::write_file(&file, "example", true).unwrap_err();
        assert!(message.en.contains("combined file") && message.en.contains("shorter name"));
        assert!(message.ru.contains("общий файл") && message.ru.contains("Сократите имя"));
        assert!(!file.with_extension("md").exists());
    }

    #[test]
    fn combined_write_failure_is_bilingual_and_can_be_retried() {
        let root = std::env::temp_dir().join(format!(
            "md-combine-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let file = root.join("missing").join("group.md");
        let error = App::write_file(&file, "example", true).unwrap_err();
        assert!(error.en.contains("combined file") && error.en.contains("another folder"));
        assert!(error.ru.contains("общий файл") && error.ru.contains("другую папку"));
        assert!(!error.en.contains("group.md") && !error.ru.contains("group.md"));
        assert!(!file.exists());
        let separate = App::write_file(&file, "example", false).unwrap_err();
        assert!(!separate.en.contains("combined") && !separate.ru.contains("общий"));
        let saved = App::write_file(&root.join("group.md"), "example", true).unwrap();
        assert_eq!(fs::read_to_string(&saved).unwrap(), "example");
        fs::remove_file(saved).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn metadata_choices_keep_separate_copies_until_the_text_changes() {
        let mut saved = Exports::default();
        saved.remember(false, "notes.md".into());
        assert_eq!(saved.path(true), None);
        saved.remember(true, "annotated.md".into());
        assert_eq!(saved.path(false), Some(Path::new("notes.md")));
        assert_eq!(saved.path(true), Some(Path::new("annotated.md")));
        let before_edit = std::mem::take(&mut saved);
        assert!(saved.path(true).is_none() && saved.path(false).is_none());
        saved = before_edit;
        saved.remember(false, "notes (2).md".into());
        assert_eq!(saved.path(false), Some(Path::new("notes (2).md")));
        assert_eq!(saved.path(true), Some(Path::new("annotated.md")));
    }

    #[test]
    fn sample_at_the_queue_limit_allows_exact_fit_and_gives_a_useful_error() {
        for language in [Language::En, Language::Ru] {
            let (_, doc) = example_document(language, 0).unwrap();
            let space = MAX_QUEUE_BYTES - doc.markdown.len();
            assert!(example_document(language, space).is_ok());
            let error = example_document(language, space + 1).unwrap_err();
            assert!(error.en.contains("open the example") && error.ru.contains("откройте пример"));
            assert!(!error.en.contains("Retry") && !error.ru.contains("Повторить"));
        }
    }

    #[test]
    fn preferences_keep_old_settings_and_default_to_english() {
        let path = std::env::temp_dir().join(format!(
            "md-preferences-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        let file = path.join("settings.json");
        assert_eq!(Preferences::read(&path), Preferences::default());
        fs::write(&file, br#"{"metadata":true,"dark":true}"#).unwrap();
        let mut settings = Preferences::read(&path);
        assert!(settings.dark && settings.metadata);
        assert_eq!(settings.language, Language::En);
        settings.language = Language::Ru;
        fs::write(&file, serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(Preferences::read(&path), settings);
        fs::write(&file, b"{").unwrap();
        assert_eq!(Preferences::read(&path), Preferences::default());
        fs::remove_file(file).unwrap();
        fs::remove_dir(path).unwrap();
    }
}
