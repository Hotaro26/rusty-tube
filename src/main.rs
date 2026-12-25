mod app;
mod auth;
mod player;
mod youtube;

use app::YouTubeApp;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    AppContext as _, AssetSource, Bounds, Result, SharedString, Size, TaskExt as _, WindowBounds,
    WindowOptions, px,
};
use std::borrow::Cow;
use std::sync::Arc;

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
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::AllAssets.list(path)
    }
}

fn main() {
    tracing_subscriber::fmt::init();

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

            let bounds = Bounds::centered(None, Size::new(px(1360.0), px(860.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("com.hotaro26.rustytube".to_string()),
                icon: load_window_icon(),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| YouTubeApp::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
