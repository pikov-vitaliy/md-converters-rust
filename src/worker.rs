//! Один фоновый поток последовательно запускает скрытые процессы разбора.
//! Если библиотека зависнет на повреждённом файле, окно продолжит работать.
use listok::convert::{self, Document, MAX_MARKDOWN};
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
const CHILD_INPUT: &str = "LISTOK_INTERNAL_DOCUMENT_PATH";
type Reply = Result<Document, String>;

pub fn is_worker() -> bool {
    let Some(path) = env::var_os(CHILD_INPUT) else {
        return false;
    };
    let result = convert::read_document(Path::new(&path));
    let mut pipe = std::io::stdout().lock();
    let _ = serde_json::to_writer(&mut pipe, &result);
    let _ = pipe.flush();
    true
}

pub struct Task {
    pub id: u32,
    pub path: PathBuf,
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

fn run(task: &Task) -> Reply {
    let mut info = ExtendedLimitInfo::new();
    info.limit_kill_on_job_close();
    let job = Job::create_with_limit_info(&info)
        .map_err(|_| "Не удалось подготовить обработку. Перезапустите Листок.")?;
    let executable =
        env::current_exe().map_err(|_| "Не удалось найти программу. Снова откройте Листок.exe.")?;
    let mut child = Command::new(executable)
        .env(CHILD_INPUT, &task.path)
        .env_remove("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .map_err(|_| "Не удалось запустить обработку документа. Перезапустите Листок.")?;
    let handle = child.as_raw_handle() as isize;
    if job.assign_process(handle).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Windows не удалось выделить процесс для чтения документа.".into());
    }
    let pipe = child
        .stdout
        .take()
        .ok_or("Недоступен результат обработки.")?;
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.take((MAX_MARKDOWN * 6 + 262_144) as u64)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let started = Instant::now();
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|_| "Не удалось проверить ход обработки. Повторите попытку.")?
        {
            if !status.success() {
                return Err(
                    "Документ не удалось прочитать. Проверьте формат и целостность.".into(),
                );
            }
            break;
        }
        let over_limit = win32job::utils::get_process_memory_info(handle)
            .is_ok_and(|c| c.working_set_size > 768 * 1024 * 1024);
        if over_limit
            || started.elapsed() > Duration::from_secs(60)
            || task.cancel.load(Ordering::Relaxed)
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Чтение остановлено. Попробуйте разделить документ на части.".into());
        }
        thread::sleep(Duration::from_millis(32));
    }
    let bytes = reader
        .join()
        .map_err(|_| "Не удалось получить текст.")?
        .map_err(|_| "Не удалось прочитать результат. Повторите попытку.")?;
    serde_json::from_slice(&bytes).map_err(|_| "Нет ответа от обработчика документа.".to_owned())?
}
