use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::empty::{
    Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Icon, Sizable as _, StyledExt as _};
use gpui_kit::{
    AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, MouseButton,
    ObjectFit, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img, prelude::FluentBuilder as _, px, relative, rgb,
};

use crate::app::cards::render_grid_video_card;
use crate::app::{DownloadsSplitLayout, Route, YouTubeApp, load_saved_string, save_string_setting};
use crate::youtube::{
    AudioTrackOption, CaptionTrackOption, StreamOption, VideoDetail, VideoSummary, WatchData,
    YouTubeService, pick_preferred_audio_track,
};

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadStatus {
    Preparing,
    Downloading {
        progress: f32,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        stage: String,
    },
    Paused {
        progress: f32,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        stage: String,
    },
    Muxing,
    Completed,
    Failed(String),
}

#[derive(Debug, Clone, Default)]
pub struct DownloadControl {
    pub paused: Arc<AtomicBool>,
    pub cancelled: Arc<AtomicBool>,
}

#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub id: String,
    pub video_id: String,
    pub title: String,
    pub author: String,
    pub channel_id: Option<String>,
    pub thumbnail_url: Option<String>,
    pub avatar_url: Option<String>,
    pub quality_label: String,
    pub audio_label: Option<String>,
    pub subtitle_label: Option<String>,
    pub file_path: String,
    pub file_size_bytes: u64,
    pub status: DownloadStatus,
}

#[derive(Debug, Clone)]
pub struct DownloadModalState {
    pub summary: VideoSummary,
    pub loading: bool,
    pub error: Option<String>,
    pub stream_options: Vec<StreamOption>,
    pub audio_tracks: Vec<AudioTrackOption>,
    pub fallback_audio_url: Option<String>,
    pub caption_tracks: Vec<CaptionTrackOption>,
    pub selected_stream_idx: usize,
    pub selected_audio_idx: Option<usize>,
    pub selected_caption_idx: Option<usize>,
}

#[derive(Default)]
struct ProgressSnapshot {
    progress: f32,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    stage: String,
    muxing: bool,
    done: bool,
    file_path: Option<String>,
    file_size_bytes: u64,
    error: Option<String>,
}

pub fn default_download_dir() -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home_path = PathBuf::from(home);
        let downloads = home_path.join("Downloads");
        if downloads.exists() {
            return downloads.join("RustyTube").to_string_lossy().to_string();
        }
        return home_path.join("RustyTube").to_string_lossy().to_string();
    }
    "/tmp/RustyTube".to_string()
}

pub fn load_saved_download_dir() -> String {
    let saved = load_saved_string("download_dir", "");
    if saved.trim().is_empty() {
        default_download_dir()
    } else {
        saved
    }
}

pub fn save_download_dir(dir: &str) {
    save_string_setting("download_dir", dir.trim());
}

fn downloads_db_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| {
        PathBuf::from(h)
            .join(".config")
            .join("youtube-gpui")
            .join("downloads.json")
    })
}

pub fn load_saved_downloads() -> Vec<DownloadItem> {
    let Some(path) = downloads_db_path() else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Array(arr)) = serde_json::from_str(&raw) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for v in arr {
        let Some(obj) = v.as_object() else {
            continue;
        };
        let status_str = obj
            .get("status")
            .and_then(|s| s.as_str())
            .unwrap_or("completed");
        let file_path = obj
            .get("file_path")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string();
        if status_str == "completed"
            && (file_path.is_empty() || !std::path::Path::new(&file_path).exists())
        {
            continue;
        }
        let status = if status_str == "paused" {
            let progress = obj
                .get("paused_progress")
                .and_then(|n| n.as_f64())
                .unwrap_or(0.0) as f32;
            let downloaded_bytes = obj
                .get("paused_downloaded_bytes")
                .and_then(|n| n.as_u64())
                .unwrap_or(0);
            let total_bytes = obj.get("paused_total_bytes").and_then(|n| n.as_u64());
            let stage = obj
                .get("paused_stage")
                .and_then(|s| s.as_str())
                .unwrap_or("Paused")
                .to_string();
            DownloadStatus::Paused {
                progress,
                downloaded_bytes,
                total_bytes,
                stage,
            }
        } else {
            DownloadStatus::Completed
        };
        let file_size_bytes = std::fs::metadata(&file_path)
            .map(|m| m.len())
            .unwrap_or_else(|_| {
                obj.get("file_size_bytes")
                    .and_then(|n| n.as_u64())
                    .unwrap_or(0)
            });
        items.push(DownloadItem {
            id: obj
                .get("id")
                .and_then(|s| s.as_str())
                .unwrap_or_default()
                .to_string(),
            video_id: obj
                .get("video_id")
                .and_then(|s| s.as_str())
                .unwrap_or_default()
                .to_string(),
            title: obj
                .get("title")
                .and_then(|s| s.as_str())
                .unwrap_or("Downloaded Video")
                .to_string(),
            author: obj
                .get("author")
                .and_then(|s| s.as_str())
                .unwrap_or_default()
                .to_string(),
            channel_id: obj
                .get("channel_id")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string()),
            thumbnail_url: obj
                .get("thumbnail_url")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string())
                .or_else(|| {
                    let vid = obj.get("video_id").and_then(|s| s.as_str()).unwrap_or_default();
                    if vid.is_empty() {
                        None
                    } else {
                        Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"))
                    }
                }),
            avatar_url: obj
                .get("avatar_url")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string()),
            quality_label: obj
                .get("quality_label")
                .and_then(|s| s.as_str())
                .unwrap_or("Video")
                .to_string(),
            audio_label: obj
                .get("audio_label")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string()),
            subtitle_label: obj
                .get("subtitle_label")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string()),
            file_path,
            file_size_bytes,
            status,
        });
    }
    items
}

pub fn save_completed_downloads(items: &[DownloadItem]) {
    let Some(path) = downloads_db_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let arr: Vec<serde_json::Value> = items
        .iter()
        .filter(|it| {
            matches!(
                it.status,
                DownloadStatus::Completed
                    | DownloadStatus::Paused { .. }
                    | DownloadStatus::Downloading { .. }
            )
        })
        .map(|it| {
            let mut m = serde_json::Map::new();
            m.insert("id".into(), serde_json::Value::String(it.id.clone()));
            match &it.status {
                DownloadStatus::Paused {
                    progress,
                    downloaded_bytes,
                    total_bytes,
                    stage,
                }
                | DownloadStatus::Downloading {
                    progress,
                    downloaded_bytes,
                    total_bytes,
                    stage,
                } => {
                    m.insert("status".into(), serde_json::Value::String("paused".into()));
                    if let Some(num) = serde_json::Number::from_f64(*progress as f64) {
                        m.insert("paused_progress".into(), serde_json::Value::Number(num));
                    }
                    m.insert(
                        "paused_downloaded_bytes".into(),
                        serde_json::Value::Number((*downloaded_bytes).into()),
                    );
                    if let Some(tb) = total_bytes {
                        m.insert(
                            "paused_total_bytes".into(),
                            serde_json::Value::Number((*tb).into()),
                        );
                    }
                    m.insert(
                        "paused_stage".into(),
                        serde_json::Value::String(stage.clone()),
                    );
                }
                _ => {
                    m.insert(
                        "status".into(),
                        serde_json::Value::String("completed".into()),
                    );
                }
            }
            m.insert(
                "video_id".into(),
                serde_json::Value::String(it.video_id.clone()),
            );
            m.insert("title".into(), serde_json::Value::String(it.title.clone()));
            m.insert(
                "author".into(),
                serde_json::Value::String(it.author.clone()),
            );
            if let Some(cid) = &it.channel_id {
                m.insert("channel_id".into(), serde_json::Value::String(cid.clone()));
            }
            if let Some(t) = &it.thumbnail_url {
                m.insert("thumbnail_url".into(), serde_json::Value::String(t.clone()));
            }
            if let Some(av) = &it.avatar_url {
                m.insert("avatar_url".into(), serde_json::Value::String(av.clone()));
            }
            m.insert(
                "quality_label".into(),
                serde_json::Value::String(it.quality_label.clone()),
            );
            if let Some(a) = &it.audio_label {
                m.insert("audio_label".into(), serde_json::Value::String(a.clone()));
            }
            if let Some(s) = &it.subtitle_label {
                m.insert(
                    "subtitle_label".into(),
                    serde_json::Value::String(s.clone()),
                );
            }
            m.insert(
                "file_path".into(),
                serde_json::Value::String(it.file_path.clone()),
            );
            m.insert(
                "file_size_bytes".into(),
                serde_json::Value::Number(it.file_size_bytes.into()),
            );
            serde_json::Value::Object(m)
        })
        .collect();
    if let Ok(json) = serde_json::to_string_pretty(&serde_json::Value::Array(arr)) {
        let _ = std::fs::write(path, json);
    }
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "video".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
}

