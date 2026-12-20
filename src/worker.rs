//! Один фоновый поток последовательно запускает скрытые процессы разбора.
//! Если библиотека зависнет на повреждённом файле, окно продолжит работать.
use md_converters_rust::convert::{self, Document, MAX_MARKDOWN};
use md_converters_rust::locale::{Language, Message};
use std::{
    env,
    io::{Read, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use tao::event_loop::EventLoopProxy;
use win32job::{ExtendedLimitInfo, Job};

use crate::Event;
const CHILD_INPUT: &str = "MD_CONVERTERS_INTERNAL_DOCUMENT_PATH";
const CHILD_LANGUAGE: &str = "MD_CONVERTERS_LANGUAGE";
type Reply = Result<Document, Message>;

pub fn is_worker() -> bool {
    let Some(path) = env::var_os(CHILD_INPUT) else {
        return false;
    };
    let language = Language::from_code(&env::var(CHILD_LANGUAGE).unwrap_or_default());
    let result = convert::read_document(Path::new(&path), language);
    let mut pipe = std::io::stdout().lock();
    let _ = serde_json::to_writer(&mut pipe, &result);
    let _ = pipe.flush();
    true
}

pub struct Task {
    pub id: u32,
    pub path: PathBuf,
    pub language: Language,
    pub cancel: Arc<AtomicBool>,
}

pub fn start(proxy: EventLoopProxy<Event>) -> mpsc::Sender<Task> {
    let (tx, rx) = mpsc::channel::<Task>();
    thread::spawn(move || {
        for task in rx {
            if task.cancel.load(Ordering::Relaxed) {
                continue;
            }
            if proxy.send_event(Event::Starting(task.id)).is_err() {
                break;
            }
            let result = run(&task);
            if proxy.send_event(Event::Finished(task.id, result)).is_err() {
                break;
            }
        }
    });
    tx
}

/// How long one conversion may run and how much memory it may hold before it is stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Limits {
    timeout: Duration,
    memory: usize,
}

impl Limits {
    const STANDARD: Self = Self {
        timeout: Duration::from_secs(60),
        memory: 768 * 1024 * 1024,
    };
}

fn run(task: &Task) -> Reply {
    run_using(task, supervise)
}

/// Prepares the reader for one document. `launch` starts it and waits for the reply.
fn run_using(task: &Task, launch: impl FnOnce(Command, Limits, &AtomicBool) -> Reply) -> Reply {
    let executable = env::current_exe().map_err(|_| {
        Message::new(
            "The executable could not be located. Open md-converters-rust.exe again.",
            "Не удалось найти программу. Снова откройте md-converters-rust.exe.",
        )
    })?;
    let mut command = Command::new(executable);
    command
        .env(CHILD_INPUT, &task.path)
        .env(CHILD_LANGUAGE, task.language.code())
        .env_remove("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS");
    launch(command, Limits::STANDARD, &task.cancel)
}

/// Runs the command as a hidden process, stops it when it exceeds the limits or the task is
/// cancelled, and reads the reply it prints.
fn supervise(mut command: Command, limits: Limits, cancel: &AtomicBool) -> Reply {
    let mut info = ExtendedLimitInfo::new();
    info.limit_kill_on_job_close();
    let job = Job::create_with_limit_info(&info).map_err(|_| {
        Message::new(
            "Could not prepare the document reader. Restart the app.",
            "Не удалось подготовить обработку. Перезапустите приложение.",
        )
    })?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .map_err(|_| {
            Message::new(
                "Could not start the document reader. Restart the app.",
                "Не удалось запустить обработку документа. Перезапустите приложение.",
            )
        })?;
    let handle = child.as_raw_handle() as isize;
    if job.assign_process(handle).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Message::new(
            "Windows could not isolate the document reader.",
            "Windows не удалось выделить процесс для чтения документа.",
        ));
    }
    let pipe = child.stdout.take().ok_or_else(|| {
        Message::new(
            "The document reader did not return any data.",
            "Недоступен результат обработки.",
        )
    })?;
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.take((MAX_MARKDOWN * 6 + 262_144) as u64)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|_| {
            Message::new(
                "Could not check the reader status. Try again.",
                "Не удалось проверить ход обработки. Повторите попытку.",
            )
        })? {
            if !status.success() {
                return Err(Message::new(
                    "Could not read the file. Check its format and make sure it is intact.",
                    "Документ не удалось прочитать. Проверьте формат и целостность.",
                ));
            }
            break;
        }
        let over_limit = win32job::utils::get_process_memory_info(handle)
            .is_ok_and(|c| c.working_set_size > limits.memory);
        if over_limit || started.elapsed() > limits.timeout || cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Message::new(
                "Reading stopped. Try splitting the document into smaller parts.",
                "Чтение остановлено. Попробуйте разделить документ на части.",
            ));
        }
        thread::sleep(Duration::from_millis(32));
    }
    let bytes = reader
        .join()
        .map_err(|_| Message::new("Could not retrieve the text.", "Не удалось получить текст."))?
        .map_err(|_| {
            Message::new(
                "Could not read the result. Try again.",
                "Не удалось прочитать результат. Повторите попытку.",
            )
        })?;
    serde_json::from_slice(&bytes).map_err(|_| {
        Message::new(
            "The document reader did not respond.",
            "Нет ответа от обработчика документа.",
        )
    })?
}
