#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

mod app;
mod worker;

use app::{App, Preferences, Request};
use md_converters_rust::{convert::Document, locale::Message};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tao::{
    dpi::LogicalSize,
    event::{Event as WindowEventLoop, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows},
    window::{Icon, WindowBuilder},
};
use wry::{DragDropEvent, NewWindowResponse, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

const WEBVIEW_DOWNLOAD: &str = "https://developer.microsoft.com/microsoft-edge/webview2/#download";

fn open_explorer(target: &std::ffi::OsStr) -> std::io::Result<()> {
    let root = std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?;
    std::process::Command::new(PathBuf::from(root).join("explorer.exe"))
        .arg(target)
        .spawn()
        .map(|_| ())
}

/// Окно открывает только свою встроенную страницу и только один раз. Повторная загрузка
/// («Обновить» в стандартном меню) показала бы пустую очередь, хотя документы и правки
/// остаются в программе.
fn first_load_only(opened: &AtomicBool, url: &str) -> bool {
    matches!(
        url,
        "mdconverters://localhost/index.html"
            | "http://mdconverters.localhost/index.html"
            | "https://mdconverters.localhost/index.html"
    ) && !opened.swap(true, Ordering::Relaxed)
}

/// The rule for navigation in the window, together with its memory of the first load.
fn navigation_rule() -> impl Fn(String) -> bool {
    let opened = AtomicBool::new(false);
    move |url| first_load_only(&opened, &url)
}

enum Event {
    Command(Request),
    Drop(Vec<PathBuf>),
    Hover(bool),
    StartupTimeout,
    Starting(u32),
    Finished(u32, Result<Document, Message>),
}

fn main() {
    if worker::is_worker() {
        return;
    }
    let data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Listok");
    let settings = Preferences::read(&data);
    let language = settings.language;
    // Если WebView2 отсутствует, встроенную справку прочитать невозможно.
    // Системный диалог работает и до создания окна.
    if wry::webview_version().is_err() {
        let reply = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(language.pick("MD Converters Desktop · Microsoft Edge WebView2 required","MD Converters Desktop · Нужен Microsoft Edge WebView2"))
            .set_description(language.pick("Windows could not find WebView2, which displays this app.\n\nInstall the Evergreen WebView2 Runtime from Microsoft, then open the app again. Rust is not required.\n\nOpen the Microsoft download page?","Windows не нашла компонент WebView2, который показывает окно MD Converters Desktop.\n\nУстановите WebView2 Runtime (Evergreen) с сайта Microsoft и снова откройте MD Converters Desktop. Устанавливать Rust не нужно.\n\nОткрыть страницу загрузки Microsoft?"))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if reply == rfd::MessageDialogResult::Yes
            && open_explorer(WEBVIEW_DOWNLOAD.as_ref()).is_err()
        {
            rfd::MessageDialog::new()
                .set_title("MD Converters Desktop")
                .set_description(format!(
                    "{}\n{WEBVIEW_DOWNLOAD}",
                    language.pick("Open this address in your browser", "Откройте в браузере")
                ))
                .show();
        }
        return;
    }
    if desktop(data, settings).is_err() {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("MD Converters Desktop")
            .set_description(language.pick("Could not open the window. Close other copies of MD Converters Desktop. Check free disk space and access to %LOCALAPPDATA%\\Listok, then try again.","Не удалось открыть окно. Закройте другие окна MD Converters Desktop, проверьте свободное место и доступ к папке %LOCALAPPDATA%\\Listok. Затем повторите запуск."))
            .show();
    }
}

fn desktop(data: PathBuf, settings: Preferences) -> Result<(), Box<dyn std::error::Error>> {
    let language = settings.language;
    let event_loop = EventLoopBuilder::<Event>::with_user_event().build();
    let icon = Icon::from_resource(1, None).ok();
    let size = event_loop
        .primary_monitor()
        .map(|m| {
            let screen = m.size().to_logical::<f64>(m.scale_factor());
            LogicalSize::new(
                (screen.width - 70.0).clamp(720.0, 1090.0),
                (screen.height - 110.0).clamp(550.0, 755.0),
            )
        })
        .unwrap_or(LogicalSize::new(990.0, 650.0));
    let window = WindowBuilder::new()
        .with_title(language.pick(
            "MD Converters Desktop · Loading…",
            "MD Converters Desktop · Загрузка…",
        ))
        .with_inner_size(size)
        .with_min_inner_size(LogicalSize::new(720.0, 550.0))
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
        .with_visible(true)
        .build(&event_loop)?;

    std::fs::create_dir_all(&data)?;
    let mut profile = WebContext::new(Some(data.join("View")));
    let mut app = App::new(data, worker::start(event_loop.create_proxy()), settings);
    let ipc = event_loop.create_proxy();
    let drops = event_loop.create_proxy();
    let html = include_str!("../ui/index.html")
        .replace("<!--HELP-->", include_str!("../ui/help.html"))
        .replace("<!--HELP_RU-->", include_str!("../ui/help.ru.html"))
        .replace("/*APP_STYLE*/", include_str!("../ui/app.css"))
        .replace("<!--LOGO-->", include_str!("../assets/mark.svg"))
        .replace("<!--ART-->", include_str!("../assets/documents.svg"));
    // Разрешены только встроенные ресурсы. Путь из запроса не попадает на диск.
    let page = html.into_bytes();
    let web = WebViewBuilder::new_with_web_context(&mut profile)
        .with_custom_protocol("mdconverters".into(), move |_, req| {
            if req.uri().path() == "/app.js" {
                return wry::http::Response::builder()
                    .header("Content-Type", "text/javascript; charset=utf-8")
                    .header("Cache-Control", "no-store")
                    .body(std::borrow::Cow::Borrowed(
                        concat!(
                            include_str!("../ui/batch.js"),
                            "\n",
                            include_str!("../ui/app.js")
                        )
                        .as_bytes(),
                    ))
                    .unwrap();
            }
            if req.uri().path() == "/icon-source.png" {
                return wry::http::Response::builder()
                    .header("Content-Type", "image/png")
                    .body(std::borrow::Cow::Borrowed(
                        &include_bytes!("../assets/icon-source.png")[..],
                    ))
                    .unwrap();
            }
            if req.uri().path() != "/index.html" {
                return wry::http::Response::builder()
                    .status(404)
                    .body(std::borrow::Cow::Owned(Vec::new()))
                    .unwrap();
            }
            wry::http::Response::builder()
                .header("Content-Type", "text/html; charset=utf-8")
                .header("Cache-Control", "no-store")
                .body(std::borrow::Cow::Owned(page.clone()))
                .unwrap()
        })
        .with_navigation_handler(navigation_rule())
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_browser_accelerator_keys(false)
        .with_additional_browser_args("--disable-gpu")
        .with_visible(true)
        .with_background_color((244, 246, 252, 255))
        .with_devtools(false)
        .with_ipc_handler(move |message| {
            if let Ok(request) = serde_json::from_str::<Request>(message.body()) {
                let _ = ipc.send_event(Event::Command(request));
            }
        })
        .with_drag_drop_handler(move |event| {
            let message = match event {
                DragDropEvent::Enter { .. } => Event::Hover(true),
                DragDropEvent::Leave => Event::Hover(false),
                DragDropEvent::Drop { paths, .. } => Event::Drop(paths),
                _ => return true,
            };
            let _ = drops.send_event(message);
            true
        })
        .with_url("mdconverters://localhost/index.html")
        .build(&window)?;
    web.set_visible(true)?;
    let watchdog = event_loop.create_proxy();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(10));
        let _ = watchdog.send_event(Event::StartupTimeout);
    });
    let mut loaded = false;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            WindowEventLoop::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if app.can_close(&window) {
                    *flow = ControlFlow::Exit;
                }
            }
            WindowEventLoop::UserEvent(Event::StartupTimeout) if !loaded => {
                rfd::MessageDialog::new()
                    .set_title("MD Converters Desktop")
                    .set_description(language.pick("The window did not load within 10 seconds. Try opening the app again. If the window stays blank, update Microsoft Edge WebView2 Runtime from Microsoft.","Окно не загрузилось за 10 секунд. Повторите запуск. Если окно снова пустое, обновите Microsoft Edge WebView2 Runtime на сайте Microsoft."))
                    .set_parent(&window)
                    .show();
                *flow = ControlFlow::Exit;
            }
            WindowEventLoop::UserEvent(action) => {
                if matches!(action, Event::Command(Request::Painted)) {
                    loaded = true;
                }
                app.handle(action, &window, &web);
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_page_is_loaded_only_once() {
        let opened = AtomicBool::new(false);
        // Чужой адрес отклоняется и первую загрузку не расходует.
        assert!(!first_load_only(&opened, "https://example.org/"));
        assert!(!first_load_only(
            &opened,
            "http://mdconverters.localhost/app.js"
        ));
        assert!(first_load_only(
            &opened,
            "http://mdconverters.localhost/index.html"
        ));
        // Повторная загрузка той же страницы – это «Обновить» из стандартного меню.
        assert!(!first_load_only(
            &opened,
            "http://mdconverters.localhost/index.html"
        ));
        assert!(!first_load_only(
            &opened,
            "mdconverters://localhost/index.html"
        ));
        assert!(!first_load_only(
            &opened,
            "https://mdconverters.localhost/index.html"
        ));
        assert!(!first_load_only(&opened, "https://example.org/"));

        for address in [
            "mdconverters://localhost/index.html",
            "http://mdconverters.localhost/index.html",
            "https://mdconverters.localhost/index.html",
        ] {
            let opened = AtomicBool::new(false);
            assert!(first_load_only(&opened, address), "{address}");
            assert!(!first_load_only(&opened, address), "{address}");
        }
    }

    #[test]
    fn window_navigation_rule_remembers_the_first_load() {
        let page = || "http://mdconverters.localhost/index.html".to_owned();
        let allow = navigation_rule();
        // An address with a query or a fragment is not the page of the window.
        assert!(!allow(format!("{}?again=1", page())));
        assert!(!allow(format!("{}#top", page())));
        assert!(!allow("https://example.org/".to_owned()));
        assert!(allow(page()));
        // The rule the window holds refuses every later load of the page.
        assert!(!allow(page()));
        assert!(!allow(page()));
        assert!(!allow("mdconverters://localhost/index.html".to_owned()));
        // Another window would start with its own memory.
        assert!(navigation_rule()(page()));
    }
}
