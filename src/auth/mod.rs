use anyhow::{Context as _, Result, bail};
use gpui_kit::RenderImage;
use image::Frame;
use smallvec::smallvec;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

#[cfg(not(target_os = "macos"))]
const LOGIN_WEBVIEW_PY: &str = r#"
import sys
import gi
gi.require_version('Gtk', '3.0')
gi.require_version('WebKit2', '4.1')
from gi.repository import Gtk, WebKit2, GLib

AUTH_COOKIE_NAMES = {'SAPISID', '__Secure-3PAPISID', 'SID', '__Secure-3PSID'}

class YouTubeLoginWindow:
    def __init__(self, fresh=False):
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

        ctx = WebKit2.WebContext.new_ephemeral() if fresh else WebKit2.WebContext.get_default()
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

app = YouTubeLoginWindow(fresh='--fresh' in sys.argv)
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

#[derive(Clone, Debug)]
pub struct SavedAccount {
    pub id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub cookie: String,
}

#[derive(Clone, Debug, Default)]
pub struct AccountsStore {
    pub active_id: Option<String>,
    pub accounts: Vec<SavedAccount>,
}

pub(crate) fn config_dir() -> PathBuf {
    cookie_file_path()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf()
}

pub fn accounts_file_path() -> PathBuf {
    config_dir().join("accounts.json")
}

pub fn avatar_cache_path(account_id: &str) -> PathBuf {
    let safe: String = account_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    config_dir().join(format!("avatar_cache_{safe}.bin"))
}

pub fn save_cached_avatar_bytes(account_id: &str, bytes: &[u8]) {
    let path = avatar_cache_path(account_id);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, bytes);
}

pub fn load_cached_avatar_image(account_id: &str) -> Option<Arc<RenderImage>> {
    let bytes = fs::read(avatar_cache_path(account_id)).ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let rgba = dyn_img.into_rgba8();
    Some(Arc::new(RenderImage::new(smallvec![Frame::new(rgba)])))
}

pub fn load_accounts_store() -> AccountsStore {
    let path = accounts_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            let active_id = val
                .get("active_id")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let mut accounts = Vec::new();
            if let Some(arr) = val.get("accounts").and_then(|v| v.as_array()) {
                for item in arr {
                    let Some(id) = item.get("id").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let Some(cookie) = item.get("cookie").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let name = item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("YouTube Account")
                        .to_string();
                    let avatar_url = item
                        .get("avatar_url")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    accounts.push(SavedAccount {
                        id: id.to_string(),
                        name,
                        avatar_url,
                        cookie: cookie.to_string(),
                    });
                }
            }
            if !accounts.is_empty() || active_id.is_none() {
                return AccountsStore { active_id, accounts };
            }
        }
    }

    // Migrate legacy single cookies.txt if accounts.json doesn't exist yet
    if let Some(cookie) = load_saved_cookie() {
        let av = load_saved_avatar();
        let acc = SavedAccount {
            id: "account-1".to_string(),
            name: "YouTube Account".to_string(),
            avatar_url: av,
            cookie,
        };
        let store = AccountsStore {
            active_id: Some(acc.id.clone()),
            accounts: vec![acc],
        };
        let _ = save_accounts_store(&store);
        return store;
    }

    AccountsStore::default()
}

pub fn save_accounts_store(store: &AccountsStore) -> Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir).context("Failed to create config directory")?;
    let json = serde_json::json!({
        "active_id": store.active_id,
        "accounts": store.accounts.iter().map(|a| serde_json::json!({
            "id": a.id,
            "name": a.name,
            "avatar_url": a.avatar_url,
            "cookie": a.cookie,
        })).collect::<Vec<_>>(),
    });
    fs::write(accounts_file_path(), serde_json::to_string_pretty(&json)?)
        .context("Failed to save accounts")?;
    Ok(())
}

pub fn upsert_account(
    name: String,
    avatar_url: Option<String>,
    cookie: String,
) -> AccountsStore {
    let mut store = load_accounts_store();
    if let Some(existing) = store
        .accounts
        .iter_mut()
        .find(|a| a.cookie == cookie || (!name.is_empty() && name != "YouTube Account" && a.name == name))
    {
        existing.name = name;
        if avatar_url.is_some() {
            existing.avatar_url = avatar_url.clone();
        }
        existing.cookie = cookie.clone();
        store.active_id = Some(existing.id.clone());
    } else {
        let next_num = store.accounts.len() + 1;
        let id = format!(
            "account-{}-{}",
            next_num,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        );
        store.accounts.push(SavedAccount {
            id: id.clone(),
            name,
            avatar_url: avatar_url.clone(),
            cookie: cookie.clone(),
        });
        store.active_id = Some(id);
    }
    let _ = save_cookie(&cookie);
    if let Some(av) = &avatar_url {
        let _ = save_avatar(av);
    }
    let _ = save_accounts_store(&store);
    store
}

