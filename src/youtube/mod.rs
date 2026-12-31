use anyhow::{Context as _, Result};
use gpui_kit::RenderImage;
use smallvec::smallvec;
use image::Frame;
use innertube_rs::{
    FormatFilter, FormatType, GetVideoInfoOptions, HomeFeed, Innertube, QualityPreference,
    SearchResultItem, Session, SessionOptions,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};

#[derive(Debug, Clone)]
pub struct CategoryChip {
    pub text: String,
    pub params: Option<String>,
    pub is_selected: bool,
}

#[derive(Debug, Clone)]
pub struct VideoSummary {
    pub video_id: String,
    pub title: String,
    pub author: String,
    pub channel_id: Option<String>,
    pub duration: Option<String>,
    pub view_count: Option<String>,
    pub published_time: Option<String>,
    pub thumbnail_url: Option<String>,
    pub avatar_url: Option<String>,
    pub is_live: bool,
}

#[derive(Debug, Clone)]
pub struct StreamOption {
    pub label: String,
    pub url: String,
    pub height: u32,
    pub is_muxed: bool,
}

#[derive(Debug, Clone)]
pub struct VideoDetail {
    pub video_id: String,
    pub title: String,
    pub author: String,
    pub channel_id: String,
    pub author_avatar: Option<String>,
    pub view_count: Option<String>,
    pub published_date: Option<String>,
    pub like_count: Option<u64>,
    pub like_count_text: Option<String>,
    pub description: String,
    pub duration_seconds: u64,
    pub is_live: bool,
}

#[derive(Debug, Clone)]
pub struct CommentItem {
    pub id: String,
    pub author: String,
    pub avatar_url: Option<String>,
    pub text: String,
    pub published_time: Option<String>,
    pub like_count: Option<String>,
    #[allow(dead_code)]
    pub is_pinned: bool,
    pub reply_count: u64,
    pub reply_continuation_token: Option<String>,
    pub replies: Vec<CommentItem>,
}

#[derive(Debug, Clone)]
pub struct HomeData {
    pub chips: Vec<CategoryChip>,
    pub videos: Vec<VideoSummary>,
    pub continuation_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NotificationItem {
    #[allow(dead_code)]
    pub id: String,
    pub title: String,
    pub sent_time: Option<String>,
    pub thumbnail_url: Option<String>,
    pub video_id: Option<String>,
    pub is_read: bool,
}

#[derive(Debug, Clone)]
pub struct CaptionCue {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct AudioTrackOption {
    pub label: String,
    pub url: String,
    pub is_default: bool,
}

#[derive(Debug, Clone)]
pub struct CaptionTrackOption {
    pub language_code: String,
    pub name: String,
    pub base_url: String,
}

#[derive(Debug, Clone)]
pub struct ChannelPageData {
    pub channel_id: String,
    pub title: String,
    pub description: Option<String>,
    pub subscriber_count: Option<String>,
    pub video_count: Option<String>,
    pub custom_url: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub videos: Vec<VideoSummary>,
    pub continuation_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ChapterItem {
    pub start_secs: f64,
    pub title: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveChatKind {
    Text,
    SuperChat {
        amount: String,
        header_color: Option<u32>,
    },
    Membership {
        subtext: Option<String>,
    },
    System,
}

#[derive(Debug, Clone)]
pub struct LiveChatItem {
    pub id: String,
    pub client_id: Option<String>,
    pub author: String,
    pub author_avatar_url: Option<String>,
    pub message: String,
    pub is_owner: bool,
    pub is_moderator: bool,
    pub kind: LiveChatKind,
}

#[derive(Debug, Clone, Default)]
pub struct LiveChatBatch {
    pub messages: Vec<LiveChatItem>,
    pub continuation_token: Option<String>,
    pub poll_timeout_ms: u64,
    pub send_params: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WatchData {
    pub detail: VideoDetail,
    pub stream_options: Vec<StreamOption>,
    pub selected_video_url: Option<String>,
    pub audio_url: Option<String>,
    pub audio_tracks: Vec<AudioTrackOption>,
    pub related_videos: Vec<VideoSummary>,
    pub up_next_continuation: Option<String>,
    pub comments: Vec<CommentItem>,
    pub total_comments_text: Option<String>,
    pub caption_tracks: Vec<CaptionTrackOption>,
    pub captions: Vec<CaptionCue>,
    pub chapters: Vec<ChapterItem>,
    pub watchtime_url: Option<String>,
    pub playback_cpn: String,
}

#[derive(Debug, Clone)]
pub struct AccountProfile {
    pub name: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WatchAccountStatus {
    pub is_subscribed: bool,
    pub is_liked: bool,
    pub is_disliked: bool,
    pub like_count: Option<u64>,
    pub like_count_text: Option<String>,
    pub view_count_text: Option<String>,
    pub published_date: Option<String>,
    pub saved_playlist_ids: Vec<String>,
    pub chapters: Vec<ChapterItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSummary {
    pub id: String,
    pub title: String,
    pub video_count: Option<u32>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscribedChannel {
    pub channel_id: String,
    pub title: String,
    pub avatar_url: Option<String>,
    pub subscriber_count: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SubscriptionsData {
    pub channels: Vec<SubscribedChannel>,
    pub videos: Vec<VideoSummary>,
    pub continuation_token: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SearchPageData {
    pub videos: Vec<VideoSummary>,
    pub continuation_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SponsorSegment {
    pub uuid: String,
    pub category: String,
    pub start_secs: f64,
    pub end_secs: f64,
}

pub struct YouTubeService {
    runtime: Arc<tokio::runtime::Runtime>,
    cookie: Arc<RwLock<Option<String>>>,
    client: Arc<RwLock<Option<Arc<Innertube>>>>,
    anon_client: Arc<RwLock<Option<Arc<Innertube>>>>,
    http: reqwest::Client,
    image_cache: Arc<Mutex<HashMap<String, (Arc<RenderImage>, Option<gpui_kit::Hsla>)>>>,
    channel_avatar_urls: Arc<Mutex<HashMap<String, Option<String>>>>,
    sync_watch_history: Arc<std::sync::atomic::AtomicBool>,
    skip_comments_fetch: Arc<std::sync::atomic::AtomicBool>,
    skip_up_next_fetch: Arc<std::sync::atomic::AtomicBool>,
    stream_cache: Arc<std::sync::Mutex<HashMap<String, (std::time::Instant, Vec<StreamOption>, Option<String>)>>>,
    watch_cache: Arc<std::sync::Mutex<HashMap<String, (std::time::Instant, WatchData)>>>,
    last_working_client: Arc<std::sync::Mutex<Option<&'static str>>>,
    prefetch_semaphore: Arc<tokio::sync::Semaphore>,
    ytdlp_primary_until: Arc<std::sync::Mutex<Option<std::time::Instant>>>,
    innertube_403_streak: Arc<std::sync::atomic::AtomicU32>,
    resolver_mode: Arc<std::sync::atomic::AtomicU8>,
}

/// Controls how stream URLs are resolved for playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamResolverMode {
    Hybrid,
    YtdlpOnly,
    InnertubeOnly,
}

impl StreamResolverMode {
    pub fn from_setting(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ytdlp" | "ytdlp_only" => Self::YtdlpOnly,
            "innertube" | "innertube_only" => Self::InnertubeOnly,
            _ => Self::Hybrid,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Hybrid => "hybrid",
            Self::YtdlpOnly => "ytdlp",
            Self::InnertubeOnly => "innertube",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Hybrid => "Hybrid",
            Self::YtdlpOnly => "yt-dlp Only",
            Self::InnertubeOnly => "InnerTube Only",
        }
    }

    fn as_u8(self) -> u8 {
        match self {
            Self::Hybrid => 0,
            Self::YtdlpOnly => 1,
            Self::InnertubeOnly => 2,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::YtdlpOnly,
            2 => Self::InnertubeOnly,
            _ => Self::Hybrid,
        }
    }
}

pub fn decode_cached_image_file(
    path: &std::path::Path,
) -> Option<(Arc<RenderImage>, Option<gpui_kit::Hsla>)> {
    let bytes = std::fs::read(path).ok()?;
    decode_render_image_with_color(&bytes).ok()
}

fn decode_render_image_with_color(
    bytes: &[u8],
) -> Result<(Arc<RenderImage>, Option<gpui_kit::Hsla>)> {
    let decoded = image::load_from_memory(bytes).context("Failed to decode image")?;
    let mut rgba = decoded.to_rgba8();
    let accent = extract_hover_color(&rgba);
    // GPUI RenderImage expects BGRA pixel layout.
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2);
    }
    let render_img = Arc::new(RenderImage::new(smallvec![Frame::new(rgba)]));
    Ok((render_img, accent))
}

#[derive(Clone, Debug)]
pub struct YtdlpStatusInfo {
    pub status_text: String,
    pub installed: bool,
    pub update_available: bool,
}

impl YouTubeService {
    pub fn new(initial_cookie: Option<String>) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()
            .context("Failed to create tokio runtime")?;

        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36")
            .pool_max_idle_per_host(16)
            .tcp_nodelay(true)
            .connect_timeout(std::time::Duration::from_secs(8))
            .read_timeout(std::time::Duration::from_secs(15))
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self {
            runtime: Arc::new(runtime),
            cookie: Arc::new(RwLock::new(initial_cookie)),
            client: Arc::new(RwLock::new(None)),
            anon_client: Arc::new(RwLock::new(None)),
            http,
            image_cache: Arc::new(Mutex::new(HashMap::new())),
            channel_avatar_urls: Arc::new(Mutex::new(HashMap::new())),
            sync_watch_history: Arc::new(std::sync::atomic::AtomicBool::new(true)),
            skip_comments_fetch: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            skip_up_next_fetch: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            stream_cache: Arc::new(std::sync::Mutex::new(HashMap::new())),
            watch_cache: Arc::new(std::sync::Mutex::new(HashMap::new())),
            last_working_client: Arc::new(std::sync::Mutex::new(load_saved_working_client())),
            prefetch_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            ytdlp_primary_until: Arc::new(std::sync::Mutex::new(None)),
            innertube_403_streak: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            resolver_mode: Arc::new(std::sync::atomic::AtomicU8::new(0)),
        })
    }

    /// Sets the active stream resolver strategy, resets cooldown counters, and clears cached URLs.
    pub fn set_stream_resolver_mode(&self, mode: StreamResolverMode) {
        self.resolver_mode
            .store(mode.as_u8(), std::sync::atomic::Ordering::Relaxed);
        self.innertube_403_streak
            .store(0, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut guard) = self.ytdlp_primary_until.lock() {
            *guard = None;
        }
        self.clear_stream_cache();
    }

    /// Returns the configured stream resolver strategy.
    pub fn stream_resolver_mode(&self) -> StreamResolverMode {
        StreamResolverMode::from_u8(
            self.resolver_mode
                .load(std::sync::atomic::Ordering::Relaxed),
        )
    }

    /// Returns true while yt-dlp should be attempted first (explicit YtdlpOnly mode or Hybrid cooldown).
    pub fn is_ytdlp_primary(&self) -> bool {
        match self.stream_resolver_mode() {
            StreamResolverMode::YtdlpOnly => return true,
            StreamResolverMode::InnertubeOnly => return false,
            StreamResolverMode::Hybrid => {}
        }
        let Ok(mut guard) = self.ytdlp_primary_until.lock() else {
            return false;
        };
        if let Some(until) = *guard {
            if std::time::Instant::now() < until {
                return true;
            }
            *guard = None;
        }
        false
    }

    /// Invalidates cached streams for `video_id`, rotates the anonymous InnerTube session,
    /// and promotes yt-dlp to primary resolver for 10 minutes after consecutive 403 failures in Hybrid mode.
    pub fn report_innertube_playback_failure(&self, video_id: &str) {
        self.invalidate_stream_cache(video_id);
        if let Ok(mut guard) = self.last_working_client.lock() {
            *guard = None;
        }
        if let Ok(mut anon_guard) = self.anon_client.try_write() {
            *anon_guard = None;
        } else {
            let anon_lock = self.anon_client.clone();
            self.runtime.spawn(async move {
                *anon_lock.write().await = None;
            });
        }
        if self.stream_resolver_mode() != StreamResolverMode::Hybrid {
            return;
        }
        let streak = self
            .innertube_403_streak
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        if streak >= 2 {
            if let Ok(mut until_guard) = self.ytdlp_primary_until.lock() {
                let first_promotion = until_guard.is_none_or(|t| std::time::Instant::now() >= t);
                *until_guard = Some(
                    std::time::Instant::now() + std::time::Duration::from_secs(10 * 60),
                );
                if first_promotion {
                    tracing::info!(
                        streak,
                        "Promoting yt-dlp to primary resolver for 10m after consecutive InnerTube failures"
                    );
                }
            }
        }
    }

    /// Resets the consecutive InnerTube failure counter once an InnerTube stream plays cleanly.
    pub fn report_innertube_playback_success(&self) {
        if self
            .innertube_403_streak
            .load(std::sync::atomic::Ordering::Relaxed)
            != 0
        {
            self.innertube_403_streak
                .store(0, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn spawn_prefetch<F>(&self, task: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let sem = self.prefetch_semaphore.clone();
        self.runtime.spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else {
                return;
            };
            let _ = tokio::task::spawn_blocking(task).await;
        });
    }

    pub fn clear_stream_cache(&self) {
        if let Ok(mut guard) = self.stream_cache.lock() {
            guard.clear();
        }
        if let Ok(mut guard) = self.watch_cache.lock() {
            guard.clear();
        }
    }

    pub fn invalidate_stream_cache(&self, video_id: &str) {
        if let Ok(mut guard) = self.stream_cache.lock() {
            guard.remove(video_id);
        }
        if let Ok(mut guard) = self.watch_cache.lock() {
            guard.remove(video_id);
        }
    }

    fn get_cached_watch(
        cache: &std::sync::Mutex<HashMap<String, (std::time::Instant, WatchData)>>,
        video_id: &str,
    ) -> Option<WatchData> {
        let mut guard = cache.lock().ok()?;
        if let Some((ts, data)) = guard.get(video_id) {
            if ts.elapsed() < std::time::Duration::from_secs(480) {
                return Some(data.clone());
            }
            guard.remove(video_id);
        }
        None
    }

    fn put_cached_watch(
        cache: &std::sync::Mutex<HashMap<String, (std::time::Instant, WatchData)>>,
        video_id: String,
        data: &WatchData,
    ) {
        if let Ok(mut guard) = cache.lock() {
            if guard.len() > 16 {
                guard.retain(|_, (ts, _)| ts.elapsed() < std::time::Duration::from_secs(480));
            }
            guard.insert(video_id, (std::time::Instant::now(), data.clone()));
        }
    }

    pub fn check_ytdlp_status_blocking(&self) -> YtdlpStatusInfo {
        let local = ytdlp_local_info();
        let Some(bin) = local.bin else {
            return YtdlpStatusInfo {
                status_text: local.status_text,
                installed: false,
                update_available: false,
            };
        };
        let Some(cur_ver) = local.version else {
            return YtdlpStatusInfo {
                status_text: local.status_text,
                installed: true,
                update_available: false,
            };
        };
        let http = self.http.clone();
        let latest = self.runtime.block_on(async move {
            let resp = http
                .get("https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest")
                .header("User-Agent", "RustyTube")
                .header("Accept", "application/vnd.github+json")
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await
                .ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let text = resp.text().await.ok()?;
            let json: serde_json::Value = serde_json::from_str(&text).ok()?;
            json.get("tag_name")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
        match latest {
            Some(ref latest_ver) if is_ytdlp_newer(latest_ver, &cur_ver) => {
                let clean_latest = latest_ver.trim_start_matches(['v', 'V']);
                YtdlpStatusInfo {
                    status_text: format!(
                        "Installed (v{cur_ver} · v{clean_latest} available, {})",
                        bin.display()
                    ),
                    installed: true,
                    update_available: true,
                }
            }
            Some(_) => YtdlpStatusInfo {
                status_text: format!("Installed (v{cur_ver} · Up to date, {})", bin.display()),
                installed: true,
                update_available: false,
            },
            None => YtdlpStatusInfo {
                status_text: local.status_text,
                installed: true,
                update_available: false,
            },
        }
    }

    pub fn install_or_update_ytdlp_blocking(&self) -> Result<YtdlpStatusInfo> {
        let http = self.http.clone();
        self.runtime.block_on(async move {
            let asset_name = if cfg!(target_os = "windows") {
                "yt-dlp.exe"
            } else if cfg!(target_os = "macos") {
                "yt-dlp_macos"
            } else {
                "yt-dlp_linux"
            };
            let target_path = if let Some(existing) = find_ytdlp_binary() {
                let writable = existing
                    .parent()
                    .and_then(|p| std::fs::metadata(p).ok())
                    .is_some_and(|m| !m.permissions().readonly());
                if writable && !existing.starts_with("/usr/") {
                    existing
                } else {
                    default_user_ytdlp_path()?
                }
            } else {
                default_user_ytdlp_path()?
            };
            if let Some(parent) = target_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let url = format!(
                "https://github.com/yt-dlp/yt-dlp/releases/latest/download/{asset_name}"
            );
            let resp = http.get(&url).send().await?.error_for_status()?;
            let bytes = resp.bytes().await?;
            std::fs::write(&target_path, &bytes)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&target_path)?.permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&target_path, perms)?;
            }
            Ok::<(), anyhow::Error>(())
        })?;
        Ok(self.check_ytdlp_status_blocking())
    }

    fn get_cached_streams(
        cache: &std::sync::Mutex<HashMap<String, (std::time::Instant, Vec<StreamOption>, Option<String>)>>,
        video_id: &str,
    ) -> Option<(Vec<StreamOption>, Option<String>)> {
        let mut guard = cache.lock().ok()?;
        if let Some((ts, opts, audio)) = guard.get(video_id) {
            if ts.elapsed() < std::time::Duration::from_secs(720) && !opts.is_empty() {
                return Some((opts.clone(), audio.clone()));
            }
            guard.remove(video_id);
        }
        None
    }

    fn put_cached_streams(
        cache: &std::sync::Mutex<HashMap<String, (std::time::Instant, Vec<StreamOption>, Option<String>)>>,
        video_id: String,
        opts: &[StreamOption],
        audio: &Option<String>,
    ) {
        if opts.is_empty() {
            return;
        }
        if let Ok(mut guard) = cache.lock() {
            if guard.len() > 32 {
                guard.retain(|_, (ts, _, _)| ts.elapsed() < std::time::Duration::from_secs(720));
            }
            guard.insert(
                video_id,
                (std::time::Instant::now(), opts.to_vec(), audio.clone()),
            );
        }
    }

    pub fn set_sync_watch_history(&self, enabled: bool) {
        self.sync_watch_history
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn set_zen_fetch_skips(&self, skip_comments: bool, skip_up_next: bool) {
        self.skip_comments_fetch
            .store(skip_comments, std::sync::atomic::Ordering::Relaxed);
        self.skip_up_next_fetch
            .store(skip_up_next, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn report_watch_time(&self, watchtime_url: String, cpn: String, position_secs: f64) {
        if !self
            .sync_watch_history
            .load(std::sync::atomic::Ordering::Relaxed)
            || watchtime_url.is_empty()
            || cpn.is_empty()
            || position_secs <= 0.0
        {
            return;
        }
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.spawn(async move {
            if cookie_lock.read().await.is_none() {
                return;
            }
            let Ok(yt) = Self::innertube(&client_lock, &cookie_lock).await else {
                return;
            };
            let ts = format!("{position_secs:.3}");
            let _ = innertube_rs::Actions::stats(
                &yt.session,
                &watchtime_url,
                innertube_rs::constants::clients::WEB_NAME,
                innertube_rs::constants::clients::WEB_VERSION,
                &[
                    ("cpn", cpn),
                    ("st", ts.clone()),
                    ("et", ts.clone()),
                    ("cmt", ts),
                    ("final", "1".to_string()),
                ],
            )
            .await;
        });
    }

    async fn innertube_anon(
        anon_lock: &RwLock<Option<Arc<Innertube>>>,
    ) -> Result<Arc<Innertube>> {
        {
            let guard = anon_lock.read().await;
            if let Some(yt) = guard.as_ref() {
                return Ok(yt.clone());
            }
        }
        let yt = Innertube::new()
            .await
            .map_err(|e| anyhow::anyhow!("Failed to initialize anonymous InnerTube: {e}"))?;
        let arc = Arc::new(yt);
        let mut guard = anon_lock.write().await;
        *guard = Some(arc.clone());
        Ok(arc)
    }

    pub fn runtime(&self) -> Arc<tokio::runtime::Runtime> {
        self.runtime.clone()
    }

    pub fn http_client(&self) -> reqwest::Client {
        self.http.clone()
    }

    async fn innertube(
        client_lock: &RwLock<Option<Arc<Innertube>>>,
        cookie_lock: &RwLock<Option<String>>,
    ) -> Result<Arc<Innertube>> {
        static INIT_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        {
            let guard = client_lock.read().await;
            if let Some(yt) = guard.as_ref() {
                return Ok(yt.clone());
            }
        }
        let _init_guard = INIT_LOCK.lock().await;
        {
            let guard = client_lock.read().await;
            if let Some(yt) = guard.as_ref() {
                return Ok(yt.clone());
            }
        }

        let cookie = cookie_lock.read().await.clone();
        let yt = if cookie.is_some() {
            Innertube::with_options(SessionOptions {
                cookie,
                ..Default::default()
            })
            .await
        } else {
            Innertube::new().await
        }
        .map_err(|e| anyhow::anyhow!("Failed to initialize InnerTube: {e}"))?;

        let arc = Arc::new(yt);
        let mut guard = client_lock.write().await;
        *guard = Some(arc.clone());
        Ok(arc)
    }

    pub fn set_cookie_blocking(&self, cookie: Option<String>) -> Result<Option<AccountProfile>> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            {
                let mut c = cookie_lock.write().await;
                *c = cookie.clone();
            }
            {
                let mut cli = client_lock.write().await;
                *cli = None;
            }
            if cookie.is_none() {
                return Ok(None);
            }
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let accounts_res = match yt.account().get_accounts().await {
                Ok(list) if !list.is_empty() => Ok(list),
                _ => yt.account().get_active_account().await,
            };
            match accounts_res {
                Ok(accounts) => {
                    let chosen = accounts
                        .iter()
                        .find(|a| a.is_selected)
                        .or_else(|| accounts.first());
                    Ok(chosen.map(|a| AccountProfile {
                        name: a.account_name.clone(),
                        avatar_url: a.account_photo.as_ref().map(|u| normalize_url(u)),
                    }))
                }
                Err(_) => Ok(Some(AccountProfile {
                    name: "YouTube Account".to_string(),
                    avatar_url: None,
                })),
            }
        })
    }

    pub fn fetch_active_account_blocking(&self) -> Result<Option<AccountProfile>> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            if cookie_lock.read().await.is_none() {
                return Ok(None);
            }
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let accounts = match yt.account().get_accounts().await {
                Ok(list) if !list.is_empty() => list,
                _ => yt
                    .account()
                    .get_active_account()
                    .await
                    .map_err(|e| anyhow::anyhow!("Failed to fetch account: {e}"))?,
            };
            let chosen = accounts
                .iter()
                .find(|a| a.is_selected)
                .or_else(|| accounts.first());
            Ok(chosen.map(|a| AccountProfile {
                name: a.account_name.clone(),
                avatar_url: a.account_photo.as_ref().map(|u| normalize_url(u)),
            }))
        })
    }