fn format_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * MB;
    if bytes as f64 >= GB {
        format!("{:.2} GB", bytes as f64 / GB)
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / MB)
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

fn modal_from_watch(summary: VideoSummary, watch: &WatchData) -> DownloadModalState {
    let app_lang = crate::youtube::detect_app_language();
    let pref_audio = pick_preferred_audio_track(&watch.audio_tracks, &app_lang)
        .and_then(|t| watch.audio_tracks.iter().position(|x| x.label == t.label));
    let selected_audio_idx = pref_audio.or_else(|| {
        if watch.audio_tracks.is_empty() {
            None
        } else {
            Some(0)
        }
    });

    DownloadModalState {
        summary,
        loading: false,
        error: if watch.stream_options.is_empty() {
            Some("No downloadable video streams found for this video".to_string())
        } else {
            None
        },
        stream_options: watch.stream_options.clone(),
        audio_tracks: watch.audio_tracks.clone(),
        fallback_audio_url: watch.audio_url.clone(),
        caption_tracks: watch.caption_tracks.clone(),
        selected_stream_idx: 0,
        selected_audio_idx,
        selected_caption_idx: None,
    }
}

impl YouTubeApp {
    pub fn active_downloads_count(&self) -> usize {
        self.downloads
            .iter()
            .filter(|d| {
                matches!(
                    d.status,
                    DownloadStatus::Preparing
                        | DownloadStatus::Downloading { .. }
                        | DownloadStatus::Paused { .. }
                        | DownloadStatus::Muxing
                )
            })
            .count()
    }