pub fn update_active_account_meta(name: &str, avatar_url: Option<&str>) -> AccountsStore {
    let mut store = load_accounts_store();
    if let Some(active_id) = store.active_id.clone() {
        if let Some(acc) = store.accounts.iter_mut().find(|a| a.id == active_id) {
            if !name.is_empty() {
                acc.name = name.to_string();
            }
            if let Some(av) = avatar_url {
                acc.avatar_url = Some(av.to_string());
                let _ = save_avatar(av);
            }
        }
        let _ = save_accounts_store(&store);
    }
    store
}

pub fn switch_active_account(id: &str) -> Option<(AccountsStore, SavedAccount)> {
    let mut store = load_accounts_store();
    let acc = store.accounts.iter().find(|a| a.id == id)?.clone();
    store.active_id = Some(acc.id.clone());
    let _ = save_cookie(&acc.cookie);
    if let Some(av) = &acc.avatar_url {
        let _ = save_avatar(av);
    }
    let _ = save_accounts_store(&store);
    Some((store, acc))
}

pub fn remove_saved_account(id: &str) -> (AccountsStore, Option<SavedAccount>) {
    let mut store = load_accounts_store();
    let _ = fs::remove_file(avatar_cache_path(id));
    store.accounts.retain(|a| a.id != id);
    if store.active_id.as_deref() == Some(id) {
        if let Some(next) = store.accounts.first().cloned() {
            store.active_id = Some(next.id.clone());
            let _ = save_cookie(&next.cookie);
            if let Some(av) = &next.avatar_url {
                let _ = save_avatar(av);
            }
            let _ = save_accounts_store(&store);
            return (store, Some(next));
        } else {
            store.active_id = None;
            let _ = clear_cookie();
            let _ = save_accounts_store(&store);
            return (store, None);
        }
    }
    let _ = save_accounts_store(&store);
    let active = store
        .active_id
        .as_ref()
        .and_then(|aid| store.accounts.iter().find(|a| &a.id == aid))
        .cloned();
    (store, active)
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn rustytube_macos_login_webview(fresh: i32) -> i32;
}

/// Runs the native macOS `WKWebView` sign-in window on the current process main thread.
#[cfg(target_os = "macos")]
pub fn run_macos_login_webview(fresh: bool) -> i32 {
    unsafe { rustytube_macos_login_webview(if fresh { 1 } else { 0 }) }
}

fn parse_login_lines(stdout: &str) -> (Option<String>, Option<String>) {
    let mut avatar_url = None;
    let mut cookie_str = None;
    for line in stdout.lines() {
        if let Some(av) = line.strip_prefix("AVATAR:") {
            let trimmed = av.trim();
            if !trimmed.is_empty() {
                avatar_url = Some(trimmed.to_string());
            }
        } else if let Some(cookies) = line.strip_prefix("COOKIES:") {
            let trimmed = cookies.trim();
            if !trimmed.is_empty() {
                cookie_str = Some(trimmed.to_string());
            }
        }
    }
    (cookie_str, avatar_url)
}

fn parse_login_output(output: &std::process::Output) -> Result<(String, Option<String>)> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let (cookie_str, avatar_url) = parse_login_lines(&stdout);
    if let Some(av) = &avatar_url {
        let _ = save_avatar(av);
    }

    if let Some(c) = cookie_str {
        save_cookie(&c)?;
        return Ok((c, avatar_url));
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("Login window failed: {}", stderr.trim());
    }

    bail!("Login cancelled or no YouTube session cookies captured")
}

#[cfg(test)]
mod tests {
    use super::parse_login_lines;

    #[test]
    fn parses_avatar_and_cookies_stdout_lines() {
        let out = "AVATAR:https://yt3.ggpht.com/a/test.jpg\nCOOKIES:SID=abc; SAPISID=xyz\n";
        let (cookies, avatar) = parse_login_lines(out);
        assert_eq!(cookies.as_deref(), Some("SID=abc; SAPISID=xyz"));
        assert_eq!(avatar.as_deref(), Some("https://yt3.ggpht.com/a/test.jpg"));

        let (none_c, none_a) = parse_login_lines("AVATAR:   \nCOOKIES:\n");
        assert!(none_c.is_none());
        assert!(none_a.is_none());
    }
}

pub fn launch_webview_login_blocking(fresh: bool) -> Result<(String, Option<String>)> {
    #[cfg(target_os = "macos")]
    {
        let exe = std::env::current_exe().context("Failed to locate RustyTube executable")?;
        let mut cmd = Command::new(exe);
        cmd.arg("--login-webview");
        if fresh {
            cmd.arg("--fresh");
        }
        let output = cmd
            .output()
            .context("Failed to launch native macOS WebKit login window")?;
        return parse_login_output(&output);
    }

    #[cfg(not(target_os = "macos"))]
    {
        let mut cmd = Command::new("python3");
        cmd.arg("-c").arg(LOGIN_WEBVIEW_PY);
        if fresh {
            cmd.arg("--fresh");
        }
        let output = cmd
            .output()
            .context("Failed to launch WebKit2 login window (requires python3 + PyGObject WebKit2)")?;
        parse_login_output(&output)
    }
}