    pub fn fetch_home_blocking(&self, params: Option<String>) -> Result<HomeData> {
        self.fetch_home_inner(params, false)
    }

    pub fn fetch_home_fresh_blocking(&self, params: Option<String>) -> Result<HomeData> {
        self.fetch_home_inner(params, true)
    }

    fn fetch_home_inner(&self, params: Option<String>, fresh: bool) -> Result<HomeData> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let cookie = cookie_lock.read().await.clone();
            let is_signed_in = cookie.is_some();
            let existing_yt = if !fresh {
                client_lock.read().await.clone()
            } else {
                None
            };

            // Cold-start & fresh refresh: use a lightweight Session without Player::create (skips player.js).
            let light_session = if existing_yt.is_none() {
                Some(
                    Session::create(SessionOptions {
                        cookie,
                        ..Default::default()
                    })
                    .await
                    .map_err(|e| anyhow::anyhow!("Failed to initialize InnerTube session: {e}"))?,
                )
            } else {
                None
            };

            let feed: HomeFeed = if let Some(p) = params.as_deref() {
                // Home filter pills carry continuationCommand tokens; try continuation first,
                // and fall back to browse params only if continuation returns empty or errors.
                let cont_res = if let Some(yt) = &existing_yt {
                    yt.get_home_feed_continuation(p).await
                } else if let Some(session) = &light_session {
                    innertube_rs::endpoints::feed::get_home_feed_continuation(session, p).await
                } else {
                    Err(innertube_rs::InnertubeError::Other("no session".into()))
                };
                match cont_res {
                    Ok(f) if !f.videos.is_empty() => f,
                    cont_fallback => {
                        let param_res = if let Some(yt) = &existing_yt {
                            yt.get_home_feed(Some(p)).await
                        } else if let Some(session) = &light_session {
                            innertube_rs::endpoints::feed::get_home_feed(session, Some(p)).await
                        } else {
                            Err(innertube_rs::InnertubeError::Other("no session".into()))
                        };
                        match param_res {
                            Ok(f) => f,
                            Err(e) => match cont_fallback {
                                Ok(empty_cont) => empty_cont,
                                Err(_) => {
                                    anyhow::bail!("Failed to load category feed: {e}")
                                }
                            },
                        }
                    }
                }
            } else if let Some(yt) = &existing_yt {
                yt.get_home_feed(None).await.unwrap_or_default()
            } else if let Some(session) = &light_session {
                innertube_rs::endpoints::feed::get_home_feed(session, None)
                    .await
                    .unwrap_or_default()
            } else {
                HomeFeed::default()
            };

            let mut chips: Vec<CategoryChip> = feed
                .filter_chips
                .into_iter()
                .filter(|c| !c.text.eq_ignore_ascii_case("custom feed"))
                .map(|c| CategoryChip {
                    text: c.text,
                    params: c.params,
                    is_selected: c.is_selected,
                })
                .collect();

            let mut continuation_token = feed.continuation_token;

            let mut videos: Vec<VideoSummary> = feed
                .videos
                .into_iter()
                .filter(|v| !v.id.is_empty())
                .map(|v| VideoSummary {
                    video_id: v.id,
                    title: v.title,
                    author: v
                        .author
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "Unknown".to_string()),
                    channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                    duration: v.duration,
                    view_count: v.view_count,
                    published_time: v.published_time,
                    thumbnail_url: v
                        .thumbnails
                        .thumbnails
                        .last()
                        .or_else(|| v.thumbnails.thumbnails.first())
                        .map(|t| normalize_url(&t.url)),
                    avatar_url: v
                        .author
                        .as_ref()
                        .and_then(|a| a.thumbnails.thumbnails.last())
                        .map(|t| normalize_url(&t.url)),
                    is_live: v.is_live,
                })
                .collect();

            if fresh && params.is_none() {
                if let Some(tok) = continuation_token.clone() {
                    let page2_res = if let Some(yt) = &existing_yt {
                        yt.get_home_feed_continuation(&tok).await
                    } else if let Some(session) = &light_session {
                        innertube_rs::endpoints::feed::get_home_feed_continuation(session, &tok)
                            .await
                    } else {
                        Err(innertube_rs::InnertubeError::Other("no session".into()))
                    };
                    if let Ok(page2) = page2_res {
                        continuation_token = page2.continuation_token;
                        let mut seen: std::collections::HashSet<String> =
                            videos.iter().map(|v| v.video_id.clone()).collect();
                        for v in page2.videos.into_iter().filter(|v| !v.id.is_empty()) {
                            if seen.insert(v.id.clone()) {
                                videos.push(VideoSummary {
                                    video_id: v.id,
                                    title: v.title,
                                    author: v
                                        .author
                                        .as_ref()
                                        .map(|a| a.name.clone())
                                        .unwrap_or_else(|| "Unknown".to_string()),
                                    channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                                    duration: v.duration,
                                    view_count: v.view_count,
                                    published_time: v.published_time,
                                    thumbnail_url: v
                                        .thumbnails
                                        .thumbnails
                                        .last()
                                        .or_else(|| v.thumbnails.thumbnails.first())
                                        .map(|t| normalize_url(&t.url)),
                                    avatar_url: v
                                        .author
                                        .as_ref()
                                        .and_then(|a| a.thumbnails.thumbnails.last())
                                        .map(|t| normalize_url(&t.url)),
                                    is_live: v.is_live,
                                });
                            }
                        }
                    }
                }
            }

            tracing::info!(
                videos = videos.len(),
                signed_in = is_signed_in,
                fresh,
                "Fetched home feed from YouTube"
            );

            // Unauthenticated YouTube home feed often returns 0 videos;
            // fall back to Trending (using server-provided Trending tabs as chips).
            if videos.is_empty() && params.is_none() {
                if let Ok(yt) = Self::innertube(&client_lock, &cookie_lock).await {
                    if let Ok(trending) = yt.get_trending(None).await {
                    if chips.is_empty() {
                        chips = trending
                            .tabs
                            .into_iter()
                            .map(|t| CategoryChip {
                                text: t.title,
                                params: t.params.map(|p| format!("trending:{p}")),
                                is_selected: t.is_selected,
                            })
                            .collect();
                    }
                    videos = trending
                        .videos
                        .into_iter()
                        .filter(|v| !v.id.is_empty())
                        .map(|v| VideoSummary {
                            video_id: v.id,
                            title: v.title,
                            author: v
                                .author
                                .as_ref()
                                .map(|a| a.name.clone())
                                .unwrap_or_else(|| "Unknown".to_string()),
                            channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                            duration: v.duration,
                            view_count: v.view_count,
                            published_time: v.published_time,
                            thumbnail_url: v
                                .thumbnails
                                .thumbnails
                                .last()
                                .or_else(|| v.thumbnails.thumbnails.first())
                                .map(|t| normalize_url(&t.url)),
                            avatar_url: v
                                .author
                                .as_ref()
                                .and_then(|a| a.thumbnails.thumbnails.last())
                                .map(|t| normalize_url(&t.url)),
                            is_live: v.is_live,
                        })
                        .collect();
                    }
                }
            }

            if videos.is_empty() && params.is_none() {
                if let Ok(yt) = Self::innertube(&client_lock, &cookie_lock).await {
                    if let Ok(results) = yt.search("popular videos", None).await {
                    videos = results
                        .items
                        .into_iter()
                        .filter_map(|item| match item {
                            SearchResultItem::Video(v) => Some(VideoSummary {
                                video_id: v.video_id,
                                title: v.title,
                                author: v.author,
                                channel_id: Some(v.channel_id),
                                duration: v.duration,
                                view_count: v.view_count,
                                published_time: v.published_time,
                                thumbnail_url: v
                                    .thumbnails
                                    .last()
                                    .or_else(|| v.thumbnails.first())
                                    .map(|t| normalize_url(&t.url)),
                                avatar_url: None,
                                is_live: false,
                            }),
                            _ => None,
                        })
                        .collect();
                    }
                }
            }

