//! Команды из окна. Пути к файлам приходят от Windows, а не из разметки документа.
use crate::{Event, worker::Task};
use listok::{
    convert::{self, Document, FORMATS, extension},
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
const EXAMPLE: &[u8] = include_bytes!("../examples/practice.html");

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
    Text { body: String },
    Theme { dark: bool },
    Metadata { enabled: bool },
    Select { id: u32 },
    Edit { id: u32, body: String },
    Remove { id: u32 },
    Clear,
    Copy { id: u32 },
    Save { id: u32, ask: bool },
    SaveAll,
    Reveal { id: u32 },
}

struct Entry {
    name: String,
    original: Option<PathBuf>,
    result: Option<Document>,
    saved: Option<PathBuf>,
    edited: bool,
    cancel: Arc<AtomicBool>,
}

pub struct App {
    data: PathBuf,
    sender: Sender<Task>,
    files: BTreeMap<u32, Entry>,
    counter: u32,
    selected: Option<u32>,
    destination: Option<PathBuf>,
    metadata: bool,
    dark: bool,
    initialized: bool,
}

fn emit(web: &WebView, message: Value) {
    let _ = web.evaluate_script(&format!("window.listok({message})"));
}

fn toast(web: &WebView, text: impl AsRef<str>) {
    emit(web, json!({"event":"toast","text":text.as_ref()}));
}

fn confirm(window: &Window, text: &str) -> bool {
    MessageDialog::new()
        .set_title("Листок")
        .set_description(text)
        .set_parent(window)
        .set_buttons(MessageButtons::YesNo)
        .show()
        == MessageDialogResult::Yes
}

impl App {
    pub fn new(data: PathBuf, sender: Sender<Task>) -> Self {
        let settings: Value = fs::read(data.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            data,
            sender,
            files: BTreeMap::new(),
            counter: 0,
            selected: None,
            destination: None,
            metadata: settings["metadata"].as_bool().unwrap_or(false),
            dark: settings["dark"].as_bool().unwrap_or(false),
            initialized: false,
        }
    }

    fn settings(&self, web: &WebView, persist: bool) {
        if persist {
            let prefs = json!({"dark":self.dark,"metadata":self.metadata});
            if fs::write(self.data.join("settings.json"), prefs.to_string()).is_err() {
                toast(web, "Настройки сохранятся только до закрытия окна.");
            }
        }
        emit(
            web,
            json!({"event":"settings","dark":self.dark,"metadata":self.metadata,
            "folder":self.destination.as_ref().map(|p|p.to_string_lossy()),"formats":FORMATS,
            "version":env!("CARGO_PKG_VERSION")}),
        );
    }

    pub fn can_close(&self, window: &Window) -> bool {
        !self.files.values().any(|e| e.edited)
            || confirm(
                window,
                "Есть несохранённые правки. Закрыть окно без сохранения?",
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

    fn command(&mut self, cmd: Request, window: &Window, web: &WebView) {
        match cmd {
            Request::Painted => {
                window.set_title("Листок · Документы в Markdown");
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
                    .set_title("Выберите документы")
                    .add_filter("Все поддерживаемые форматы", FORMATS)
                    .add_filter("Документы", &["docx", "pdf", "pptx", "odt", "epub"])
                    .add_filter(
                        "Таблицы",
                        &["xlsx", "xls", "xlsm", "xlsb", "ods", "csv", "tsv"],
                    )
                    .add_filter("Все файлы", &["*"])
                    .pick_files()
                {
                    self.add_paths(web, paths);
                }
            }
            Request::PickFolder => {
                if let Some(path) = FileDialog::new()
                    .set_parent(window)
                    .set_title("Добавьте документы из папки")
                    .pick_folder()
                {
                    self.add_paths(web, vec![path]);
                }
            }
            Request::PickOutput => {
                if let Some(folder) = self.output_dialog(window) {
                    self.destination = Some(folder);
                    self.settings(web, false);
                }
            }
            Request::ResetOutput => {
                self.destination = None;
                self.settings(web, false);
            }
            Request::Example => {
                if let Some(id) = self.add(
                    web,
                    "Практикум по Rust.html".into(),
                    None,
                    EXAMPLE.len() as u64,
                ) {
                    self.finish(web, id, convert::convert("html", EXAMPLE));
                }
            }
            Request::Text { body } => {
                if body.trim().is_empty() {
                    toast(web, "Вставьте текст документа.");
                    return;
                }
                if let Some(id) = self.add(web, "Заметка.txt".into(), None, body.len() as u64)
                {
                    self.finish(web, id, convert::convert("txt", body.as_bytes()));
                }
            }
            Request::Theme { dark } => {
                self.dark = dark;
                self.settings(web, true);
            }
            Request::Metadata { enabled } => {
                if self.metadata != enabled {
                    self.metadata = enabled;
                    for entry in self.files.values_mut() {
                        entry.saved = None;
                    }
                    emit(web, json!({"event":"unsaved"}));
                }
                self.settings(web, true);
            }
            Request::Select { id } => {
                if self.files.contains_key(&id) {
                    self.selected = Some(id);
                    self.preview(web, id);
                }
            }
            Request::Edit { id, body } => {
                if let Some(entry) = self.files.get_mut(&id)
                    && let Some(doc) = entry.result.as_mut()
                {
                    if body.len() > preview::MAX_PREVIEW
                        || doc.markdown.len() > preview::MAX_PREVIEW
                    {
                        toast(
                            web,
                            "Текст слишком велик для редактора. Последнее изменение не применено.",
                        );
                        self.preview(web, id);
                        return;
                    }
                    if doc.markdown != body {
                        entry.edited = true;
                        entry.saved = None;
                        doc.markdown = body;
                        emit(web, json!({"event":"edited","id":id}));
                    }
                }
            }
            Request::Remove { id } => {
                if self.files.get(&id).is_some_and(|e| e.edited)
                    && !confirm(window, "Убрать файл и потерять несохранённые правки?")
                {
                    return;
                }
                if let Some(entry) = self.files.remove(&id) {
                    entry.cancel.store(true, Ordering::Relaxed);
                }
                if self.selected == Some(id) {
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
                if let Some(next) = self.selected {
                    self.preview(web, next);
                }
            }
            Request::Clear => {
                if self.files.values().any(|e| e.edited)
                    && !confirm(window, "Очистить список и потерять несохранённые правки?")
                {
                    return;
                }
                for f in self.files.values() {
                    f.cancel.store(true, Ordering::Relaxed);
                }
                self.files.clear();
                self.selected = None;
                emit(web, json!({"event":"clear"}));
            }
            Request::Copy { id } => {
                if let Some(doc) = self.content(id) {
                    let result = arboard::Clipboard::new().and_then(|mut c| c.set_text(doc));
                    toast(
                        web,
                        if result.is_ok() {
                            "Markdown скопирован"
                        } else {
                            "Не удалось открыть буфер обмена."
                        },
                    );
                }
            }
            Request::Save { id, ask } => self.save_one(web, window, id, ask),
            Request::SaveAll => self.save_all(web, window),
            Request::Reveal { id } => {
                if let Some(file) = self.files.get(&id).and_then(|e| e.saved.as_ref())
                    && let Some(dir) = file.parent()
                    && dir.is_dir()
                    && std::process::Command::new("explorer.exe")
                        .arg(dir)
                        .spawn()
                        .is_err()
                {
                    toast(web, "Не удалось открыть папку.");
                }
            }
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
                    "Нет доступа к папке."
                } else {
                    "В папке нет поддерживаемых файлов. Подпапки не просматриваются."
                },
            );
            return;
        }
        let mut duplicates = 0;
        for path in files {
            if self.files.len() >= MAX_FILES {
                toast(web, "За один раз можно добавить до 100 файлов.");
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
                let cancel = self.files[&id].cancel.clone();
                if self.sender.send(Task { id, path, cancel }).is_err() {
                    self.finish(web, id, Err("Не удалось запустить обработку.".into()));
                }
            }
        }
        if duplicates > 0 {
            toast(web, format!("Уже в списке: {duplicates}"));
        }
        if failed {
            toast(web, "Часть файлов недоступна.");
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
            toast(web, "Очистите список, чтобы добавить больше файлов.");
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
                saved: None,
                edited: false,
                cancel: Arc::default(),
            },
        );
        Some(id)
    }

