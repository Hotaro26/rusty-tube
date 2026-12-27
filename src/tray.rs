use std::sync::{OnceLock, RwLock};
#[cfg(target_os = "linux")]
use tokio::sync::Notify;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrayAction {
    Show,
    Quit,
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    SeekDelta(f64),
    SetPositionSecs(f64),
}

#[derive(Debug, Clone, Default)]
pub struct MprisState {
    pub title: String,
    pub artist: String,
    pub art_url: String,
    pub video_id: String,
    pub is_playing: bool,
    pub has_track: bool,
    pub duration_secs: f64,
    pub position_secs: f64,
}

static MPRIS_STATE: OnceLock<RwLock<MprisState>> = OnceLock::new();
#[cfg(target_os = "linux")]
static MPRIS_NOTIFY: OnceLock<Notify> = OnceLock::new();
#[cfg(target_os = "macos")]
static MACOS_MEDIA_WAKE: OnceLock<(std::sync::Mutex<bool>, std::sync::Condvar)> = OnceLock::new();
#[cfg(target_os = "windows")]
static WIN_TRAY_HWND: OnceLock<isize> = OnceLock::new();

fn mpris_state_lock() -> &'static RwLock<MprisState> {
    MPRIS_STATE.get_or_init(|| RwLock::new(MprisState::default()))
}

fn current_mpris() -> MprisState {
    mpris_state_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn mpris_notify() -> &'static Notify {
    MPRIS_NOTIFY.get_or_init(Notify::new)
}

#[cfg(target_os = "macos")]
fn macos_media_wake() -> &'static (std::sync::Mutex<bool>, std::sync::Condvar) {
    MACOS_MEDIA_WAKE.get_or_init(|| (std::sync::Mutex::new(false), std::sync::Condvar::new()))
}

fn notify_media_controls() {
    #[cfg(target_os = "linux")]
    mpris_notify().notify_one();

    #[cfg(target_os = "macos")]
    {
        let (lock, cvar) = macos_media_wake();
        if let Ok(mut pending) = lock.lock() {
            *pending = true;
            cvar.notify_one();
        }
    }

    #[cfg(target_os = "windows")]
    if let Some(&hwnd_raw) = WIN_TRAY_HWND.get() {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
        const WM_MPRIS_UPDATE: u32 = WM_APP + 2;
        unsafe {
            let _ = PostMessageW(hwnd_raw as HWND, WM_MPRIS_UPDATE, 0, 0);
        }
    }
}

pub fn update_mpris_state(state: MprisState) {
    let mut changed = false;
    if let Ok(mut guard) = mpris_state_lock().write() {
        let seek_jumped = guard.has_track
            && state.has_track
            && guard.video_id == state.video_id
            && (guard.position_secs - state.position_secs).abs() > 2.5;
        changed = guard.title != state.title
            || guard.artist != state.artist
            || guard.art_url != state.art_url
            || guard.video_id != state.video_id
            || guard.is_playing != state.is_playing
            || guard.has_track != state.has_track
            || (guard.duration_secs - state.duration_secs).abs() > 0.5
            || seek_jumped;
        *guard = state;
    }
    if changed {
        notify_media_controls();
    }
}

#[cfg(target_os = "linux")]
pub fn try_activate_existing_instance() -> bool {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return false;
    };
    rt.block_on(async {
        let Ok(conn) = zbus::Connection::session().await else {
            return false;
        };
        conn.call_method(
            Some("com.hotaro26.rustytube.Instance"),
            "/Instance",
            Some("com.hotaro26.rustytube.Instance"),
            "Show",
            &(),
        )
        .await
        .is_ok()
    })
}

#[cfg(not(target_os = "linux"))]
pub fn try_activate_existing_instance() -> bool {
    false
}

