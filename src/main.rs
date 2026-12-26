mod app;
mod auth;
mod player;
mod tray;
mod youtube;

use app::YouTubeApp;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    AppContext as _, AssetSource, Bounds, Entity, Global, Result, SharedString, Size, TaskExt as _,
    WindowBounds, WindowOptions, px,
};

struct HeldApp(Option<Entity<YouTubeApp>>);
impl Global for HeldApp {}
use std::borrow::Cow;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};

static LOG_BUFFER: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();

fn log_buffer() -> &'static Mutex<VecDeque<String>> {
    LOG_BUFFER.get_or_init(|| Mutex::new(VecDeque::with_capacity(3000)))
}

struct TeeLogWriter {
    line_buf: Vec<u8>,
}

impl Write for TeeLogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        self.line_buf.extend_from_slice(buf);
        while let Some(pos) = self.line_buf.iter().position(|&b| b == b'\n') {
            let line = String::from_utf8_lossy(&self.line_buf[..pos]).into_owned();
            self.line_buf.drain(..=pos);
            if let Ok(mut guard) = log_buffer().lock() {
                if guard.len() >= 3000 {
                    guard.pop_front();
                }
                guard.push_back(line);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.line_buf.is_empty() {
            let line = String::from_utf8_lossy(&self.line_buf).into_owned();
            self.line_buf.clear();
            if let Ok(mut guard) = log_buffer().lock() {
                if guard.len() >= 3000 {
                    guard.pop_front();
                }
                guard.push_back(line);
            }
        }
        std::io::stderr().flush()
    }
}

struct TeeLogMakeWriter;

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for TeeLogMakeWriter {
    type Writer = TeeLogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        TeeLogWriter {
            line_buf: Vec::new(),
        }
    }
}

pub fn captured_logs() -> String {
    log_buffer()
        .lock()
        .map(|g| g.iter().cloned().collect::<Vec<_>>().join("\n"))
        .unwrap_or_default()
}

fn load_window_icon() -> Option<Arc<image::RgbaImage>> {
    let bytes = include_bytes!("../assets/rustytube-128.png");
    image::load_from_memory(bytes)
        .ok()
        .map(|img| Arc::new(img.into_rgba8()))
}

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "rustytube-logo.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/rustytube-logo.svg"
            ))));
        }
        if path == "subscriptions-outline.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/subscriptions-outline.svg"
            ))));
        }
        if path == "subscriptions-filled.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/subscriptions-filled.svg"
            ))));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::AllAssets.list(path)
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer(TeeLogMakeWriter)
        .init();

    gpui_kit::application()
        .with_assets(AppAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            let mode = if app::load_saved_theme_dark() {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            Theme::change(mode, None, cx);

            let (tray_tx, tray_rx) = std::sync::mpsc::channel();
            tray::start_tray(tray_tx);

            cx.set_global(HeldApp(None));

            let open_main_window = |cx: &mut gpui_kit::App| {
                let bounds = Bounds::centered(None, Size::new(px(1360.0), px(860.0)), cx);
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    app_id: Some("com.hotaro26.rustytube".to_string()),
                    icon: load_window_icon(),
                    ..Default::default()
                };
                gpui_kit::open_window(options, cx, |window, cx| {
                    let existing = cx.global::<HeldApp>().0.clone();
                    if let Some(entity) = existing {
                        entity.update(cx, |app, cx| {
                            app.attach_window(window, cx);
                        });
                        entity
                    } else {
                        let entity = cx.new(|cx| YouTubeApp::new(window, cx));
                        cx.set_global(HeldApp(Some(entity.clone())));
                        entity
                    }
                })
                .detach_and_log_err(cx);
            };

            open_main_window(cx);

            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(150))
                        .await;
                    while let Ok(action) = tray_rx.try_recv() {
                        match action {
                            tray::TrayAction::Show => {
                                let _ = cx.update(|cx| {
                                    if let Some(win) = cx.windows().first().cloned() {
                                        let _ = win.update(cx, |_, window, _| {
                                            window.activate_window();
                                        });
                                    } else {
                                        let bounds = Bounds::centered(
                                            None,
                                            Size::new(px(1360.0), px(860.0)),
                                            cx,
                                        );
                                        let options = WindowOptions {
                                            window_bounds: Some(WindowBounds::Windowed(bounds)),
                                            app_id: Some("com.hotaro26.rustytube".to_string()),
                                            icon: load_window_icon(),
                                            ..Default::default()
                                        };
                                        gpui_kit::open_window(options, cx, |window, cx| {
                                            let existing = cx.global::<HeldApp>().0.clone();
                                            if let Some(entity) = existing {
                                                entity.update(cx, |app, cx| {
                                                    app.attach_window(window, cx);
                                                });
                                                entity
                                            } else {
                                                let entity =
                                                    cx.new(|cx| YouTubeApp::new(window, cx));
                                                cx.set_global(HeldApp(Some(entity.clone())));
                                                entity
                                            }
                                        })
                                        .detach_and_log_err(cx);
                                    }
                                });
                            }
                            tray::TrayAction::Quit => {
                                let _ = cx.update(|cx| {
                                    app::set_force_quit_requested(true);
                                    if let Some(entity) = cx.global::<HeldApp>().0.clone() {
                                        entity.update(cx, |app, _| {
                                            app.shutdown_for_quit();
                                        });
                                    }
                                    cx.quit();
                                });
                                return;
                            }
                        }
                    }
                }
            })
            .detach();
        });
}