            Ok(HomeData {
                chips,
                videos,
                continuation_token,
            })
        })
    }

    pub fn fetch_home_continuation_blocking(&self, token: String) -> Result<HomeData> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let feed = yt
                .get_home_feed_continuation(&token)
                .await
                .map_err(|e| anyhow::anyhow!("Failed to load more home videos: {e}"))?;

            let videos = feed
                .videos
                .into_iter()
                .filter(|v| !v.id.is_empty())
                .map(|v| VideoSummary {
                    video_id: v.id,
                    title: v.title,
                    author: v
                        .author
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "Unknown".to_string()),
                    channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                    duration: v.duration,
                    view_count: v.view_count,
                    published_time: v.published_time,
                    thumbnail_url: v
                        .thumbnails
                        .thumbnails
                        .last()
                        .or_else(|| v.thumbnails.thumbnails.first())
                        .map(|t| normalize_url(&t.url)),
                    avatar_url: v
                        .author
                        .as_ref()
                        .and_then(|a| a.thumbnails.thumbnails.last())
                        .map(|t| normalize_url(&t.url)),
                    is_live: v.is_live,
                })
                .collect();

            Ok(HomeData {
                chips: Vec::new(),
                videos,
                continuation_token: feed.continuation_token,
            })
        })
    }

    pub fn fetch_notifications_blocking(&self) -> Result<(u64, Vec<NotificationItem>)> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            if cookie_lock.read().await.is_none() {
                return Ok((0, Vec::new()));
            }
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let (count_res, list_res) =
                tokio::join!(yt.get_unseen_notifications_count(), yt.get_notifications());
            let unseen = count_res.unwrap_or(0);
            let items = list_res
                .map(|r| {
                    r.notifications
                        .into_iter()
                        .map(|n| NotificationItem {
                            id: n.id,
                            title: n.title,
                            sent_time: n.sent_time,
                            thumbnail_url: n.thumbnail.map(|u| normalize_url(&u)),
                            video_id: n.video_id,
                            is_read: n.is_read,
                        })
                        .collect()
                })
                .unwrap_or_default();
            Ok((unseen, items))
        })
    }

    pub fn fetch_trending_tab_blocking(&self, tab_params: Option<String>) -> Result<HomeData> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let trending = yt
                .get_trending(tab_params.as_deref())
                .await
                .map_err(|e| anyhow::anyhow!("Failed to load trending tab: {e}"))?;

            let chips = trending
                .tabs
                .into_iter()
                .map(|t| CategoryChip {
                    text: t.title,
                    params: t.params.map(|p| format!("trending:{p}")),
                    is_selected: t.is_selected,
                })
                .collect();

            let videos = trending
                .videos
                .into_iter()
                .filter(|v| !v.id.is_empty())
                .map(|v| VideoSummary {
                    video_id: v.id,
                    title: v.title,
                    author: v
                        .author
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "Unknown".to_string()),
                    channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                    duration: v.duration,
                    view_count: v.view_count,
                    published_time: v.published_time,
                    thumbnail_url: v
                        .thumbnails
                        .thumbnails
                        .last()
                        .or_else(|| v.thumbnails.thumbnails.first())
                        .map(|t| normalize_url(&t.url)),
                    avatar_url: v
                        .author
                        .as_ref()
                        .and_then(|a| a.thumbnails.thumbnails.last())
                        .map(|t| normalize_url(&t.url)),
                    is_live: v.is_live,
                })
                .collect();

            Ok(HomeData {
                chips,
                videos,
                continuation_token: None,
            })
        })
    }

    #[allow(dead_code)]
    pub fn fetch_channel_avatar_blocking(
        &self,
        channel_id: String,
    ) -> Result<Option<Arc<RenderImage>>> {
        self.fetch_channel_avatar_with_cache_blocking(channel_id, None)
    }

    pub fn fetch_channel_avatar_with_cache_blocking(
        &self,
        channel_id: String,
        cache_path: Option<std::path::PathBuf>,
    ) -> Result<Option<Arc<RenderImage>>> {
        if let Some(ref path) = cache_path {
            if let Some((img, _)) = decode_cached_image_file(path) {
                return Ok(Some(img));
            }
        }
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        let url_cache = self.channel_avatar_urls.clone();
        let img_cache = self.image_cache.clone();
        let http = self.http.clone();

        self.runtime.block_on(async move {
            let cached_url = {
                let guard = url_cache.lock().await;
                guard.get(&channel_id).cloned()
            };

            let avatar_url = match cached_url {
                Some(opt) => opt,
                None => {
                    let yt = Self::innertube(&client_lock, &cookie_lock).await?;
                    let fetched = yt
                        .get_channel(&channel_id)
                        .await
                        .ok()
                        .and_then(|c| c.image)
                        .map(|u| normalize_url(&u));
                    let mut guard = url_cache.lock().await;
                    guard.insert(channel_id, fetched.clone());
                    fetched
                }
            };

            let Some(url) = avatar_url else {
                return Ok(None);
            };

            {
                let guard = img_cache.lock().await;
                if let Some((existing, _)) = guard.get(&url) {
                    return Ok(Some(existing.clone()));
                }
            }

            let resp = http.get(&url).send().await?.error_for_status()?;
            let bytes = resp.bytes().await?;
            if let Some(ref path) = cache_path {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(path, &bytes);
            }
            let decoded = image::load_from_memory(&bytes)?;
            let mut rgba = decoded.to_rgba8();
            for px in rgba.pixels_mut() {
                px.0.swap(0, 2);
            }
            let render_img = Arc::new(RenderImage::new(smallvec![Frame::new(rgba)]));
            let mut guard = img_cache.lock().await;
            guard.insert(url, (render_img.clone(), None));
            Ok(Some(render_img))
        })
    }

    #[allow(dead_code)]
    pub fn fetch_trending_blocking(&self) -> Result<Vec<VideoSummary>> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let feed = yt
                .get_trending(None)
                .await
                .map_err(|e| anyhow::anyhow!("Failed to load trending feed: {e}"))?;

            let videos = feed
                .videos
                .into_iter()
                .filter(|v| !v.id.is_empty())
                .map(|v| VideoSummary {
                    video_id: v.id,
                    title: v.title,
                    author: v
                        .author
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "Unknown".to_string()),
                    channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                    duration: v.duration,
                    view_count: v.view_count,
                    published_time: v.published_time,
                    thumbnail_url: v
                        .thumbnails
                        .thumbnails
                        .last()
                        .or_else(|| v.thumbnails.thumbnails.first())
                        .map(|t| normalize_url(&t.url)),
                    avatar_url: v
                        .author
                        .as_ref()
                        .and_then(|a| a.thumbnails.thumbnails.last())
                        .map(|t| normalize_url(&t.url)),
                    is_live: v.is_live,
                })
                .collect();

            Ok(videos)
        })
    }

    pub fn search_blocking(&self, query: String) -> Result<Vec<VideoSummary>> {
        self.search_page_blocking(query, None, None)
            .map(|d| d.videos)
    }

    pub fn search_page_blocking(
        &self,
        query: String,
        filters: Option<innertube_rs::SearchFilters>,
        continuation_token: Option<String>,
    ) -> Result<SearchPageData> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let results = if let Some(tok) = continuation_token.as_deref() {
                yt.search(&query, Some(tok)).await
            } else if let Some(ref f) = filters {
                yt.search_with_filters(&query, Some(f), None).await
            } else {
                yt.search(&query, None).await
            }
            .map_err(|e| anyhow::anyhow!("Search failed: {e}"))?;

            let videos = results
                .items
                .into_iter()
                .filter_map(|item| match item {
                    SearchResultItem::Video(v) => {
                        let is_live = v.duration.is_none()
                            && v.view_count
                                .as_deref()
                                .is_some_and(|s| s.to_ascii_lowercase().contains("watching"));
                        Some(VideoSummary {
                            video_id: v.video_id,
                            title: v.title,
                            author: v.author,
                            channel_id: Some(v.channel_id),
                            duration: v.duration,
                            view_count: v.view_count,
                            published_time: v.published_time,
                            thumbnail_url: v
                                .thumbnails
                                .last()
                                .or_else(|| v.thumbnails.first())
                                .map(|t| normalize_url(&t.url)),
                            avatar_url: None,
                            is_live,
                        })
                    }
                    _ => None,
                })
                .collect();

            Ok(SearchPageData {
                videos,
                continuation_token: results.continuation_token,
            })
        })
    }

    pub fn fetch_search_suggestions_blocking(&self, query: String) -> Vec<String> {
        let http = self.http.clone();
        self.runtime.block_on(async move {
            let mut encoded = String::with_capacity(query.len() * 3);
            for b in query.bytes() {
                match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                        encoded.push(b as char);
                    }
                    b' ' => encoded.push('+'),
                    _ => encoded.push_str(&format!("%{:02X}", b)),
                }
            }
            let url = format!(
                "https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&q={encoded}"
            );
            let Ok(resp) = http
                .get(&url)
                .header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36")
                .timeout(std::time::Duration::from_secs(4))
                .send()
                .await
            else {
                return Vec::new();
            };
            if !resp.status().is_success() {
                return Vec::new();
            }
            let Ok(text) = resp.text().await else {
                return Vec::new();
            };
            let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
                return Vec::new();
            };
            val.get(1)
                .and_then(|arr| arr.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .take(12)
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    pub fn fetch_sponsorblock_segments_blocking(&self, video_id: String) -> Vec<SponsorSegment> {
        let http = self.http.clone();
        self.runtime.block_on(async move {
            let url = format!(
                "https://sponsor.ajay.app/api/skipSegments?videoID={}&categories=%5B%22sponsor%22%2C%22selfpromo%22%2C%22interaction%22%2C%22intro%22%2C%22outro%22%2C%22preview%22%2C%22music_offtopic%22%2C%22filler%22%5D",
                video_id
            );
            let Ok(resp) = http
                .get(&url)
                .header("User-Agent", "RustyTube-SponsorBlock")
                .timeout(std::time::Duration::from_secs(6))
                .send()
                .await
            else {
                return Vec::new();
            };
            if !resp.status().is_success() {
                return Vec::new();
            }
            let Ok(text) = resp.text().await else {
                return Vec::new();
            };
            let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else {
                return Vec::new();
            };
            arr.into_iter()
                .filter_map(|item| {
                    let seg = item.get("segment")?.as_array()?;
                    let start = seg.first()?.as_f64()?;
                    let end = seg.get(1)?.as_f64()?;
                    if end <= start {
                        return None;
                    }
                    let uuid = item
                        .get("UUID")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let category = item
                        .get("category")
                        .and_then(|v| v.as_str())
                        .unwrap_or("sponsor")
                        .to_string();
                    Some(SponsorSegment {
                        uuid,
                        category,
                        start_secs: start,
                        end_secs: end,
                    })
                })
                .collect()
        })
    }

    pub fn load_fast_streams_blocking(
        &self,
        video_id: String,
    ) -> Result<(Vec<StreamOption>, Option<String>)> {
        let mode = self.stream_resolver_mode();
        self.load_fast_streams_inner(video_id, mode != StreamResolverMode::InnertubeOnly, mode)
    }

    /// Lightweight prefetch resolver used in background Up Next warming; never spawns yt-dlp
    /// and skips work while yt-dlp mode/cooldown is active to avoid extra RAM/CPU usage.
    pub fn load_prefetch_streams_blocking(
        &self,
        video_id: String,
    ) -> Result<(Vec<StreamOption>, Option<String>)> {
        if self.is_ytdlp_primary() {
            anyhow::bail!("Skipping background InnerTube prefetch while yt-dlp is primary");
        }
        self.load_fast_streams_inner(video_id, false, self.stream_resolver_mode())
    }

    fn load_fast_streams_inner(
        &self,
        video_id: String,
        allow_ytdlp: bool,
        mode: StreamResolverMode,
    ) -> Result<(Vec<StreamOption>, Option<String>)> {
        if let Some(cached) = Self::get_cached_streams(&self.stream_cache, &video_id) {
            return Ok(cached);
        }
        let ytdlp_primary = allow_ytdlp && self.is_ytdlp_primary();
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        let stream_cache = self.stream_cache.clone();
        let http = self.http.clone();
        let last_client_lock = self.last_working_client.clone();
        let preferred_client = last_client_lock.lock().ok().and_then(|g| *g);
        self.runtime.block_on(async move {
            if ytdlp_primary {
                if let Some((yt_opts, yt_audio)) = resolve_via_ytdlp(&http, &video_id).await {
                    Self::put_cached_streams(&stream_cache, video_id, &yt_opts, &yt_audio);
                    return Ok((yt_opts, yt_audio));
                }
                if mode == StreamResolverMode::YtdlpOnly {
                    anyhow::bail!("yt-dlp Only mode could not resolve playable streams");
                }
            }
            // Prefer anonymous InnerTube for stream URLs so googlevideo.com URLs aren't bound
            // to browser cookies (which causes HTTP 403 in mpv); fall back to signed-in client
            // only if anonymous returns no playable streams (e.g. age-restricted/private).
            let yt = match Self::innertube_anon(&anon_lock).await {
                Ok(anon) => anon,
                Err(_) => Self::innertube(&client_lock, &cookie_lock).await?,
            };
            if let Some(cname) = preferred_client {
                if let Ok(Some((_, opts, audio))) = tokio::time::timeout(
                    std::time::Duration::from_secs(4),
                    resolve_single_client_streams(yt.clone(), http.clone(), video_id.clone(), cname),
                )
                .await
                {
                    if has_hd_streams(&opts) {
                        Self::put_cached_streams(&stream_cache, video_id, &opts, &audio);
                        return Ok((opts, audio));
                    }
                }
            }
            if let Some((fb_opts, fb_audio)) = resolve_fallback_streams_async(
                &anon_lock,
                &http,
                &video_id,
                Some(&last_client_lock),
                allow_ytdlp,
            )
            .await
            {
                Self::put_cached_streams(&stream_cache, video_id, &fb_opts, &fb_audio);
                return Ok((fb_opts, fb_audio));
            }
            let fallback_already_ran = true;
            let mut player_res = tokio::time::timeout(
                std::time::Duration::from_secs(10),
                yt.get_video_info(&video_id),
            )
            .await
            .map_err(|_| anyhow::anyhow!("Timed out fetching fast video info"))?;
            if player_res
                .as_ref()
                .ok()
                .and_then(|p| p.streaming_data.as_ref())
                .is_none()
            {
                if let Ok(auth_yt) = Self::innertube(&client_lock, &cookie_lock).await {
                    if let Ok(Ok(auth_p)) = tokio::time::timeout(
                        std::time::Duration::from_secs(10),
                        auth_yt.get_video_info(&video_id),
                    )
                    .await
                    {
                        player_res = Ok(auth_p);
                    }
                }
            }
            let player =
                player_res.map_err(|e| anyhow::anyhow!("Failed to load fast video info: {e}"))?;

            let is_live = player
                .video_details
                .as_ref()
                .is_some_and(|d| d.is_live.unwrap_or(false));
            let mut hls_url_opt = if is_live {
                player
                    .streaming_data
                    .as_ref()
                    .and_then(|s| s.hls_manifest_url.clone())
            } else {
                None
            };
            if is_live && hls_url_opt.is_none() {
                hls_url_opt = resolve_live_hls_url(&yt, &video_id).await;
            }
            if is_live {
                if let Some(hls_url) = hls_url_opt {
                    tracing::info!(video_id = %video_id, "Using HLS manifest for live stream (fast)");
                    return Ok((
                        vec![StreamOption {
                            label: "Live (Auto)".to_string(),
                            url: hls_url,
                            height: 1080,
                            is_muxed: true,
                        }],
                        None,
                    ));
                }
            }
            let mut stream_options = Vec::new();
            let mut audio_tracks: Vec<AudioTrackOption> = Vec::new();
            let mut audio_url = None;

            if let Some(streaming) = &player.streaming_data {
                let mut adaptive = streaming.adaptive_formats.clone();
                adaptive.sort_by_key(|f| std::cmp::Reverse(f.height.unwrap_or(0)));
                for fmt in &adaptive {
                    if fmt.is_video_only() {
                        if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                            fmt,
                            &yt.player.decipherer,
                            yt.session.po_token.as_deref(),
                            None,
                        ) {
                            let height = fmt.height.unwrap_or(0);
                            let label = fmt
                                .quality_label
                                .clone()
                                .unwrap_or_else(|| format!("{height}p"));
                            if !stream_options.iter().any(|o: &StreamOption| o.label == label) {
                                stream_options.push(StreamOption {
                                    label,
                                    url,
                                    height,
                                    is_muxed: false,
                                });
                            }
                        }
                    } else if fmt.is_audio_only() {
                        if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                            fmt,
                            &yt.player.decipherer,
                            yt.session.po_token.as_deref(),
                            None,
                        ) {
                            let (label, is_default) = match &fmt.audio_track {
                                Some(t) => (t.display_name.clone(), t.audio_is_default),
                                None => ("Original".to_string(), true),
                            };
                            if !audio_tracks.iter().any(|a| a.label == label) {
                                audio_tracks.push(AudioTrackOption {
                                    label,
                                    url: url.clone(),
                                    is_default,
                                });
                            }
                            if audio_url.is_none() || is_default {
                                audio_url = Some(url);
                            }
                        }
                    }
                }
            }

            if stream_options.iter().all(|o| o.height <= 360) {
                if let Ok(anon_yt) = Self::innertube_anon(&anon_lock).await {
                    let vr_opts = GetVideoInfoOptions {
                        client: Some("VISIONOS".to_string()),
                        ..Default::default()
                    };
                    let ios_opts = GetVideoInfoOptions {
                        client: Some("IOS".to_string()),
                        ..Default::default()
                    };
                    let (vr_res, ios_res) = tokio::join!(
                        anon_yt.get_basic_info(&video_id, Some(&vr_opts)),
                        anon_yt.get_basic_info(&video_id, Some(&ios_opts)),
                    );
                    for extra in [vr_res, ios_res].into_iter().flatten() {
                        if let Some(streaming) = &extra.player_response.streaming_data {
                            let mut adaptive = streaming.adaptive_formats.clone();
                            adaptive.sort_by_key(|f| std::cmp::Reverse(f.height.unwrap_or(0)));
                            for fmt in &adaptive {
                                if fmt.is_video_only() {
                                    if let Ok(url) =
                                        innertube_rs::endpoints::player::resolve_stream_url_full(
                                            fmt,
                                            &anon_yt.player.decipherer,
                                            anon_yt.session.po_token.as_deref(),
                                            None,
                                        )
                                    {
                                        let height = fmt.height.unwrap_or(0);
                                        let label = fmt
                                            .quality_label
                                            .clone()
                                            .unwrap_or_else(|| format!("{height}p"));
                                        if !stream_options
                                            .iter()
                                            .any(|o: &StreamOption| o.label == label)
                                        {
                                            stream_options.push(StreamOption {
                                                label,
                                                url,
                                                height,
                                                is_muxed: false,
                                            });
                                        }
                                    }
                                } else if fmt.is_audio_only() {
                                    if let Ok(url) =
                                        innertube_rs::endpoints::player::resolve_stream_url_full(
                                            fmt,
                                            &anon_yt.player.decipherer,
                                            anon_yt.session.po_token.as_deref(),
                                            None,
                                        )
                                    {
                                        let (label, is_default) = match &fmt.audio_track {
                                            Some(t) => (t.display_name.clone(), t.audio_is_default),
                                            None => ("Original".to_string(), true),
                                        };
                                        if !audio_tracks.iter().any(|a| a.label == label) {
                                            audio_tracks.push(AudioTrackOption {
                                                label,
                                                url: url.clone(),
                                                is_default,
                                            });
                                        }
                                        if audio_url.is_none() || is_default {
                                            audio_url = Some(url);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let app_lang = detect_app_language();
            if let Some(preferred) = pick_preferred_audio_track(&audio_tracks, &app_lang) {
                audio_url = Some(preferred.url.clone());
            }
            stream_options.sort_by_key(|o| std::cmp::Reverse(o.height));
            // Verify top HD, 360p, and audio streams are reachable (not HTTP 403) before returning;
            // if 403, race fallback InnerTube clients / yt-dlp right here instead of failing fast.
            let probe_ok = verify_playable_streams(&http, &stream_options, &audio_url).await;
            if !probe_ok {
                if !fallback_already_ran {
                    if let Some((fb_opts, fb_audio)) = resolve_fallback_streams_async(
                        &anon_lock,
                        &http,
                        &video_id,
                        Some(&last_client_lock),
                        allow_ytdlp,
                    )
                    .await
                    {
                        Self::put_cached_streams(&stream_cache, video_id, &fb_opts, &fb_audio);
                        return Ok((fb_opts, fb_audio));
                    }
                }
                anyhow::bail!("Fast stream URL returned 403/unreachable, falling back");
            }
            Self::put_cached_streams(&stream_cache, video_id, &stream_options, &audio_url);
            Ok((stream_options, audio_url))
        })
    }

    pub fn load_watch_blocking(&self, video_id: String) -> Result<WatchData> {
        let skip_comments = self
            .skip_comments_fetch
            .load(std::sync::atomic::Ordering::Relaxed);
        let skip_up_next = self
            .skip_up_next_fetch
            .load(std::sync::atomic::Ordering::Relaxed);
        if !skip_comments && !skip_up_next {
            if let Some(cached) = Self::get_cached_watch(&self.watch_cache, &video_id) {
                return Ok(cached);
            }
        }
        let initial_cached_streams = Self::get_cached_streams(&self.stream_cache, &video_id);
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        let stream_cache = self.stream_cache.clone();
        let watch_cache = self.watch_cache.clone();
        let last_client_lock = self.last_working_client.clone();
        let sync_history = self
            .sync_watch_history
            .load(std::sync::atomic::Ordering::Relaxed);
        let has_cached_streams = initial_cached_streams.is_some();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let anon_yt_opt = if has_cached_streams {
                None
            } else {
                Self::innertube_anon(&anon_lock).await.ok()
            };

            let (info_res, anon_info_res, next_res, comments_res) = tokio::join!(
                async {
                    match tokio::time::timeout(
                        std::time::Duration::from_secs(15),
                        yt.get_video_info(&video_id),
                    )
                    .await
                    {
                        Ok(res) => res.map_err(|e| anyhow::anyhow!("{e}")),
                        Err(_) => Err(anyhow::anyhow!("Timed out fetching video info")),
                    }
                },
                async {
                    if let Some(ay) = &anon_yt_opt {
                        tokio::time::timeout(
                            std::time::Duration::from_secs(10),
                            ay.get_video_info(&video_id),
                        )
                        .await
                        .ok()
                        .and_then(Result::ok)
                    } else {
                        None
                    }
                },
                async {
                    match tokio::time::timeout(
                        std::time::Duration::from_secs(12),
                        yt.get_watch_next(&video_id),
                    )
                    .await
                    {
                        Ok(res) => res.map_err(|e| anyhow::anyhow!("{e}")),
                        Err(_) => Err(anyhow::anyhow!("Timed out fetching watch next")),
                    }
                },
                async {
                    if skip_comments {
                        Err(anyhow::anyhow!("Skipped in Zen Mode"))
                    } else {
                        match tokio::time::timeout(
                            std::time::Duration::from_secs(10),
                            yt.get_comments(&video_id),
                        )
                        .await
                        {
                            Ok(res) => res.map_err(|e| anyhow::anyhow!("{e}")),
                            Err(_) => Err(anyhow::anyhow!("Timed out fetching comments")),
                        }
                    }
                }
            );

            let mut player =
                info_res.map_err(|e| anyhow::anyhow!("Failed to load video info: {e}"))?;
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let playback_cpn = format!("{nanos:016x}");
            let watchtime_url = player
                .playback_tracking
                .as_ref()
                .and_then(|pt| pt.videostats_watchtime_url.as_ref())
                .and_then(|u| u.base_url.as_ref())
                .map(|u| u.replace("https://s.", "https://www."));
            if sync_history && cookie_lock.read().await.is_some() {
                if let Some(stats_url) = player
                    .playback_tracking
                    .as_ref()
                    .and_then(|pt| pt.videostats_playback_url.as_ref())
                    .and_then(|u| u.base_url.as_ref())
                    .map(|u| u.replace("https://s.", "https://www."))
                {
                    let _ = innertube_rs::Actions::stats(
                        &yt.session,
                        &stats_url,
                        innertube_rs::constants::clients::WEB_NAME,
                        innertube_rs::constants::clients::WEB_VERSION,
                        &[
                            ("cpn", playback_cpn.clone()),
                            ("fmt", "251".to_string()),
                            ("rtn", "0".to_string()),
                            ("rt", "0".to_string()),
                        ],
                    )
                    .await;
                }
            }
            // Prefer anonymous streaming_data for mpv compatibility when available
            if let Some(anon_p) = anon_info_res {
                if anon_p.streaming_data.is_some() {
                    player.streaming_data = anon_p.streaming_data;
                }
            }
            let details = player.video_details.clone();

            let title = details
                .as_ref()
                .map(|d| d.title.clone())
                .unwrap_or_else(|| "Untitled video".to_string());
            let author = details
                .as_ref()
                .map(|d| d.author.clone())
                .unwrap_or_else(|| "Unknown channel".to_string());
            let channel_id = details
                .as_ref()
                .map(|d| d.channel_id.clone())
                .unwrap_or_default();
            let description = details
                .as_ref()
                .and_then(|d| d.short_description.clone())
                .unwrap_or_default();
            let view_count = details.as_ref().and_then(|d| d.view_count.clone());
            let duration_seconds = details
                .as_ref()
                .and_then(|d| d.length_seconds.parse::<u64>().ok())
                .unwrap_or(0);
            let is_live = details
                .as_ref()
                .is_some_and(|d| d.is_live.unwrap_or(false));

            let mut stream_options = Vec::new();
            let mut audio_tracks: Vec<AudioTrackOption> = Vec::new();
            let mut audio_url = None;

            if !has_cached_streams {
            let mut hls_url_opt = if is_live {
                player
                    .streaming_data
                    .as_ref()
                    .and_then(|s| s.hls_manifest_url.clone())
            } else {
                None
            };
            if is_live && hls_url_opt.is_none() {
                let hls_yt = anon_yt_opt.as_ref().unwrap_or(&yt);
                hls_url_opt = resolve_live_hls_url(hls_yt, &video_id).await;
            }
            if is_live {
                if let Some(hls_url) = hls_url_opt {
                    tracing::info!(video_id = %video_id, "Using HLS manifest for live stream");
                    stream_options.push(StreamOption {
                        label: "Live (Auto)".to_string(),
                        url: hls_url,
                        height: 1080,
                        is_muxed: true,
                    });
                }
            }

            if let Some(streaming) = &player.streaming_data {
                let mut adaptive = streaming.adaptive_formats.clone();
                adaptive.sort_by_key(|f| std::cmp::Reverse(f.height.unwrap_or(0)));

                for fmt in &adaptive {
                    if fmt.is_video_only() {
                        if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                            fmt,
                            &yt.player.decipherer,
                            yt.session.po_token.as_deref(),
                            None,
                        ) {
                            let height = fmt.height.unwrap_or(0);
                            let label = fmt
                                .quality_label
                                .clone()
                                .unwrap_or_else(|| format!("{height}p"));
                            if !stream_options.iter().any(|o: &StreamOption| o.label == label) {
                                stream_options.push(StreamOption {
                                    label,
                                    url,
                                    height,
                                    is_muxed: false,
                                });
                            }
                        }
                    } else if fmt.is_audio_only() {
                        if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                            fmt,
                            &yt.player.decipherer,
                            yt.session.po_token.as_deref(),
                            None,
                        ) {
                            let (label, is_default) = match &fmt.audio_track {
                                Some(t) => (t.display_name.clone(), t.audio_is_default),
                                None => ("Original".to_string(), true),
                            };
                            if !audio_tracks.iter().any(|a| a.label == label) {
                                audio_tracks.push(AudioTrackOption {
                                    label,
                                    url: url.clone(),
                                    is_default,
                                });
                            }
                            if audio_url.is_none() || is_default {
                                audio_url = Some(url);
                            }
                        }
                    }
                }

                for fmt in &streaming.formats {
                    if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                        fmt,
                        &yt.player.decipherer,
                        yt.session.po_token.as_deref(),
                        None,
                    ) {
                        let height = fmt.height.unwrap_or(0);
                        let label = fmt
                            .quality_label
                            .clone()
                            .unwrap_or_else(|| format!("{height}p"));
                        if !stream_options.iter().any(|o| o.label == label) {
                            stream_options.push(StreamOption {
                                label,
                                url,
                                height,
                                is_muxed: true,
                            });
                        }
                    }
                }
            }

            if stream_options.iter().all(|o| o.height <= 360) {
                if let Ok(anon_yt) = Self::innertube_anon(&anon_lock).await {
                    if let Ok(anon_player) = anon_yt.get_video_info(&video_id).await {
                        if let Some(streaming) = &anon_player.streaming_data {
                            let mut adaptive = streaming.adaptive_formats.clone();
                            adaptive.sort_by_key(|f| std::cmp::Reverse(f.height.unwrap_or(0)));
                            for fmt in &adaptive {
                                if fmt.is_video_only() {
                                    if let Ok(url) =
                                        innertube_rs::endpoints::player::resolve_stream_url_full(
                                            fmt,
                                            &anon_yt.player.decipherer,
                                            anon_yt.session.po_token.as_deref(),
                                            None,
                                        )
                                    {
                                        let height = fmt.height.unwrap_or(0);
                                        let label = fmt
                                            .quality_label
                                            .clone()
                                            .unwrap_or_else(|| format!("{height}p"));
                                        if !stream_options
                                            .iter()
                                            .any(|o: &StreamOption| o.label == label)
                                        {
                                            stream_options.push(StreamOption {
                                                label,
                                                url,
                                                height,
                                                is_muxed: false,
                                            });
                                        }
                                    }
                                } else if fmt.is_audio_only() {
                                    if let Ok(url) =
                                        innertube_rs::endpoints::player::resolve_stream_url_full(
                                            fmt,
                                            &anon_yt.player.decipherer,
                                            anon_yt.session.po_token.as_deref(),
                                            None,
                                        )
                                    {
                                        let (label, is_default) = match &fmt.audio_track {
                                            Some(t) => (t.display_name.clone(), t.audio_is_default),
                                            None => ("Original".to_string(), true),
                                        };
                                        if !audio_tracks.iter().any(|a| a.label == label) {
                                            audio_tracks.push(AudioTrackOption {
                                                label,
                                                url: url.clone(),
                                                is_default,
                                            });
                                        }
                                        if audio_url.is_none() || is_default {
                                            audio_url = Some(url);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if stream_options.iter().all(|o| o.height <= 360) {
                for client_name in ["IOS", "ANDROID_VR", "MWEB", "WEB"] {
                    let opts = GetVideoInfoOptions {
                        client: Some(client_name.to_string()),
                        ..Default::default()
                    };
                    if let Ok(extra) = yt.get_basic_info(&video_id, Some(&opts)).await {
                        if let Some(streaming) = &extra.player_response.streaming_data {
                            let mut adaptive = streaming.adaptive_formats.clone();
                            adaptive.sort_by_key(|f| std::cmp::Reverse(f.height.unwrap_or(0)));
                            for fmt in &adaptive {
                                if fmt.is_video_only() {
                                    if let Ok(url) =
                                        innertube_rs::endpoints::player::resolve_stream_url_full(
                                            fmt,
                                            &yt.player.decipherer,
                                            yt.session.po_token.as_deref(),
                                            None,
                                        )
                                    {
                                        let height = fmt.height.unwrap_or(0);
                                        let label = fmt
                                            .quality_label
                                            .clone()
                                            .unwrap_or_else(|| format!("{height}p"));
                                        if !stream_options
                                            .iter()
                                            .any(|o: &StreamOption| o.label == label)
                                        {
                                            stream_options.push(StreamOption {
                                                label,
                                                url,
                                                height,
                                                is_muxed: false,
                                            });
                                        }
                                    }
                                } else if fmt.is_audio_only() && audio_url.is_none() {
                                    if let Ok(url) =
                                        innertube_rs::endpoints::player::resolve_stream_url_full(
                                            fmt,
                                            &yt.player.decipherer,
                                            yt.session.po_token.as_deref(),
                                            None,
                                        )
                                    {
                                        audio_url = Some(url);
                                    }
                                }
                            }
                        }
                        if stream_options.iter().any(|o| o.height >= 720) {
                            break;
                        }
                    }
                }
            }
            } else if let Some(streaming) = &player.streaming_data {
                for fmt in &streaming.adaptive_formats {
                    if fmt.is_audio_only() {
                        if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                            fmt,
                            &yt.player.decipherer,
                            yt.session.po_token.as_deref(),
                            None,
                        ) {
                            let (label, is_default) = match &fmt.audio_track {
                                Some(t) => (t.display_name.clone(), t.audio_is_default),
                                None => ("Original".to_string(), true),
                            };
                            if !audio_tracks.iter().any(|a| a.label == label) {
                                audio_tracks.push(AudioTrackOption {
                                    label,
                                    url,
                                    is_default,
                                });
                            }
                        }
                    }
                }
            }

            let app_lang = detect_app_language();
            // Re-check stream_cache after metadata fetches so we never hand back URLs invalidated
            // by fast_stream during the metadata wait.
            let still_cached = if has_cached_streams {
                Self::get_cached_streams(&stream_cache, &video_id)
            } else {
                None
            };
            let mut audio_from_verified_source = false;
            if let Some((cached_opts, cached_audio)) = still_cached {
                stream_options = cached_opts;
                if cached_audio.is_some() {
                    audio_url = cached_audio.clone();
                    audio_from_verified_source = true;
                    if audio_tracks.is_empty() {
                        if let Some(au) = cached_audio {
                            audio_tracks.push(AudioTrackOption {
                                label: "Original".to_string(),
                                url: au,
                                is_default: true,
                            });
                        }
                    }
                }
            } else if let Some((cached_opts, cached_audio)) =
                Self::get_cached_streams(&stream_cache, &video_id)
            {
                stream_options = cached_opts;
                if cached_audio.is_some() {
                    audio_url = cached_audio.clone();
                    audio_from_verified_source = true;
                    if audio_tracks.is_empty() {
                        if let Some(au) = cached_audio {
                            audio_tracks.push(AudioTrackOption {
                                label: "Original".to_string(),
                                url: au,
                                is_default: true,
                            });
                        }
                    }
                }
            } else if self.is_ytdlp_primary() {
                let mut verified = false;
                if let Some((fb_opts, fb_audio)) = resolve_via_ytdlp(&self.http, &video_id).await {
                    stream_options = fb_opts;
                    audio_tracks.clear();
                    audio_url = fb_audio.clone();
                    audio_from_verified_source = fb_audio.is_some();
                    if let Some(au) = fb_audio {
                        audio_tracks.push(AudioTrackOption {
                            label: "Original".to_string(),
                            url: au,
                            is_default: true,
                        });
                    }
                    verified = true;
                } else if self.stream_resolver_mode() != StreamResolverMode::YtdlpOnly {
                    if let Some((fb_opts, fb_audio)) = resolve_fallback_streams_async(
                        &anon_lock,
                        &self.http,
                        &video_id,
                        Some(&last_client_lock),
                        true,
                    )
                    .await
                    {
                        stream_options = fb_opts;
                        audio_tracks.clear();
                        audio_url = fb_audio.clone();
                        audio_from_verified_source = fb_audio.is_some();
                        if let Some(au) = fb_audio {
                            audio_tracks.push(AudioTrackOption {
                                label: "Original".to_string(),
                                url: au,
                                is_default: true,
                            });
                        }
                        verified = true;
                    }
                }
                if verified {
                    Self::put_cached_streams(&stream_cache, video_id.clone(), &stream_options, &audio_url);
                }
            } else {
                if let Some(preferred) = pick_preferred_audio_track(&audio_tracks, &app_lang) {
                    audio_url = Some(preferred.url.clone());
                }
                stream_options.sort_by_key(|o| std::cmp::Reverse(o.height));
                // Verify the target playable video & audio streams (both HD and 360p) are reachable (200/206);
                // if 403 or unreachable, try any alternate audio track URL or refresh via fallback clients / yt-dlp.
                let mut verified = verify_playable_streams(&self.http, &stream_options, &audio_url).await;
                if !verified && audio_tracks.len() > 1 {
                    for alt in &audio_tracks {
                        if Some(&alt.url) == audio_url.as_ref() {
                            continue;
                        }
                        let candidate_audio = Some(alt.url.clone());
                        if verify_playable_streams(&self.http, &stream_options, &candidate_audio).await {
                            audio_url = candidate_audio;
                            verified = true;
                            break;
                        }
                    }
                }
                if !verified {
                    let allow_ytdlp = self.stream_resolver_mode() != StreamResolverMode::InnertubeOnly;
                    if let Some((fb_opts, fb_audio)) = resolve_fallback_streams_async(
                        &anon_lock,
                        &self.http,
                        &video_id,
                        Some(&last_client_lock),
                        allow_ytdlp,
                    )
                    .await
                    {
                        stream_options = fb_opts;
                        audio_tracks.clear();
                        audio_url = fb_audio.clone();
                        audio_from_verified_source = fb_audio.is_some();
                        if let Some(au) = fb_audio {
                            audio_tracks.push(AudioTrackOption {
                                label: "Original".to_string(),
                                url: au,
                                is_default: true,
                            });
                        }
                        verified = true;
                    }
                }
                if verified {
                    audio_from_verified_source = audio_url.is_some();
                    Self::put_cached_streams(&stream_cache, video_id.clone(), &stream_options, &audio_url);
                }
            }
            tracing::info!(
                video_id = %video_id,
                qualities = ?stream_options.iter().map(|s| &s.label).collect::<Vec<_>>(),
                has_audio = audio_url.is_some(),
                "Resolved watch stream options"
            );

            if stream_options.is_empty() {
                let filter = FormatFilter {
                    format_type: FormatType::AudioVideo,
                    quality: QualityPreference::Highest,
                    container: None,
                };
                if let Ok(url) = yt.get_stream_url(&video_id, &filter).await {
                    stream_options.push(StreamOption {
                        label: "Auto".to_string(),
                        url,
                        height: 720,
                        is_muxed: true,
                    });
                }
            }

            if audio_url.is_none() {
                let audio_filter = FormatFilter {
                    format_type: FormatType::AudioOnly,
                    quality: QualityPreference::Highest,
                    container: None,
                };
                audio_url = yt.get_stream_url(&video_id, &audio_filter).await.ok();
            }

            if !audio_from_verified_source {
                if let Some(preferred) = pick_preferred_audio_track(&audio_tracks, &app_lang) {
                    audio_url = Some(preferred.url.clone());
                }
            }

            // Prefer muxed AudioVideo if no separate audio_url could be resolved,
            // otherwise prefer crisp 720p/1080p stream + separate audio-add.
            let selected_video_url = if audio_url.is_some() {
                stream_options
                    .iter()
                    .find(|s| s.height <= 1080 && s.height >= 480)
                    .or_else(|| stream_options.first())
                    .map(|s| s.url.clone())
            } else {
                stream_options
                    .iter()
                    .find(|s| s.is_muxed)
                    .or_else(|| stream_options.first())
                    .map(|s| s.url.clone())
            };

            let (author_avatar, related_videos, next_cont_token) = match next_res {
                Ok(next) => {
                    let avatar = next.current_author_avatar.map(|u| normalize_url(&u));
                    if skip_up_next {
                        (avatar, Vec::new(), None)
                    } else {
                        let cont = next.continuation_token;
                        let related = map_and_dedupe_related_videos(next.related_videos, &video_id);
                        (avatar, related, cont)
                    }
                }
                Err(_) => (None, Vec::new(), None),
            };

            let up_next_continuation = next_cont_token;

            let (comments, total_comments_text) = match comments_res {
                Ok(c) => parse_comments_page(c),
                Err(_) => (Vec::new(), None),
            };

            let mut caption_tracks: Vec<CaptionTrackOption> = Vec::new();
            if let Ok(val) = serde_json::to_value(&player) {
                if let Ok(tracks) =
                    innertube_rs::endpoints::transcript::extract_caption_tracks_from_player(&val)
                {
                    caption_tracks = tracks
                        .into_iter()
                        .map(|t| CaptionTrackOption {
                            language_code: t.language_code,
                            name: t.name,
                            base_url: t.base_url,
                        })
                        .collect();
                }
            }
            if caption_tracks.is_empty() {
                if let Ok(anon_yt) = Self::innertube_anon(&anon_lock).await {
                    if let Ok(Ok(tracks)) = tokio::time::timeout(
                        std::time::Duration::from_secs(3),
                        anon_yt.get_transcript_tracks(&video_id),
                    )
                    .await
                    {
                        caption_tracks = tracks
                            .into_iter()
                            .map(|t| CaptionTrackOption {
                                language_code: t.language_code,
                                name: t.name,
                                base_url: t.base_url,
                            })
                            .collect();
                    }
                }
            }

            let preferred_track = pick_preferred_caption_track(&caption_tracks, &app_lang);

            let cookie_str = cookie_lock.read().await.clone();
            let mut captions = if let Some(track) = preferred_track {
                match fetch_json3_captions(&self.http, &track.base_url, cookie_str.as_deref()).await
                {
                    Ok(c) => c,
                    Err(e) => {
                        tracing::warn!(
                            video_id = %video_id,
                            lang = %track.language_code,
                            name = %track.name,
                            "fetch_json3_captions failed: {e}"
                        );
                        Vec::new()
                    }
                }
            } else {
                Vec::new()
            };
            if captions.is_empty() {
                if let Some(track) = preferred_track {
                    let mut url = track.base_url.clone();
                    if url.starts_with('/') {
                        url = format!("https://www.youtube.com{url}");
                    }
                    if !url.contains("fmt=") {
                        url = if url.contains('?') {
                            format!("{url}&fmt=json3")
                        } else {
                            format!("{url}?fmt=json3")
                        };
                    }
                    if let Ok(Ok(resp)) = tokio::time::timeout(
                        std::time::Duration::from_secs(3),
                        yt.session.http_client.get(&url).send(),
                    )
                    .await
                    {
                        if let Ok(body) = resp.text().await {
                            if let Ok(tr) =
                                innertube_rs::endpoints::transcript::parse_transcript_response(
                                    &video_id,
                                    &track.language_code,
                                    &body,
                                )
                            {
                                captions = tr
                                    .segments
                                    .into_iter()
                                    .map(|s| CaptionCue {
                                        start_ms: s.start_ms,
                                        end_ms: s.end_ms.max(s.start_ms + 1500),
                                        text: s.text,
                                    })
                                    .collect();
                            }
                        }
                    }
                }
            }
            if captions.is_empty() && !caption_tracks.is_empty() {
                if let Ok(anon_yt) = Self::innertube_anon(&anon_lock).await {
                    if let Ok(Ok(anon_tracks)) = tokio::time::timeout(
                        std::time::Duration::from_secs(3),
                        anon_yt.get_transcript_tracks(&video_id),
                    )
                    .await
                    {
                        let mapped: Vec<CaptionTrackOption> = anon_tracks
                            .into_iter()
                            .map(|t| CaptionTrackOption {
                                language_code: t.language_code,
                                name: t.name,
                                base_url: t.base_url,
                            })
                            .collect();
                        if let Some(best) = pick_preferred_caption_track(&mapped, &app_lang) {
                            captions = fetch_json3_captions(&self.http, &best.base_url, None)
                                .await
                                .unwrap_or_default();
                        }
                    }
                }
            }

            let data = WatchData {
                detail: VideoDetail {
                    video_id: video_id.clone(),
                    title,
                    author,
                    channel_id,
                    author_avatar,
                    view_count,
                    published_date: None,
                    like_count: None,
                    like_count_text: None,
                    description,
                    duration_seconds,
                    is_live,
                },
                stream_options,
                selected_video_url,
                audio_url,
                audio_tracks,
                related_videos,
                up_next_continuation,
                comments,
                total_comments_text,
                caption_tracks,
                captions,
                chapters: Vec::new(),
                watchtime_url,
                playback_cpn,
            };
            if !skip_comments && !skip_up_next {
                Self::put_cached_watch(&watch_cache, video_id, &data);
            }
            Ok(data)
        })
    }

    pub fn create_comment_blocking(&self, video_id: String, text: String) -> Result<String> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            if cookie_lock.read().await.is_none() {
                return Err(anyhow::anyhow!("Sign in required to comment"));
            }
            let client = Self::innertube(&client_lock, &cookie_lock).await?;
            let res = client.create_comment(&video_id, &text).await?;
            if !res.success {
                return Err(anyhow::anyhow!("Failed to post comment"));
            }
            Ok(res.comment_id.unwrap_or_else(|| {
                format!(
                    "local-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0)
                )
            }))
        })
    }

    pub fn like_comment_blocking(
        &self,
        video_id: String,
        comment_id: String,
        like: bool,
    ) -> Result<()> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            if cookie_lock.read().await.is_none() {
                return Err(anyhow::anyhow!("Sign in required to like comments"));
            }
            let client = Self::innertube(&client_lock, &cookie_lock).await?;
            let action_type = if like { 4 } else { 5 };
            let encoded = innertube_rs::utils::proto::encode_comment_action_params(
                action_type,
                &innertube_rs::utils::proto::CommentActionParamsArgs {
                    comment_id: Some(comment_id),
                    video_id: Some(video_id),
                    ..Default::default()
                },
            )?;
            let payload = serde_json::json!({
                "actions": [encoded],
            });
            let resp = client
                .session
                .post_innertube("/comment/perform_comment_action", payload)
                .await?;
            if !resp.status().is_success() {
                return Err(anyhow::anyhow!(
                    "Comment like failed (HTTP {})",
                    resp.status()
                ));
            }
            Ok::<(), anyhow::Error>(())
        })
    }

    pub fn reply_to_comment_blocking(
        &self,
        video_id: String,
        comment_id: String,
        text: String,
    ) -> Result<String> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            if cookie_lock.read().await.is_none() {
                return Err(anyhow::anyhow!("Sign in required to reply"));
            }
            let client = Self::innertube(&client_lock, &cookie_lock).await?;
            let cont = innertube_rs::utils::proto::encode_comments_section_params(
                &video_id,
                innertube_rs::models::comments::PostCommentSort::TopComments,
                Some(&comment_id),
            )?;
            let next_resp = client
                .session
                .post_innertube(
                    "/next",
                    serde_json::json!({
                        "continuation": cont,
                        "contentCheckOk": true,
                        "racyCheckOk": true,
                    }),
                )
                .await?;
            let next_val: serde_json::Value = next_resp.json().await?;
            let create_reply_params = find_json_string_field(&next_val, "createReplyParams")
                .ok_or_else(|| {
                    anyhow::anyhow!("Could not resolve reply parameters for this comment")
                })?;

            let resp = client
                .session
                .post_innertube(
                    "/comment/create_comment_reply",
                    serde_json::json!({
                        "commentText": text,
                        "createReplyParams": create_reply_params,
                    }),
                )
                .await?;
            if !resp.status().is_success() {
                return Err(anyhow::anyhow!(
                    "Comment reply failed (HTTP {})",
                    resp.status()
                ));
            }
            let val: serde_json::Value = resp.json().await.unwrap_or_default();
            let reply_id = find_json_string_field(&val, "commentId").unwrap_or_else(|| {
                format!(
                    "reply-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0)
                )
            });
            Ok(reply_id)
        })
    }

    pub fn fetch_comment_replies_blocking(
        &self,
        continuation_token: String,
    ) -> Result<Vec<CommentItem>> {
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let payload = serde_json::json!({
                "continuation": continuation_token,
                "contentCheckOk": true,
                "racyCheckOk": true,
            });
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let raw = Self::post_next_json_with_fallback(&yt, &anon_lock, payload).await?;
            let replies = parse_comment_replies_json(&raw);
            tracing::info!(count = replies.len(), "Fetched comment replies");
            Ok(replies)
        })
    }

    async fn post_next_json_with_fallback(
        yt: &innertube_rs::Innertube,
        anon_lock: &tokio::sync::RwLock<Option<Arc<innertube_rs::Innertube>>>,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value> {
        match yt.session.post_innertube("/next", payload.clone()).await {
            Ok(resp) if resp.status().is_success() => resp
                .json()
                .await
                .map_err(|e| anyhow::anyhow!("Replies JSON error: {e}")),
            _ => {
                let anon = Self::innertube_anon(anon_lock).await?;
                anon.session
                    .post_innertube("/next", payload)
                    .await?
                    .json()
                    .await
                    .map_err(|e| anyhow::anyhow!("Replies JSON error: {e}"))
            }
        }
    }

    pub fn fetch_comment_replies_for_comment_blocking(
        &self,
        video_id: String,
        comment_id: String,
    ) -> Result<Vec<CommentItem>> {
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let res = match innertube_rs::endpoints::comments::get_comments_with_options(
                &yt.session,
                &video_id,
                None,
                Some(&comment_id),
                None,
            )
            .await
            {
                Ok(r) => Some(r),
                Err(_) => {
                    let anon = Self::innertube_anon(&anon_lock).await?;
                    innertube_rs::endpoints::comments::get_comments_with_options(
                        &anon.session,
                        &video_id,
                        None,
                        Some(&comment_id),
                        None,
                    )
                    .await
                    .ok()
                }
            };
            let thread = res.and_then(|r| {
                r.comments
                    .into_iter()
                    .find(|t| t.comment.comment_id == comment_id)
            });
            let mut reply_token = None;
            if let Some(t) = thread {
                if !t.replies.is_empty() {
                    return Ok(t
                        .replies
                        .into_iter()
                        .map(|r| CommentItem {
                            id: r.comment_id,
                            author: r.author_name,
                            avatar_url: r.author_thumbnail.map(|u| normalize_url(&u)),
                            text: r.text,
                            published_time: r.published_time,
                            like_count: r.like_count_text,
                            is_pinned: r.is_pinned,
                            reply_count: 0,
                            reply_continuation_token: None,
                            replies: Vec::new(),
                        })
                        .collect());
                }
                reply_token = t
                    .comment
                    .reply_continuation_token
                    .or(t.replies_continuation_token);
            }
            if reply_token.is_none() {
                if let Ok(sec_tok) = innertube_rs::utils::proto::encode_comments_section_params(
                    &video_id,
                    Default::default(),
                    Some(&comment_id),
                ) {
                    let sec_payload = serde_json::json!({
                        "continuation": sec_tok,
                        "contentCheckOk": true,
                        "racyCheckOk": true,
                    });
                    if let Ok(sec_raw) =
                        Self::post_next_json_with_fallback(&yt, &anon_lock, sec_payload).await
                    {
                        reply_token =
                            extract_reply_continuation_from_next_json(&sec_raw, &comment_id);
                    }
                }
            }
            let Some(tok) = reply_token else {
                return Ok(Vec::new());
            };
            let payload = serde_json::json!({
                "continuation": tok,
                "contentCheckOk": true,
                "racyCheckOk": true,
            });
            let raw = Self::post_next_json_with_fallback(&yt, &anon_lock, payload).await?;
            let replies = parse_comment_replies_json(&raw);
            tracing::info!(count = replies.len(), "Fetched comment replies");
            Ok(replies)
        })
    }

    async fn fetch_live_chat_page_async(
        yt: &innertube_rs::Innertube,
        continuation_token: &str,
    ) -> Result<LiveChatBatch> {
        let resp = yt
            .session
            .post_innertube(
                "/live_chat/get_live_chat",
                serde_json::json!({ "continuation": continuation_token }),
            )
            .await?;
        let raw: serde_json::Value = resp.json().await?;
        let parsed = innertube_rs::endpoints::live_chat::parse_live_chat_response(&raw)?;

        let send_params = raw
            .pointer("/continuationContents/liveChatContinuation/actionPanel/liveChatMessageInputRenderer/sendButton/buttonRenderer/serviceEndpoint/sendLiveChatMessageEndpoint/params")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or_else(|| {
                raw.pointer("/continuationContents/liveChatContinuation/actionPanel")
                    .and_then(|ap| find_json_string_field(ap, "params"))
            });

        let messages = parse_live_chat_items_from_raw(&raw);

        Ok(LiveChatBatch {
            messages,
            continuation_token: parsed.continuation_token,
            poll_timeout_ms: parsed.poll_timeout_ms.clamp(1000, 15000),
            send_params,
        })
    }

    pub fn fetch_live_chat_initial_blocking(
        &self,
        video_id: String,
    ) -> Result<Option<LiveChatBatch>> {
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let token = match yt.get_live_chat_token(&video_id).await {
                Ok(Some(t)) => Some(t),
                Ok(None) => None,
                Err(_) => {
                    let anon = Self::innertube_anon(&anon_lock).await?;
                    anon.get_live_chat_token(&video_id).await.ok().flatten()
                }
            };
            let Some(tok) = token else {
                return Ok(None);
            };
            let batch = match Self::fetch_live_chat_page_async(&yt, &tok).await {
                Ok(b) => b,
                Err(_) => {
                    let anon = Self::innertube_anon(&anon_lock).await?;
                    Self::fetch_live_chat_page_async(&anon, &tok).await?
                }
            };
            Ok(Some(batch))
        })
    }

    pub fn fetch_live_chat_poll_blocking(
        &self,
        continuation_token: String,
    ) -> Result<LiveChatBatch> {
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            match Self::fetch_live_chat_page_async(&yt, &continuation_token).await {
                Ok(b) => Ok(b),
                Err(_) => {
                    let anon = Self::innertube_anon(&anon_lock).await?;
                    Self::fetch_live_chat_page_async(&anon, &continuation_token).await
                }
            }
        })
    }

    pub fn mark_not_interested_blocking(
        &self,
        video_id: String,
        source_video_id: Option<String>,
    ) -> Result<bool> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let has_cookie = cookie_lock
                .read()
                .await
                .as_deref()
                .is_some_and(|c| !c.trim().is_empty());
            if !has_cookie {
                return Ok(false);
            }
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let mut token = None;
            if let Some(src_vid) = source_video_id.as_deref() {
                if let Ok(resp) = yt
                    .session
                    .post_innertube("/next", serde_json::json!({ "videoId": src_vid }))
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(raw) = resp.json::<serde_json::Value>().await {
                            token = find_not_interested_feedback_token(&raw, &video_id);
                        }
                    }
                }
            }
            if token.is_none() {
                if let Ok(resp) = yt
                    .session
                    .post_innertube(
                        "/browse",
                        serde_json::json!({ "browseId": "FEwhat_to_watch" }),
                    )
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(raw) = resp.json::<serde_json::Value>().await {
                            token = find_not_interested_feedback_token(&raw, &video_id);
                        }
                    }
                }
            }
            if token.is_none() {
                if let Ok(resp) = yt
                    .session
                    .post_innertube("/next", serde_json::json!({ "videoId": video_id }))
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(raw) = resp.json::<serde_json::Value>().await {
                            token = find_not_interested_feedback_token(&raw, &video_id);
                        }
                    }
                }
            }
            let Some(tok) = token else {
                return Ok(false);
            };
            let resp = yt
                .session
                .post_innertube(
                    "/feedback",
                    serde_json::json!({
                        "feedbackTokens": [tok],
                        "isFeedbackTokenUnencrypted": false,
                    }),
                )
                .await?;
            Ok(resp.status().is_success())
        })
    }

    pub fn send_live_chat_message_blocking(
        &self,
        send_params: String,
        text: String,
        client_message_id: String,
    ) -> Result<Option<LiveChatItem>> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let has_cookie = cookie_lock
                .read()
                .await
                .as_deref()
                .is_some_and(|c| !c.trim().is_empty());
            if !has_cookie {
                return Err(anyhow::anyhow!(
                    "Sign in to send messages in Live Chat"
                ));
            }
            let client = Self::innertube(&client_lock, &cookie_lock).await?;
            let resp = client
                .session
                .post_innertube(
                    "/live_chat/send_message",
                    serde_json::json!({
                        "params": send_params,
                        "clientMessageId": client_message_id,
                        "richMessage": {
                            "textSegments": [{ "text": text }]
                        }
                    }),
                )
                .await?;
            if !resp.status().is_success() {
                return Err(anyhow::anyhow!(
                    "Failed to send live chat message (HTTP {})",
                    resp.status()
                ));
            }
            let server_item = resp
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|raw| parse_live_chat_items_from_raw(&raw).into_iter().next());
            Ok(server_item)
        })
    }

    pub fn fetch_channel_page_blocking(&self, channel_id: String) -> Result<ChannelPageData> {
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let (about_res, videos_res) = tokio::join!(
                yt.get_channel_about(&channel_id),
                yt.get_channel_videos(&channel_id, None)
            );
            let about = match about_res {
                Ok(a) => a,
                Err(_) => {
                    let anon = Self::innertube_anon(&anon_lock).await?;
                    anon.get_channel_about(&channel_id).await?
                }
            };
            let vids_resp = match videos_res {
                Ok(v) => v,
                Err(_) => {
                    let anon = Self::innertube_anon(&anon_lock).await?;
                    anon.get_channel_videos(&channel_id, None).await?
                }
            };
            let avatar_url = about.avatar.map(|u| normalize_url(&u));
            let banner_url = about.banner.map(|u| normalize_url(&u));
            let author_name = about.title.clone();
            let videos = vids_resp
                .videos
                .into_iter()
                .filter(|v| !v.video_id.is_empty())
                .map(|v| VideoSummary {
                    thumbnail_url: v
                        .thumbnail
                        .map(|u| normalize_url(&u))
                        .or_else(|| Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", v.video_id))),
                    video_id: v.video_id,
                    title: v.title,
                    author: author_name.clone(),
                    channel_id: Some(channel_id.clone()),
                    duration: v.duration,
                    view_count: v.views,
                    published_time: v.published_time,
                    avatar_url: avatar_url.clone(),
                    is_live: false,
                })
                .collect();

            Ok(ChannelPageData {
                channel_id,
                title: about.title,
                description: about.description,
                subscriber_count: about.subscriber_count,
                video_count: about.video_count,
                custom_url: about.custom_url,
                avatar_url,
                banner_url,
                videos,
                continuation_token: vids_resp.continuation_token,
            })
        })
    }

    pub fn fetch_channel_videos_continuation_blocking(
        &self,
        channel_id: String,
        author: String,
        avatar_url: Option<String>,
        token: String,
    ) -> Result<(Vec<VideoSummary>, Option<String>)> {
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let vids_resp = match yt.get_channel_videos(&channel_id, Some(&token)).await {
                Ok(v) => v,
                Err(_) => {
                    let anon = Self::innertube_anon(&anon_lock).await?;
                    anon.get_channel_videos(&channel_id, Some(&token)).await?
                }
            };
            let videos = vids_resp
                .videos
                .into_iter()
                .filter(|v| !v.video_id.is_empty())
                .map(|v| VideoSummary {
                    thumbnail_url: v
                        .thumbnail
                        .map(|u| normalize_url(&u))
                        .or_else(|| Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", v.video_id))),
                    video_id: v.video_id,
                    title: v.title,
                    author: author.clone(),
                    channel_id: Some(channel_id.clone()),
                    duration: v.duration,
                    view_count: v.views,
                    published_time: v.published_time,
                    avatar_url: avatar_url.clone(),
                    is_live: false,
                })
                .collect();
            Ok((videos, vids_resp.continuation_token))
        })
    }

    pub fn fetch_up_next_more_blocking(
        &self,
        video_id: String,
        next_token: Option<String>,
    ) -> Result<(Vec<VideoSummary>, Option<String>)> {
        let Some(token) = next_token.filter(|t| !t.trim().is_empty()) else {
            return Ok((Vec::new(), None));
        };
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let payload = serde_json::json!({
                "contentCheckOk": true,
                "racyCheckOk": true,
                "continuation": token,
            });
            let resp = yt
                .session
                .post_innertube("/next", payload)
                .await
                .map_err(|e| anyhow::anyhow!("Failed to fetch more Up Next videos: {e}"))?;
            let raw: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| anyhow::anyhow!("Failed to parse Up Next continuation JSON: {e}"))?;
            Ok(parse_up_next_continuation_json(&video_id, &raw))
        })
    }

    pub fn fetch_captions_track_blocking(
        &self,
        video_id: String,
        language_code: String,
        base_url: String,
    ) -> Result<Vec<CaptionCue>> {
        let http = self.http.clone();
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let cookie = cookie_lock.read().await.clone();
            if let Ok(cues) = fetch_json3_captions(&http, &base_url, cookie.as_deref()).await {
                if !cues.is_empty() {
                    return Ok(cues);
                }
            }
            if let Ok(yt) = Self::innertube(&client_lock, &cookie_lock).await {
                let mut url = base_url.clone();
                if url.starts_with('/') {
                    url = format!("https://www.youtube.com{url}");
                }
                if !url.contains("fmt=") {
                    url = if url.contains('?') {
                        format!("{url}&fmt=json3")
                    } else {
                        format!("{url}?fmt=json3")
                    };
                }
                if let Ok(resp) = yt.session.http_client.get(&url).send().await {
                    if let Ok(body) = resp.text().await {
                        if let Ok(tr) =
                            innertube_rs::endpoints::transcript::parse_transcript_response(
                                &video_id,
                                &language_code,
                                &body,
                            )
                        {
                            let cues: Vec<CaptionCue> = tr
                                .segments
                                .into_iter()
                                .map(|s| CaptionCue {
                                    start_ms: s.start_ms,
                                    end_ms: s.end_ms.max(s.start_ms + 1500),
                                    text: s.text,
                                })
                                .collect();
                            if !cues.is_empty() {
                                return Ok(cues);
                            }
                        }
                    }
                }
                if !video_id.is_empty() {
                    if let Ok(tracks) = yt.get_transcript_tracks(&video_id).await {
                        if let Some(matched) = tracks
                            .iter()
                            .find(|t| t.language_code.eq_ignore_ascii_case(&language_code))
                        {
                            if let Ok(cues) =
                                fetch_json3_captions(&http, &matched.base_url, cookie.as_deref())
                                    .await
                            {
                                if !cues.is_empty() {
                                    return Ok(cues);
                                }
                            }
                        }
                    }
                }
            }
            if !video_id.is_empty() {
                if let Ok(anon_yt) = Self::innertube_anon(&anon_lock).await {
                    if let Ok(tracks) = anon_yt.get_transcript_tracks(&video_id).await {
                        if let Some(matched) = tracks
                            .iter()
                            .find(|t| t.language_code.eq_ignore_ascii_case(&language_code))
                        {
                            if let Ok(cues) =
                                fetch_json3_captions(&http, &matched.base_url, None).await
                            {
                                if !cues.is_empty() {
                                    return Ok(cues);
                                }
                            }
                        }
                    }
                }
            }
            Ok(Vec::new())
        })
    }

    pub fn fetch_fallback_streams_blocking(
        &self,
        video_id: String,
    ) -> Result<(Vec<StreamOption>, Option<String>)> {
        let mode = self.stream_resolver_mode();
        if mode == StreamResolverMode::YtdlpOnly {
            return self.fetch_ytdlp_streams_blocking(video_id);
        }
        let allow_ytdlp = mode != StreamResolverMode::InnertubeOnly;
        let anon_lock = self.anon_client.clone();
        let http = self.http.clone();
        let last_client_lock = self.last_working_client.clone();
        let stream_cache = self.stream_cache.clone();
        self.runtime.block_on(async move {
            let (opts, audio) =
                resolve_fallback_streams_async(&anon_lock, &http, &video_id, Some(&last_client_lock), allow_ytdlp)
                    .await
                    .ok_or_else(|| anyhow::anyhow!("No playable fallback stream URLs available"))?;
            Self::put_cached_streams(&stream_cache, video_id, &opts, &audio);
            Ok((opts, audio))
        })
    }

    pub fn fetch_ytdlp_streams_blocking(
        &self,
        video_id: String,
    ) -> Result<(Vec<StreamOption>, Option<String>)> {
        let http = self.http.clone();
        let stream_cache = self.stream_cache.clone();
        self.runtime.block_on(async move {
            let (opts, audio) = resolve_via_ytdlp(&http, &video_id)
                .await
                .ok_or_else(|| anyhow::anyhow!("yt-dlp could not resolve playable streams"))?;
            Self::put_cached_streams(&stream_cache, video_id, &opts, &audio);
            Ok((opts, audio))
        })
    }

    pub fn captions_to_srt(cues: &[CaptionCue]) -> String {
        fn fmt_ts(ms: u64) -> String {
            let h = ms / 3_600_000;
            let m = (ms % 3_600_000) / 60_000;
            let s = (ms % 60_000) / 1_000;
            let rem = ms % 1_000;
            format!("{h:02}:{m:02}:{s:02},{rem:03}")
        }
        let mut out = String::new();
        for (i, c) in cues.iter().enumerate() {
            let end = c.end_ms.max(c.start_ms + 500);
            out.push_str(&format!(
                "{}\n{} --> {}\n{}\n\n",
                i + 1,
                fmt_ts(c.start_ms),
                fmt_ts(end),
                c.text
            ));
        }
        out
    }

    pub fn fetch_video_comments_blocking(
        &self,
        video_id: String,
    ) -> Result<(Vec<CommentItem>, Option<String>)> {
        let client_lock = self.client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let c = yt.get_comments(&video_id).await?;
            Ok(parse_comments_page(c))
        })
    }

    #[allow(dead_code)]
    pub fn fetch_image_blocking(&self, url: String) -> Result<Arc<RenderImage>> {
        self.fetch_image_with_color_blocking(url).map(|(img, _)| img)
    }

    pub fn fetch_image_with_color_blocking(
        &self,
        url: String,
    ) -> Result<(Arc<RenderImage>, Option<gpui_kit::Hsla>)> {
        self.fetch_image_with_optional_disk_cache(url, None)
    }

    pub fn fetch_or_load_cached_image_with_color_blocking(
        &self,
        url: String,
        cache_path: std::path::PathBuf,
    ) -> Result<(Arc<RenderImage>, Option<gpui_kit::Hsla>)> {
        self.fetch_image_with_optional_disk_cache(url, Some(cache_path))
    }

    fn fetch_image_with_optional_disk_cache(
        &self,
        url: String,
        cache_path: Option<std::path::PathBuf>,
    ) -> Result<(Arc<RenderImage>, Option<gpui_kit::Hsla>)> {
        let cache = self.image_cache.clone();
        let http = self.http.clone();
        self.runtime.block_on(async move {
            {
                let guard = cache.lock().await;
                if let Some(existing) = guard.get(&url) {
                    return Ok(existing.clone());
                }
            }

            if let Some(path) = &cache_path {
                if let Ok(bytes) = std::fs::read(path) {
                    if let Ok(entry) = decode_render_image_with_color(&bytes) {
                        let mut guard = cache.lock().await;
                        guard.insert(url, entry.clone());
                        return Ok(entry);
                    }
                }
            }

            let resp = http
                .get(&url)
                .send()
                .await
                .context("Failed to request image")?
                .error_for_status()
                .context("Image HTTP error")?;
            let bytes = resp.bytes().await.context("Failed to read image bytes")?;

            if let Some(path) = &cache_path {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(path, &bytes);
            }

            let entry = decode_render_image_with_color(&bytes)?;
            let mut guard = cache.lock().await;
            guard.insert(url, entry.clone());
            Ok(entry)
        })
    }

    pub fn fetch_user_playlists_blocking(&self) -> Result<Vec<PlaylistSummary>> {
        self.runtime.block_on(async {
            let client = self
                .client
                .read()
                .await
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Sign in required to load playlists"))?;
            let feed = client.get_playlists().await?;
            Ok(feed
                .playlists
                .into_iter()
                .filter(|p| !p.is_mix && !p.id.is_empty())
                .map(|p| PlaylistSummary {
                    id: p.id,
                    title: p.title,
                    video_count: p.video_count,
                    thumbnail_url: p.thumbnails.thumbnails.last().map(|t| t.url.clone()),
                })
                .collect())
        })
    }

    pub fn fetch_subscriptions_blocking(&self) -> Result<SubscriptionsData> {
        self.runtime.block_on(async {
            let client = self
                .client
                .read()
                .await
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Sign in required to load subscriptions"))?;

            let (feed_res, channels_res) = tokio::join!(
                client.get_subscriptions_feed(),
                client.get_channels_feed(),
            );

            let feed = feed_res?;
            let videos: Vec<VideoSummary> = feed
                .videos
                .into_iter()
                .filter(|v| !v.id.is_empty())
                .map(|v| VideoSummary {
                    video_id: v.id,
                    title: v.title,
                    author: v
                        .author
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "Unknown".to_string()),
                    channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                    duration: v.duration,
                    view_count: v.view_count,
                    published_time: v.published_time,
                    thumbnail_url: v
                        .thumbnails
                        .thumbnails
                        .last()
                        .or_else(|| v.thumbnails.thumbnails.first())
                        .map(|t| normalize_url(&t.url)),
                    avatar_url: v
                        .author
                        .as_ref()
                        .and_then(|a| a.thumbnails.thumbnails.last())
                        .map(|t| normalize_url(&t.url)),
                    is_live: v.is_live,
                })
                .collect();

            let mut avatar_by_channel: HashMap<String, String> = HashMap::new();
            for v in &videos {
                if let (Some(cid), Some(av)) = (&v.channel_id, &v.avatar_url) {
                    avatar_by_channel
                        .entry(cid.clone())
                        .or_insert_with(|| av.clone());
                }
            }

            let mut seen_channels = HashSet::new();
            let mut channels = Vec::new();
            if let Ok(ch_feed) = channels_res {
                for ch in ch_feed.channels {
                    let Some(cid) = ch.id.filter(|id| !id.is_empty()) else {
                        continue;
                    };
                    if !seen_channels.insert(cid.clone()) {
                        continue;
                    }
                    let avatar_url = ch
                        .thumbnail
                        .thumbnails
                        .last()
                        .or_else(|| ch.thumbnail.thumbnails.first())
                        .map(|t| normalize_url(&t.url))
                        .or_else(|| avatar_by_channel.get(&cid).cloned());
                    channels.push(SubscribedChannel {
                        channel_id: cid,
                        title: ch.title,
                        avatar_url,
                        subscriber_count: ch.subscriber_count,
                    });
                }
            }

            // Ensure any channel present in the subscriptions feed is also represented
            for v in &videos {
                if let Some(cid) = &v.channel_id {
                    if seen_channels.insert(cid.clone()) {
                        channels.push(SubscribedChannel {
                            channel_id: cid.clone(),
                            title: v.author.clone(),
                            avatar_url: v.avatar_url.clone(),
                            subscriber_count: None,
                        });
                    }
                }
            }

            Ok(SubscriptionsData {
                channels,
                videos,
                continuation_token: feed.continuation_token,
            })
        })
    }

    pub fn fetch_subscriptions_more_blocking(
        &self,
        continuation_token: String,
    ) -> Result<(Vec<VideoSummary>, Option<String>)> {
        self.runtime.block_on(async {
            let client = self
                .client
                .read()
                .await
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Sign in required to load subscriptions"))?;
            let feed = innertube_rs::endpoints::feed::get_browse_continuation(
                &client.session,
                &continuation_token,
            )
            .await?;
            let videos = feed
                .videos
                .into_iter()
                .filter(|v| !v.id.is_empty())
                .map(|v| VideoSummary {
                    video_id: v.id,
                    title: v.title,
                    author: v
                        .author
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "Unknown".to_string()),
                    channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                    duration: v.duration,
                    view_count: v.view_count,
                    published_time: v.published_time,
                    thumbnail_url: v
                        .thumbnails
                        .thumbnails
                        .last()
                        .or_else(|| v.thumbnails.thumbnails.first())
                        .map(|t| normalize_url(&t.url)),
                    avatar_url: v
                        .author
                        .as_ref()
                        .and_then(|a| a.thumbnails.thumbnails.last())
                        .map(|t| normalize_url(&t.url)),
                    is_live: v.is_live,
                })
                .collect();
            Ok((videos, feed.continuation_token))
        })
    }

    pub fn fetch_playlist_videos_blocking(&self, playlist_id: String) -> Result<Vec<VideoSummary>> {
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let yt = Self::innertube(&client_lock, &cookie_lock).await?;
            let view = match yt.get_playlist(&playlist_id).await {
                Ok(v) => v,
                Err(_) => {
                    let anon = Self::innertube_anon(&anon_lock).await?;
                    anon.get_playlist(&playlist_id).await?
                }
            };
            Ok(view
                .videos
                .into_iter()
                .filter(|v| !v.id.is_empty() && v.is_playable)
                .map(|v| {
                    let thumb = v
                        .thumbnail
                        .or_else(|| Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", v.id)));
                    VideoSummary {
                        video_id: v.id,
                        title: v.title,
                        author: v.author,
                        channel_id: v.author_id,
                        duration: v.duration,
                        view_count: None,
                        published_time: None,
                        thumbnail_url: thumb,
                        avatar_url: None,
                        is_live: false,
                    }
                })
                .collect())
        })
    }

    pub fn add_video_to_playlist_blocking(
        &self,
        playlist_id: String,
        video_id: String,
    ) -> Result<()> {
        self.runtime.block_on(async {
            let client = self
                .client
                .read()
                .await
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Sign in required to save to playlist"))?;
            client.add_to_playlist(&playlist_id, &[&video_id]).await?;
            Ok::<(), anyhow::Error>(())
        })
    }

    pub fn create_playlist_with_video_blocking(
        &self,
        title: String,
        video_id: String,
    ) -> Result<String> {
        self.runtime.block_on(async {
            let client = self
                .client
                .read()
                .await
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Sign in required to create a playlist"))?;
            let res = client
                .create_playlist(&title, Some(&[&video_id]))
                .await?;
            Ok(res.playlist_id.unwrap_or_default())
        })
    }

    pub fn fetch_watch_account_status_blocking(
        &self,
        video_id: String,
    ) -> Result<WatchAccountStatus> {
        let client_lock = self.client.clone();
        let anon_lock = self.anon_client.clone();
        let cookie_lock = self.cookie.clone();
        self.runtime.block_on(async move {
            let signed_in = cookie_lock.read().await.is_some();
            let client = if signed_in {
                Self::innertube(&client_lock, &cookie_lock).await?
            } else {
                Self::innertube_anon(&anon_lock).await?
            };

            let next_payload = serde_json::json!({
                "videoId": video_id,
                "contentCheckOk": true,
                "racyCheckOk": true,
            });
            let (next_res, pl_res) = if signed_in {
                let pl_payload = serde_json::json!({
                    "videoIds": [&video_id],
                });
                let (n, p) = tokio::join!(
                    client.session.post_innertube("/next", next_payload),
                    client
                        .session
                        .post_innertube("/playlist/get_add_to_playlist", pl_payload)
                );
                (n, Some(p))
            } else {
                (client.session.post_innertube("/next", next_payload).await, None)
            };

            let mut status = WatchAccountStatus::default();
            match next_res {
                Ok(resp) => {
                    let http_status = resp.status();
                    match resp.json::<serde_json::Value>().await {
                        Ok(val) => {
                            extract_watch_account_flags(&val, &mut status);
                            status.chapters.sort_by(|a, b| {
                                a.start_secs
                                    .partial_cmp(&b.start_secs)
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            });
                            status.chapters.dedup_by(|a, b| {
                                (a.start_secs - b.start_secs).abs() < 0.5 && a.title == b.title
                            });
                            tracing::info!(
                                video_id = %video_id,
                                http_status = %http_status,
                                is_liked = status.is_liked,
                                is_subscribed = status.is_subscribed,
                                like_count_text = ?status.like_count_text,
                                has_framework_updates = val.get("frameworkUpdates").is_some(),
                                "fetch_watch_account_status /next parsed"
                            );
                        }
                        Err(e) => tracing::warn!(video_id = %video_id, "fetch_watch_account_status /next json error: {e}"),
                    }
                }
                Err(e) => tracing::warn!(video_id = %video_id, "fetch_watch_account_status /next request error: {e}"),
            }
            if let Some(pl_res) = pl_res {
                match pl_res {
                    Ok(resp) => {
                        let http_status = resp.status();
                        match resp.json::<serde_json::Value>().await {
                            Ok(val) => {
                                extract_saved_playlists(&val, &mut status.saved_playlist_ids);
                                tracing::info!(
                                    video_id = %video_id,
                                    http_status = %http_status,
                                    saved_count = status.saved_playlist_ids.len(),
                                    "fetch_watch_account_status /playlist/get_add_to_playlist parsed"
                                );
                            }
                            Err(e) => tracing::warn!(video_id = %video_id, "fetch_watch_account_status /playlist json error: {e}"),
                        }
                    }
                    Err(e) => tracing::warn!(video_id = %video_id, "fetch_watch_account_status /playlist request error: {e}"),
                }
            }
            Ok(status)
        })
    }

    pub fn set_channel_subscription_blocking(
        &self,
        channel_id: String,
        subscribe: bool,
    ) -> Result<()> {
        let client_lock = self.client.clone();
        self.runtime.block_on(async move {
            let client = client_lock
                .read()
                .await
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Sign in required"))?;
            if subscribe {
                client.subscribe(&[&channel_id]).await?;
            } else {
                client.unsubscribe(&[&channel_id]).await?;
            }
            Ok::<(), anyhow::Error>(())
        })
    }

    pub fn set_video_like_blocking(&self, video_id: String, like: bool) -> Result<()> {
        let client_lock = self.client.clone();
        self.runtime.block_on(async move {
            let client = client_lock
                .read()
                .await
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Sign in required"))?;
            if like {
                client.like(&video_id).await?;
            } else {
                client
                    .session
                    .post_innertube(
                        "/like/removelike",
                        serde_json::json!({ "target": { "videoId": video_id } }),
                    )
                    .await?;
            }
            Ok::<(), anyhow::Error>(())
        })
    }

    pub fn set_video_dislike_blocking(&self, video_id: String, dislike: bool) -> Result<()> {
        let client_lock = self.client.clone();
        self.runtime.block_on(async move {
            let client = client_lock
                .read()
                .await
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Sign in required"))?;
            if dislike {
                client.dislike(&video_id).await?;
            } else {
                client
                    .session
                    .post_innertube(
                        "/like/removelike",
                        serde_json::json!({ "target": { "videoId": video_id } }),
                    )
                    .await?;
            }
            Ok::<(), anyhow::Error>(())
        })
    }
}

