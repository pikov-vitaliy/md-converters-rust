#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

mod app;
mod worker;

use app::{App, Request};
use listok::convert::Document;
use std::path::PathBuf;
use tao::{
    dpi::LogicalSize,
    event::{Event as WindowEventLoop, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows},
    window::{Icon, WindowBuilder},
};
use wry::{DragDropEvent, NewWindowResponse, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

enum Event {
    Command(Request),
    Drop(Vec<PathBuf>),
    Hover(bool),
    StartupTimeout,
    Starting(u32),
    Finished(u32, Result<Document, String>),
}

fn main() {
    if worker::is_worker() {
        return;
    }
    if let Err(e) = desktop() {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Листок")
            .set_description(format!("Не удалось открыть окно. Убедитесь, что установлен Microsoft Edge WebView2 Runtime.\n\n{e}"))
            .show();
    }
}

fn desktop() -> Result<(), Box<dyn std::error::Error>> {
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
        .with_title("Листок · Загрузка…")
        .with_inner_size(size)
        .with_min_inner_size(LogicalSize::new(720.0, 550.0))
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
        .with_visible(true)
        .build(&event_loop)?;

    let data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Listok");
    std::fs::create_dir_all(&data)?;
    let mut profile = WebContext::new(Some(data.join("View")));
    let mut app = App::new(data, worker::start(event_loop.create_proxy()));
    let ipc = event_loop.create_proxy();
    let drops = event_loop.create_proxy();
    let html = include_str!("../ui/index.html")
        .replace("/*APP_STYLE*/", include_str!("../ui/app.css"))
        .replace("<!--LOGO-->", include_str!("../assets/mark.svg"))
        .replace("<!--ART-->", include_str!("../assets/documents.svg"))
        .replace("/*APP_SCRIPT*/", include_str!("../ui/app.js"));
    // У страницы есть собственный адрес внутри приложения. Браузер и веб-сервер
    // не запускаем. Отдаём встроенный HTML только для одного пути.
    let page = html.into_bytes();
    let web = WebViewBuilder::new_with_web_context(&mut profile)
        .with_custom_protocol("listok".into(), move |_, req| {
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
        .with_navigation_handler(|url| {
            matches!(
                url.as_str(),
                "listok://localhost/index.html"
                    | "http://listok.localhost/index.html"
                    | "https://listok.localhost/index.html"
            )
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_browser_accelerator_keys(false)
        .with_additional_browser_args("--disable-gpu")
        .with_visible(true)
        .with_background_color((244, 247, 249, 255))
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
        .with_url("listok://localhost/index.html")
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
            WindowEventLoop::UserEvent(Event::StartupTimeout) if !loaded=>{
                rfd::MessageDialog::new().set_title("Листок")
                    .set_description("Окно не смогло загрузить интерфейс за 10 секунд. Закройте приложение и откройте его заново. Если это повторится, сообщите о проблеме с загрузкой WebView2.")
                    .set_parent(&window).show();
                *flow=ControlFlow::Exit;
            }
            WindowEventLoop::UserEvent(action) => {
                if matches!(action,Event::Command(Request::Painted)) { loaded=true; }
                app.handle(action, &window, &web);
            }
            _ => {}
        }
    });
}