#[cfg(target_os = "linux")]
pub fn start_tray(tx: std::sync::mpsc::Sender<TrayAction>) {
    use std::collections::HashMap;
    use zbus::zvariant::{ObjectPath, OwnedValue, Value};

    struct SniService {
        tx: std::sync::mpsc::Sender<TrayAction>,
        pixmap: Vec<(i32, i32, Vec<u8>)>,
    }

    #[zbus::interface(name = "org.kde.StatusNotifierItem")]
    impl SniService {
        #[zbus(property)]
        fn category(&self) -> &str {
            "ApplicationStatus"
        }

        #[zbus(property)]
        fn id(&self) -> &str {
            "com.hotaro26.rustytube"
        }

        #[zbus(property)]
        fn title(&self) -> &str {
            "RustyTube"
        }

        #[zbus(property)]
        fn status(&self) -> &str {
            "Active"
        }

        #[zbus(property)]
        fn icon_name(&self) -> &str {
            "com.hotaro26.rustytube"
        }

        #[zbus(property)]
        fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
            self.pixmap.clone()
        }

        #[zbus(property)]
        fn item_is_menu(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn menu(&self) -> ObjectPath<'_> {
            ObjectPath::from_static_str_unchecked("/MenuBar")
        }

        fn activate(&self, _x: i32, _y: i32) {
            let _ = self.tx.send(TrayAction::Show);
        }

        fn secondary_activate(&self, _x: i32, _y: i32) {
            let _ = self.tx.send(TrayAction::Show);
        }

        fn context_menu(&self, _x: i32, _y: i32) {}
    }

    struct DbusMenuService {
        tx: std::sync::mpsc::Sender<TrayAction>,
    }

    fn menu_item_value(id: i32, label: &str) -> OwnedValue {
        let mut props: HashMap<String, OwnedValue> = HashMap::new();
        if let Ok(v) = Value::from(label).try_to_owned() {
            props.insert("label".to_string(), v);
        }
        if let Ok(v) = Value::from(true).try_to_owned() {
            props.insert("enabled".to_string(), v.clone());
            props.insert("visible".to_string(), v);
        }
        let children: Vec<OwnedValue> = Vec::new();
        Value::from((id, props, children))
            .try_to_owned()
            .unwrap_or_else(|_| Value::from(0i32).try_into().unwrap())
    }

    #[zbus::interface(name = "com.canonical.dbusmenu")]
    impl DbusMenuService {
        #[zbus(property)]
        fn version(&self) -> u32 {
            3
        }

        #[zbus(property)]
        fn status(&self) -> &str {
            "normal"
        }

        fn get_layout(
            &self,
            parent_id: i32,
            _recursion_depth: i32,
            _property_names: Vec<String>,
        ) -> (u32, (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>)) {
            if parent_id != 0 {
                return (1, (parent_id, HashMap::new(), Vec::new()));
            }
            let mut root_props: HashMap<String, OwnedValue> = HashMap::new();
            if let Ok(v) = Value::from("submenu").try_to_owned() {
                root_props.insert("children-display".to_string(), v);
            }
            let children = vec![
                menu_item_value(1, "Show RustyTube"),
                menu_item_value(2, "Quit RustyTube"),
            ];
            (1, (0, root_props, children))
        }

        fn about_to_show(&self, _id: i32) -> bool {
            false
        }

        fn event(&self, id: i32, event_id: &str, _data: OwnedValue, _timestamp: u32) {
            if event_id == "clicked" {
                match id {
                    1 => {
                        let _ = self.tx.send(TrayAction::Show);
                    }
                    2 => {
                        let _ = self.tx.send(TrayAction::Quit);
                    }
                    _ => {}
                }
            }
        }
    }

    struct MprisRoot {
        tx: std::sync::mpsc::Sender<TrayAction>,
    }

    #[zbus::interface(name = "org.mpris.MediaPlayer2")]
    impl MprisRoot {
        #[zbus(property)]
        fn can_quit(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_raise(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn has_track_list(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn identity(&self) -> &str {
            "RustyTube"
        }

        #[zbus(property)]
        fn desktop_entry(&self) -> &str {
            "com.hotaro26.rustytube"
        }

        #[zbus(property)]
        fn supported_uri_schemes(&self) -> Vec<String> {
            vec!["https".to_string()]
        }

        #[zbus(property)]
        fn supported_mime_types(&self) -> Vec<String> {
            Vec::new()
        }

        fn raise(&self) {
            let _ = self.tx.send(TrayAction::Show);
        }

        fn quit(&self) {
            let _ = self.tx.send(TrayAction::Quit);
        }
    }

    struct MprisPlayer {
        tx: std::sync::mpsc::Sender<TrayAction>,
    }

    #[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
    impl MprisPlayer {
        #[zbus(property)]
        fn playback_status(&self) -> String {
            let st = current_mpris();
            if !st.has_track {
                "Stopped".to_string()
            } else if st.is_playing {
                "Playing".to_string()
            } else {
                "Paused".to_string()
            }
        }

        #[zbus(property)]
        fn rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, OwnedValue> {
            let st = current_mpris();
            let mut map: HashMap<String, OwnedValue> = HashMap::new();
            let track_id = if st.video_id.is_empty() {
                "/org/mpris/MediaPlayer2/TrackList/NoTrack".to_string()
            } else {
                let safe: String = st
                    .video_id
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
                    .collect();
                format!("/org/mpris/MediaPlayer2/Track/{safe}")
            };
            if let Ok(path) = ObjectPath::try_from(track_id) {
                if let Ok(v) = Value::from(path).try_to_owned() {
                    map.insert("mpris:trackid".to_string(), v);
                }
            }
            if st.has_track {
                if st.duration_secs > 0.0 {
                    let len_us = (st.duration_secs * 1_000_000.0) as i64;
                    if let Ok(v) = Value::from(len_us).try_to_owned() {
                        map.insert("mpris:length".to_string(), v);
                    }
                }
                if !st.title.is_empty() {
                    if let Ok(v) = Value::from(st.title.as_str()).try_to_owned() {
                        map.insert("xesam:title".to_string(), v);
                    }
                }
                if !st.artist.is_empty() {
                    if let Ok(v) = Value::from(vec![st.artist]).try_to_owned() {
                        map.insert("xesam:artist".to_string(), v);
                    }
                }
                if !st.art_url.is_empty() {
                    if let Ok(v) = Value::from(st.art_url.as_str()).try_to_owned() {
                        map.insert("mpris:artUrl".to_string(), v);
                    }
                }
            }
            map
        }

        #[zbus(property)]
        fn volume(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn set_volume(&self, _vol: f64) {}

        #[zbus(property)]
        fn position(&self) -> i64 {
            let st = current_mpris();
            (st.position_secs.max(0.0) * 1_000_000.0) as i64
        }

        #[zbus(property)]
        fn minimum_rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn maximum_rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn can_go_next(&self) -> bool {
            current_mpris().has_track
        }

        #[zbus(property)]
        fn can_go_previous(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn can_play(&self) -> bool {
            current_mpris().has_track
        }

        #[zbus(property)]
        fn can_pause(&self) -> bool {
            current_mpris().has_track
        }

        #[zbus(property)]
        fn can_seek(&self) -> bool {
            let st = current_mpris();
            st.has_track && st.duration_secs > 0.0
        }

        #[zbus(property)]
        fn can_control(&self) -> bool {
            true
        }

        fn next(&self) {
            let _ = self.tx.send(TrayAction::Next);
        }

        fn previous(&self) {}

        fn pause(&self) {
            let _ = self.tx.send(TrayAction::Pause);
        }

        fn play_pause(&self) {
            let _ = self.tx.send(TrayAction::PlayPause);
        }

        fn stop(&self) {
            let _ = self.tx.send(TrayAction::Stop);
        }

        fn play(&self) {
            let _ = self.tx.send(TrayAction::Play);
        }

        fn seek(&self, offset_us: i64) {
            let _ = self.tx.send(TrayAction::SeekDelta(offset_us as f64 / 1_000_000.0));
        }

        fn set_position(&self, _track_id: ObjectPath<'_>, position_us: i64) {
            let _ = self
                .tx
                .send(TrayAction::SetPositionSecs(position_us as f64 / 1_000_000.0));
        }

        fn open_uri(&self, _uri: &str) {}
    }

    fn decode_argb32_pixmap() -> Vec<(i32, i32, Vec<u8>)> {
        let bytes = include_bytes!("../assets/rustytube-128.png");
        let Ok(img) = image::load_from_memory(bytes) else {
            return Vec::new();
        };
        let rgba = img.to_rgba8();
        let w = rgba.width() as i32;
        let h = rgba.height() as i32;
        let mut argb = Vec::with_capacity((w * h * 4) as usize);
        for px in rgba.pixels() {
            argb.push(px[3]);
            argb.push(px[0]);
            argb.push(px[1]);
            argb.push(px[2]);
        }
        vec![(w, h, argb)]
    }

    let _ = std::thread::Builder::new()
        .name("rustytube-tray".to_string())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                struct SingleInstanceService {
                    tx: std::sync::mpsc::Sender<TrayAction>,
                }

                #[zbus::interface(name = "com.hotaro26.rustytube.Instance")]
                impl SingleInstanceService {
                    fn show(&self) {
                        let _ = self.tx.send(TrayAction::Show);
                    }
                }

                let _instance_conn = match zbus::connection::Builder::session()
                    .and_then(|b| b.name("com.hotaro26.rustytube.Instance"))
                    .and_then(|b| b.serve_at("/Instance", SingleInstanceService { tx: tx.clone() }))
                {
                    Ok(b) => b.build().await.ok(),
                    Err(_) => None,
                };

                let bus_name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
                let sni = SniService {
                    tx: tx.clone(),
                    pixmap: decode_argb32_pixmap(),
                };
                let menu = DbusMenuService { tx: tx.clone() };
                let sni_conn = zbus::connection::Builder::session()
                    .and_then(|b| b.name(bus_name.as_str()))
                    .and_then(|b| b.serve_at("/StatusNotifierItem", sni))
                    .and_then(|b| b.serve_at("/MenuBar", menu));
                let _sni_handle = match sni_conn {
                    Ok(b) => match b.build().await {
                        Ok(conn) => {
                            let _ = conn
                                .call_method(
                                    Some("org.kde.StatusNotifierWatcher"),
                                    "/StatusNotifierWatcher",
                                    Some("org.kde.StatusNotifierWatcher"),
                                    "RegisterStatusNotifierItem",
                                    &(bus_name.as_str(),),
                                )
                                .await;
                            Some(conn)
                        }
                        Err(_) => None,
                    },
                    Err(_) => None,
                };

                let base_mpris = "org.mpris.MediaPlayer2.rustytube".to_string();
                let inst_mpris = format!("org.mpris.MediaPlayer2.rustytube.instance{}", std::process::id());
                let mpris_conn = match zbus::connection::Builder::session()
                    .and_then(|b| b.name(base_mpris.as_str()))
                    .and_then(|b| b.serve_at("/org/mpris/MediaPlayer2", MprisRoot { tx: tx.clone() }))
                    .and_then(|b| b.serve_at("/org/mpris/MediaPlayer2", MprisPlayer { tx: tx.clone() }))
                {
                    Ok(b) => match b.build().await {
                        Ok(c) => {
                            tracing::info!(bus_name = %base_mpris, "Registered MPRIS2 D-Bus service");
                            Some(c)
                        }
                        Err(_) => {
                            match zbus::connection::Builder::session()
                                .and_then(|b| b.name(inst_mpris.as_str()))
                                .and_then(|b| b.serve_at("/org/mpris/MediaPlayer2", MprisRoot { tx: tx.clone() }))
                                .and_then(|b| b.serve_at("/org/mpris/MediaPlayer2", MprisPlayer { tx }))
                            {
                                Ok(b2) => match b2.build().await {
                                    Ok(c) => {
                                        tracing::info!(bus_name = %inst_mpris, "Registered MPRIS2 D-Bus service");
                                        Some(c)
                                    }
                                    Err(e) => {
                                        tracing::warn!("Failed to build MPRIS2 D-Bus connection: {e}");
                                        None
                                    }
                                },
                                Err(e) => {
                                    tracing::warn!("Failed to configure MPRIS2 D-Bus connection: {e}");
                                    None
                                }
                            }
                        }
                    },
                    Err(e) => {
                        tracing::warn!("Failed to open session D-Bus for MPRIS2: {e}");
                        None
                    }
                };

                if let Some(conn) = mpris_conn {
                    let notify = mpris_notify();
                    loop {
                        notify.notified().await;
                        if let Ok(iface_ref) = conn
                            .object_server()
                            .interface::<_, MprisPlayer>("/org/mpris/MediaPlayer2")
                            .await
                        {
                            let iface = iface_ref.get().await;
                            let ctxt = iface_ref.signal_emitter();
                            let _ = iface.playback_status_changed(ctxt).await;
                            let _ = iface.metadata_changed(ctxt).await;
                            let _ = iface.can_play_changed(ctxt).await;
                            let _ = iface.can_pause_changed(ctxt).await;
                            let _ = iface.can_seek_changed(ctxt).await;
                            let _ = iface.can_go_next_changed(ctxt).await;
                        }
                    }
                } else {
                    std::future::pending::<()>().await;
                }
            });
        });
}