fn extract_exact_like_count_from_a11y(a11y: &str) -> Option<u64> {
    let lower = a11y.to_ascii_lowercase();
    if lower.contains("no likes") {
        return Some(0);
    }
    let slice = if let Some(rest) = lower.split("along with").nth(1) {
        rest
    } else {
        lower.as_str()
    };
    let mut best: Option<String> = None;
    let mut cur = String::new();
    for ch in slice.chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else if ch == ',' && !cur.is_empty() {
            continue;
        } else if !cur.is_empty() {
            best = Some(cur.clone());
            break;
        }
    }
    if best.is_none() && !cur.is_empty() {
        best = Some(cur);
    }
    best.and_then(|s| s.parse::<u64>().ok())
}

fn parse_exact_unsigned_digits(raw: &str) -> Option<u64> {
    let cleaned = raw.trim().replace([',', ' '], "");
    if cleaned.is_empty() || !cleaned.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    cleaned.parse::<u64>().ok()
}

fn extract_watch_account_flags(v: &serde_json::Value, out: &mut WatchAccountStatus) {
    match v {
        serde_json::Value::Object(map) => {
            if let Some(sub) = map.get("subscribeButtonRenderer") {
                if let Some(b) = sub.get("subscribed").and_then(|x| x.as_bool()) {
                    out.is_subscribed = b;
                }
            }
            if let Some(sub_vm) = map.get("subscribeButtonViewModel") {
                if let Some(b) = sub_vm
                    .get("subscribeButtonContent")
                    .and_then(|c| c.get("subscribed"))
                    .and_then(|x| x.as_bool())
                {
                    out.is_subscribed = b;
                }
            }
            if let Some(sub_entity) = map.get("subscriptionStateEntity") {
                if let Some(b) = sub_entity.get("subscribed").and_then(|x| x.as_bool()) {
                    out.is_subscribed = b;
                }
            }
            if let Some(vpi) = map.get("videoPrimaryInfoRenderer") {
                if out.view_count_text.is_none() {
                    out.view_count_text = vpi
                        .pointer("/viewCount/videoViewCountRenderer/viewCount/simpleText")
                        .or_else(|| {
                            vpi.pointer("/viewCount/videoViewCountRenderer/shortViewCount/simpleText")
                        })
                        .and_then(|x| x.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                }
                if out.published_date.is_none() {
                    out.published_date = vpi
                        .pointer("/relativeDateText/simpleText")
                        .or_else(|| vpi.pointer("/dateText/simpleText"))
                        .and_then(|x| x.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                }
            }
            if let Some(dh) = map.get("videoDescriptionHeaderRenderer") {
                if out.published_date.is_none() {
                    out.published_date = dh
                        .pointer("/publishDate/simpleText")
                        .and_then(|x| x.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                }
            }
            if let Some(fr) = map.get("factoidRenderer") {
                if fr.pointer("/label/simpleText").and_then(|s| s.as_str()) == Some("Likes") {
                    if let Some(val_txt) = fr
                        .pointer("/value/simpleText")
                        .and_then(|s| s.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("Like"))
                    {
                        if out.like_count_text.is_none() {
                            out.like_count_text = Some(val_txt.to_string());
                        }
                        if out.like_count.is_none() {
                            out.like_count = parse_exact_unsigned_digits(val_txt);
                        }
                    }
                }
            }
            if let Some(like_entity) = map.get("likeStatusEntity") {
                match like_entity.get("likeStatus").and_then(|s| s.as_str()) {
                    Some("LIKE") => out.is_liked = true,
                    Some("DISLIKE") => out.is_disliked = true,
                    _ => {}
                }
            }
            if let Some(like_btn) = map.get("likeButtonRenderer") {
                match like_btn.get("likeStatus").and_then(|s| s.as_str()) {
                    Some("LIKE") => out.is_liked = true,
                    Some("DISLIKE") => out.is_disliked = true,
                    _ => {}
                }
                if out.like_count_text.is_none() {
                    out.like_count_text = like_btn
                        .pointer("/likeCountText/simpleText")
                        .or_else(|| like_btn.pointer("/defaultText/simpleText"))
                        .and_then(|s| s.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("Like"));
                }
            }
            if let Some(dislike_vm) = map.get("dislikeButtonViewModel") {
                if dislike_vm
                    .pointer("/toggleButtonViewModel/toggleButtonViewModel/isToggled")
                    .or_else(|| dislike_vm.pointer("/toggleButtonViewModel/isToggled"))
                    .and_then(|b| b.as_bool())
                    == Some(true)
                {
                    out.is_disliked = true;
                }
            }
            if let Some(like_vm) = map.get("likeButtonViewModel") {
                if let Some(ls) = like_vm
                    .get("likeStatusEntity")
                    .and_then(|e| e.get("likeStatus"))
                    .and_then(|s| s.as_str())
                {
                    if ls == "LIKE" {
                        out.is_liked = true;
                    } else if ls == "DISLIKE" {
                        out.is_disliked = true;
                    }
                }
                if like_vm
                    .pointer("/toggleButtonViewModel/toggleButtonViewModel/isToggled")
                    .or_else(|| like_vm.pointer("/toggleButtonViewModel/isToggled"))
                    .and_then(|b| b.as_bool())
                    == Some(true)
                {
                    out.is_liked = true;
                }
                let btn_vm = like_vm
                    .pointer("/toggleButtonViewModel/toggleButtonViewModel/defaultButtonViewModel/buttonViewModel")
                    .or_else(|| {
                        like_vm.pointer("/toggleButtonViewModel/defaultButtonViewModel/buttonViewModel")
                    })
                    .or_else(|| {
                        like_vm.pointer("/toggleButtonViewModel/toggleButtonViewModel/toggledButtonViewModel/buttonViewModel")
                    });
                if let Some(btn) = btn_vm {
                    if let Some(title) = btn
                        .get("title")
                        .and_then(|s| s.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("Like"))
                    {
                        if out.like_count_text.is_none() {
                            out.like_count_text = Some(title.to_string());
                        }
                        if out.like_count.is_none() {
                            out.like_count = parse_exact_unsigned_digits(title);
                        }
                    }
                    if out.like_count.is_none() {
                        if let Some(a11y) = btn.get("accessibilityText").and_then(|s| s.as_str()) {
                            out.like_count = extract_exact_like_count_from_a11y(a11y);
                        }
                    }
                }
            }
            if let Some(cr) = map.get("chapterRenderer") {
                let title = cr
                    .get("title")
                    .and_then(|t| {
                        t.get("simpleText").or_else(|| {
                            t.get("runs")
                                .and_then(|r| r.get(0))
                                .and_then(|r| r.get("text"))
                        })
                    })
                    .and_then(|s| s.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let start_secs = cr
                    .get("timeRangeStartMillis")
                    .and_then(|m| {
                        m.as_u64()
                            .or_else(|| m.as_str().and_then(|s| s.parse::<u64>().ok()))
                    })
                    .map(|ms| ms as f64 / 1000.0);
                let thumbnail_url = cr
                    .get("thumbnail")
                    .and_then(|t| t.get("thumbnails"))
                    .and_then(|arr| arr.as_array())
                    .and_then(|arr| arr.last().or_else(|| arr.first()))
                    .and_then(|t| t.get("url"))
                    .and_then(|u| u.as_str())
                    .map(normalize_url);
                if let (Some(title), Some(start_secs)) = (title, start_secs) {
                    out.chapters.push(ChapterItem {
                        start_secs,
                        title: title.to_string(),
                        thumbnail_url,
                    });
                }
            }
            for child in map.values() {
                extract_watch_account_flags(child, out);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                extract_watch_account_flags(item, out);
            }
        }
        _ => {}
    }
}

fn extract_saved_playlists(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(map) => {
            if let Some(opt) = map.get("playlistAddToOptionRenderer") {
                let contains = opt
                    .get("containsSelectedVideos")
                    .and_then(|s| s.as_str())
                    .is_some_and(|s| s == "ALL" || s == "SOME")
                    || opt
                        .get("isSelected")
                        .and_then(|b| b.as_bool())
                        .unwrap_or(false);
                if contains {
                    if let Some(pid) = opt.get("playlistId").and_then(|s| s.as_str()) {
                        if !pid.is_empty() && !out.iter().any(|x| x == pid) {
                            out.push(pid.to_string());
                        }
                    }
                }
            }
            for child in map.values() {
                extract_saved_playlists(child, out);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                extract_saved_playlists(item, out);
            }
        }
        _ => {}
    }
}

async fn resolve_live_hls_url(yt: &Innertube, video_id: &str) -> Option<String> {
    for client_name in ["IOS", "VISIONOS", "WEB"] {
        let opts = GetVideoInfoOptions {
            client: Some(client_name.to_string()),
            ..Default::default()
        };
        if let Ok(info) = yt.get_basic_info(video_id, Some(&opts)).await {
            if let Some(hls) = info
                .player_response
                .streaming_data
                .and_then(|s| s.hls_manifest_url)
            {
                return Some(hls);
            }
        }
    }
    None
}

async fn resolve_single_client_streams(
    yt: Arc<Innertube>,
    http: reqwest::Client,
    video_id: String,
    client_name: &'static str,
) -> Option<(&'static str, Vec<StreamOption>, Option<String>)> {
    let mut stream_options = Vec::new();
    let mut audio_tracks: Vec<AudioTrackOption> = Vec::new();
    let mut fallback_audio_urls: Vec<String> = Vec::new();
    let mut audio_url = None;
    let opts = GetVideoInfoOptions {
        client: Some(client_name.to_string()),
        ..Default::default()
    };
    let extra = yt.get_basic_info(&video_id, Some(&opts)).await.ok()?;
    let streaming = extra.player_response.streaming_data.as_ref()?;
    if extra
        .player_response
        .video_details
        .as_ref()
        .is_some_and(|d| d.is_live.unwrap_or(false))
    {
        if let Some(hls_url) = streaming.hls_manifest_url.clone() {
            return Some((
                client_name,
                vec![StreamOption {
                    label: "Live (Auto)".to_string(),
                    url: hls_url,
                    height: 1080,
                    is_muxed: true,
                }],
                None,
            ));
        }
    }
    let mut adaptive = streaming.adaptive_formats.clone();
    adaptive.sort_by_key(|f| std::cmp::Reverse(f.height.unwrap_or(0)));
    for fmt in &adaptive {
        if fmt.is_video_only() {
            if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                fmt,
                &yt.player.decipherer,
                yt.session.po_token.as_deref(),
                None,
            ) {
                let height = fmt.height.unwrap_or(0);
                let label = fmt
                    .quality_label
                    .clone()
                    .unwrap_or_else(|| format!("{height}p"));
                if !stream_options
                    .iter()
                    .any(|o: &StreamOption| o.label == label)
                {
                    stream_options.push(StreamOption {
                        label,
                        url,
                        height,
                        is_muxed: false,
                    });
                }
            }
        } else if fmt.is_audio_only() {
            if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                fmt,
                &yt.player.decipherer,
                yt.session.po_token.as_deref(),
                None,
            ) {
                let (label, is_default) = match &fmt.audio_track {
                    Some(t) => (t.display_name.clone(), t.audio_is_default),
                    None => ("Original".to_string(), true),
                };
                if !audio_tracks.iter().any(|a| a.label == label) {
                    audio_tracks.push(AudioTrackOption {
                        label,
                        url: url.clone(),
                        is_default,
                    });
                }
                if fallback_audio_urls.len() < 4 && !fallback_audio_urls.contains(&url) {
                    fallback_audio_urls.push(url.clone());
                }
                if audio_url.is_none() || is_default {
                    audio_url = Some(url);
                }
            }
        }
    }
    if let Some(preferred) = pick_preferred_audio_track(&audio_tracks, &detect_app_language()) {
        audio_url = Some(preferred.url.clone());
    }
    if stream_options.is_empty() {
        for fmt in &streaming.formats {
            if let Ok(url) = innertube_rs::endpoints::player::resolve_stream_url_full(
                fmt,
                &yt.player.decipherer,
                yt.session.po_token.as_deref(),
                None,
            ) {
                let height = fmt.height.unwrap_or(360);
                let label = fmt
                    .quality_label
                    .clone()
                    .unwrap_or_else(|| format!("{height}p"));
                if !stream_options
                    .iter()
                    .any(|o: &StreamOption| o.label == label)
                {
                    stream_options.push(StreamOption {
                        label,
                        url,
                        height,
                        is_muxed: true,
                    });
                }
            }
        }
    }
    stream_options.sort_by_key(|o| std::cmp::Reverse(o.height));
    if verify_playable_streams(&http, &stream_options, &audio_url).await {
        return Some((client_name, stream_options, audio_url));
    }
    for alt_audio in &fallback_audio_urls {
        if Some(alt_audio) == audio_url.as_ref() {
            continue;
        }
        let alt_opt = Some(alt_audio.clone());
        if verify_playable_streams(&http, &stream_options, &alt_opt).await {
            return Some((client_name, stream_options, alt_opt));
        }
    }
    if let Some(muxed) = stream_options.iter().find(|o| o.is_muxed) {
        if verify_stream_url(&http, &muxed.url).await {
            let muxed_only: Vec<StreamOption> =
                stream_options.into_iter().filter(|o| o.is_muxed).collect();
            return Some((client_name, muxed_only, None));
        }
    }
    None
}

async fn verify_playable_streams(
    http: &reqwest::Client,
    stream_options: &[StreamOption],
    audio_url: &Option<String>,
) -> bool {
    let Some(cand) = stream_options
        .iter()
        .find(|o| o.height <= 1080 && o.height >= 480)
        .or_else(|| stream_options.iter().find(|o| o.height <= 720))
        .or_else(|| stream_options.first())
    else {
        return false;
    };
    let hd720_cand = stream_options
        .iter()
        .find(|o| o.height <= 720 && o.height > 360 && o.url != cand.url);
    let sd_cand = stream_options
        .iter()
        .find(|o| o.height <= 360 && o.url != cand.url);
    let (v_ok, hd720_ok, sd_ok, a_ok) = tokio::join!(
        verify_stream_url(http, &cand.url),
        async {
            if let Some(hd720) = hd720_cand {
                verify_stream_url(http, &hd720.url).await
            } else {
                true
            }
        },
        async {
            if let Some(sd) = sd_cand {
                verify_stream_url(http, &sd.url).await
            } else {
                true
            }
        },
        async {
            if cand.is_muxed {
                true
            } else if let Some(au) = audio_url.as_ref() {
                verify_stream_url(http, au).await
            } else {
                true
            }
        }
    );
    v_ok && hd720_ok && sd_ok && a_ok
}

fn client_name_to_static(name: &str) -> Option<&'static str> {
    match name.trim() {
        "ANDROID_VR" => Some("ANDROID_VR"),
        "VISIONOS" => Some("VISIONOS"),
        "IOS" => Some("IOS"),
        "ANDROID" => Some("ANDROID"),
        "MWEB" => Some("MWEB"),
        "WEB" => Some("WEB"),
        _ => None,
    }
}