    pub fn toggle_download_pause(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(ctrl) = self.download_controls.get(id) {
            let next = !ctrl.paused.load(Ordering::Relaxed);
            ctrl.paused.store(next, Ordering::Relaxed);
            if let Some(entry) = self.downloads.iter_mut().find(|d| d.id == id) {
                if next {
                    if let DownloadStatus::Downloading {
                        progress,
                        downloaded_bytes,
                        total_bytes,
                        stage,
                    } = &entry.status
                    {
                        entry.status = DownloadStatus::Paused {
                            progress: *progress,
                            downloaded_bytes: *downloaded_bytes,
                            total_bytes: *total_bytes,
                            stage: stage.clone(),
                        };
                    }
                } else if let DownloadStatus::Paused {
                    progress,
                    downloaded_bytes,
                    total_bytes,
                    stage,
                } = &entry.status
                {
                    entry.status = DownloadStatus::Downloading {
                        progress: *progress,
                        downloaded_bytes: *downloaded_bytes,
                        total_bytes: *total_bytes,
                        stage: stage.clone(),
                    };
                }
            }
            save_completed_downloads(&self.downloads);
            cx.notify();
            return;
        }

        // Restored paused download from a previous session: re-resolve streams & resume
        let Some(item) = self.downloads.iter().find(|d| d.id == id).cloned() else {
            return;
        };
        if !matches!(item.status, DownloadStatus::Paused { .. }) {
            return;
        }
        let dl_id = item.id.clone();
        let control = DownloadControl::default();
        self.download_controls.insert(dl_id.clone(), control.clone());
        if let Some(entry) = self.downloads.iter_mut().find(|d| d.id == id) {
            entry.status = DownloadStatus::Preparing;
        }
        cx.notify();

        let yt = self.yt.clone();
        let vid = item.video_id.clone();
        let target_quality = item.quality_label.clone();
        let target_audio = item.audio_label.clone();
        let dir = std::path::PathBuf::from(&self.download_dir);
        let safe_title = sanitize_filename(&item.title);
        let progress = Arc::new(Mutex::new(ProgressSnapshot {
            stage: "Resuming download...".to_string(),
            ..Default::default()
        }));
        let progress_bg = progress.clone();
        let control_bg = control.clone();

        let use_ytdlp = self.use_ytdlp_downloads;
        let vid_for_ytdlp = vid.clone();
        std::thread::spawn(move || {
            let res = if use_ytdlp {
                let target_h: u32 = target_quality
                    .trim_end_matches("p60")
                    .trim_end_matches('p')
                    .parse()
                    .unwrap_or(720);
                run_ytdlp_download_job(
                    &vid_for_ytdlp,
                    &dir,
                    &safe_title,
                    &target_quality,
                    target_h,
                    None,
                    &progress_bg,
                    &control_bg,
                )
            } else {
                yt.load_watch_blocking(vid)
                    .map_err(|e| e.to_string())
                    .and_then(|watch| {
                        let stream = watch
                            .stream_options
                            .iter()
                            .find(|s| s.label == target_quality)
                            .or_else(|| watch.stream_options.first())
                            .cloned()
                            .ok_or_else(|| "No video stream found".to_string())?;
                        let audio_url = if stream.is_muxed {
                            None
                        } else if let Some(lbl) = &target_audio {
                            watch
                                .audio_tracks
                                .iter()
                                .find(|a| &a.label == lbl)
                                .map(|a| a.url.clone())
                                .or(watch.audio_url.clone())
                        } else {
                            watch.audio_url.clone()
                        };
                        execute_download_with_policy(
                            false,
                            &yt,
                            &vid_for_ytdlp,
                            &dir,
                            &safe_title,
                            &stream.label,
                            stream.height,
                            &stream.url,
                            audio_url.as_deref(),
                            None,
                            &progress_bg,
                            &control_bg,
                        )
                    })
                    .or_else(|err| {
                        if !control_bg.cancelled.load(Ordering::Relaxed)
                            && crate::youtube::find_ytdlp_binary().is_some()
                        {
                            tracing::warn!(error = %err, video_id = %vid_for_ytdlp, "Direct download resume failed, falling back to yt-dlp");
                            let target_h: u32 = target_quality
                                .trim_end_matches("p60")
                                .trim_end_matches('p')
                                .parse()
                                .unwrap_or(720);
                            run_ytdlp_download_job(
                                &vid_for_ytdlp,
                                &dir,
                                &safe_title,
                                &target_quality,
                                target_h,
                                None,
                                &progress_bg,
                                &control_bg,
                            )
                        } else {
                            Err(err)
                        }
                    })
            };
            let mut guard = progress_bg.lock().unwrap();
            match res {
                Ok((final_path, size)) => {
                    guard.file_path = Some(final_path);
                    guard.file_size_bytes = size;
                    guard.progress = 1.0;
                    guard.muxing = false;
                    guard.done = true;
                }
                Err(err) => {
                    guard.error = Some(err);
                    guard.muxing = false;
                    guard.done = true;
                }
            }
        });

        let poll_id = dl_id.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(160))
                    .await;
                let snap = {
                    let g = progress.lock().unwrap();
                    (
                        g.progress,
                        g.downloaded_bytes,
                        g.total_bytes,
                        g.stage.clone(),
                        g.muxing,
                        g.done,
                        g.file_path.clone(),
                        g.file_size_bytes,
                        g.error.clone(),
                    )
                };
                let finished = this
                    .update(cx, |app, cx| {
                        let Some(entry) = app.downloads.iter_mut().find(|d| d.id == poll_id) else {
                            return true;
                        };
                        if snap.5 {
                            app.download_controls.remove(&poll_id);
                            if let Some(err) = snap.8.clone() {
                                entry.status = DownloadStatus::Failed(err.clone());
                                app.show_toast(format!("Download failed: {err}"), cx);
                            } else {
                                if let Some(path) = snap.6.clone() {
                                    entry.file_path = path;
                                }
                                entry.file_size_bytes = snap.7;
                                entry.status = DownloadStatus::Completed;
                                let completed_title = entry.title.clone();
                                save_completed_downloads(&app.downloads);
                                app.show_toast(format!("Download complete: {completed_title}"), cx);
                            }
                            cx.notify();
                            return true;
                        }
                        if snap.4 {
                            entry.status = DownloadStatus::Muxing;
                        } else if control.paused.load(Ordering::Relaxed) {
                            entry.status = DownloadStatus::Paused {
                                progress: snap.0,
                                downloaded_bytes: snap.1,
                                total_bytes: snap.2,
                                stage: snap.3,
                            };
                        } else {
                            entry.status = DownloadStatus::Downloading {
                                progress: snap.0,
                                downloaded_bytes: snap.1,
                                total_bytes: snap.2,
                                stage: snap.3,
                            };
                        }
                        cx.notify();
                        false
                    })
                    .unwrap_or(true);
                if finished {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn open_download_modal(&mut self, mut summary: VideoSummary, cx: &mut Context<Self>) {
        if summary.thumbnail_url.is_none() && !summary.video_id.is_empty() {
            summary.thumbnail_url = Some(format!(
                "https://i.ytimg.com/vi/{}/hqdefault.jpg",
                summary.video_id
            ));
        }
        if let Some(t) = &summary.thumbnail_url {
            self.enqueue_image(t.clone(), cx);
        }
        if let Some(av) = &summary.avatar_url {
            self.enqueue_image(av.clone(), cx);
        } else if let Some(cid) = &summary.channel_id {
            self.enqueue_channel_avatar(cid.clone(), cx);
        }
        if let Some(watch) = &self.watch_data {
            if watch.detail.video_id == summary.video_id && !watch.stream_options.is_empty() {
                if summary.avatar_url.is_none() {
                    summary.avatar_url = watch.detail.author_avatar.clone();
                }
                if summary.channel_id.is_none() && !watch.detail.channel_id.is_empty() {
                    summary.channel_id = Some(watch.detail.channel_id.clone());
                }
                let modal = modal_from_watch(summary.clone(), watch);
                if let Some(av) = &summary.avatar_url {
                    self.enqueue_image(av.clone(), cx);
                } else if let Some(cid) = &summary.channel_id {
                    self.enqueue_channel_avatar(cid.clone(), cx);
                }
                self.download_modal = Some(modal);
                cx.notify();
                return;
            }
        }

        let vid = summary.video_id.clone();
        self.download_modal = Some(DownloadModalState {
            summary,
            loading: true,
            error: None,
            stream_options: Vec::new(),
            audio_tracks: Vec::new(),
            fallback_audio_url: None,
            caption_tracks: Vec::new(),
            selected_stream_idx: 0,
            selected_audio_idx: None,
            selected_caption_idx: None,
        });
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.load_watch_blocking(vid) })
                .await;
            this.update(cx, |app, cx| {
                let Some(modal) = app.download_modal.as_mut() else {
                    return;
                };
                modal.loading = false;
                match res {
                    Ok(watch) => {
                        let mut summary = modal.summary.clone();
                        if summary.avatar_url.is_none() {
                            summary.avatar_url = watch.detail.author_avatar.clone();
                        }
                        if summary.channel_id.is_none() && !watch.detail.channel_id.is_empty() {
                            summary.channel_id = Some(watch.detail.channel_id.clone());
                        }
                        *modal = modal_from_watch(summary.clone(), &watch);
                        if let Some(av) = summary.avatar_url {
                            app.enqueue_image(av, cx);
                        } else if let Some(cid) = summary.channel_id {
                            app.enqueue_channel_avatar(cid, cx);
                        }
                    }
                    Err(e) => {
                        modal.error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn start_selected_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.download_modal.clone() else {
            return;
        };
        let Some(stream) = modal.stream_options.get(modal.selected_stream_idx).cloned() else {
            return;
        };

        let audio_opt = modal
            .selected_audio_idx
            .and_then(|i| modal.audio_tracks.get(i))
            .cloned();
        let audio_url = if stream.is_muxed {
            None
        } else {
            audio_opt
                .as_ref()
                .map(|a| a.url.clone())
                .or_else(|| modal.fallback_audio_url.clone())
        };
        let audio_label = audio_opt.as_ref().map(|a| a.label.clone());

        let caption_opt = modal
            .selected_caption_idx
            .and_then(|i| modal.caption_tracks.get(i))
            .cloned();
        let subtitle_label = caption_opt.as_ref().map(|c| c.name.clone());

        let dl_id = format!(
            "dl-{}-{}",
            modal.summary.video_id,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        );

        let dir = PathBuf::from(&self.download_dir);
        let safe_title = sanitize_filename(&modal.summary.title);
        let base_file = dir.join(format!("{safe_title} [{}].mp4", stream.label));

        let item = DownloadItem {
            id: dl_id.clone(),
            video_id: modal.summary.video_id.clone(),
            title: modal.summary.title.clone(),
            author: modal.summary.author.clone(),
            channel_id: modal.summary.channel_id.clone(),
            thumbnail_url: modal.summary.thumbnail_url.clone().or_else(|| {
                Some(format!(
                    "https://i.ytimg.com/vi/{}/hqdefault.jpg",
                    modal.summary.video_id
                ))
            }),
            avatar_url: modal.summary.avatar_url.clone(),
            quality_label: stream.label.clone(),
            audio_label: audio_label.clone(),
            subtitle_label: subtitle_label.clone(),
            file_path: base_file.to_string_lossy().to_string(),
            file_size_bytes: 0,
            status: DownloadStatus::Preparing,
        };

        let control = DownloadControl::default();
        self.download_controls.insert(dl_id.clone(), control.clone());
        self.downloads.insert(0, item);
        self.download_modal = None;
        self.focus_handle.focus(window, cx);
        self.show_toast(
            format!("Downloading {} ({})", modal.summary.title, stream.label),
            cx,
        );
        cx.notify();

        let progress = Arc::new(Mutex::new(ProgressSnapshot {
            stage: "Starting download...".to_string(),
            ..Default::default()
        }));
        let progress_bg = progress.clone();
        let control_bg = control.clone();
        let yt = self.yt.clone();
        let use_ytdlp = self.use_ytdlp_downloads;
        let video_id_for_dl = modal.summary.video_id.clone();
        let video_url = stream.url.clone();
        let target_height = stream.height;
        let title_for_file = safe_title;
        let quality_for_file = stream.label.clone();

        std::thread::spawn(move || {
            let res = execute_download_with_policy(
                use_ytdlp,
                &yt,
                &video_id_for_dl,
                &dir,
                &title_for_file,
                &quality_for_file,
                target_height,
                &video_url,
                audio_url.as_deref(),
                caption_opt.as_ref(),
                &progress_bg,
                &control_bg,
            );
            let mut guard = progress_bg.lock().unwrap();
            match res {
                Ok((final_path, size)) => {
                    guard.file_path = Some(final_path);
                    guard.file_size_bytes = size;
                    guard.progress = 1.0;
                    guard.muxing = false;
                    guard.done = true;
                }
                Err(err) => {
                    guard.error = Some(err);
                    guard.muxing = false;
                    guard.done = true;
                }
            }
        });

        let poll_id = dl_id.clone();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(160))
                    .await;

                let snap = {
                    let g = progress.lock().unwrap();
                    (
                        g.progress,
                        g.downloaded_bytes,
                        g.total_bytes,
                        g.stage.clone(),
                        g.muxing,
                        g.done,
                        g.file_path.clone(),
                        g.file_size_bytes,
                        g.error.clone(),
                    )
                };

                let finished = this
                    .update_in(cx, |app, _window, cx| {
                        let Some(entry) = app.downloads.iter_mut().find(|d| d.id == poll_id) else {
                            return true;
                        };
                        if snap.5 {
                            app.download_controls.remove(&poll_id);
                            if let Some(err) = snap.8.clone() {
                                entry.status = DownloadStatus::Failed(err.clone());
                                app.show_toast(format!("Download failed: {err}"), cx);
                            } else {
                                if let Some(path) = snap.6.clone() {
                                    entry.file_path = path;
                                }
                                entry.file_size_bytes = snap.7;
                                entry.status = DownloadStatus::Completed;
                                let completed_title = entry.title.clone();
                                save_completed_downloads(&app.downloads);
                                app.show_toast(format!("Download complete: {completed_title}"), cx);
                            }
                            cx.notify();
                            return true;
                        }

                        if snap.4 {
                            entry.status = DownloadStatus::Muxing;
                        } else if control.paused.load(Ordering::Relaxed) {
                            entry.status = DownloadStatus::Paused {
                                progress: snap.0,
                                downloaded_bytes: snap.1,
                                total_bytes: snap.2,
                                stage: snap.3,
                            };
                        } else {
                            entry.status = DownloadStatus::Downloading {
                                progress: snap.0,
                                downloaded_bytes: snap.1,
                                total_bytes: snap.2,
                                stage: snap.3,
                            };
                        }
                        cx.notify();
                        false
                    })
                    .unwrap_or(true);

                if finished {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn play_downloaded_video(
        &mut self,
        item: &DownloadItem,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !std::path::Path::new(&item.file_path).exists() {
            self.show_toast("Downloaded file not found on disk", cx);
            return;
        }
        self.miniplayer_active = false;
        self.miniplayer_drag_offset = None;
        self.miniplayer_video = Some(VideoSummary {
            video_id: item.video_id.clone(),
            title: item.title.clone(),
            author: item.author.clone(),
            channel_id: None,
            duration: None,
            view_count: None,
            published_time: None,
            thumbnail_url: None,
            avatar_url: None,
            is_live: false,
        });
        self.watch_loading = false;
        self.watch_error = None;
        self.watch_data = Some(WatchData {
            detail: VideoDetail {
                video_id: item.video_id.clone(),
                title: item.title.clone(),
                author: item.author.clone(),
                channel_id: String::new(),
                author_avatar: None,
                view_count: Some("Downloaded locally".to_string()),
                published_date: None,
                like_count: None,
                like_count_text: None,
                description: format!("Local file: {}", item.file_path),
                duration_seconds: 0,
                is_live: false,
            },
            stream_options: vec![StreamOption {
                label: item.quality_label.clone(),
                url: item.file_path.clone(),
                height: 1080,
                is_muxed: true,
            }],
            selected_video_url: Some(item.file_path.clone()),
            audio_url: None,
            audio_tracks: Vec::new(),
            related_videos: Vec::new(),
            up_next_continuation: None,
            comments: Vec::new(),
            total_comments_text: None,
            caption_tracks: Vec::new(),
            captions: Vec::new(),
            chapters: Vec::new(),
            watchtime_url: None,
            playback_cpn: String::new(),
        });
        self.selected_quality = item.quality_label.clone();
        self.set_route(Route::Watch(item.video_id.clone()));
        self.player.load(item.file_path.clone(), None, None);
        cx.notify();
    }

    pub fn request_delete_download(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(item) = self.downloads.iter().find(|d| d.id == id) {
            self.confirm_delete_download = Some((item.id.clone(), item.title.clone()));
            cx.notify();
        }
    }

    pub fn delete_downloaded_item(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(ctrl) = self.download_controls.remove(id) {
            ctrl.cancelled.store(true, Ordering::Relaxed);
        }
        if let Some(pos) = self.downloads.iter().position(|d| d.id == id) {
            let item = self.downloads.remove(pos);
            let _ = std::fs::remove_file(&item.file_path);
            save_completed_downloads(&self.downloads);
            cx.notify();
        }
    }

    pub fn render_download_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(modal) = self.download_modal.as_ref() else {
            return div().into_any_element();
        };
        let modal_thumb = modal
            .summary
            .thumbnail_url
            .as_ref()
            .and_then(|u| self.thumbnails.get(u))
            .cloned();

        div()
            .id("download-modal-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x000000).opacity(0.64))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| {
                this.download_modal = None;
                this.focus_handle.focus(window, cx);
                cx.notify();
            }))
            .child(
                div()
                    .id("download-modal-card")
                    .flex()
                    .flex_col()
                    .w(px(460.))
                    .max_h(px(600.))
                    .p_5()
                    .gap_4()
                    .rounded(px(18.))
                    .backdrop_blur(px(28.))
                    .backdrop_saturate(1.4)
                    .bg(cx.theme().popover.opacity(0.84))
                    .shadow_xl()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(LucideIcon::Download)
                                            .size(px(18.))
                                            .text_color(cx.theme().foreground),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child("Download Video"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("dl-modal-close")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(cx.theme().secondary))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.download_modal = None;
                                        this.focus_handle.focus(window, cx);
                                        cx.notify();
                                    }))
                                    .child(
                                        Icon::new(LucideIcon::X)
                                            .size(px(16.))
                                            .text_color(cx.theme().foreground),
                                    ),
                            ),
                    )
                    // Video preview card inside modal
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .p_2p5()
                            .rounded(px(12.))
                            .bg(cx.theme().secondary.opacity(0.45))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(112.))
                                    .h(px(63.))
                                    .rounded(px(8.))
                                    .overflow_hidden()
                                    .bg(cx.theme().muted)
                                    .when_some(modal_thumb, |box_div, frame| {
                                        box_div.child(
                                            img(frame)
                                                .size_full()
                                                .rounded(px(8.))
                                                .object_fit(ObjectFit::Cover),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .line_clamp(2)
                                            .child(modal.summary.title.clone()),
                                    )
                                    .when(!modal.summary.author.is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(modal.summary.author.clone()),
                                        )
                                    }),
                            ),
                    )
                    .when(modal.loading, |card| {
                        card.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .py_6()
                                .child(Spinner::new())
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Fetching available qualities, audio tracks, and subtitles..."),
                                ),
                        )
                    })
                    .when_some(modal.error.clone(), |card, err| {
                        card.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(err),
                        )
                    })
                    .when(!modal.loading && modal.error.is_none(), |card| {
                        card.child(
                            div()
                                .id("dl-modal-options")
                                .flex()
                                .flex_col()
                                .gap_3()
                                .max_h(px(340.))
                                .overflow_y_scroll()
                                .on_scroll(|_, _, cx| cx.stop_propagation())
                                // Video Quality
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("Quality"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .children(modal.stream_options.iter().enumerate().map(|(i, opt)| {
                                                    let active = modal.selected_stream_idx == i;
                                                    div()
                                                        .id(SharedString::from(format!("dl-q-{i}")))
                                                        .px_3()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .text_xs()
                                                        .font_medium()
                                                        .cursor_pointer()
                                                        .when(active, |s| {
                                                            s.bg(cx.theme().foreground)
                                                                .text_color(cx.theme().background)
                                                        })
                                                        .when(!active, |s| {
                                                            s.bg(cx.theme().secondary)
                                                                .text_color(cx.theme().foreground)
                                                                .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                                        })
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if let Some(m) = this.download_modal.as_mut() {
                                                                m.selected_stream_idx = i;
                                                                cx.notify();
                                                            }
                                                        }))
                                                        .child(opt.label.clone())
                                                })),
                                        ),
                                )
                                // Audio Track
                                .when(!modal.audio_tracks.is_empty(), |col| {
                                    col.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Audio Track"),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .gap_1p5()
                                                    .children(modal.audio_tracks.iter().enumerate().map(|(i, trk)| {
                                                        let active = modal.selected_audio_idx == Some(i);
                                                        div()
                                                            .id(SharedString::from(format!("dl-a-{i}")))
                                                            .px_3()
                                                            .py_1p5()
                                                            .rounded_full()
                                                            .text_xs()
                                                            .font_medium()
                                                            .cursor_pointer()
                                                            .when(active, |s| {
                                                                s.bg(cx.theme().foreground)
                                                                    .text_color(cx.theme().background)
                                                            })
                                                            .when(!active, |s| {
                                                                s.bg(cx.theme().secondary)
                                                                    .text_color(cx.theme().foreground)
                                                                    .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                                            })
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                if let Some(m) = this.download_modal.as_mut() {
                                                                    m.selected_audio_idx = Some(i);
                                                                    cx.notify();
                                                                }
                                                            }))
                                                            .child(trk.label.clone())
                                                    })),
                                            ),
                                    )
                                })
                                // Subtitles
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("Subtitles"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .child({
                                                    let active = modal.selected_caption_idx.is_none();
                                                    div()
                                                        .id("dl-sub-none")
                                                        .px_3()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .text_xs()
                                                        .font_medium()
                                                        .cursor_pointer()
                                                        .when(active, |s| {
                                                            s.bg(cx.theme().foreground)
                                                                .text_color(cx.theme().background)
                                                        })
                                                        .when(!active, |s| {
                                                            s.bg(cx.theme().secondary)
                                                                .text_color(cx.theme().foreground)
                                                                .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                                        })
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            if let Some(m) = this.download_modal.as_mut() {
                                                                m.selected_caption_idx = None;
                                                                cx.notify();
                                                            }
                                                        }))
                                                        .child("No subtitles")
                                                })
                                                .children(modal.caption_tracks.iter().enumerate().map(|(i, trk)| {
                                                    let active = modal.selected_caption_idx == Some(i);
                                                    div()
                                                        .id(SharedString::from(format!("dl-sub-{i}")))
                                                        .px_3()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .text_xs()
                                                        .font_medium()
                                                        .cursor_pointer()
                                                        .when(active, |s| {
                                                            s.bg(cx.theme().foreground)
                                                                .text_color(cx.theme().background)
                                                        })
                                                        .when(!active, |s| {
                                                            s.bg(cx.theme().secondary)
                                                                .text_color(cx.theme().foreground)
                                                                .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                                        })
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if let Some(m) = this.download_modal.as_mut() {
                                                                m.selected_caption_idx = Some(i);
                                                                cx.notify();
                                                            }
                                                        }))
                                                        .child(trk.name.clone())
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(format!("Save to: {}", self.download_dir)),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                Button::new("dl-cancel")
                                    .outline()
                                    .small()
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.download_modal = None;
                                        this.focus_handle.focus(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .when(!modal.loading && modal.error.is_none(), |card| {
                                card.child(
                                    Button::new("dl-start")
                                        .primary()
                                        .small()
                                        .icon(LucideIcon::Download)
                                        .label("Download")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.start_selected_download(window, cx);
                                        })),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    pub fn render_downloads_page(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dir_display = self.download_dir.clone();
        let dir_open = self.download_dir.clone();
        let viewport_w: f32 = window.viewport_size().width.into();
        let sidebar_w: f32 = if self.sidebar_collapsed { 52.0 } else { 216.0 };

        let ongoing: Vec<&DownloadItem> = self
            .downloads
            .iter()
            .filter(|d| !matches!(d.status, DownloadStatus::Completed))
            .collect();
        let completed: Vec<&DownloadItem> = self
            .downloads
            .iter()
            .filter(|d| matches!(d.status, DownloadStatus::Completed))
            .collect();
        let has_both = !ongoing.is_empty() && !completed.is_empty();
        let is_vertical = self.downloads_split_layout == DownloadsSplitLayout::Vertical;
        let split_size = self.downloads_split_size;

        let grid_avail_w = if has_both && is_vertical {
            (viewport_w - sidebar_w - split_size - 64.0).max(280.0)
        } else {
            (viewport_w - sidebar_w - 48.0).max(340.0)
        };
        let cols = ((grid_avail_w / 320.0).floor() as usize).max(1);
        let gap_total = (cols.saturating_sub(1) as f32) * 16.0;
        let card_w = ((grid_avail_w - gap_total) / (cols as f32)).max(240.0);

        let header = div()
            .flex()
            .flex_row()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xl()
                            .font_bold()
                            .text_color(cx.theme().foreground)
                            .child("Downloads"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("Saved in: {dir_display}")),
                    ),
            )
            .child(
                Button::new("downloads-open-folder")
                    .outline()
                    .small()
                    .icon(LucideIcon::FolderOpen)
                    .label("Open Folder")
                    .on_click(move |_, _, _| {
                        let _ = std::fs::create_dir_all(&dir_open);
                        let _ = std::process::Command::new("xdg-open")
                            .arg(&dir_open)
                            .spawn();
                    }),
            );

        let render_active_list = || {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child("Active Downloads"),
                )
                .children(ongoing.iter().enumerate().map(|(i, item)| {
                    let item_del = item.id.clone();
                    let item_pause = item.id.clone();
                    let is_paused = matches!(item.status, DownloadStatus::Paused { .. });
                    let can_pause = matches!(
                        item.status,
                        DownloadStatus::Downloading { .. } | DownloadStatus::Paused { .. }
                    );
                    let thumb = item
                        .thumbnail_url
                        .as_ref()
                        .and_then(|u| self.thumbnails.get(u))
                        .cloned();
                    let meta_parts = [
                        Some(item.author.clone()).filter(|s| !s.is_empty()),
                        Some(item.quality_label.clone()),
                        item.audio_label.clone(),
                        item.subtitle_label.clone().map(|s| format!("CC: {s}")),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");

                    div()
                        .id(SharedString::from(format!("dl-active-{i}")))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded(px(14.))
                        .bg(cx.theme().secondary.opacity(0.45))
                        .child(
                            div()
                                .flex_shrink_0()
                                .w(px(128.))
                                .h(px(72.))
                                .rounded(px(10.))
                                .overflow_hidden()
                                .bg(cx.theme().muted)
                                .when_some(thumb, |box_div, frame| {
                                    box_div.child(
                                        img(frame)
                                            .size_full()
                                            .rounded(px(10.))
                                            .object_fit(ObjectFit::Cover),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_1p5()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(item.title.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate()
                                                        .child(meta_parts),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .when(can_pause, |btns| {
                                                    btns.child(
                                                        Button::new(SharedString::from(format!("dl-pause-{i}")))
                                                            .outline()
                                                            .xsmall()
                                                            .icon(if is_paused {
                                                                LucideIcon::Play
                                                            } else {
                                                                LucideIcon::Pause
                                                            })
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.toggle_download_pause(&item_pause, cx);
                                                            })),
                                                    )
                                                })
                                                .child(
                                                    Button::new(SharedString::from(format!("dl-cancel-{i}")))
                                                        .outline()
                                                        .xsmall()
                                                        .icon(LucideIcon::Trash)
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.request_delete_download(&item_del, cx);
                                                        })),
                                                ),
                                        ),
                                )
                                .when_some(
                                    match &item.status {
                                        DownloadStatus::Preparing => Some((0.0_f32, "Preparing...".to_string())),
                                        DownloadStatus::Downloading {
                                            progress,
                                            downloaded_bytes,
                                            total_bytes,
                                            stage,
                                        } => {
                                            let pct = (progress * 100.0).round() as i32;
                                            let size_txt = match total_bytes {
                                                Some(tot) if *tot > 0 => format!(
                                                    "{} / {} ({pct}%)",
                                                    format_bytes(*downloaded_bytes),
                                                    format_bytes(*tot)
                                                ),
                                                _ => format_bytes(*downloaded_bytes),
                                            };
                                            Some((*progress, format!("{stage} · {size_txt}")))
                                        }
                                        DownloadStatus::Paused {
                                            progress,
                                            downloaded_bytes,
                                            total_bytes,
                                            stage,
                                        } => {
                                            let pct = (progress * 100.0).round() as i32;
                                            let size_txt = match total_bytes {
                                                Some(tot) if *tot > 0 => format!(
                                                    "{} / {} ({pct}%)",
                                                    format_bytes(*downloaded_bytes),
                                                    format_bytes(*tot)
                                                ),
                                                _ => format_bytes(*downloaded_bytes),
                                            };
                                            Some((*progress, format!("Paused ({stage}) · {size_txt}")))
                                        }
                                        DownloadStatus::Muxing => Some((0.96_f32, "Muxing audio & subtitles with ffmpeg...".to_string())),
                                        _ => None,
                                    },
                                    |card, (pct, label)| {
                                        card.child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .w_full()
                                                        .h(px(6.))
                                                        .rounded_full()
                                                        .overflow_hidden()
                                                        .bg(cx.theme().secondary)
                                                        .child(
                                                            div()
                                                                .h_full()
                                                                .rounded_full()
                                                                .w(relative(pct.clamp(0.02, 1.0)))
                                                                .bg(rgb(0xff0033)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(label),
                                                ),
                                        )
                                    },
                                )
                                .when_some(
                                    match &item.status {
                                        DownloadStatus::Failed(err) => Some(err.clone()),
                                        _ => None,
                                    },
                                    |card, err| {
                                        card.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().danger)
                                                .child(format!("Error: {err}")),
                                        )
                                    },
                                ),
                        )
                }))
        };

        let render_completed_grid = || {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .when(has_both, |col| {
                    col.child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child("Downloaded Videos"),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_4()
                        .children(completed.iter().copied().map(|item| {
                            let thumb = item
                                .thumbnail_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u));
                            let avatar = item
                                .avatar_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u))
                                .or_else(|| {
                                    item.channel_id
                                        .as_ref()
                                        .and_then(|cid| self.channel_avatars.get(cid))
                                });
                            let summary = VideoSummary {
                                video_id: item.video_id.clone(),
                                title: item.title.clone(),
                                author: item.author.clone(),
                                channel_id: item.channel_id.clone(),
                                duration: Some(item.quality_label.clone()),
                                view_count: Some(format_bytes(item.file_size_bytes)),
                                published_time: Some("Downloaded".to_string()),
                                thumbnail_url: item.thumbnail_url.clone(),
                                avatar_url: item.avatar_url.clone(),
                                is_live: false,
                            };
                            let item_play = item.clone();
                            let item_id_ctx = item.id.clone();
                            let v_rc = summary.clone();
                            let hover_c = self.video_hover_color(&summary);
                            render_grid_video_card(
                                &summary,
                                card_w,
                                thumb,
                                avatar,
                                hover_c,
                                cx.listener(move |this, _, window, cx| {
                                    this.play_downloaded_video(&item_play, window, cx);
                                }),
                                Some(Box::new(cx.listener(
                                    move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                        this.open_downloaded_video_context_menu(
                                            v_rc.clone(),
                                            item_id_ctx.clone(),
                                            ev.position,
                                            cx,
                                        );
                                    },
                                ))),
                                None,
                                None,
                                cx,
                            )
                        })),
                )
        };

        if has_both {
            return div()
                .id("downloads-split-root")
                .flex()
                .flex_col()
                .size_full()
                .p_5()
                .gap_4()
                .overflow_hidden()
                .child(header)
                .when(is_vertical, |root| {
                    root.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_h_0()
                            .gap_2()
                            .child(
                                div()
                                    .id("dl-active-pane")
                                    .w(px(split_size))
                                    .flex_shrink_0()
                                    .h_full()
                                    .overflow_y_scroll()
                                    .pr_1()
                                    .child(render_active_list()),
                            )
                            .child(
                                div()
                                    .id("dl-split-resizer")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(8.))
                                    .h_full()
                                    .flex_shrink_0()
                                    .cursor_col_resize()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.resizing_downloads_split = true;
                                            cx.stop_propagation();
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w(px(if self.resizing_downloads_split { 2. } else { 1. }))
                                            .h_full()
                                            .rounded_full()
                                            .bg(if self.resizing_downloads_split {
                                                cx.theme().muted_foreground.opacity(0.55)
                                            } else {
                                                cx.theme().border.opacity(0.55)
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .child(
                                        div()
                                            .id("downloads-scroll")
                                            .size_full()
                                            .overflow_y_scroll()
                                            .track_scroll(&self.downloads_scroll_handle)
                                            .child(render_completed_grid()),
                                    )
                                    .when(self.show_scrollbars, |d| {
                                        d.child(Scrollbar::vertical(&self.downloads_scroll_handle))
                                    }),
                            ),
                    )
                })
                .when(!is_vertical, |root| {
                    root.child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .gap_2()
                            .child(
                                div()
                                    .id("dl-active-pane")
                                    .h(px(split_size))
                                    .flex_shrink_0()
                                    .w_full()
                                    .overflow_y_scroll()
                                    .pb_1()
                                    .child(render_active_list()),
                            )
                            .child(
                                div()
                                    .id("dl-split-resizer")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .h(px(8.))
                                    .w_full()
                                    .flex_shrink_0()
                                    .cursor_row_resize()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.resizing_downloads_split = true;
                                            cx.stop_propagation();
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .h(px(if self.resizing_downloads_split { 2. } else { 1. }))
                                            .w_full()
                                            .rounded_full()
                                            .bg(if self.resizing_downloads_split {
                                                cx.theme().muted_foreground.opacity(0.55)
                                            } else {
                                                cx.theme().border.opacity(0.55)
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .child(
                                        div()
                                            .id("downloads-scroll")
                                            .size_full()
                                            .overflow_y_scroll()
                                            .track_scroll(&self.downloads_scroll_handle)
                                            .child(render_completed_grid()),
                                    )
                                    .when(self.show_scrollbars, |d| {
                                        d.child(Scrollbar::vertical(&self.downloads_scroll_handle))
                                    }),
                            ),
                    )
                })
                .into_any_element();
        }

        let inner = div()
            .id("downloads-scroll")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.downloads_scroll_handle)
            .p_5()
            .gap_5()
            .child(header)
            .when(self.downloads.is_empty(), |this| {
                this.child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .py_12()
                        .child(
                            Empty::new().header(
                                EmptyHeader::new()
                                    .media(
                                        EmptyMedia::new()
                                            .with_variant(EmptyMediaVariant::Icon)
                                            .child(
                                                Icon::new(LucideIcon::Download)
                                                    .size(px(22.))
                                                    .text_color(cx.theme().foreground),
                                            ),
                                    )
                                    .title(EmptyTitle::new().child("No downloads yet"))
                                    .description(EmptyDescription::new().child(
                                        "Click Download on any video or right-click a card to save videos offline.",
                                    )),
                            ),
                        ),
                )
            })
            .when(!ongoing.is_empty(), |this| this.child(render_active_list()))
            .when(!completed.is_empty(), |this| this.child(render_completed_grid()));

        div()
            .relative()
            .size_full()
            .child(inner)
            .when(self.show_scrollbars, |d| {
                d.child(Scrollbar::vertical(&self.downloads_scroll_handle))
            })
            .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_download_with_policy(
    use_ytdlp: bool,
    yt: &YouTubeService,
    video_id: &str,
    dir: &std::path::Path,
    title: &str,
    quality: &str,
    target_height: u32,
    video_url: &str,
    audio_url: Option<&str>,
    caption: Option<&CaptionTrackOption>,
    progress: &Arc<Mutex<ProgressSnapshot>>,
    control: &DownloadControl,
) -> Result<(String, u64), String> {
    if use_ytdlp {
        return run_ytdlp_download_job(
            video_id,
            dir,
            title,
            quality,
            target_height,
            caption,
            progress,
            control,
        );
    }
    match run_download_job(
        yt,
        dir,
        title,
        quality,
        video_url,
        audio_url,
        caption,
        progress,
        control,
    ) {
        Ok(ok) => Ok(ok),
        Err(err) => {
            if !control.cancelled.load(Ordering::Relaxed)
                && crate::youtube::find_ytdlp_binary().is_some()
            {
                tracing::warn!(error = %err, video_id = %video_id, "Direct download failed, falling back to yt-dlp");
                run_ytdlp_download_job(
                    video_id,
                    dir,
                    title,
                    quality,
                    target_height,
                    caption,
                    progress,
                    control,
                )
            } else {
                Err(err)
            }
        }
    }
}

