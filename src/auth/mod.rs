use anyhow::{Context as _, Result, bail};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const LOGIN_WEBVIEW_PY: &str = r#"
import gi
gi.require_version('Gtk', '3.0')
gi.require_version('WebKit2', '4.1')
from gi.repository import Gtk, WebKit2, GLib

AUTH_COOKIE_NAMES = {'SAPISID', '__Secure-3PAPISID', 'SID', '__Secure-3PSID'}

class YouTubeLoginWindow:
    def __init__(self):
        self.extracted = None
        self.win = Gtk.Window(title='Sign in to YouTube')
        self.win.set_default_size(520, 720)
        self.win.connect('destroy', Gtk.main_quit)

        header = Gtk.HeaderBar(title='Sign in to YouTube')
        header.set_show_close_button(True)
        btn = Gtk.Button(label='Use Current Session')
        btn.connect('clicked', lambda *_: self.try_extract(force=True))
        header.pack_end(btn)
        self.win.set_titlebar(header)

        ctx = WebKit2.WebContext.get_default()
        self.cookie_mgr = ctx.get_cookie_manager()

        settings = WebKit2.Settings()
        settings.set_user_agent(
            'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 '
            '(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36'
        )
        self.webview = WebKit2.WebView.new_with_context(ctx)
        self.webview.set_settings(settings)
        self.webview.connect('load-changed', self.on_load_changed)

        self.win.add(self.webview)
        self.webview.load_uri(
            'https://accounts.google.com/ServiceLogin?service=youtube&continue=https://www.youtube.com/'
        )
        self.win.show_all()

    def on_load_changed(self, webview, event):
        if event != WebKit2.LoadEvent.FINISHED:
            return
        uri = webview.get_uri() or ''
        if 'youtube.com' in uri and 'accounts.google.com' not in uri:
            GLib.timeout_add(600, lambda: (self.try_extract(force=False), False)[1])

    def try_extract(self, force=False):
        self.cookie_mgr.get_cookies('https://www.youtube.com', None, self.on_cookies, force)

    def on_cookies(self, mgr, res, force):
        try:
            cookies = mgr.get_cookies_finish(res)
        except Exception:
            return
        names = {c.get_name() for c in cookies}
        if not force and not (names & AUTH_COOKIE_NAMES):
            return
        if not cookies:
            return
        pairs = [f'{c.get_name()}={c.get_value()}' for c in cookies]
        self.extracted = '; '.join(pairs)
        self.webview.run_javascript(
            "(function(){var img=document.querySelector('#avatar-btn img, yt-img-shadow#avatar img'); return img ? img.src : '';})()",
            None,
            self.on_avatar_js,
            None,
        )

    def on_avatar_js(self, webview, res, _user_data):
        avatar_url = ''
        try:
            js_res = webview.run_javascript_finish(res)
            val = js_res.get_js_value()
            if val and val.is_string():
                avatar_url = val.to_string() or ''
        except Exception:
            pass
        if avatar_url:
            print('AVATAR:' + avatar_url, flush=True)
        print('COOKIES:' + self.extracted, flush=True)
        self.win.destroy()

app = YouTubeLoginWindow()
Gtk.main()
"#;

pub fn cookie_file_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("youtube-gpui").join("cookies.txt")
}

pub fn load_saved_cookie() -> Option<String> {
    let path = cookie_file_path();
    let content = fs::read_to_string(path).ok()?;
    let trimmed = content.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn save_cookie(cookie: &str) -> Result<()> {
    let path = cookie_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).context("Failed to create config directory")?;
    }
    fs::write(&path, cookie.trim()).context("Failed to save cookies")?;
    Ok(())
}

pub fn avatar_file_path() -> PathBuf {
    cookie_file_path()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("avatar.txt")
}

pub fn load_saved_avatar() -> Option<String> {
    let content = fs::read_to_string(avatar_file_path()).ok()?;
    let trimmed = content.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn save_avatar(url: &str) -> Result<()> {
    let path = avatar_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).context("Failed to create config directory")?;
    }
    fs::write(&path, url.trim()).context("Failed to save avatar URL")?;
    Ok(())
}

pub fn clear_cookie() -> Result<()> {
    let path = cookie_file_path();
    if path.exists() {
        fs::remove_file(&path).context("Failed to remove saved cookies")?;
    }
    let av_path = avatar_file_path();
    if av_path.exists() {
        let _ = fs::remove_file(&av_path);
    }
    Ok(())
}

pub fn launch_webview_login_blocking() -> Result<(String, Option<String>)> {
    let output = Command::new("python3")
        .arg("-c")
        .arg(LOGIN_WEBVIEW_PY)
        .output()
        .context("Failed to launch WebKit2 login window (requires python3 + PyGObject WebKit2)")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut avatar_url = None;
    let mut cookie_str = None;
    for line in stdout.lines() {
        if let Some(av) = line.strip_prefix("AVATAR:") {
            let trimmed = av.trim();
            if !trimmed.is_empty() {
                let _ = save_avatar(trimmed);
                avatar_url = Some(trimmed.to_string());
            }
        } else if let Some(cookies) = line.strip_prefix("COOKIES:") {
            let trimmed = cookies.trim();
            if !trimmed.is_empty() {
                save_cookie(trimmed)?;
                cookie_str = Some(trimmed.to_string());
            }
        }
    }

    if let Some(c) = cookie_str {
        return Ok((c, avatar_url));
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("Login window failed: {}", stderr.trim());
    }

    bail!("Login cancelled or no YouTube session cookies captured")
}