fn working_client_cache_path() -> std::path::PathBuf {
    crate::auth::config_dir().join("working_client.txt")
}

fn has_hd_streams(opts: &[StreamOption]) -> bool {
    opts.iter().any(|o| o.height > 360)
}

fn load_saved_working_client() -> Option<&'static str> {
    let raw = std::fs::read_to_string(working_client_cache_path()).ok()?;
    let client = client_name_to_static(&raw)?;
    if client == "MWEB" {
        return None;
    }
    Some(client)
}

fn save_working_client(lock: &std::sync::Mutex<Option<&'static str>>, winner: &'static str) {
    let changed = if let Ok(mut g) = lock.lock() {
        let diff = *g != Some(winner);
        *g = Some(winner);
        diff
    } else {
        false
    };
    if changed {
        let path = working_client_cache_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, winner);
    }
}

async fn resolve_fallback_streams_async(
    anon_lock: &RwLock<Option<Arc<Innertube>>>,
    http: &reqwest::Client,
    video_id: &str,
    last_working_client: Option<&std::sync::Mutex<Option<&'static str>>>,
    allow_ytdlp: bool,
) -> Option<(Vec<StreamOption>, Option<String>)> {
    match tokio::time::timeout(
        std::time::Duration::from_secs(15),
        resolve_fallback_streams_inner(
            anon_lock,
            http,
            video_id,
            last_working_client,
            allow_ytdlp,
        ),
    )
    .await
    {
        Ok(res) => res,
        Err(_) => {
            tracing::warn!(video_id = %video_id, "Fallback stream resolution timed out");
            None
        }
    }
}