fn run_ytdlp_download_job(
    video_id: &str,
    dir: &std::path::Path,
    title: &str,
    quality: &str,
    target_height: u32,
    caption: Option<&CaptionTrackOption>,
    progress: &Arc<Mutex<ProgressSnapshot>>,
    control: &DownloadControl,
) -> Result<(String, u64), String> {
    let ytdlp_bin = crate::youtube::find_ytdlp_binary()
        .ok_or_else(|| "yt-dlp is not installed or not in PATH".to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create folder: {e}"))?;

    let base_name = format!("{title} [{quality}]");
    let out_path = unique_output_path(dir, &base_name, "mp4");
    let h = target_height.max(144);
    let fmt = format!(
        "bestvideo[height<={h}][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<={h}]+bestaudio/best[height<={h}]/best"
    );
    let watch_url = format!("https://www.youtube.com/watch?v={video_id}");

    {
        let mut g = progress.lock().unwrap();
        g.stage = "Downloading via yt-dlp...".to_string();
        g.muxing = false;
    }

    let cookies = crate::youtube::write_temp_ytdlp_cookies();
    let mut cmd = std::process::Command::new(&ytdlp_bin);
    cmd.args([
        "--newline",
        "--no-playlist",
        "--no-warnings",
        "--progress",
        "-f",
        &fmt,
        "--merge-output-format",
        "mp4",
        "-o",
    ])
    .arg(&out_path);
    if let Some(cpath) = cookies.path() {
        cmd.arg("--cookies").arg(cpath);
    }
    if let Some(cap) = caption {
        cmd.args(["--write-subs", "--sub-langs", &cap.language_code, "--embed-subs"]);
    }
    cmd.arg(&watch_url)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start yt-dlp: {e}"))?;

    if let Some(stdout) = child.stdout.take() {
        use std::io::{BufRead, BufReader};
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if control.cancelled.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(&out_path);
                return Err("Cancelled".to_string());
            }
            if let Some(pct_pos) = line.find('%') {
                let prefix = &line[..pct_pos];
                if let Some(num_str) = prefix.split_whitespace().last() {
                    if let Ok(pct) = num_str.parse::<f32>() {
                        let mut g = progress.lock().unwrap();
                        g.progress = (pct / 100.0).clamp(0.0, 0.99);
                        g.stage = format!("Downloading via yt-dlp ({pct:.0}%)...");
                    }
                }
            } else if line.contains("[Merger]") || line.contains("[EmbedSubtitle]") {
                let mut g = progress.lock().unwrap();
                g.muxing = true;
                g.stage = "Muxing via yt-dlp...".to_string();
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("yt-dlp process failed: {e}"))?;
    if control.cancelled.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&out_path);
        return Err("Cancelled".to_string());
    }
    if !status.success() {
        let _ = std::fs::remove_file(&out_path);
        return Err(format!("yt-dlp failed with exit code {:?}", status.code()));
    }
    let size = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    Ok((out_path.to_string_lossy().to_string(), size))
}

