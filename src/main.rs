mod app;
mod auth;
mod player;
mod tray;
mod youtube;

use app::YouTubeApp;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    AppContext as _, AssetSource, Bounds, Entity, Global, Result, SharedString, Size,
    WindowBounds, WindowOptions, px,
};

struct HeldApp(Option<Entity<YouTubeApp>>);
impl Global for HeldApp {}
use std::borrow::Cow;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

static LOG_BUFFER: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();
static LOG_SEQ: AtomicU64 = AtomicU64::new(0);

fn log_buffer() -> &'static Mutex<VecDeque<String>> {
    LOG_BUFFER.get_or_init(|| Mutex::new(VecDeque::with_capacity(3000)))
}

fn push_log_line(line: String) {
    if let Ok(mut guard) = log_buffer().lock() {
        if guard.len() >= 3000 {
            guard.pop_front();
        }
        guard.push_back(line);
    }
    LOG_SEQ.fetch_add(1, Ordering::Relaxed);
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
            push_log_line(line);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.line_buf.is_empty() {
            let line = String::from_utf8_lossy(&self.line_buf).into_owned();
            self.line_buf.clear();
            push_log_line(line);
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

/// Returns a snapshot of every captured log line currently in the ring buffer.
pub fn captured_log_lines() -> Vec<String> {
    log_buffer()
        .lock()
        .map(|g| g.iter().cloned().collect())
        .unwrap_or_default()
}

pub fn captured_logs() -> String {
    captured_log_lines().join("\n")
}

/// Monotonic sequence counter incremented whenever captured logs change.
pub fn log_sequence() -> u64 {
    LOG_SEQ.load(Ordering::Relaxed)
}

/// Clears the captured log ring buffer and notifies listeners via `log_sequence()`.
pub fn clear_captured_logs() {
    if let Ok(mut guard) = log_buffer().lock() {
        guard.clear();
    }
    LOG_SEQ.fetch_add(1, Ordering::Relaxed);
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
        let embedded: Option<&'static [u8]> = match path {
            "rustytube-logo.svg" => Some(include_bytes!("../assets/rustytube-logo.svg")),
            "home-outline.svg" => Some(include_bytes!("../assets/home-outline.svg")),
            "home-filled.svg" => Some(include_bytes!("../assets/home-filled.svg")),
            "subscriptions-outline.svg" => Some(include_bytes!("../assets/subscriptions-outline.svg")),
            "subscriptions-filled.svg" => Some(include_bytes!("../assets/subscriptions-filled.svg")),
            "playlists-outline.svg" => Some(include_bytes!("../assets/playlists-outline.svg")),
            "playlists-filled.svg" => Some(include_bytes!("../assets/playlists-filled.svg")),
            "downloads-outline.svg" => Some(include_bytes!("../assets/downloads-outline.svg")),
            "downloads-filled.svg" => Some(include_bytes!("../assets/downloads-filled.svg")),
            "history-outline.svg" => Some(include_bytes!("../assets/history-outline.svg")),
            "history-filled.svg" => Some(include_bytes!("../assets/history-filled.svg")),
            "settings-outline.svg" => Some(include_bytes!("../assets/settings-outline.svg")),
            "settings-filled.svg" => Some(include_bytes!("../assets/settings-filled.svg")),
            "thumbs-up-filled.svg" => Some(include_bytes!("../assets/thumbs-up-filled.svg")),
            "thumbs-down-filled.svg" => Some(include_bytes!("../assets/thumbs-down-filled.svg")),
            _ => None,
        };
        if let Some(bytes) = embedded {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::AllAssets.list(path)
    }
}

pub fn open_or_activate_main_window_then(
    cx: &mut gpui_kit::App,
    on_ready: impl FnOnce(&mut gpui_kit::App) + 'static,
) {
    let main_handle = cx
        .global::<HeldApp>()
        .0
        .as_ref()
        .and_then(|e| e.read(cx).main_window_handle);
    if let Some(win) = main_handle {
        if win
            .update(cx, |_, window, _| {
                window.activate_window();
            })
            .is_ok()
        {
            on_ready(cx);
            return;
        }
    }
    let bounds = Bounds::centered(None, Size::new(px(1360.0), px(860.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        app_id: Some("com.hotaro26.rustytube".to_string()),
        icon: load_window_icon(),
        ..Default::default()
    };
    let open_task = gpui_kit::open_window(options, cx, |window, cx| {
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
    });
    cx.spawn(async move |cx| {
        if open_task.await.is_ok() {
            let _ = cx.update(|cx| {
                on_ready(cx);
            });
        }
    })
    .detach();
}

pub fn open_or_activate_main_window(cx: &mut gpui_kit::App) {
    open_or_activate_main_window_then(cx, |_| {});
}

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().any(|a| a == "--login-webview") {
        let fresh = std::env::args().any(|a| a == "--fresh");
        std::process::exit(auth::run_macos_login_webview(fresh));
    }

    if tray::try_activate_existing_instance() {
        return;
    }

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

            open_or_activate_main_window(cx);

            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(150))
                        .await;
                    while let Ok(action) = tray_rx.try_recv() {
                        match action {
                            tray::TrayAction::Show => {
                                let _ = cx.update(|cx| {
                                    open_or_activate_main_window(cx);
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
                            media_action => {
                                let _ = cx.update(|cx| {
                                    if let Some(entity) = cx.global::<HeldApp>().0.clone() {
                                        let main_win = entity
                                            .read(cx)
                                            .main_window_handle
                                            .or_else(|| cx.windows().first().cloned());
                                        if let Some(win) = main_win {
                                            let _ = win.update(cx, |_, window, cx| {
                                                entity.update(cx, |app, cx| {
                                                    app.handle_tray_media_action(
                                                        media_action,
                                                        Some(window),
                                                        cx,
                                                    );
                                                });
                                            });
                                        } else {
                                            entity.update(cx, |app, cx| {
                                                app.handle_tray_media_action(
                                                    media_action,
                                                    None,
                                                    cx,
                                                );
                                            });
                                        }
                                    }
                                });
                            }
                        }
                    }
                }
            })
            .detach();
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_log_buffer_records_and_clears_with_sequence() {
        clear_captured_logs();
        let before = log_sequence();
        push_log_line("2026-12-27T12:00:00Z INFO test-log-entry".to_string());
        assert!(log_sequence() > before);
        assert!(captured_logs().contains("test-log-entry"));
        assert!(captured_log_lines().iter().any(|l| l.contains("test-log-entry")));

        let mid = log_sequence();
        clear_captured_logs();
        assert!(log_sequence() > mid);
        assert!(captured_log_lines().is_empty());
    }
}