async fn resolve_fallback_streams_inner(
    anon_lock: &RwLock<Option<Arc<Innertube>>>,
    http: &reqwest::Client,
    video_id: &str,
    last_working_client: Option<&std::sync::Mutex<Option<&'static str>>>,
    allow_ytdlp: bool,
) -> Option<(Vec<StreamOption>, Option<String>)> {
    let yt = YouTubeService::innertube_anon(anon_lock).await.ok()?;

    let preferred_first = last_working_client.and_then(|l| l.lock().ok().and_then(|g| *g));
    let mut wave1: Vec<&'static str> = Vec::with_capacity(4);
    if let Some(p) = preferred_first {
        wave1.push(p);
    }
    for c in ["ANDROID_VR", "VISIONOS", "IOS"] {
        if !wave1.contains(&c) {
            wave1.push(c);
        }
    }

    let mut set = tokio::task::JoinSet::new();
    for client_name in &wave1 {
        let yt_c = yt.clone();
        let http_c = http.clone();
        let vid_c = video_id.to_string();
        let cname = *client_name;
        set.spawn(async move { resolve_single_client_streams(yt_c, http_c, vid_c, cname).await });
    }
    if allow_ytdlp {
        let http_c = http.clone();
        let vid_c = video_id.to_string();
        set.spawn(async move {
            resolve_via_ytdlp(&http_c, &vid_c)
                .await
                .map(|(opts, audio)| ("YTDLP", opts, audio))
        });
    }

    // Track Wave 1 InnerTube tasks vs yt-dlp so Wave 2 starts immediately if Wave 1 clients fail
    // instead of blocking behind yt-dlp. Never abort HD-capable clients/yt-dlp for an SD-only
    // (<=360p) result such as MWEB muxed fallback.
    let mut wave1_innertube_left = wave1.len();
    let mut wave2_spawned = false;
    let mut sd_backup: Option<(Vec<StreamOption>, Option<String>)> = None;
    let deadline = tokio::time::sleep(std::time::Duration::from_millis(14_500));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            _ = &mut deadline => {
                set.abort_all();
                return sd_backup;
            }
            joined = set.join_next() => {
                let Some(joined) = joined else {
                    return sd_backup;
                };
                if let Ok(Some((winner, opts, audio))) = joined {
                    if has_hd_streams(&opts) {
                        set.abort_all();
                        if winner != "YTDLP" {
                            if let Some(lock) = last_working_client {
                                save_working_client(lock, winner);
                            }
                        }
                        return Some((opts, audio));
                    }
                    if sd_backup.is_none() {
                        sd_backup = Some((opts, audio));
                    }
                }
                if wave1_innertube_left > 0 {
                    wave1_innertube_left -= 1;
                    if wave1_innertube_left == 0 && !wave2_spawned {
                        wave2_spawned = true;
                        for client_name in ["ANDROID", "MWEB"] {
                            if !wave1.contains(&client_name) {
                                let yt_c = yt.clone();
                                let http_c = http.clone();
                                let vid_c = video_id.to_string();
                                set.spawn(async move {
                                    resolve_single_client_streams(yt_c, http_c, vid_c, client_name).await
                                });
                            }
                        }
                    }
                }
            }
        }
    }
}

async fn verify_stream_url(http: &reqwest::Client, url: &str) -> bool {
    let ua = crate::player::user_agent_for_stream_url(url);
    // Probe both head (0..8KB) and the full first pipelined StreamProxy chunk boundary
    // (512KB..2MB, reading status/headers only) so CDN 403s on >512KB ranges are caught
    // before reaching mpv.
    let (r0, r512) = tokio::join!(
        http.get(url)
            .header("User-Agent", ua)
            .header("Range", "bytes=0-8191")
            .timeout(std::time::Duration::from_secs(4))
            .send(),
        http.get(url)
            .header("User-Agent", ua)
            .header("Range", "bytes=524288-2097151")
            .timeout(std::time::Duration::from_secs(4))
            .send(),
    );
    let head_ok = r0.is_ok_and(|r| {
        let s = r.status();
        s.is_success() || s == reqwest::StatusCode::PARTIAL_CONTENT
    });
    if !head_ok {
        return false;
    }
    r512.is_ok_and(|r| {
        let s = r.status();
        s.is_success()
            || s == reqwest::StatusCode::PARTIAL_CONTENT
            || s == reqwest::StatusCode::RANGE_NOT_SATISFIABLE
    })
}

fn parse_comments_page(
    c: innertube_rs::models::comments::CommentsResult,
) -> (Vec<CommentItem>, Option<String>) {
    let items = c
        .comments
        .into_iter()
        .take(30)
        .map(|thread| {
            let reply_cont = thread
                .comment
                .reply_continuation_token
                .or(thread.replies_continuation_token);
            let replies = thread
                .replies
                .into_iter()
                .map(|r| CommentItem {
                    id: r.comment_id,
                    author: r.author_name,
                    avatar_url: r.author_thumbnail.map(|u| normalize_url(&u)),
                    text: r.text,
                    published_time: r.published_time,
                    like_count: r.like_count_text,
                    is_pinned: r.is_pinned,
                    reply_count: 0,
                    reply_continuation_token: None,
                    replies: Vec::new(),
                })
                .collect();
            CommentItem {
                id: thread.comment.comment_id,
                author: thread.comment.author_name,
                avatar_url: thread
                    .comment
                    .author_thumbnail
                    .map(|u| normalize_url(&u)),
                text: thread.comment.text,
                published_time: thread.comment.published_time,
                like_count: thread.comment.like_count_text,
                is_pinned: thread.comment.is_pinned,
                reply_count: thread.comment.reply_count.unwrap_or(0),
                reply_continuation_token: reply_cont,
                replies,
            }
        })
        .collect();
    (items, c.total_comments_text)
}

fn default_user_ytdlp_path() -> Result<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .ok_or_else(|| anyhow::anyhow!("LOCALAPPDATA not set"))?;
        return Ok(base.join("RustyTube").join("yt-dlp.exe"));
    }
    #[cfg(not(target_os = "windows"))]
    {
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .ok_or_else(|| anyhow::anyhow!("HOME not set"))?;
        Ok(home.join(".local").join("bin").join("yt-dlp"))
    }
}

pub fn find_ytdlp_binary() -> Option<std::path::PathBuf> {
    if let Ok(user_bin) = default_user_ytdlp_path() {
        if user_bin.is_file() {
            return Some(user_bin);
        }
    }
    let bin_name = if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(bin_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let mut extra_dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        extra_dirs.push(home.join(".local/bin"));
    }
    #[cfg(target_os = "macos")]
    {
        extra_dirs.push(std::path::PathBuf::from("/opt/homebrew/bin"));
        extra_dirs.push(std::path::PathBuf::from("/usr/local/bin"));
    }
    #[cfg(target_os = "linux")]
    {
        extra_dirs.push(std::path::PathBuf::from("/usr/local/bin"));
        extra_dirs.push(std::path::PathBuf::from("/usr/bin"));
    }
    #[cfg(target_os = "windows")]
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from) {
        extra_dirs.push(local_app_data.join("Programs").join("RustyTube"));
        extra_dirs.push(local_app_data.join("RustyTube").join("bin"));
    }
    for dir in extra_dirs {
        let candidate = dir.join(bin_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

struct LocalYtdlpInfo {
    bin: Option<std::path::PathBuf>,
    version: Option<String>,
    status_text: String,
}

fn parse_ytdlp_version_parts(v: &str) -> Option<Vec<u64>> {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    if clean.is_empty() {
        return None;
    }
    let core = clean.split('-').next()?;
    let parts: Option<Vec<u64>> = core.split('.').map(|p| p.parse::<u64>().ok()).collect();
    parts.filter(|p| !p.is_empty())
}

fn is_ytdlp_newer(latest: &str, current: &str) -> bool {
    let (Some(mut l), Some(mut c)) = (
        parse_ytdlp_version_parts(latest),
        parse_ytdlp_version_parts(current),
    ) else {
        return false;
    };
    let len = l.len().max(c.len());
    l.resize(len, 0);
    c.resize(len, 0);
    l > c
}

fn ytdlp_local_info() -> LocalYtdlpInfo {
    let Some(bin) = find_ytdlp_binary() else {
        return LocalYtdlpInfo {
            bin: None,
            version: None,
            status_text: "Not installed".to_string(),
        };
    };
    let out = std::process::Command::new(&bin).arg("--version").output();
    match out {
        Ok(o) if o.status.success() => {
            let ver = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if ver.is_empty() {
                LocalYtdlpInfo {
                    status_text: format!("Installed ({})", bin.display()),
                    bin: Some(bin),
                    version: None,
                }
            } else {
                LocalYtdlpInfo {
                    status_text: format!("Installed (v{ver}, {})", bin.display()),
                    bin: Some(bin),
                    version: Some(ver),
                }
            }
        }
        _ => LocalYtdlpInfo {
            status_text: format!("Installed ({})", bin.display()),
            bin: Some(bin),
            version: None,
        },
    }
}

pub struct TempYtdlpCookies(Option<std::path::PathBuf>);

impl TempYtdlpCookies {
    pub fn path(&self) -> Option<&std::path::Path> {
        self.0.as_deref()
    }
}

impl Drop for TempYtdlpCookies {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub fn write_temp_ytdlp_cookies() -> TempYtdlpCookies {
    let Some(raw) = crate::auth::load_saved_cookie() else {
        return TempYtdlpCookies(None);
    };
    let mut lines = vec!["# Netscape HTTP Cookie File".to_string()];
    for part in raw.split(';') {
        let trimmed = part.trim();
        let Some((name, val)) = trimmed.split_once('=') else {
            continue;
        };
        let n = name.trim();
        let v = val.trim();
        if n.is_empty() {
            continue;
        }
        lines.push(format!(".youtube.com\tTRUE\t/\tTRUE\t2147483647\t{n}\t{v}"));
    }
    if lines.len() <= 1 {
        return TempYtdlpCookies(None);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "rustytube_ytdlp_cookies_{}_{stamp}.txt",
        std::process::id()
    ));
    if std::fs::write(&path, lines.join("\n")).is_ok() {
        TempYtdlpCookies(Some(path))
    } else {
        TempYtdlpCookies(None)
    }
}

fn run_command_with_timeout(
    mut cmd: std::process::Command,
    timeout: std::time::Duration,
) -> Option<std::process::Output> {
    use std::io::Read as _;
    cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().ok()?;
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut r) = stdout_pipe {
            let _ = r.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut r) = stderr_pipe {
            let _ = r.read_to_end(&mut buf);
        }
        buf
    });
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout = out_handle.join().unwrap_or_default();
                let stderr = err_handle.join().unwrap_or_default();
                return Some(std::process::Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_handle.join();
                let _ = err_handle.join();
                return None;
            }
        }
    }
}

/// Selects diverse audio candidates so multiple codecs/tracks (e.g. m4a and opus/webm)
/// are probed concurrently rather than filling all slots with duplicate dubbed m4a tracks.
fn select_diverse_audio_candidates(sorted_cands: &[(f64, String, String)]) -> Vec<String> {
    let mut picked: Vec<String> = Vec::new();
    let mut m4a_count = 0usize;
    let mut other_count = 0usize;
    for (_, ext, url) in sorted_cands {
        if picked.contains(url) {
            continue;
        }
        if ext == "m4a" {
            if m4a_count >= 3 {
                continue;
            }
            m4a_count += 1;
        } else {
            if other_count >= 3 {
                continue;
            }
            other_count += 1;
        }
        picked.push(url.clone());
        if picked.len() >= 6 {
            break;
        }
    }
    picked
}

static YTDLP_SEMAPHORE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

type YtdlpParsedCandidates = (Vec<StreamOption>, Vec<(f64, String, String)>, Vec<StreamOption>);

fn parse_ytdlp_formats_json(json: &serde_json::Value) -> Option<YtdlpParsedCandidates> {
    let formats = json.get("formats").and_then(|f| f.as_array())?;
    let mut video_opts: Vec<StreamOption> = Vec::new();
    let mut muxed_opts: Vec<StreamOption> = Vec::new();
    let mut audio_cands: Vec<(f64, String, String)> = Vec::new();

    for fmt in formats {
        let Some(url) = fmt.get("url").and_then(|u| u.as_str()) else {
            continue;
        };
        if !url.starts_with("http") {
            continue;
        }
        let proto = fmt.get("protocol").and_then(|p| p.as_str()).unwrap_or("");
        if proto.contains("m3u8") || proto.contains("dash") {
            continue;
        }
        let vcodec = fmt.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
        let acodec = fmt.get("acodec").and_then(|a| a.as_str()).unwrap_or("none");
        let has_v = vcodec != "none";
        let has_a = acodec != "none";

        if has_v && !has_a {
            let height = fmt.get("height").and_then(|h| h.as_u64()).unwrap_or(0) as u32;
            if height == 0 {
                continue;
            }
            let fps = fmt.get("fps").and_then(|f| f.as_f64()).unwrap_or(30.0);
            let note_label = fmt
                .get("format_note")
                .and_then(|n| n.as_str())
                .map(str::trim)
                .filter(|n| n.chars().next().is_some_and(|c| c.is_ascii_digit()) && n.contains('p'))
                .map(str::to_string);
            let label = note_label.unwrap_or_else(|| {
                if fps >= 50.0 {
                    format!("{height}p60")
                } else {
                    format!("{height}p")
                }
            });
            // Keep up to 3 codec variants per height so verification can skip blocked formats.
            let same_label_count = video_opts.iter().filter(|o| o.label == label).count();
            if same_label_count < 3 {
                video_opts.push(StreamOption {
                    label,
                    url: url.to_string(),
                    height,
                    is_muxed: false,
                });
            }
        } else if !has_v && has_a {
            let abr = fmt.get("abr").and_then(|a| a.as_f64()).unwrap_or(0.0);
            let ext = fmt
                .get("ext")
                .and_then(|e| e.as_str())
                .unwrap_or("")
                .to_string();
            let is_dubbed = fmt
                .get("format_note")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n.to_lowercase().contains("dubbed"))
                || url.contains("acont%3Ddubbed")
                || url.contains("acont=dubbed");
            let score = abr
                + if ext == "m4a" { 50.0 } else { 0.0 }
                - if is_dubbed { 200.0 } else { 0.0 };
            audio_cands.push((score, ext, url.to_string()));
        } else if has_v && has_a {
            let height = fmt.get("height").and_then(|h| h.as_u64()).unwrap_or(360) as u32;
            let label = format!("{height}p");
            if !muxed_opts.iter().any(|o| o.label == label) {
                muxed_opts.push(StreamOption {
                    label,
                    url: url.to_string(),
                    height,
                    is_muxed: true,
                });
            }
        }
    }

    video_opts.sort_by_key(|o| std::cmp::Reverse(o.height));
    muxed_opts.sort_by_key(|o| std::cmp::Reverse(o.height));
    audio_cands.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    if (!video_opts.is_empty() && !audio_cands.is_empty()) || !muxed_opts.is_empty() {
        Some((video_opts, audio_cands, muxed_opts))
    } else {
        None
    }
}