#[cfg(target_os = "windows")]
pub fn start_tray(tx: std::sync::mpsc::Sender<TrayAction>) {
    use std::cell::RefCell;
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
        GetCursorPos, GetMessageW, IDI_APPLICATION, LoadIconW, MF_STRING, MSG, PostQuitMessage,
        RegisterClassW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu,
        TranslateMessage, WM_APP, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
        WM_RBUTTONUP, WNDCLASSW,
    };

    const WM_TRAYICON: u32 = WM_APP + 1;
    const WM_MPRIS_UPDATE: u32 = WM_APP + 2;
    const CMD_SHOW: usize = 1001;
    const CMD_QUIT: usize = 1002;

    static WIN_TRAY_TX: OnceLock<std::sync::mpsc::Sender<TrayAction>> = OnceLock::new();
    let _ = WIN_TRAY_TX.set(tx.clone());

    thread_local! {
        static WIN_MEDIA_CONTROLS: RefCell<Option<souvlaki::MediaControls>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_MPRIS_UPDATE => {
                WIN_MEDIA_CONTROLS.with(|cell| {
                    if let Some(controls) = cell.borrow_mut().as_mut() {
                        sync_souvlaki_controls(controls, &current_mpris());
                    }
                });
                0
            }
            WM_TRAYICON => {
                let ev = (lparam as u32) & 0xFFFF;
                if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                    if let Some(tx) = WIN_TRAY_TX.get() {
                        let _ = tx.send(TrayAction::Show);
                    }
                } else if ev == WM_RBUTTONUP {
                    let mut pt = POINT { x: 0, y: 0 };
                    unsafe {
                        let _ = GetCursorPos(&mut pt);
                        let menu = CreatePopupMenu();
                        if !menu.is_null() {
                            let show_lbl: Vec<u16> =
                                "Show RustyTube\0".encode_utf16().collect();
                            let quit_lbl: Vec<u16> =
                                "Quit RustyTube\0".encode_utf16().collect();
                            let _ = AppendMenuW(menu, MF_STRING, CMD_SHOW, show_lbl.as_ptr());
                            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, quit_lbl.as_ptr());
                            let _ = SetForegroundWindow(hwnd);
                            let _ = TrackPopupMenu(
                                menu,
                                TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                std::ptr::null(),
                            );
                            let _ = DestroyMenu(menu);
                        }
                    }
                }
                0
            }
            WM_COMMAND => {
                let cmd = wparam & 0xFFFF;
                if cmd == CMD_SHOW {
                    if let Some(tx) = WIN_TRAY_TX.get() {
                        let _ = tx.send(TrayAction::Show);
                    }
                } else if cmd == CMD_QUIT {
                    if let Some(tx) = WIN_TRAY_TX.get() {
                        let _ = tx.send(TrayAction::Quit);
                    }
                    unsafe {
                        PostQuitMessage(0);
                    }
                }
                0
            }
            WM_DESTROY => {
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    let _ = std::thread::Builder::new()
        .name("rustytube-tray".to_string())
        .spawn(move || unsafe {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class_name: Vec<u16> = "RustyTubeTrayClass\0".encode_utf16().collect();
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return;
            }
            let _ = WIN_TRAY_HWND.set(hwnd as isize);
            if let Some(mut controls) = create_souvlaki_controls(Some(hwnd as *mut std::ffi::c_void), tx) {
                sync_souvlaki_controls(&mut controls, &current_mpris());
                WIN_MEDIA_CONTROLS.with(|cell| {
                    *cell.borrow_mut() = Some(controls);
                });
            }
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
            let tip: Vec<u16> = "RustyTube\0".encode_utf16().collect();
            let copy_len = tip.len().min(nid.szTip.len());
            nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            WIN_MEDIA_CONTROLS.with(|cell| {
                let _ = cell.borrow_mut().take();
            });
        });
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn map_souvlaki_event(event: souvlaki::MediaControlEvent) -> Option<TrayAction> {
    use souvlaki::{MediaControlEvent, MediaPosition, SeekDirection};
    const SEEK_STEP_SECS: f64 = 10.0;

    Some(match event {
        MediaControlEvent::Play => TrayAction::Play,
        MediaControlEvent::Pause => TrayAction::Pause,
        MediaControlEvent::Stop => TrayAction::Stop,
        MediaControlEvent::Toggle => TrayAction::PlayPause,
        MediaControlEvent::Next => TrayAction::Next,
        MediaControlEvent::SetPosition(MediaPosition(pos)) => {
            TrayAction::SetPositionSecs(pos.as_secs_f64())
        }
        MediaControlEvent::Seek(dir) => TrayAction::SeekDelta(match dir {
            SeekDirection::Forward => SEEK_STEP_SECS,
            SeekDirection::Backward => -SEEK_STEP_SECS,
        }),
        MediaControlEvent::SeekBy(dir, dur) => TrayAction::SeekDelta(match dir {
            SeekDirection::Forward => dur.as_secs_f64(),
            SeekDirection::Backward => -dur.as_secs_f64(),
        }),
        _ => return None,
    })
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn create_souvlaki_controls(
    hwnd: Option<*mut std::ffi::c_void>,
    tx: std::sync::mpsc::Sender<TrayAction>,
) -> Option<souvlaki::MediaControls> {
    let config = souvlaki::PlatformConfig {
        dbus_name: "rustytube",
        display_name: "RustyTube",
        hwnd,
    };
    let mut controls = match souvlaki::MediaControls::new(config) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("Failed to initialize OS media controls: {e:?}");
            return None;
        }
    };
    if let Err(e) = controls.attach(move |event| {
        if let Some(action) = map_souvlaki_event(event) {
            let _ = tx.send(action);
        }
    }) {
        tracing::warn!("Failed to attach OS media control listener: {e:?}");
    } else {
        tracing::info!("Registered OS media controls (SMTC / Now Playing)");
    }
    Some(controls)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn sync_souvlaki_controls(controls: &mut souvlaki::MediaControls, st: &MprisState) {
    use std::time::Duration;
    use souvlaki::{MediaMetadata, MediaPlayback, MediaPosition};

    if !st.has_track {
        let _ = controls.set_playback(MediaPlayback::Stopped);
        let _ = controls.set_metadata(MediaMetadata::default());
        return;
    }

    let metadata = MediaMetadata {
        title: (!st.title.is_empty()).then_some(st.title.as_str()),
        artist: (!st.artist.is_empty()).then_some(st.artist.as_str()),
        album: None,
        duration: (st.duration_secs > 0.0).then(|| Duration::from_secs_f64(st.duration_secs)),
        cover_url: (!st.art_url.is_empty()).then_some(st.art_url.as_str()),
    };
    if let Err(e) = controls.set_metadata(metadata) {
        tracing::debug!("Failed to update OS media metadata: {e:?}");
    }

    let progress = Some(MediaPosition(Duration::from_secs_f64(st.position_secs.max(0.0))));
    let playback = if st.is_playing {
        MediaPlayback::Playing { progress }
    } else {
        MediaPlayback::Paused { progress }
    };
    if let Err(e) = controls.set_playback(playback) {
        tracing::debug!("Failed to update OS playback state: {e:?}");
    }
}

#[cfg(target_os = "macos")]
pub fn start_tray(tx: std::sync::mpsc::Sender<TrayAction>) {
    let _ = std::thread::Builder::new()
        .name("rustytube-media-controls".to_string())
        .spawn(move || {
            let Some(mut controls) = create_souvlaki_controls(None, tx) else {
                return;
            };
            sync_souvlaki_controls(&mut controls, &current_mpris());
            let (lock, cvar) = macos_media_wake();
            loop {
                let Ok(mut pending) = lock.lock() else {
                    break;
                };
                while !*pending {
                    let Ok(guard) = cvar.wait(pending) else {
                        return;
                    };
                    pending = guard;
                }
                *pending = false;
                drop(pending);
                sync_souvlaki_controls(&mut controls, &current_mpris());
            }
        });
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn start_tray(_tx: std::sync::mpsc::Sender<TrayAction>) {}