fn run_download_job(
    yt: &YouTubeService,
    dir: &std::path::Path,
    title: &str,
    quality: &str,
    video_url: &str,
    audio_url: Option<&str>,
    caption: Option<&CaptionTrackOption>,
    progress: &Arc<Mutex<ProgressSnapshot>>,
    control: &DownloadControl,
) -> Result<(String, u64), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create folder: {e}"))?;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let tmp_video = dir.join(format!(".tmp_{stamp}_video"));
    let tmp_audio = dir.join(format!(".tmp_{stamp}_audio"));
    let tmp_srt = dir.join(format!(".tmp_{stamp}_subs.srt"));

    let rt = yt.runtime();
    let http = yt.http_client();

    let has_audio = audio_url.is_some();
    let video_weight = if has_audio { 0.78_f32 } else { 0.96_f32 };

    if let Err(err) = download_url_to_file(
        &rt,
        &http,
        video_url,
        &tmp_video,
        "Downloading video",
        0.0,
        video_weight,
        progress,
        control,
    ) {
        let _ = std::fs::remove_file(&tmp_video);
        return Err(err);
    }

    if let Some(aurl) = audio_url {
        if let Err(err) = download_url_to_file(
            &rt,
            &http,
            aurl,
            &tmp_audio,
            "Downloading audio",
            video_weight,
            0.95 - video_weight,
            progress,
            control,
        ) {
            let _ = std::fs::remove_file(&tmp_video);
            let _ = std::fs::remove_file(&tmp_audio);
            return Err(err);
        }
    }

    let mut has_subs = false;
    if let Some(cap) = caption {
        if let Ok(cues) = yt.fetch_captions_track_blocking(
            String::new(),
            cap.language_code.clone(),
            cap.base_url.clone(),
        ) {
            let srt = YouTubeService::captions_to_srt(&cues);
            if !srt.is_empty() && std::fs::write(&tmp_srt, srt).is_ok() {
                has_subs = true;
            }
        }
    }

    {
        let mut g = progress.lock().unwrap();
        g.muxing = true;
        g.stage = "Muxing streams...".to_string();
    }

    let base_name = format!("{title} [{quality}]");
    let mp4_out = unique_output_path(dir, &base_name, "mp4");
    let mkv_out = unique_output_path(dir, &base_name, "mkv");

    let final_path = if has_audio || has_subs {
        let mut args: Vec<String> = vec![
            "-y".into(),
            "-i".into(),
            tmp_video.to_string_lossy().to_string(),
        ];
        if has_audio {
            args.push("-i".into());
            args.push(tmp_audio.to_string_lossy().to_string());
        }
        if has_subs {
            args.push("-i".into());
            args.push(tmp_srt.to_string_lossy().to_string());
        }
        args.push("-c".into());
        args.push("copy".into());
        if has_subs {
            args.push("-c:s".into());
            args.push("mov_text".into());
        }
        args.push(mp4_out.to_string_lossy().to_string());

        let mp4_ok = std::process::Command::new("ffmpeg")
            .args(&args)
            .output()
            .is_ok_and(|o| o.status.success());

        if mp4_ok {
            mp4_out
        } else {
            // Fallback to MKV container (supports VP9/AV1 + Opus + SRT losslessly with -c copy)
            let mut mkv_args: Vec<String> = vec![
                "-y".into(),
                "-i".into(),
                tmp_video.to_string_lossy().to_string(),
            ];
            if has_audio {
                mkv_args.push("-i".into());
                mkv_args.push(tmp_audio.to_string_lossy().to_string());
            }
            if has_subs {
                mkv_args.push("-i".into());
                mkv_args.push(tmp_srt.to_string_lossy().to_string());
            }
            mkv_args.push("-c".into());
            mkv_args.push("copy".into());
            mkv_args.push(mkv_out.to_string_lossy().to_string());

            let out = std::process::Command::new("ffmpeg")
                .args(&mkv_args)
                .output()
                .map_err(|e| format!("ffmpeg execution failed: {e}"))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                let _ = std::fs::remove_file(&tmp_video);
                let _ = std::fs::remove_file(&tmp_audio);
                let _ = std::fs::remove_file(&tmp_srt);
                return Err(format!("ffmpeg mux failed: {}", err.lines().last().unwrap_or("unknown error")));
            }
            mkv_out
        }
    } else {
        std::fs::rename(&tmp_video, &mp4_out)
            .map_err(|e| format!("Failed to save video file: {e}"))?;
        mp4_out
    };

    let _ = std::fs::remove_file(&tmp_video);
    let _ = std::fs::remove_file(&tmp_audio);
    let _ = std::fs::remove_file(&tmp_srt);

    let size = std::fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
    Ok((final_path.to_string_lossy().to_string(), size))
}