async fn verify_ytdlp_candidates(
    http: &reqwest::Client,
    parsed_cands: YtdlpParsedCandidates,
    allow_muxed_only_fallback: bool,
) -> Option<(Vec<StreamOption>, Option<String>)> {
    let (video_opts, audio_cands, muxed_opts) = parsed_cands;
    let top_audio = select_diverse_audio_candidates(&audio_cands);
    let mut per_label_count: HashMap<String, usize> = HashMap::new();
    let mut top_videos: Vec<(usize, StreamOption)> = Vec::new();
    for (i, v) in video_opts.iter().enumerate() {
        if v.height <= 1080 {
            let count = per_label_count.entry(v.label.clone()).or_insert(0);
            if *count < 2 {
                *count += 1;
                top_videos.push((i, v.clone()));
                if top_videos.len() >= 10 {
                    break;
                }
            }
        }
    }

    let mut audio_set = tokio::task::JoinSet::new();
    for (idx, aurl) in top_audio.iter().cloned().enumerate() {
        let http_c = http.clone();
        audio_set.spawn(async move { (idx, verify_stream_url(&http_c, &aurl).await) });
    }
    let mut video_set = tokio::task::JoinSet::new();
    for (idx, v) in &top_videos {
        let http_c = http.clone();
        let vurl = v.url.clone();
        let i = *idx;
        video_set.spawn(async move { (i, verify_stream_url(&http_c, &vurl).await) });
    }
    let mut muxed_set = tokio::task::JoinSet::new();
    for (idx, m) in muxed_opts.iter().enumerate().take(2) {
        let http_c = http.clone();
        let murl = m.url.clone();
        muxed_set.spawn(async move { (idx, verify_stream_url(&http_c, &murl).await) });
    }

    let mut audio_ok_indices = Vec::new();
    while let Some(res) = audio_set.join_next().await {
        if let Ok((idx, true)) = res {
            audio_ok_indices.push(idx);
        }
    }
    audio_ok_indices.sort_unstable();
    let verified_audio = audio_ok_indices
        .first()
        .and_then(|&idx| top_audio.get(idx).cloned());

    let mut video_ok_indices = Vec::new();
    while let Some(res) = video_set.join_next().await {
        if let Ok((idx, true)) = res {
            video_ok_indices.push(idx);
        }
    }
    video_ok_indices.sort_unstable();

    let mut muxed_ok_indices = Vec::new();
    while let Some(res) = muxed_set.join_next().await {
        if let Ok((idx, true)) = res {
            muxed_ok_indices.push(idx);
        }
    }
    muxed_ok_indices.sort_unstable();
    let ok_muxed: Vec<StreamOption> = muxed_ok_indices
        .into_iter()
        .filter_map(|idx| muxed_opts.get(idx).cloned())
        .collect();

    if verified_audio.is_some() && !video_ok_indices.is_empty() {
        let mut ok_videos: Vec<StreamOption> = Vec::new();
        for idx in video_ok_indices {
            if let Some(opt) = video_opts.get(idx) {
                if !ok_videos.iter().any(|o| o.label == opt.label) {
                    ok_videos.push(opt.clone());
                }
            }
        }
        // Merge verified muxed options for any missing quality tier (e.g. itag 18 360p).
        for m in &ok_muxed {
            if !ok_videos.iter().any(|o| o.height == m.height) {
                ok_videos.push(m.clone());
            }
        }
        ok_videos.sort_by_key(|o| std::cmp::Reverse(o.height));
        if !ok_videos.is_empty() {
            return Some((ok_videos, verified_audio));
        }
    }
    if allow_muxed_only_fallback && !ok_muxed.is_empty() {
        return Some((ok_muxed, None));
    }
    None
}

async fn resolve_via_ytdlp(
    http: &reqwest::Client,
    video_id: &str,
) -> Option<(Vec<StreamOption>, Option<String>)> {
    let _permit = YTDLP_SEMAPHORE.acquire().await.ok()?;
    let ytdlp_bin = find_ytdlp_binary()?;

    // Pass 1: fast android_vr,visionos extraction (~2.8-3.5s instead of ~5-7s full scrape).
    let bin_fast = ytdlp_bin.clone();
    let vid_fast = video_id.to_string();
    let fast_cands = tokio::task::spawn_blocking(move || {
        let watch_url = format!("https://www.youtube.com/watch?v={vid_fast}");
        let mut cmd_j = std::process::Command::new(&bin_fast);
        cmd_j.args([
            "--no-playlist",
            "--no-warnings",
            "--extractor-args",
            "youtube:player_client=android_vr,visionos",
            "-J",
            &watch_url,
        ]);
        let out = run_command_with_timeout(cmd_j, std::time::Duration::from_secs(8))?;
        if !out.status.success() {
            return None;
        }
        let json = serde_json::from_slice::<serde_json::Value>(&out.stdout).ok()?;
        parse_ytdlp_formats_json(&json)
    })
    .await
    .ok()
    .flatten();

    let mut pass1_muxed_backup = None;
    if let Some(cands) = fast_cands {
        let muxed_only = (Vec::new(), Vec::new(), cands.2.clone());
        if let Some(verified) = verify_ytdlp_candidates(http, cands, false).await {
            return Some(verified);
        }
        if !muxed_only.2.is_empty() {
            pass1_muxed_backup = Some(muxed_only);
        }
    }

    // Pass 2: full client + cookie fallback when targeted fast extraction isn't sufficient.
    let vid = video_id.to_string();
    let parsed_cands = tokio::task::spawn_blocking(move || {
        let watch_url = format!("https://www.youtube.com/watch?v={vid}");
        for use_cookies in [false, true] {
            let cookies = if use_cookies {
                write_temp_ytdlp_cookies()
            } else {
                TempYtdlpCookies(None)
            };
            if use_cookies && cookies.path().is_none() {
                continue;
            }
            let mut cmd_j = std::process::Command::new(&ytdlp_bin);
            cmd_j.args(["--no-playlist", "--no-warnings", "-J"]);
            if let Some(cpath) = cookies.path() {
                cmd_j.arg("--cookies").arg(cpath);
            }
            cmd_j.arg(&watch_url);
            if let Some(out) = run_command_with_timeout(cmd_j, std::time::Duration::from_secs(10))
            {
                if out.status.success() {
                    if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                        if let Some(cands) = parse_ytdlp_formats_json(&json) {
                            return Some(cands);
                        }
                    }
                }
            }
        }

        let mut cmd_g = std::process::Command::new(&ytdlp_bin);
        cmd_g.args([
            "--no-playlist",
            "--no-warnings",
            "-f",
            "bestvideo[height<=720][ext=mp4]+bestaudio/best[height<=720]/best",
            "-g",
            &watch_url,
        ]);
        let out = run_command_with_timeout(cmd_g, std::time::Duration::from_secs(10))?;
        if !out.status.success() {
            return None;
        }
        let lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| l.starts_with("http"))
            .collect();
        match lines.as_slice() {
            [video, audio, ..] => Some((
                vec![StreamOption {
                    label: "720p".to_string(),
                    url: video.clone(),
                    height: 720,
                    is_muxed: false,
                }],
                vec![(100.0, "m4a".to_string(), audio.clone())],
                Vec::new(),
            )),
            [muxed] => Some((
                Vec::new(),
                Vec::new(),
                vec![StreamOption {
                    label: "Auto".to_string(),
                    url: muxed.clone(),
                    height: 360,
                    is_muxed: true,
                }],
            )),
            _ => None,
        }
    })
    .await
    .ok()
    .flatten();

    if let Some(cands) = parsed_cands {
        if let Some(verified) = verify_ytdlp_candidates(http, cands, true).await {
            return Some(verified);
        }
    }
    if let Some(backup) = pass1_muxed_backup {
        return verify_ytdlp_candidates(http, backup, true).await;
    }
    None
}

async fn fetch_json3_captions(
    http: &reqwest::Client,
    base_url: &str,
    cookie: Option<&str>,
) -> Result<Vec<CaptionCue>> {
    let normalized = if base_url.starts_with('/') {
        format!("https://www.youtube.com{base_url}")
    } else {
        base_url.to_string()
    };
    let url = if normalized.contains("fmt=") {
        normalized
    } else if normalized.contains('?') {
        format!("{normalized}&fmt=json3")
    } else {
        format!("{normalized}?fmt=json3")
    };

    let mut req = http
        .get(&url)
        .header("User-Agent", innertube_rs::constants::clients::WEB_USER_AGENT);
    if let Some(c) = cookie {
        req = req.header("Cookie", c);
    }
    let resp = req.send().await?.error_for_status()?;
    let body = resp.text().await?;
    let mut cues = Vec::new();

    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
        if let Some(events) = json.get("events").and_then(|e| e.as_array()) {
            for ev in events {
                let start_ms = ev.get("tStartMs").and_then(|v| v.as_u64()).unwrap_or(0);
                let dur_ms = ev.get("dDurationMs").and_then(|v| v.as_u64()).unwrap_or(2500);
                let Some(segs) = ev.get("segs").and_then(|s| s.as_array()) else {
                    continue;
                };
                let text: String = segs
                    .iter()
                    .filter_map(|s| s.get("utf8").and_then(|u| u.as_str()))
                    .collect::<Vec<_>>()
                    .join("")
                    .replace('\n', " ")
                    .trim()
                    .to_string();
                if !text.is_empty() {
                    cues.push(CaptionCue {
                        start_ms,
                        end_ms: start_ms + dur_ms,
                        text,
                    });
                }
            }
        }
    }
    if cues.is_empty() {
        if let Ok(tr) = innertube_rs::endpoints::transcript::parse_transcript_response("video", "en", &body) {
            cues = tr
                .segments
                .into_iter()
                .map(|s| CaptionCue {
                    start_ms: s.start_ms,
                    end_ms: s.end_ms.max(s.start_ms + 1500),
                    text: s.text,
                })
                .collect();
        }
    }

    Ok(cues)
}

pub fn shuffle_videos(videos: &mut [VideoSummary]) {
    let len = videos.len();
    if len <= 1 {
        return;
    }
    let mut state = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15);
    if state == 0 {
        state = 0x9e37_79b9_7f4a_7c15;
    }
    for i in (1..len).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let j = (state as usize) % (i + 1);
        videos.swap(i, j);
    }
}

pub fn detect_app_language() -> String {
    std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .ok()
        .and_then(|v| v.split(['_', '.', '-']).next().map(|s| s.to_ascii_lowercase()))
        .filter(|s| !s.is_empty() && s != "c" && s != "posix")
        .unwrap_or_else(|| "en".to_string())
}

pub fn pick_preferred_caption_track<'a>(
    tracks: &'a [CaptionTrackOption],
    app_lang: &str,
) -> Option<&'a CaptionTrackOption> {
    if tracks.is_empty() {
        return None;
    }
    let norm = |s: &str| s.trim().to_ascii_lowercase();
    let app_full = norm(app_lang);
    let app_base = app_full.split('-').next().unwrap_or(&app_full).to_string();
    let matches_lang = |t: &CaptionTrackOption, full: &str, base: &str| -> bool {
        let code = norm(&t.language_code);
        code == full || code == base || code.starts_with(&format!("{base}-"))
    };
    let is_auto = |t: &CaptionTrackOption| -> bool {
        t.name.to_ascii_lowercase().contains("auto-generated")
    };

    // 1. Exact/base app language, non-auto-generated
    if let Some(t) = tracks
        .iter()
        .find(|t| !is_auto(t) && matches_lang(t, &app_full, &app_base))
    {
        return Some(t);
    }
    // 2. App language, auto-generated
    if let Some(t) = tracks
        .iter()
        .find(|t| matches_lang(t, &app_full, &app_base))
    {
        return Some(t);
    }
    // 3. English fallback (non-auto, then auto) when app_lang is not English
    if app_base != "en" {
        if let Some(t) = tracks
            .iter()
            .find(|t| !is_auto(t) && matches_lang(t, "en", "en"))
        {
            return Some(t);
        }
        if let Some(t) = tracks.iter().find(|t| matches_lang(t, "en", "en")) {
            return Some(t);
        }
    }
    // 4. Any non-auto-generated track, else first
    tracks.iter().find(|t| !is_auto(t)).or_else(|| tracks.first())
}

pub fn pick_preferred_audio_track<'a>(
    tracks: &'a [AudioTrackOption],
    app_lang: &str,
) -> Option<&'a AudioTrackOption> {
    if let Some(def) = tracks.iter().find(|t| t.is_default) {
        return Some(def);
    }
    let lang_keyword = match app_lang {
        "en" => "english",
        "hi" => "hindi",
        "es" => "spanish",
        "fr" => "french",
        "de" => "german",
        "ja" => "japanese",
        "ko" => "korean",
        "zh" => "chinese",
        other => other,
    };
    tracks
        .iter()
        .find(|t| {
            let l = t.label.to_ascii_lowercase();
            l.contains(lang_keyword) || l.starts_with(app_lang)
        })
        .or_else(|| tracks.first())
}

fn extract_live_chat_text(v: &serde_json::Value) -> String {
    if let Some(s) = v.get("simpleText").and_then(|x| x.as_str()) {
        return s.to_string();
    }
    let Some(runs) = v.get("runs").and_then(|x| x.as_array()) else {
        return String::new();
    };
    let mut out = String::new();
    for run in runs {
        if let Some(t) = run.get("text").and_then(|x| x.as_str()) {
            out.push_str(t);
        } else if let Some(emoji) = run.get("emoji") {
            if let Some(eid) = emoji.get("emojiId").and_then(|x| x.as_str()) {
                if !emoji.get("isCustomEmoji").and_then(|x| x.as_bool()).unwrap_or(false) {
                    out.push_str(eid);
                    continue;
                }
            }
            if let Some(shortcut) = emoji
                .get("shortcuts")
                .and_then(|x| x.as_array())
                .and_then(|a| a.first())
                .and_then(|x| x.as_str())
            {
                out.push_str(shortcut);
            }
        }
    }
    out
}

fn extract_live_chat_author_and_avatar(
    node: &serde_json::Value,
    fallback_name: &str,
) -> (String, Option<String>, bool, bool) {
    let author = node
        .get("authorName")
        .map(extract_live_chat_text)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    let avatar = node
        .pointer("/authorPhoto/thumbnails")
        .and_then(|x| x.as_array())
        .and_then(|a| a.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(normalize_url);
    let mut is_owner = false;
    let mut is_moderator = false;
    if let Some(badges) = node.get("authorBadges").and_then(|x| x.as_array()) {
        for badge in badges {
            let icon_type = badge
                .pointer("/liveChatAuthorBadgeRenderer/icon/iconType")
                .and_then(|x| x.as_str())
                .unwrap_or("");
            if icon_type == "OWNER" {
                is_owner = true;
            } else if icon_type == "MODERATOR" {
                is_moderator = true;
            }
        }
    }
    (author, avatar, is_owner, is_moderator)
}

fn parse_live_chat_items_from_raw(raw: &serde_json::Value) -> Vec<LiveChatItem> {
    let actions = raw
        .pointer("/continuationContents/liveChatContinuation/actions")
        .or_else(|| raw.pointer("/continuationContents/liveChatContinuation/initialDisplayState/actions"))
        .or_else(|| raw.get("actions"))
        .or_else(|| raw.pointer("/onResponseReceivedEndpoints/0/reloadContinuationItemsCommand/continuationItems"))
        .or_else(|| raw.pointer("/onResponseReceivedEndpoints/0/appendContinuationItemsAction/continuationItems"))
        .and_then(|a| a.as_array());

    let Some(act_arr) = actions else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for action in act_arr {
        let client_id = action
            .pointer("/addChatItemAction/clientId")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let item = action
            .pointer("/addChatItemAction/item")
            .or_else(|| action.pointer("/addLiveChatTickerItemAction/item"))
            .unwrap_or(action);

        if let Some(node) = item.get("liveChatTextMessageRenderer") {
            let id = node
                .get("id")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string();
            let message = node
                .get("message")
                .map(extract_live_chat_text)
                .unwrap_or_default();
            if message.trim().is_empty() {
                continue;
            }
            let (author, author_avatar_url, is_owner, is_moderator) =
                extract_live_chat_author_and_avatar(node, "Viewer");
            out.push(LiveChatItem {
                id,
                client_id,
                author,
                author_avatar_url,
                message,
                is_owner,
                is_moderator,
                kind: LiveChatKind::Text,
            });
        } else if let Some(node) = item.get("liveChatPaidMessageRenderer") {
            let id = node
                .get("id")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string();
            let amount = node
                .get("purchaseAmountText")
                .map(extract_live_chat_text)
                .unwrap_or_default();
            let message = node
                .get("message")
                .map(extract_live_chat_text)
                .unwrap_or_default();
            let header_color = node
                .get("headerBackgroundColor")
                .and_then(|x| x.as_u64())
                .map(|v| v as u32);
            let (author, author_avatar_url, is_owner, is_moderator) =
                extract_live_chat_author_and_avatar(node, "Viewer");
            out.push(LiveChatItem {
                id,
                client_id,
                author,
                author_avatar_url,
                message,
                is_owner,
                is_moderator,
                kind: LiveChatKind::SuperChat {
                    amount,
                    header_color,
                },
            });
        } else if let Some(node) = item.get("liveChatMembershipItemRenderer") {
            let id = node
                .get("id")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string();
            let subtext = node
                .get("headerSubtext")
                .map(extract_live_chat_text)
                .filter(|s| !s.is_empty());
            let message = node
                .get("message")
                .map(extract_live_chat_text)
                .unwrap_or_default();
            let (author, author_avatar_url, is_owner, is_moderator) =
                extract_live_chat_author_and_avatar(node, "Member");
            out.push(LiveChatItem {
                id,
                client_id,
                author,
                author_avatar_url,
                message,
                is_owner,
                is_moderator,
                kind: LiveChatKind::Membership { subtext },
            });
        } else if let Some(node) = item.get("liveChatViewerEngagementMessageRenderer") {
            let id = node
                .get("id")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string();
            let message = node
                .get("message")
                .map(extract_live_chat_text)
                .unwrap_or_default();
            if !message.trim().is_empty() {
                out.push(LiveChatItem {
                    id,
                    client_id: None,
                    author: "System".to_string(),
                    author_avatar_url: None,
                    message,
                    is_owner: false,
                    is_moderator: false,
                    kind: LiveChatKind::System,
                });
            }
        }
    }
    out
}

pub(crate) fn find_not_interested_feedback_token(
    v: &serde_json::Value,
    video_id: &str,
) -> Option<String> {
    fn json_contains_video_id(v: &serde_json::Value, video_id: &str) -> bool {
        match v {
            serde_json::Value::Object(map) => {
                if map
                    .get("videoId")
                    .or_else(|| map.get("contentId"))
                    .and_then(|x| x.as_str())
                    .is_some_and(|s| s == video_id)
                {
                    return true;
                }
                map.values().any(|c| json_contains_video_id(c, video_id))
            }
            serde_json::Value::Array(arr) => {
                arr.iter().any(|c| json_contains_video_id(c, video_id))
            }
            _ => false,
        }
    }

    fn extract_not_interested_in_subtree(v: &serde_json::Value) -> Option<String> {
        match v {
            serde_json::Value::Object(map) => {
                let is_not_interested_label = map
                    .get("title")
                    .and_then(|t| t.get("content").or_else(|| t.get("simpleText")))
                    .or_else(|| map.get("text").and_then(|t| t.get("simpleText").or_else(|| t.pointer("/runs/0/text"))))
                    .and_then(|s| s.as_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("Not interested"));
                if is_not_interested_label {
                    if let Some(tok) = find_json_string_field(v, "feedbackToken") {
                        return Some(tok);
                    }
                }
                for child in map.values() {
                    if let Some(tok) = extract_not_interested_in_subtree(child) {
                        return Some(tok);
                    }
                }
                None
            }
            serde_json::Value::Array(arr) => {
                for item in arr {
                    if let Some(tok) = extract_not_interested_in_subtree(item) {
                        return Some(tok);
                    }
                }
                None
            }
            _ => None,
        }
    }

    match v {
        serde_json::Value::Object(map) => {
            for key in [
                "richItemRenderer",
                "videoRenderer",
                "compactVideoRenderer",
                "lockupViewModel",
            ] {
                if let Some(card) = map.get(key) {
                    if json_contains_video_id(card, video_id) {
                        if let Some(tok) = extract_not_interested_in_subtree(card) {
                            return Some(tok);
                        }
                    }
                }
            }
            for child in map.values() {
                if let Some(tok) = find_not_interested_feedback_token(child, video_id) {
                    return Some(tok);
                }
            }
            None
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                if let Some(tok) = find_not_interested_feedback_token(item, video_id) {
                    return Some(tok);
                }
            }
            None
        }
        _ => None,
    }
}