    fn finish(&mut self, web: &WebView, id: u32, result: Result<Document, String>) {
        let used: usize = self
            .files
            .values()
            .filter_map(|e| e.result.as_ref())
            .map(|doc| doc.markdown.len())
            .sum();
        let Some(entry) = self.files.get_mut(&id) else {
            return;
        };
        let result = result.and_then(|doc| {
            if used + doc.markdown.len() > MAX_QUEUE_BYTES {
                Err("Сохраните готовые файлы и освободите место в очереди.".to_owned())
            } else {
                Ok(doc)
            }
        });
        match result {
            Ok(doc) => {
                entry.result = Some(doc);
                emit(web, json!({"event":"state","id":id,"status":"ready"}));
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
            .set_title("Куда сохранить Markdown?");
        if let Some(dir) = &self.destination {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_folder()
    }

    fn content(&self, id: u32) -> Option<String> {
        let entry = self.files.get(&id)?;
        let text = &entry.result.as_ref()?.markdown;
        Some(if self.metadata {
            output::add_metadata(&entry.name, text)
        } else {
            text.clone()
        })
    }

    fn write(&mut self, web: &WebView, id: u32, path: &Path) -> Result<PathBuf, String> {
        let body = self.content(id).ok_or("Документ ещё не готов.")?;
        let actual =
            save_new(path, &body).map_err(|e| format!("Не удалось сохранить файл. {e}"))?;
        if let Some(entry) = self.files.get_mut(&id) {
            entry.saved = Some(actual.clone());
            entry.edited = false;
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
                    .set_title("Сохранить новый файл Markdown")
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
            Ok(actual) => toast(
                web,
                format!(
                    "Сохранено: {}",
                    actual.file_name().unwrap_or_default().to_string_lossy()
                ),
            ),
            Err(error) => toast(web, error),
        }
    }

    fn save_all(&mut self, web: &WebView, window: &Window) {
        let pending: Vec<_> = self
            .files
            .iter()
            .filter(|(_, e)| e.result.is_some() && e.saved.is_none())
            .map(|(&id, _)| id)
            .collect();
        if pending.is_empty() {
            toast(web, "Нет новых документов для сохранения.");
            return;
        }
        if self.destination.is_none() && pending.iter().any(|id| self.files[id].original.is_none())
        {
            let Some(folder) = self.output_dialog(window) else {
                return;
            };
            self.destination = Some(folder);
            self.settings(web, false);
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
                errors.push(entry.name.clone());
                continue;
            };
            let path = dir.join(suggested_name(Path::new(&entry.name)));
            match self.write(web, id, &path) {
                Ok(_) => done += 1,
                Err(_) => errors.push(self.files[&id].name.clone()),
            }
        }
        if errors.is_empty() {
            toast(web, format!("Сохранено файлов: {done}"));
        } else {
            toast(
                web,
                format!(
                    "Сохранено: {done}. Не удалось сохранить: {}. Укажите другую папку.",
                    errors.join(", ")
                ),
            );
        }
    }
}