fn unique_output_path(dir: &std::path::Path, base: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{base}.{ext}"));
    if !first.exists() {
        return first;
    }
    for n in 2..1000 {
        let cand = dir.join(format!("{base} ({n}).{ext}"));
        if !cand.exists() {
            return cand;
        }
    }
    dir.join(format!("{base}_{}.{ext}", std::process::id()))
}

#[allow(clippy::too_many_arguments)]
fn download_url_to_file(
    rt: &Arc<tokio::runtime::Runtime>,
    http: &reqwest::Client,
    url: &str,
    dest: &std::path::Path,
    stage: &str,
    base_progress: f32,
    weight: f32,
    progress: &Arc<Mutex<ProgressSnapshot>>,
    control: &DownloadControl,
) -> Result<(), String> {
    use std::io::{Seek as _, SeekFrom, Write as _};
    use std::sync::atomic::AtomicU64;

    let ua: &'static str = if url.contains("c=VISIONOS") {
        innertube_rs::constants::clients::VISIONOS_USER_AGENT
    } else if url.contains("c=ANDROID_VR") {
        innertube_rs::constants::clients::ANDROID_VR_USER_AGENT
    } else if url.contains("c=IOS") {
        innertube_rs::constants::clients::IOS_USER_AGENT
    } else if url.contains("c=ANDROID") {
        innertube_rs::constants::clients::ANDROID_USER_AGENT
    } else {
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36"
    };

    rt.block_on(async {
        // Probe total size via a 1-byte Range request; fall back cleanly to single-stream on error
        let probe_res = http
            .get(url)
            .header("User-Agent", ua)
            .header("Range", "bytes=0-0")
            .send()
            .await;

        let ranged_total = match probe_res {
            Ok(probe) => {
                let total = if probe.status() == reqwest::StatusCode::PARTIAL_CONTENT {
                    probe
                        .headers()
                        .get(reqwest::header::CONTENT_RANGE)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.rsplit('/').next())
                        .and_then(|n| n.parse::<u64>().ok())
                } else {
                    None
                };
                drop(probe);
                total
            }
            Err(e) => {
                tracing::warn!(error = %e, "Download range probe failed, falling back to direct stream");
                None
            }
        };

        if let Some(total) = ranged_total.filter(|&t| t >= 1_048_576) {
            let file = std::fs::File::create(dest)
                .map_err(|e| format!("Failed to create temp file: {e}"))?;
            file.set_len(total)
                .map_err(|e| format!("Failed to preallocate file: {e}"))?;
            let file = Arc::new(Mutex::new(file));
            let downloaded = Arc::new(AtomicU64::new(0));
            let chunk_size: u64 = 2 * 1024 * 1024;
            let mut ranges = Vec::new();
            let mut offset = 0u64;
            while offset < total {
                let end = (offset + chunk_size - 1).min(total - 1);
                ranges.push((offset, end));
                offset = end + 1;
            }

            let next_idx = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let mut handles = Vec::with_capacity(4);
            for _ in 0..4 {
                let http_c = http.clone();
                let url_c = url.to_string();
                let file_c = file.clone();
                let dl_c = downloaded.clone();
                let prog_c = progress.clone();
                let ctrl_c = control.clone();
                let ranges_c = ranges.clone();
                let idx_c = next_idx.clone();
                let stage_c = stage.to_string();
                handles.push(tokio::spawn(async move {
                    loop {
                        if ctrl_c.cancelled.load(Ordering::Relaxed) {
                            return Err("Cancelled".to_string());
                        }
                        while ctrl_c.paused.load(Ordering::Relaxed) {
                            if ctrl_c.cancelled.load(Ordering::Relaxed) {
                                return Err("Cancelled".to_string());
                            }
                            tokio::time::sleep(Duration::from_millis(120)).await;
                        }
                        let i = idx_c.fetch_add(1, Ordering::Relaxed);
                        if i >= ranges_c.len() {
                            return Ok(());
                        }
                        let (start, end) = ranges_c[i];
                        let mut resp = http_c
                            .get(&url_c)
                            .header("User-Agent", ua)
                            .header("Range", format!("bytes={start}-{end}"))
                            .send()
                            .await
                            .map_err(|e| format!("Chunk request failed: {e}"))?
                            .error_for_status()
                            .map_err(|e| format!("HTTP error: {e}"))?;

                        let mut write_pos = start;
                        while let Some(chunk) = resp
                            .chunk()
                            .await
                            .map_err(|e| format!("Stream read failed: {e}"))?
                        {
                            if ctrl_c.cancelled.load(Ordering::Relaxed) {
                                return Err("Cancelled".to_string());
                            }
                            while ctrl_c.paused.load(Ordering::Relaxed) {
                                if ctrl_c.cancelled.load(Ordering::Relaxed) {
                                    return Err("Cancelled".to_string());
                                }
                                tokio::time::sleep(Duration::from_millis(120)).await;
                            }
                            {
                                let mut f = file_c.lock().unwrap();
                                f.seek(SeekFrom::Start(write_pos))
                                    .map_err(|e| format!("Seek failed: {e}"))?;
                                f.write_all(&chunk)
                                    .map_err(|e| format!("File write failed: {e}"))?;
                            }
                            write_pos += chunk.len() as u64;
                            let cur = dl_c.fetch_add(chunk.len() as u64, Ordering::Relaxed)
                                + chunk.len() as u64;
                            let frac = (cur as f32 / total as f32).clamp(0.0, 1.0);
                            let mut g = prog_c.lock().unwrap();
                            g.downloaded_bytes = cur;
                            g.total_bytes = Some(total);
                            g.stage = stage_c.clone();
                            g.progress = base_progress + frac * weight;
                        }
                    }
                }));
            }

            for h in handles {
                h.await
                    .map_err(|e| format!("Download worker failed: {e}"))??;
            }
            return Ok(());
        }

        let mut resp = http
            .get(url)
            .header("User-Agent", ua)
            .send()
            .await
            .map_err(|e| format!("Request failed: {e}"))?
            .error_for_status()
            .map_err(|e| format!("HTTP error: {e}"))?;

        let total = resp.content_length();
        let mut file = std::io::BufWriter::with_capacity(
            256 * 1024,
            std::fs::File::create(dest)
                .map_err(|e| format!("Failed to create temp file: {e}"))?,
        );
        let mut downloaded = 0u64;

        loop {
            if control.cancelled.load(Ordering::Relaxed) {
                return Err("Cancelled".to_string());
            }
            if control.paused.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(120)).await;
                continue;
            }
            let Some(chunk) = resp
                .chunk()
                .await
                .map_err(|e| format!("Stream read failed: {e}"))?
            else {
                break;
            };
            file.write_all(&chunk)
                .map_err(|e| format!("File write failed: {e}"))?;
            downloaded += chunk.len() as u64;
            let frac = total
                .filter(|&t| t > 0)
                .map(|t| (downloaded as f32 / t as f32).clamp(0.0, 1.0))
                .unwrap_or(0.5);
            let mut g = progress.lock().unwrap();
            g.downloaded_bytes = downloaded;
            g.total_bytes = total;
            g.stage = stage.to_string();
            g.progress = base_progress + frac * weight;
        }
        file.flush().map_err(|e| format!("File flush failed: {e}"))?;
        Ok(())
    })
}