fn find_json_string_field(v: &serde_json::Value, key: &str) -> Option<String> {
    match v {
        serde_json::Value::Object(map) => {
            if let Some(s) = map.get(key).and_then(|x| x.as_str()) {
                if !s.is_empty() {
                    return Some(s.to_string());
                }
            }
            for child in map.values() {
                if let Some(found) = find_json_string_field(child, key) {
                    return Some(found);
                }
            }
            None
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                if let Some(found) = find_json_string_field(item, key) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_hover_color(rgba: &image::RgbaImage) -> Option<gpui_kit::Hsla> {
    let mut best_score = -1.0_f32;
    let mut best_hsl: Option<(f32, f32, f32)> = None;
    let mut r_sum = 0.0_f32;
    let mut g_sum = 0.0_f32;
    let mut b_sum = 0.0_f32;
    let mut count = 0.0_f32;

    for px in rgba.pixels().step_by(23) {
        let [r, g, b, a] = px.0;
        if a < 128 {
            continue;
        }
        let rf = r as f32 / 255.0;
        let gf = g as f32 / 255.0;
        let bf = b as f32 / 255.0;
        r_sum += rf;
        g_sum += gf;
        b_sum += bf;
        count += 1.0;

        let max = rf.max(gf).max(bf);
        let min = rf.min(gf).min(bf);
        let l = (max + min) * 0.5;
        if !(0.08..=0.90).contains(&l) {
            continue;
        }
        let d = max - min;
        if d <= 0.001 {
            continue;
        }
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let mut h = if (max - rf).abs() < 1e-6 {
            (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
        } else if (max - gf).abs() < 1e-6 {
            (bf - rf) / d + 2.0
        } else {
            (rf - gf) / d + 4.0
        };
        h /= 6.0;

        let score = s * 2.0 + (0.45 - (l - 0.48).abs());
        if score > best_score {
            best_score = score;
            best_hsl = Some((h, s, l));
        }
    }

    if let Some((h, s, l)) = best_hsl {
        let light_s = s.clamp(0.32, 0.72);
        let light_l = (l + 0.20).clamp(0.50, 0.74);
        return Some(gpui_kit::hsla(h, light_s, light_l, 1.0));
    }
    if count > 0.0 {
        let avg_l = ((r_sum + g_sum + b_sum) / (3.0 * count) + 0.25).clamp(0.50, 0.72);
        return Some(gpui_kit::hsla(0.0, 0.0, avg_l, 1.0));
    }
    None
}

fn normalize_url(url: &str) -> String {
    if url.starts_with("//") {
        format!("https:{url}")
    } else {
        url.to_string()
    }
}

fn parse_comment_entity_payload(payload: &serde_json::Value) -> Option<(String, CommentItem)> {
    let key = payload
        .get("key")
        .and_then(|k| k.as_str())
        .unwrap_or_default()
        .to_string();
    let props = payload.get("properties")?;
    let id = props
        .get("commentId")
        .and_then(|v| v.as_str())
        .unwrap_or(&key)
        .to_string();
    let text = props
        .pointer("/content/content")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if id.is_empty() && text.is_empty() {
        return None;
    }
    let published_time = props
        .get("publishedTime")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let author = payload
        .pointer("/author/displayName")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let avatar_url = payload
        .pointer("/author/avatarThumbnailUrl")
        .and_then(|v| v.as_str())
        .map(normalize_url);
    let like_count = payload
        .pointer("/toolbar/likeCountNotliked")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    Some((
        key,
        CommentItem {
            id,
            author,
            avatar_url,
            text,
            published_time,
            like_count,
            is_pinned: false,
            reply_count: 0,
            reply_continuation_token: None,
            replies: Vec::new(),
        },
    ))
}

fn parse_comment_renderer_json(cr: &serde_json::Value) -> Option<CommentItem> {
    let id = cr.get("commentId").and_then(|v| v.as_str())?.to_string();
    let text = cr
        .pointer("/contentText/runs")
        .and_then(|r| r.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.get("text").and_then(|t| t.as_str()))
                .collect::<String>()
        })
        .or_else(|| {
            cr.pointer("/contentText/simpleText")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_default();
    let author = cr
        .pointer("/authorText/simpleText")
        .or_else(|| cr.pointer("/authorText/runs/0/text"))
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let avatar_url = cr
        .pointer("/authorThumbnail/thumbnails")
        .and_then(|t| t.as_array())
        .and_then(|a| a.last().or_else(|| a.first()))
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(normalize_url);
    let published_time = cr
        .pointer("/publishedTimeText/runs/0/text")
        .or_else(|| cr.pointer("/publishedTimeText/simpleText"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let like_count = cr
        .pointer("/voteCount/simpleText")
        .or_else(|| cr.pointer("/likeCount"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Some(CommentItem {
        id,
        author,
        avatar_url,
        text,
        published_time,
        like_count,
        is_pinned: false,
        reply_count: 0,
        reply_continuation_token: None,
        replies: Vec::new(),
    })
}

pub(crate) fn parse_comment_replies_json(raw: &serde_json::Value) -> Vec<CommentItem> {
    let mut entity_map: HashMap<String, CommentItem> = HashMap::new();
    let mut entity_order: Vec<CommentItem> = Vec::new();

    if let Some(mutations) = raw
        .pointer("/frameworkUpdates/entityBatchUpdate/mutations")
        .and_then(|m| m.as_array())
    {
        for m in mutations {
            if let Some(cep) = m.pointer("/payload/commentEntityPayload") {
                if let Some((key, item)) = parse_comment_entity_payload(cep) {
                    if !key.is_empty() {
                        entity_map.insert(key, item.clone());
                    }
                    entity_map.insert(item.id.clone(), item.clone());
                    entity_order.push(item);
                }
            }
        }
    }

    let mut replies = Vec::new();
    let mut seen_ids = HashSet::new();

    if let Some(endpoints) = raw
        .get("onResponseReceivedEndpoints")
        .and_then(|e| e.as_array())
    {
        for ep in endpoints {
            let items = ep
                .pointer("/appendContinuationItemsAction/continuationItems")
                .or_else(|| ep.pointer("/reloadContinuationItemsCommand/continuationItems"))
                .and_then(|i| i.as_array());
            let Some(arr) = items else {
                continue;
            };
            for item in arr {
                if let Some(cr) = item.get("commentRenderer") {
                    if let Some(c) = parse_comment_renderer_json(cr) {
                        if seen_ids.insert(c.id.clone()) {
                            replies.push(c);
                        }
                    }
                    continue;
                }
                let cvm = item
                    .pointer("/commentViewModel/commentViewModel")
                    .or_else(|| item.get("commentViewModel"))
                    .or_else(|| item.pointer("/commentThreadRenderer/commentViewModel/commentViewModel"));
                if let Some(cvm) = cvm {
                    let key = cvm.get("commentKey").and_then(|v| v.as_str());
                    let cid = cvm.get("commentId").and_then(|v| v.as_str());
                    if let Some(found) = key
                        .and_then(|k| entity_map.get(k))
                        .or_else(|| cid.and_then(|id| entity_map.get(id)))
                        .cloned()
                    {
                        if seen_ids.insert(found.id.clone()) {
                            replies.push(found);
                        }
                    }
                }
            }
        }
    }

    if replies.is_empty() && !entity_order.is_empty() {
        for item in entity_order {
            if seen_ids.insert(item.id.clone()) {
                replies.push(item);
            }
        }
    }

    replies
}

pub(crate) fn extract_reply_continuation_from_next_json(
    raw: &serde_json::Value,
    comment_id: &str,
) -> Option<String> {
    let endpoints = raw.get("onResponseReceivedEndpoints")?.as_array()?;
    let mut first_token: Option<String> = None;
    for ep in endpoints {
        let items = ep
            .pointer("/reloadContinuationItemsCommand/continuationItems")
            .or_else(|| ep.pointer("/appendContinuationItemsAction/continuationItems"))
            .and_then(|i| i.as_array());
        let Some(arr) = items else {
            continue;
        };
        for item in arr {
            let Some(ctr) = item.get("commentThreadRenderer") else {
                continue;
            };
            let tok = ctr
                .get("replies")
                .and_then(|r| find_json_string_field(r, "token"));
            let matches_id = ctr
                .pointer("/comment/commentRenderer/commentId")
                .or_else(|| ctr.pointer("/commentViewModel/commentViewModel/commentId"))
                .and_then(|v| v.as_str())
                .is_some_and(|id| id == comment_id);
            if matches_id {
                if tok.is_some() {
                    return tok;
                }
            } else if first_token.is_none() {
                first_token = tok;
            }
        }
    }
    first_token
}

fn parse_up_next_continuation_json(
    video_id: &str,
    raw: &serde_json::Value,
) -> (Vec<VideoSummary>, Option<String>) {
    use innertube_rs::NodeListExt as _;
    if raw.get("contents").is_some() {
        if let Ok(next) = innertube_rs::endpoints::next::parse_watch_next_response(video_id, raw) {
            let videos = map_and_dedupe_related_videos(next.related_videos, video_id);
            return (videos, next.continuation_token);
        }
    }

    let mut videos = Vec::new();
    let mut seen = HashSet::new();
    let mut next_token = None;
    if let Some(endpoints) = raw
        .get("onResponseReceivedEndpoints")
        .and_then(|e| e.as_array())
    {
        for ep in endpoints {
            let items_val = ep
                .pointer("/appendContinuationItemsAction/continuationItems")
                .or_else(|| ep.pointer("/reloadContinuationItemsCommand/continuationItems"));
            let Some(items_val) = items_val else {
                continue;
            };
            let parsed_tree = innertube_rs::parser::Parser::parse_tree(items_val);
            for node in &parsed_tree {
                match node {
                    innertube_rs::parser::YTNode::Video(v) => {
                        if v.id.is_empty() || v.id == video_id || !seen.insert(v.id.clone()) {
                            continue;
                        }
                        videos.push(VideoSummary {
                            video_id: v.id.clone(),
                            title: v.title.clone(),
                            author: v.author.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
                            channel_id: v.author.as_ref().and_then(|a| a.id.clone()),
                            duration: v.duration.clone(),
                            view_count: v.view_count.clone(),
                            published_time: v.published_time.clone(),
                            thumbnail_url: v
                                .thumbnails
                                .thumbnails
                                .last()
                                .or_else(|| v.thumbnails.thumbnails.first())
                                .map(|t| normalize_url(&t.url)),
                            avatar_url: v
                                .author
                                .as_ref()
                                .and_then(|a| a.avatar_url().map(normalize_url)),
                            is_live: v.is_live,
                        });
                    }
                    innertube_rs::parser::YTNode::CompactVideo(cv) => {
                        let Some(vid) = cv.video_id.as_ref().filter(|id| !id.is_empty()) else {
                            continue;
                        };
                        if vid == video_id || !seen.insert(vid.clone()) {
                            continue;
                        }
                        let author = cv
                            .short_byline_text
                            .clone()
                            .or_else(|| cv.long_byline_text.clone())
                            .unwrap_or_default();
                        let channel_id = cv
                            .author
                            .as_ref()
                            .and_then(|a| {
                                a.pointer("/runs/0/navigationEndpoint/browseEndpoint/browseId")
                            })
                            .and_then(|s| s.as_str())
                            .map(str::to_string);
                        let thumbnail_url = cv.thumbnails.as_ref().and_then(|ts| {
                            ts.thumbnails
                                .last()
                                .or_else(|| ts.thumbnails.first())
                                .map(|t| normalize_url(&t.url))
                        });
                        videos.push(VideoSummary {
                            video_id: vid.clone(),
                            title: cv.title.clone().unwrap_or_default(),
                            author,
                            channel_id,
                            duration: cv.length_text.clone(),
                            view_count: cv
                                .short_view_count
                                .clone()
                                .or_else(|| cv.view_count.clone()),
                            published_time: cv.published.clone(),
                            thumbnail_url,
                            avatar_url: None,
                            is_live: false,
                        });
                    }
                    _ => {}
                }
            }
            if next_token.is_none() {
                next_token = parsed_tree.find_continuation_token();
            }
        }
    }
    (videos, next_token)
}

fn map_and_dedupe_related_videos(
    related: Vec<innertube_rs::models::next::RelatedVideo>,
    current_video_id: &str,
) -> Vec<VideoSummary> {
    let mut seen = HashSet::new();
    related
        .into_iter()
        .filter(|r| {
            !r.video_id.is_empty()
                && r.video_id != current_video_id
                && seen.insert(r.video_id.clone())
        })
        .map(|r| VideoSummary {
            video_id: r.video_id,
            title: r.title,
            author: r.author,
            channel_id: r.author_id,
            duration: r.duration_text,
            view_count: r.view_count_text,
            published_time: r.published_time_text,
            thumbnail_url: r
                .thumbnails
                .last()
                .or_else(|| r.thumbnails.first())
                .map(|t| normalize_url(&t.url)),
            avatar_url: r.author_avatar.map(|u| normalize_url(&u)),
            is_live: r.is_live,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        AudioTrackOption, YouTubeService, extract_reply_continuation_from_next_json,
        is_ytdlp_newer, pick_preferred_audio_track, select_diverse_audio_candidates,
    };

    #[test]
    fn extracts_modern_reply_continuation_token() {
        let raw = serde_json::json!({
            "onResponseReceivedEndpoints": [{
                "reloadContinuationItemsCommand": {
                    "continuationItems": [{
                        "commentThreadRenderer": {
                            "commentViewModel": {
                                "commentViewModel": {
                                    "commentId": "Ugx123"
                                }
                            },
                            "replies": {
                                "commentRepliesRenderer": {
                                    "contents": [{
                                        "continuationItemRenderer": {
                                            "button": {
                                                "buttonRenderer": {
                                                    "command": {
                                                        "continuationCommand": {
                                                            "token": "REPLY_TOK_ABC"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }]
        });
        assert_eq!(
            extract_reply_continuation_from_next_json(&raw, "Ugx123").as_deref(),
            Some("REPLY_TOK_ABC")
        );
    }

    #[test]
    fn prefers_default_then_app_language_audio() {
        let tracks = vec![
            AudioTrackOption {
                label: "Spanish".into(),
                url: "es".into(),
                is_default: false,
            },
            AudioTrackOption {
                label: "English (US)".into(),
                url: "en".into(),
                is_default: false,
            },
        ];
        assert_eq!(
            pick_preferred_audio_track(&tracks, "en").map(|t| t.url.as_str()),
            Some("en")
        );

        let with_default = vec![
            AudioTrackOption {
                label: "English (US)".into(),
                url: "en".into(),
                is_default: false,
            },
            AudioTrackOption {
                label: "Japanese original".into(),
                url: "ja".into(),
                is_default: true,
            },
        ];
        assert_eq!(
            pick_preferred_audio_track(&with_default, "en").map(|t| t.url.as_str()),
            Some("ja")
        );
    }

    #[test]
    fn parses_modern_comment_replies_json() {
        let sample = serde_json::json!({
            "onResponseReceivedEndpoints": [{
                "appendContinuationItemsAction": {
                    "continuationItems": [{
                        "commentViewModel": {
                            "commentKey": "Egw123",
                            "commentId": "UgxReply1"
                        }
                    }]
                }
            }],
            "frameworkUpdates": {
                "entityBatchUpdate": {
                    "mutations": [{
                        "payload": {
                            "commentEntityPayload": {
                                "key": "Egw123",
                                "properties": {
                                    "commentId": "UgxReply1",
                                    "content": { "content": "Nice video!" },
                                    "publishedTime": "2 hours ago"
                                },
                                "author": {
                                    "displayName": "Alice",
                                    "avatarThumbnailUrl": "https://yt3.ggpht.com/a.jpg"
                                },
                                "toolbar": {
                                    "likeCountNotliked": "14"
                                }
                            }
                        }
                    }]
                }
            }
        });
        let replies = super::parse_comment_replies_json(&sample);
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].id, "UgxReply1");
        assert_eq!(replies[0].author, "Alice");
        assert_eq!(replies[0].text, "Nice video!");
        assert_eq!(replies[0].like_count.as_deref(), Some("14"));
    }

    #[test]
    fn compares_ytdlp_calver_versions() {
        assert!(is_ytdlp_newer("2026.12.26", "2026.12.12"));
        assert!(is_ytdlp_newer("2026.12.12.1", "2026.12.12"));
        assert!(!is_ytdlp_newer("2026.12.12", "2026.12.12"));
        assert!(!is_ytdlp_newer("2026.11.30", "2026.12.12"));
    }

    #[test]
    fn diverse_audio_candidates_include_opus_alongside_m4a() {
        let sorted = vec![
            (178.0, "m4a".to_string(), "m4a-1".to_string()),
            (178.0, "m4a".to_string(), "m4a-2".to_string()),
            (178.0, "m4a".to_string(), "m4a-3".to_string()),
            (178.0, "m4a".to_string(), "m4a-4".to_string()),
            (128.0, "webm".to_string(), "opus-1".to_string()),
            (96.0, "webm".to_string(), "opus-2".to_string()),
        ];
        let picked = select_diverse_audio_candidates(&sorted);
        assert_eq!(picked, vec!["m4a-1", "m4a-2", "m4a-3", "opus-1", "opus-2"]);
    }

    #[test]
    fn parses_live_chat_send_response_actions_and_client_id() {
        let raw = serde_json::json!({
            "actions": [{
                "addChatItemAction": {
                    "clientId": "rustytube-123",
                    "item": {
                        "liveChatTextMessageRenderer": {
                            "id": "ChwServerId1",
                            "message": { "runs": [{ "text": "hello world" }] },
                            "authorName": { "simpleText": "ChannelName" }
                        }
                    }
                }
            }]
        });
        let items = super::parse_live_chat_items_from_raw(&raw);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "ChwServerId1");
        assert_eq!(items[0].client_id.as_deref(), Some("rustytube-123"));
        assert_eq!(items[0].author, "ChannelName");
        assert_eq!(items[0].message, "hello world");
    }

    #[test]
    fn promotes_ytdlp_primary_after_consecutive_failures_and_resets() {
        let svc = YouTubeService::new(None).unwrap();
        assert!(!svc.is_ytdlp_primary());
        svc.report_innertube_playback_failure("vid1");
        assert!(!svc.is_ytdlp_primary());
        svc.report_innertube_playback_success();
        svc.report_innertube_playback_failure("vid2");
        assert!(!svc.is_ytdlp_primary());
        svc.report_innertube_playback_failure("vid3");
        assert!(svc.is_ytdlp_primary());
    }

    #[test]
    fn parses_ytdlp_formats_json_preferring_non_dubbed_audio_and_note_labels() {
        let sample = serde_json::json!({
            "formats": [
                {
                    "url": "https://cdn/v720",
                    "protocol": "https",
                    "vcodec": "avc1",
                    "acodec": "none",
                    "height": 534,
                    "fps": 30.0,
                    "format_note": "720p"
                },
                {
                    "url": "https://cdn/a_dub",
                    "protocol": "https",
                    "vcodec": "none",
                    "acodec": "mp4a.40.2",
                    "abr": 128.0,
                    "ext": "m4a",
                    "format_note": "English dubbed-auto"
                },
                {
                    "url": "https://cdn/a_opus",
                    "protocol": "https",
                    "vcodec": "none",
                    "acodec": "opus",
                    "abr": 128.0,
                    "ext": "webm"
                }
            ]
        });
        let (videos, audios, _muxed) = super::parse_ytdlp_formats_json(&sample).unwrap();
        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].label, "720p");
        let picked = select_diverse_audio_candidates(&audios);
        assert_eq!(picked[0], "https://cdn/a_opus");
    }

    #[test]
    fn stream_resolver_mode_controls_ytdlp_primary_and_clears_cache() {
        let svc = YouTubeService::new(None).unwrap();
        assert_eq!(
            svc.stream_resolver_mode(),
            super::StreamResolverMode::Hybrid
        );
        svc.report_innertube_playback_failure("vid1");
        svc.report_innertube_playback_failure("vid2");
        assert!(svc.is_ytdlp_primary());

        svc.set_stream_resolver_mode(super::StreamResolverMode::InnertubeOnly);
        assert_eq!(
            svc.stream_resolver_mode(),
            super::StreamResolverMode::InnertubeOnly
        );
        assert!(!svc.is_ytdlp_primary());
        svc.report_innertube_playback_failure("vid3");
        svc.report_innertube_playback_failure("vid4");
        assert!(!svc.is_ytdlp_primary());

        svc.set_stream_resolver_mode(super::StreamResolverMode::YtdlpOnly);
        assert!(svc.is_ytdlp_primary());
    }

    #[test]
    fn extracts_watch_like_count_views_and_dislike_state() {
        let sample = serde_json::json!({
            "videoPrimaryInfoRenderer": {
                "viewCount": {
                    "videoViewCountRenderer": {
                        "viewCount": { "simpleText": "2,412,000 views" },
                        "shortViewCount": { "simpleText": "2.4M views" }
                    }
                },
                "relativeDateText": { "simpleText": "10 days ago" },
                "videoActions": {
                    "menuRenderer": {
                        "topLevelButtons": [{
                            "segmentedLikeDislikeButtonViewModel": {
                                "likeButtonViewModel": {
                                    "likeButtonViewModel": {
                                        "toggleButtonViewModel": {
                                            "toggleButtonViewModel": {
                                                "isToggled": false,
                                                "defaultButtonViewModel": {
                                                    "buttonViewModel": {
                                                        "title": "28K",
                                                        "accessibilityText": "like this video along with 28,402 other people"
                                                    }
                                                }
                                            }
                                        },
                                        "likeStatusEntity": { "likeStatus": "DISLIKE" }
                                    }
                                },
                                "dislikeButtonViewModel": {
                                    "dislikeButtonViewModel": {
                                        "toggleButtonViewModel": {
                                            "toggleButtonViewModel": { "isToggled": true }
                                        }
                                    }
                                }
                            }
                        }]
                    }
                }
            }
        });
        let mut status = super::WatchAccountStatus::default();
        super::extract_watch_account_flags(&sample, &mut status);
        assert!(!status.is_liked);
        assert!(status.is_disliked);
        assert_eq!(status.like_count, Some(28402));
        assert_eq!(status.like_count_text.as_deref(), Some("28K"));
        assert_eq!(status.view_count_text.as_deref(), Some("2,412,000 views"));
        assert_eq!(status.published_date.as_deref(), Some("10 days ago"));
    }

    #[test]
    fn has_hd_streams_detects_hd_above_360p() {
        let sd_only = vec![super::StreamOption {
            label: "360p".to_string(),
            url: "https://example.com/360".to_string(),
            height: 360,
            is_muxed: true,
        }];
        assert!(!super::has_hd_streams(&sd_only));

        let with_hd = vec![
            super::StreamOption {
                label: "720p".to_string(),
                url: "https://example.com/720".to_string(),
                height: 720,
                is_muxed: false,
            },
            sd_only[0].clone(),
        ];
        assert!(super::has_hd_streams(&with_hd));
    }

    #[test]
    fn parses_up_next_continuation_append_items() {
        let sample = serde_json::json!({
            "onResponseReceivedEndpoints": [{
                "appendContinuationItemsAction": {
                    "continuationItems": [
                        {
                            "compactVideoRenderer": {
                                "videoId": "next_vid_123",
                                "title": { "simpleText": "Next Up Video" },
                                "shortBylineText": {
                                    "runs": [{
                                        "text": "Test Channel",
                                        "navigationEndpoint": {
                                            "browseEndpoint": { "browseId": "UC123" }
                                        }
                                    }]
                                },
                                "lengthText": { "simpleText": "5:10" },
                                "shortViewCountText": { "simpleText": "12K views" },
                                "publishedTimeText": { "simpleText": "2 days ago" },
                                "thumbnail": {
                                    "thumbnails": [{ "url": "https://i.ytimg.com/vi/next_vid_123/hqdefault.jpg", "width": 480, "height": 360 }]
                                }
                            }
                        },
                        {
                            "continuationItemRenderer": {
                                "continuationEndpoint": {
                                    "continuationCommand": {
                                        "token": "NEXT_CONT_TOKEN_2"
                                    }
                                }
                            }
                        }
                    ]
                }
            }]
        });
        let (videos, token) = super::parse_up_next_continuation_json("curr_vid", &sample);
        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].video_id, "next_vid_123");
        assert_eq!(videos[0].title, "Next Up Video");
        assert_eq!(token.as_deref(), Some("NEXT_CONT_TOKEN_2"));
    }

    #[test]
    #[ignore]
    fn inspect_watch_streams() {
        let svc = YouTubeService::new(None).unwrap();
        let vid = "oFtcsJkzxT8";
        let watch = svc.load_watch_blocking(vid.to_string()).unwrap();
        let http = svc.http_client();
        for opt in watch.stream_options.iter().take(3) {
            let ua = innertube_rs::constants::clients::VISIONOS_USER_AGENT;
            let status = svc.runtime().block_on(async {
                http.get(&opt.url).header("User-Agent", ua).header("Range", "bytes=0-1023").send().await.map(|r| r.status().as_u16())
            });
            println!("REQWEST {} (muxed={}): {:?}", opt.label, opt.is_muxed, status);
            let player = crate::player::MpvPlayer::new_with_volume(0.0, true);
            player.load(opt.url.clone(), watch.audio_url.clone(), None);
            for _ in 0..35 {
                std::thread::sleep(std::time::Duration::from_millis(120));
                let snap = player.snapshot();
                if snap.error.is_some() || (!snap.is_loading && snap.duration_secs > 0.0) {
                    println!("MPVPLAYER {}: playing={} dur={} err={:?}", opt.label, snap.is_playing, snap.duration_secs, snap.error);
                    break;
                }
            }
        }
    }
}
