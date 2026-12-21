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

/// The longest reply that is read: the largest Markdown with every byte written as a
/// six-character escape, and room for notices.
const MAX_REPLY: usize = MAX_MARKDOWN * 6 + 262_144;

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
        pipe.take(MAX_REPLY as u64)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use std::fs;

    const STOPPED_EN: &str = "Reading stopped. Try splitting the document into smaller parts.";
    const STOPPED_RU: &str = "Чтение остановлено. Попробуйте разделить документ на части.";
    /// What the reader prints for a document it has read.
    const REPLY: &str =
        r#"{"Ok":{"markdown":"Привет\n","notices":[{"en":"Note","ru":"Заметка"}]}}"#;
    const NOT_STOPPED: Limits = Limits {
        timeout: Duration::from_secs(60),
        memory: usize::MAX,
    };

    /// A folder with `reply.json`, which the stand-in readers print.
    fn folder(test: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!(
            "md-worker-{test}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("reply.json"), REPLY).unwrap();
        dir
    }

    fn remove(dir: PathBuf) {
        fs::remove_file(dir.join("reply.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    /// A stand-in reader: one line for `cmd.exe`, run in `dir`.
    fn shell(dir: &Path, line: &str) -> Command {
        let mut command = Command::new("cmd.exe");
        command
            .current_dir(dir)
            .raw_arg(format!("/d /c \"{line}\""));
        command
    }

    /// A stand-in reader that prints nothing useful for about half a minute.
    fn stalled() -> Command {
        let mut command = Command::new("ping.exe");
        command.args(["-n", "30", "127.0.0.1"]);
        command
    }

    fn idle() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn standard_limits_match_the_guide() {
        assert_eq!(Limits::STANDARD.timeout, Duration::from_secs(60));
        assert_eq!(Limits::STANDARD.memory, 805_306_368);
        assert!(include_str!("../docs/guide.md").contains(
            "stops slow or memory-intensive jobs after about a minute or when it observes a working set over 768 MiB"
        ));
        assert!(include_str!("../docs/guide.ru.md").contains(
            "останавливает его примерно через минуту или при обнаружении рабочего набора памяти свыше 768 МиБ"
        ));
    }

    #[test]
    fn run_passes_the_standard_limits() {
        let path = PathBuf::from(r"C:\Документы\План занятия.docx");
        let task = Task {
            id: 7,
            path: path.clone(),
            language: Language::Ru,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let mut seen = None;
        let reply = run_using(&task, |command, limits, cancel| {
            cancel.store(true, Ordering::Relaxed);
            seen = Some((command, limits));
            Err(Message::new("Probe", "Проба"))
        });
        // The reply of the launcher comes back as is, and the launcher holds the flag of this task.
        assert_eq!(reply.unwrap_err(), Message::new("Probe", "Проба"));
        assert!(task.cancel.load(Ordering::Relaxed));
        let (command, limits) = seen.unwrap();
        assert_eq!(limits.timeout, Duration::from_secs(60));
        assert_eq!(limits.memory, 805_306_368);
        assert_eq!(command.get_program(), env::current_exe().unwrap());
        assert_eq!(command.get_args().count(), 0);
        let settings: Vec<_> = command.get_envs().collect();
        assert_eq!(settings.len(), 3);
        assert!(settings.contains(&(
            OsStr::new("MD_CONVERTERS_INTERNAL_DOCUMENT_PATH"),
            Some(path.as_os_str())
        )));
        assert!(settings.contains(&(OsStr::new("MD_CONVERTERS_LANGUAGE"), Some(OsStr::new("ru")))));
        assert!(settings.contains(&(OsStr::new("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"), None)));
    }

    #[test]
    fn reply_of_a_finished_reader_is_passed_on() {
        let dir = folder("reply");
        let doc = supervise(shell(&dir, "type reply.json"), Limits::STANDARD, &idle()).unwrap();
        assert_eq!(doc.markdown, "Привет\n");
        assert_eq!(doc.notices, [Message::new("Note", "Заметка")]);

        // The reader's own refusal is passed on too.
        fs::write(
            dir.join("reply.json"),
            r#"{"Err":{"topic":"limits","en":"Too large.","ru":"Слишком большой."}}"#,
        )
        .unwrap();
        let error =
            supervise(shell(&dir, "type reply.json"), Limits::STANDARD, &idle()).unwrap_err();
        assert_eq!(
            error,
            Message::new("Too large.", "Слишком большой.")
                .help(md_converters_rust::locale::Topic::Limits)
        );

        // Output that is not a reply is an error of its own.
        fs::write(dir.join("reply.json"), "not a reply").unwrap();
        let error =
            supervise(shell(&dir, "type reply.json"), Limits::STANDARD, &idle()).unwrap_err();
        assert_eq!(error.en, "The document reader did not respond.");
        assert_eq!(error.ru, "Нет ответа от обработчика документа.");
        remove(dir);
    }

    #[test]
    fn reader_that_ends_with_an_error_code_is_not_trusted() {
        // The reader prints a complete reply and then ends with code 3, as a crash would.
        let dir = folder("code");
        let error = supervise(
            shell(&dir, "type reply.json & exit 3"),
            Limits::STANDARD,
            &idle(),
        )
        .unwrap_err();
        assert_eq!(
            error.en,
            "Could not read the file. Check its format and make sure it is intact."
        );
        assert_eq!(
            error.ru,
            "Документ не удалось прочитать. Проверьте формат и целостность."
        );
        // The same reader that ends with code 0 is believed.
        let doc = supervise(
            shell(&dir, "type reply.json & exit 0"),
            Limits::STANDARD,
            &idle(),
        )
        .unwrap();
        assert_eq!(doc.markdown, "Привет\n");
        remove(dir);
    }

    #[test]
    fn slow_reader_is_stopped_at_the_time_limit() {
        let limits = Limits {
            timeout: Duration::from_millis(300),
            memory: usize::MAX,
        };
        let started = Instant::now();
        let error = supervise(stalled(), limits, &idle()).unwrap_err();
        let elapsed = started.elapsed();
        assert_eq!(error.en, STOPPED_EN);
        assert_eq!(error.ru, STOPPED_RU);
        assert!(elapsed > Duration::from_millis(300), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");

        // A reader that needs about a second is stopped by the same short limit and is left
        // alone by the standard one.
        let dir = folder("time");
        let slow = "ping -n 2 127.0.0.1 >nul & type reply.json";
        let error = supervise(shell(&dir, slow), limits, &idle()).unwrap_err();
        assert_eq!(error.ru, STOPPED_RU);
        let doc = supervise(shell(&dir, slow), Limits::STANDARD, &idle()).unwrap();
        assert_eq!(doc.markdown, "Привет\n");
        remove(dir);
    }

    #[test]
    fn reader_over_the_memory_limit_is_stopped() {
        // Any running process holds more than one byte.
        let limits = Limits {
            timeout: Duration::from_secs(60),
            memory: 1,
        };
        let started = Instant::now();
        let error = supervise(stalled(), limits, &idle()).unwrap_err();
        let elapsed = started.elapsed();
        assert_eq!(error.en, STOPPED_EN);
        assert_eq!(error.ru, STOPPED_RU);
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");

        // The same kind of reader fits into 256 MiB and is left alone.
        let dir = folder("memory");
        let limits = Limits {
            timeout: Duration::from_secs(60),
            memory: 256 * 1024 * 1024,
        };
        let slow = "ping -n 2 127.0.0.1 >nul & type reply.json";
        let doc = supervise(shell(&dir, slow), limits, &idle()).unwrap();
        assert_eq!(doc.markdown, "Привет\n");
        remove(dir);

        // The limit is in bytes: a running process holds more than 256 KiB, though far
        // fewer than 256 thousand of any larger unit.
        let limits = Limits {
            timeout: Duration::from_secs(60),
            memory: 256 * 1024,
        };
        let started = Instant::now();
        let error = supervise(stalled(), limits, &idle()).unwrap_err();
        let elapsed = started.elapsed();
        assert_eq!(error.ru, STOPPED_RU);
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    }

    #[test]
    fn reply_is_read_up_to_its_limit_and_no_further() {
        assert_eq!(MAX_REPLY, 38_010_880);
        let dir = folder("size");
        let reply = |bytes: usize| {
            let (open, close) = (r#"{"Ok":{"markdown":""#, r#"","notices":[]}}"#);
            let text = "a".repeat(bytes - open.len() - close.len());
            fs::write(dir.join("reply.json"), format!("{open}{text}{close}")).unwrap();
            text.len()
        };
        // A reply of exactly the limit is read whole.
        let length = reply(38_010_880);
        let doc = supervise(shell(&dir, "type reply.json"), NOT_STOPPED, &idle()).unwrap();
        assert_eq!(doc.markdown.len(), length);
        // One byte more is not read: the reply ends before its closing brace.
        reply(38_010_881);
        // The stand-in reader may also end with an error code when its output is cut off.
        let error = supervise(shell(&dir, "type reply.json"), NOT_STOPPED, &idle()).unwrap_err();
        assert!(
            [
                "The document reader did not respond.",
                "Could not read the file. Check its format and make sure it is intact."
            ]
            .contains(&error.en.as_str()),
            "{error:?}"
        );
        remove(dir);
    }

    #[test]
    fn cancelled_reader_is_stopped() {
        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        let error = thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(300));
                cancel.store(true, Ordering::Relaxed);
            });
            supervise(stalled(), NOT_STOPPED, &cancel).unwrap_err()
        });
        let elapsed = started.elapsed();
        assert_eq!(error.en, STOPPED_EN);
        assert_eq!(error.ru, STOPPED_RU);
        assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    }
}
