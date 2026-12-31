pub mod cards;
pub mod downloads;
pub mod miniplayer;
pub mod swipe_cue;
pub mod watch;

use crate::app::cards::{
    render_avatar, render_compact_skeleton_row, render_compact_video_row,
    render_grid_skeleton_card, render_grid_video_card, render_youtube_logo,
};
use crate::app::downloads::{
    DownloadControl, DownloadItem, DownloadModalState, default_download_dir,
    load_saved_download_dir, load_saved_downloads, save_download_dir,
};
use crate::app::swipe_cue::{SwipeCue, SwipeTurned, pop_icon_scale};
use crate::auth;
use crate::player::{MpvPlayer, format_duration};
use crate::youtube::{
    AccountProfile, CategoryChip, ChannelPageData, NotificationItem, PlaylistSummary,
    StreamResolverMode, VideoSummary, WatchData, YouTubeService,
};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::setting::{
    SettingField, SettingGroup, SettingItem, SettingPage, Settings,
};
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::component::{ActiveTheme, Icon, Sizable as _, StyledExt as _, Theme, ThemeMode};
use gpui_kit::{
    AnyElement, AppContext as _, AsyncWindowContext, Context, Entity, FocusHandle, Focusable as _,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, NavigationDirection,
    ObjectFit, ParentElement as _, Pixels, Point, Render, RenderImage, ScrollEvent, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription,
    Task, Window, div, img, point, prelude::FluentBuilder as _, px, relative, rgb,
};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

static ANIMATED_ICONS_ENABLED: AtomicBool = AtomicBool::new(true);
static MINIMIZE_TO_TRAY_ENABLED: AtomicBool = AtomicBool::new(false);
static FORCE_QUIT_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn animated_icons_enabled() -> bool {
    ANIMATED_ICONS_ENABLED.load(Ordering::Relaxed)
}

pub fn set_animated_icons_enabled(enabled: bool) {
    ANIMATED_ICONS_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn set_force_quit_requested(force: bool) {
    FORCE_QUIT_REQUESTED.store(force, Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Home,
    Subscriptions,
    Playlists,
    Downloads,
    History,
}

#[derive(Clone, Debug)]
pub struct SponsorSkipNotice {
    pub category: String,
    pub start_secs: f64,
    pub end_secs: f64,
    pub is_manual: bool,
    pub shown_at: std::time::Instant,
}

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    #[allow(dead_code)]
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub has_update: bool,
}

#[derive(Clone, Debug)]
pub struct GitHubProfile {
    #[allow(dead_code)]
    pub login: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub html_url: String,
    pub bio: Option<String>,
    pub public_repos: u64,
    pub followers: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Feed(NavSection),
    Playlist(PlaylistSummary),
    Channel(String),
    Search(String),
    Watch(String),
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerSettingsTab {
    Root,
    Quality,
    Speed,
    Audio,
    Subtitles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerUiBg {
    Solid,
    Glass,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickSearchBg {
    Blurred,
    Translucent,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoRefreshTrigger {
    Both,
    DoubleClick,
    RightClick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadsSplitLayout {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone)]
pub struct VideoContextMenu {
    pub video: VideoSummary,
    pub download_id: Option<String>,
    pub position: Point<Pixels>,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub message: String,
}

pub struct YouTubeApp {
    pub yt: Arc<YouTubeService>,
    pub player: Arc<MpvPlayer>,
    pub sidebar_collapsed: bool,
    pub collapsed_sidebar_style: String,
    pub route: Route,
    pub back_stack: Vec<Route>,
    pub forward_stack: Vec<Route>,
    pub swipe_cue: Entity<SwipeCue>,
    pub route_entrance: Option<std::time::Instant>,

    pub search_input: Entity<InputState>,
    pub quick_search_input: Entity<InputState>,
    pub seek_slider: Entity<SliderState>,
    #[allow(dead_code)]
    pub volume_slider: Entity<SliderState>,

    pub show_quick_search: bool,
    pub quick_search_loading: bool,
    pub quick_search_results: Vec<VideoSummary>,
    quick_search_task: Option<Task<()>>,
    quick_search_seq: u64,
    pub search_suggestions: Vec<String>,
    pub show_search_suggestions: bool,
    search_suggestions_seq: u64,
    search_suggestions_task: Option<Task<()>>,

    pub home_chips: Vec<CategoryChip>,
    pub active_chip: Option<String>,
    pub feed_videos: Vec<VideoSummary>,
    pub home_continuation: Option<String>,
    pub feed_loading: bool,
    pub feed_loading_more: bool,
    pub feed_error: Option<String>,
    feed_scroll_handle: ScrollHandle,
    search_scroll_handle: ScrollHandle,
    history_scroll_handle: ScrollHandle,
    channel_scroll_handle: ScrollHandle,
    notifications_scroll_handle: ScrollHandle,
    logs_sidebar_scroll_handle: ScrollHandle,
    downloads_scroll_handle: ScrollHandle,
    pub watch_left_scroll_handle: ScrollHandle,
    pub watch_right_scroll_handle: ScrollHandle,
    pub chapters_scroll_handle: ScrollHandle,

    pub search_videos: Vec<VideoSummary>,
    pub search_loading: bool,
    pub search_loading_more: bool,
    pub search_continuation: Option<String>,
    pub search_filter_key: &'static str,
    pub search_query: String,
    pub search_error: Option<String>,

    pub watch_data: Option<WatchData>,
    pub watch_loading: bool,
    watch_request_seq: u64,
    pub watch_error: Option<String>,
    pub up_next_continuation: Option<String>,
    pub up_next_loading_more: bool,
    pub up_next_filter_key: &'static str,
    pub up_next_chips_scroll_handle: ScrollHandle,
    pub channel_data: Option<ChannelPageData>,
    pub channel_loading: bool,
    pub channel_loading_more: bool,
    pub channel_error: Option<String>,
    pub channel_desc_expanded: bool,
    pub watch_thumbnail_url: Option<String>,
    pub description_expanded: bool,
    pub comments_expanded: bool,
    pub theater_mode: bool,
    pub player_fullscreen: bool,
    pub captions_enabled: bool,
    pub subtitle_font_size: f32,
    pub subtitle_bg_enabled: bool,
    pub subtitle_bg_opacity: f32,
    pub subtitle_position: String,
    pub subtitle_size_slider: Entity<SliderState>,
    pub subtitle_opacity_slider: Entity<SliderState>,
    pub show_quality_menu: bool,
    pub show_speed_menu: bool,
    pub show_player_settings: bool,
    pub player_settings_tab: PlayerSettingsTab,
    pub loop_video: bool,
    pub autoplay_next: bool,
    last_eof_seq: u64,
    pub selected_quality: String,
    pub default_quality_pref: String,
    pub stream_resolver_mode: StreamResolverMode,
    pub manual_quality_override: bool,
    stream_fallback_attempted: bool,
    ytdlp_fallback_attempted: bool,
    mid_playback_recovery_at: Option<std::time::Instant>,
    fast_stream_started: bool,
    buffering_since: Option<std::time::Instant>,
    last_quality_step_down: Option<std::time::Instant>,
    pub auto_hide_controls: bool,
    pub auto_hide_delay_secs: f32,
    pub auto_hide_slider: Entity<SliderState>,
    pub last_player_activity: std::time::Instant,
    pub controls_auto_hidden: bool,
    pub selected_audio_label: String,
    pub selected_caption_lang: Option<String>,
    pub show_create_button: bool,
    pub show_notifications_button: bool,
    pub show_scrollbars: bool,
    pub show_skeletons: bool,
    pub dynamic_hover_color: bool,
    pub animated_icons: bool,
    pub menu_glass_effect: bool,
    pub zen_mode_enabled: bool,
    pub zen_hide_home_feed: bool,
    pub zen_hide_comments: bool,
    pub zen_hide_up_next: bool,
    pub zen_hide_description: bool,
    pub zen_hide_view_counts: bool,
    pub zen_hide_sidebar_home: bool,
    pub zen_hide_sidebar_subscriptions: bool,
    pub zen_hide_sidebar_playlists: bool,
    pub zen_hide_sidebar_downloads: bool,
    pub zen_hide_sidebar_history: bool,
    pub zen_hide_notifications_icon: bool,
    pub minimize_to_tray: bool,
    pub sync_watch_history: bool,
    pub sidebar_order: Vec<NavSection>,
    pub dragging_sidebar_item: Option<usize>,
    pub player_ui_bg: PlayerUiBg,
    pub quick_search_bg: QuickSearchBg,
    pub quick_search_blur_enabled: bool,
    pub quick_search_blur_intensity: f32,
    pub quick_search_blur_slider: Entity<SliderState>,
    pub logo_refresh_trigger: LogoRefreshTrigger,
    pub last_logo_click: Option<std::time::Instant>,
    pub ui_scale: f32,
    pub up_next_width: f32,
    pub resizing_up_next: bool,
    pub downloads_split_layout: DownloadsSplitLayout,
    pub downloads_split_size: f32,
    pub resizing_downloads_split: bool,
    pub use_ytdlp_downloads: bool,
    pub ytdlp_status: String,
    pub ytdlp_installed: bool,
    pub ytdlp_update_available: bool,
    pub ytdlp_checking: bool,
    pub ytdlp_installing: bool,
    pub home_feed_cache_enabled: bool,
    pub selectable_player_text: bool,
    pub cache_size_bytes: u64,
    hover_prefetch_task: Option<Task<()>>,
    pub video_context_menu: Option<VideoContextMenu>,
    pub play_next_queue: Vec<VideoSummary>,
    pub show_save_playlist_modal: bool,
    pub save_playlist_video_id: Option<String>,
    pub user_playlists: Vec<PlaylistSummary>,
    pub playlists_loading: bool,
    pub playlists_error: Option<String>,
    pub subscribed_channel_list: Vec<crate::youtube::SubscribedChannel>,
    pub subscriptions_videos: Vec<VideoSummary>,
    pub subscriptions_loading: bool,
    pub subscriptions_loading_more: bool,
    pub subscriptions_error: Option<String>,
    pub subscriptions_continuation: Option<String>,
    pub subscriptions_scroll_handle: ScrollHandle,
    pub subscriptions_channels_scroll_handle: ScrollHandle,
    pub subscriptions_show_all_channels: bool,
    pub recently_subscribed_channels: Vec<String>,
    pub seen_subscription_channels: HashSet<String>,
    pub selected_playlist: Option<PlaylistSummary>,
    pub playlist_videos: Vec<VideoSummary>,
    pub playlist_videos_loading: bool,
    pub playlist_videos_error: Option<String>,
    pub playlists_scroll_handle: ScrollHandle,
    pub saving_playlist: bool,
    pub new_playlist_input: Entity<InputState>,
    pub comment_input: Entity<InputState>,
    pub reply_input: Entity<InputState>,
    pub live_chat_input: Entity<InputState>,
    pub live_chat_enabled: bool,
    pub live_chat_open: bool,
    pub live_chat_messages: Vec<crate::youtube::LiveChatItem>,
    pub live_chat_seen_ids: HashSet<String>,
    pub live_chat_continuation: Option<String>,
    pub live_chat_send_params: Option<String>,
    pub live_chat_loading: bool,
    pub live_chat_sending: bool,
    pub live_chat_error: Option<String>,
    pub live_chat_scroll_handle: ScrollHandle,
    live_chat_task: Option<Task<()>>,
    pub replying_to_comment_id: Option<String>,
    pub posting_comment: bool,
    pub posting_reply: bool,
    pub liked_comments: HashSet<String>,
    pub expanded_comment_replies: HashSet<String>,
    pub loading_comment_replies: HashSet<String>,
    pub download_dir: String,
    pub downloads: Vec<DownloadItem>,
    pub download_controls: HashMap<String, DownloadControl>,
    pub download_modal: Option<DownloadModalState>,
    pub show_notifications_menu: bool,
    pub show_logs_sidebar: bool,
    logs_sidebar_last_seq: u64,
    logs_sidebar_open_settle_frames: u8,
    logs_sidebar_stick_to_bottom: bool,
    logs_sidebar_poll_task: Option<Task<()>>,
    pub notifications_loading: bool,
    pub unseen_notifications_count: u64,
    pub notifications: Vec<NotificationItem>,
    focus_handle: FocusHandle,

    pub history: Vec<VideoSummary>,
    pub hidden_video_ids: HashSet<String>,
    pub refresh_seen_ids: HashSet<String>,
    pub subscribed_channels: HashSet<String>,
    pub liked_videos: HashSet<String>,
    pub disliked_videos: HashSet<String>,
    pub watch_like_baseline: HashMap<String, bool>,
    pub saved_video_playlists: HashMap<String, HashSet<String>>,
    pub pending_watch_sub_status: HashMap<String, bool>,
    pub pending_watch_status: HashMap<String, crate::youtube::WatchAccountStatus>,
    pub thumbnails: HashMap<String, Arc<RenderImage>>,
    pub thumbnail_colors: HashMap<String, Hsla>,
    pub channel_avatars: HashMap<String, Arc<RenderImage>>,
    loading_thumbs: HashSet<String>,
    loading_channel_avatars: HashSet<String>,

    pub account: Option<AccountProfile>,
    pub saved_accounts: Vec<auth::SavedAccount>,
    pub active_account_id: Option<String>,
    pub confirm_logout_account: Option<(String, String)>,
    pub confirm_delete_download: Option<(String, String)>,
    pub login_in_progress: bool,
    pub login_error: Option<String>,
    pub is_listening: bool,
    voice_child: Option<std::process::Child>,

    pub miniplayer_active: bool,
    pub miniplayer_video: Option<VideoSummary>,
    pub main_window_handle: Option<gpui_kit::AnyWindowHandle>,
    pub true_miniplayer_window: Option<gpui_kit::AnyWindowHandle>,
    miniplayer_pos: Option<Point<Pixels>>,
    miniplayer_snap_anim: Option<(f32, f32, f32, f32, std::time::Instant)>,
    miniplayer_drag_offset: Option<Point<Pixels>>,
    miniplayer_drag_start: Option<Point<Pixels>>,
    miniplayer_dragged: bool,
    pub miniplayer_width: f32,
    pub resizing_miniplayer: bool,
    miniplayer_resize_start_x: f32,
    miniplayer_resize_start_w: f32,
    pub github_profile: Option<GitHubProfile>,
    pub github_profile_loading: bool,
    pub update_info: Option<UpdateInfo>,
    pub update_checking: bool,
    pub update_error: Option<String>,
    pub show_update_modal: bool,
    pub updating_app: bool,
    pub update_progress: Option<f32>,
    pub update_stage_text: Option<String>,
    pub show_restart_modal: bool,
    pub video_progress: HashMap<String, f64>,
    last_progress_save: std::time::Instant,
    pub sponsorblock_enabled: bool,
    pub sponsorblock_categories: HashMap<String, String>,
    pub sponsor_segments: Vec<crate::youtube::SponsorSegment>,
    pub skipped_sponsor_uuids: HashSet<String>,
    pub sponsor_skip_notice: Option<SponsorSkipNotice>,
    pub startup_init_active: bool,
    pub startup_init_dismissed: bool,
    pub show_startup_notifications: bool,
    pub search_bar_bounds: std::cell::Cell<(f32, f32, f32)>,
    pub toasts: Vec<ToastItem>,
    next_toast_id: u64,

    is_seeking: bool,
    pub seek_preview_frac: Option<f32>,
    pub seek_hover_frac: Option<f32>,
    pub chapters_sidebar_open: bool,
    pub speed_boost_active: bool,
    pub speed_before_boost: f64,
    pub speed_hold_seq: u64,
    pub suppress_next_player_click: bool,
    pub seek_bar_bounds: Option<(f32, f32)>,
    pub seek_dur_secs: f64,
    last_frame_seq: u64,
    last_pos_tenths: u64,
    last_is_buffering: bool,
    last_is_loading: bool,
    last_is_playing: bool,
    last_has_error: bool,
    _player_poll_task: Task<()>,
    _account_refresh_task: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl YouTubeApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let accounts_store = auth::load_accounts_store();
        let active_acc = accounts_store
            .active_id
            .as_ref()
            .and_then(|id| accounts_store.accounts.iter().find(|a| &a.id == id))
            .cloned()
            .or_else(|| accounts_store.accounts.first().cloned());
        let saved_cookie = active_acc
            .as_ref()
            .map(|a| a.cookie.clone())
            .or_else(auth::load_saved_cookie);
        let has_saved_cookie = saved_cookie.is_some();
        let yt = Arc::new(
            YouTubeService::new(saved_cookie).expect("Failed to initialize YouTubeService"),
        );
        let saved_volume = load_saved_f32("player_volume", 85.0).clamp(0.0, 100.0);
        let saved_muted = load_saved_bool("player_muted", false);
        let saved_loop_video = load_saved_bool("loop_video", false);
        let mut saved_autoplay_next = load_saved_bool("autoplay_next", true);
        if saved_loop_video && saved_autoplay_next {
            saved_autoplay_next = false;
            save_bool_setting("autoplay_next", false);
        }
        let saved_auto_hide = load_saved_bool("auto_hide_controls", true);
        let saved_auto_hide_delay = load_saved_f32("auto_hide_delay_secs", 2.0).clamp(1.0, 10.0);
        let saved_sub_size = load_saved_f32("subtitle_font_size", 15.0).clamp(12.0, 36.0);
        let saved_sub_bg = load_saved_bool("subtitle_bg_enabled", true);
        let saved_sub_opacity = load_saved_f32("subtitle_bg_opacity", 0.78).clamp(0.0, 1.0);
        let saved_sub_position = load_saved_string("subtitle_position", "bottom");
        let saved_show_skeletons = load_saved_bool("show_skeletons", true);
        let saved_animated_icons = load_saved_bool("animated_icons", true);
        set_animated_icons_enabled(saved_animated_icons);
        let saved_minimize_to_tray = load_saved_bool("minimize_to_tray", true);
        let saved_sync_watch_history = load_saved_bool("sync_watch_history", true);
        yt.set_sync_watch_history(saved_sync_watch_history);
        MINIMIZE_TO_TRAY_ENABLED.store(saved_minimize_to_tray, Ordering::Relaxed);
        cx.set_quit_mode(if saved_minimize_to_tray {
            gpui_kit::QuitMode::Explicit
        } else {
            gpui_kit::QuitMode::Default
        });
        Self::register_window_close_handler(window, cx);
        let player = Arc::new(MpvPlayer::new_with_volume(saved_volume as f64, saved_muted));
        player.set_loop(saved_loop_video);

        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search RustyTube"));
        let quick_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search videos… (Enter to search, Esc to close)"));
        let new_playlist_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("New playlist title…"));
        let comment_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Add a comment…"));
        let reply_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Add a reply…"));
        let live_chat_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Chat in live stream…"));
        let seek_slider = cx.new(|_| SliderState::new().min(0.0).max(100.0).step(0.5));
        let saved_qs_blur_intensity = load_saved_f32("quick_search_blur_intensity", 10.0).clamp(4.0, 48.0);
        let quick_search_blur_slider = cx.new(|_| {
            SliderState::new()
                .min(4.0)
                .max(48.0)
                .step(2.0)
                .default_value(saved_qs_blur_intensity)
        });
        let volume_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(saved_volume)
        });
        let auto_hide_slider = cx.new(|_| {
            SliderState::new()
                .min(1.0)
                .max(10.0)
                .step(0.5)
                .default_value(saved_auto_hide_delay)
        });
        let subtitle_size_slider = cx.new(|_| {
            SliderState::new()
                .min(12.0)
                .max(36.0)
                .step(1.0)
                .default_value(saved_sub_size)
        });
        let subtitle_opacity_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(1.0)
                .step(0.05)
                .default_value(saved_sub_opacity)
        });

        let search_sub = cx.subscribe_in(&search_input, window, |this, state, event, _, cx| {
            match event {
                InputEvent::PressEnter { .. } => {
                    let query = state.read(cx).value().trim().to_string();
                    this.show_search_suggestions = false;
                    this.search_suggestions_task = None;
                    this.search_suggestions_seq = this.search_suggestions_seq.wrapping_add(1);
                    this.search_suggestions.clear();
                    if !query.is_empty() {
                        this.perform_search(query, cx);
                    } else {
                        cx.notify();
                    }
                }
                InputEvent::Focus => {
                    let query = state.read(cx).value().trim().to_string();
                    if !query.is_empty() && !this.search_suggestions.is_empty() {
                        this.show_search_suggestions = true;
                        cx.notify();
                    }
                }
                InputEvent::Blur => {
                    this.show_search_suggestions = false;
                    cx.notify();
                }
                InputEvent::Change => {
                    let query = state.read(cx).value().trim().to_string();
                    if query.is_empty() {
                        this.search_suggestions_task = None;
                        this.search_suggestions_seq = this.search_suggestions_seq.wrapping_add(1);
                        this.search_suggestions.clear();
                        this.show_search_suggestions = false;
                        cx.notify();
                        return;
                    }
                    this.search_suggestions_seq = this.search_suggestions_seq.wrapping_add(1);
                    let seq = this.search_suggestions_seq;
                    let yt = this.yt.clone();
                    this.search_suggestions_task = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(140))
                            .await;
                        let suggestions = cx
                            .background_spawn(async move {
                                yt.fetch_search_suggestions_blocking(query)
                            })
                            .await;
                        let _ = this.update(cx, |app, cx| {
                            if app.search_suggestions_seq != seq {
                                return;
                            }
                            app.show_search_suggestions = !suggestions.is_empty();
                            app.search_suggestions = suggestions;
                            cx.notify();
                        });
                    }));
                }
            }
        });

        let quick_search_sub =
            cx.subscribe_in(&quick_search_input, window, |this, state, event, _, cx| {
                match event {
                    InputEvent::PressEnter { .. } => {
                        let query = state.read(cx).value().trim().to_string();
                        if !query.is_empty() {
                            this.quick_search_task = None;
                            this.show_quick_search = false;
                            this.perform_search(query, cx);
                        }
                    }
                    InputEvent::Change => {
                        let query = state.read(cx).value().trim().to_string();
                        if query.is_empty() {
                            this.quick_search_task = None;
                            this.quick_search_seq = this.quick_search_seq.wrapping_add(1);
                            this.quick_search_loading = false;
                            this.quick_search_results.clear();
                            cx.notify();
                            return;
                        }
                        this.quick_search_loading = true;
                        cx.notify();
                        this.quick_search_task = Some(cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(180))
                                .await;
                            this.update(cx, |app, cx| {
                                app.perform_quick_search(query, cx);
                            })
                            .ok();
                        }));
                    }
                    _ => {}
                }
            });

        let search_blink_sub = cx.observe(&search_input, |_, _, cx| cx.notify());
        let quick_search_blink_sub = cx.observe(&quick_search_input, |_, _, cx| cx.notify());

        let seek_sub = cx.subscribe_in(&seek_slider, window, |this, _, event, _, cx| match event {
            SliderEvent::Change(_) => {
                this.is_seeking = true;
            }
            SliderEvent::Release(val) => {
                this.is_seeking = false;
                this.player.seek(val.start() as f64);
                cx.notify();
            }
        });

        let vol_sub = cx.subscribe_in(&volume_slider, window, |this, _, event, _, cx| {
            let (SliderEvent::Change(val) | SliderEvent::Release(val)) = event;
            this.set_and_save_volume(val.start() as f64);
            cx.notify();
        });
        let auto_hide_sub = cx.subscribe_in(&auto_hide_slider, window, |this, _, event, _, cx| {
            let (SliderEvent::Change(val) | SliderEvent::Release(val)) = event;
            let secs = val.start().clamp(1.0, 10.0);
            this.auto_hide_delay_secs = secs;
            save_f32_setting("auto_hide_delay_secs", secs);
            cx.notify();
        });
        let sub_size_sub = cx.subscribe_in(&subtitle_size_slider, window, |this, _, event, _, cx| {
            let (SliderEvent::Change(val) | SliderEvent::Release(val)) = event;
            let sz = val.start().clamp(12.0, 36.0);
            this.subtitle_font_size = sz;
            save_f32_setting("subtitle_font_size", sz);
            cx.notify();
        });
        let sub_opacity_sub = cx.subscribe_in(&subtitle_opacity_slider, window, |this, _, event, _, cx| {
            let (SliderEvent::Change(val) | SliderEvent::Release(val)) = event;
            let op = val.start().clamp(0.0, 1.0);
            this.subtitle_bg_opacity = op;
            save_f32_setting("subtitle_bg_opacity", op);
            cx.notify();
        });
        let qs_blur_sub =
            cx.subscribe_in(&quick_search_blur_slider, window, |this, _, event, _, cx| match event {
                SliderEvent::Change(val) => {
                    this.quick_search_blur_intensity = val.start().clamp(4.0, 48.0);
                    cx.notify();
                }
                SliderEvent::Release(val) => {
                    let v = val.start().clamp(4.0, 48.0);
                    this.quick_search_blur_intensity = v;
                    save_f32_setting("quick_search_blur_intensity", v);
                    cx.notify();
                }
            });
        let live_chat_sub = cx.subscribe_in(&live_chat_input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submit_live_chat_message(window, cx);
            }
        });

        let poll_task = Self::spawn_player_poll_task(window, cx);

        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let swipe_cue = cx.new(SwipeCue::new);
        let account_refresh_task = cx.spawn_in(window, async move |this, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(600))
                    .await;
                let ok = this
                    .update_in(cx, |app, _, cx| {
                        if app.account.is_some() || app.active_account_id.is_some() {
                            app.refresh_account(cx);
                        }
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        });
        let swipe_sub = cx.subscribe_in(
            &swipe_cue,
            window,
            |this, _, ev: &SwipeTurned, window, cx| match ev.0 {
                NavigationDirection::Back => this.go_back(window, cx),
                NavigationDirection::Forward => this.go_forward(window, cx),
            },
        );

        let mut app = Self {
            yt,
            player,
            sidebar_collapsed: load_saved_sidebar_collapsed(),
            collapsed_sidebar_style: load_saved_string("collapsed_sidebar_style", "attached"),
            route: Route::Feed(NavSection::Home),
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            swipe_cue,
            route_entrance: Some(std::time::Instant::now()),
            search_input,
            quick_search_input,
            seek_slider,
            volume_slider,
            show_quick_search: false,
            quick_search_loading: false,
            quick_search_results: Vec::new(),
            quick_search_task: None,
            quick_search_seq: 0,
            search_suggestions: Vec::new(),
            show_search_suggestions: false,
            search_suggestions_seq: 0,
            search_suggestions_task: None,
            home_chips: Vec::new(),
            active_chip: None,
            feed_videos: Vec::new(),
            home_continuation: None,
            feed_loading: true,
            feed_loading_more: false,
            feed_error: None,
            feed_scroll_handle: ScrollHandle::new(),
            search_scroll_handle: ScrollHandle::new(),
            history_scroll_handle: ScrollHandle::new(),
            channel_scroll_handle: ScrollHandle::new(),
            notifications_scroll_handle: ScrollHandle::new(),
            logs_sidebar_scroll_handle: ScrollHandle::new(),
            downloads_scroll_handle: ScrollHandle::new(),
            watch_left_scroll_handle: ScrollHandle::new(),
            watch_right_scroll_handle: ScrollHandle::new(),
            chapters_scroll_handle: ScrollHandle::new(),
            search_videos: Vec::new(),
            search_loading: false,
            search_loading_more: false,
            search_continuation: None,
            search_filter_key: "all",
            search_query: String::new(),
            search_error: None,
            watch_data: None,
            watch_loading: false,
            watch_request_seq: 0,
            watch_error: None,
            up_next_continuation: None,
            up_next_loading_more: false,
            up_next_filter_key: "all",
            up_next_chips_scroll_handle: ScrollHandle::new(),
            channel_data: None,
            channel_loading: false,
            channel_loading_more: false,
            channel_error: None,
            channel_desc_expanded: false,
            watch_thumbnail_url: None,
            description_expanded: false,
            comments_expanded: false,
            theater_mode: false,
            player_fullscreen: false,
            captions_enabled: load_saved_bool("captions_enabled", false),
            subtitle_font_size: saved_sub_size,
            subtitle_bg_enabled: saved_sub_bg,
            subtitle_bg_opacity: saved_sub_opacity,
            subtitle_position: saved_sub_position,
            subtitle_size_slider,
            subtitle_opacity_slider,
            show_quality_menu: false,
            show_speed_menu: false,
            show_player_settings: false,
            player_settings_tab: PlayerSettingsTab::Root,
            loop_video: saved_loop_video,
            autoplay_next: saved_autoplay_next,
            last_eof_seq: 0,
            selected_quality: "Auto".to_string(),
            default_quality_pref: load_saved_string("default_quality_pref", "auto"),
            stream_resolver_mode: StreamResolverMode::from_setting(&load_saved_string(
                "stream_resolver_mode",
                "hybrid",
            )),
            manual_quality_override: false,
            stream_fallback_attempted: false,
            ytdlp_fallback_attempted: false,
            mid_playback_recovery_at: None,
            fast_stream_started: false,
            buffering_since: None,
            last_quality_step_down: None,
            auto_hide_controls: saved_auto_hide,
            auto_hide_delay_secs: saved_auto_hide_delay,
            auto_hide_slider,
            last_player_activity: std::time::Instant::now(),
            controls_auto_hidden: false,
            selected_audio_label: "Original".to_string(),
            selected_caption_lang: None,
            show_create_button: load_saved_bool("show_create_button", false),
            show_notifications_button: load_saved_bool("show_notifications_button", true),
            show_scrollbars: load_saved_bool("show_scrollbars", true),
            show_skeletons: saved_show_skeletons,
            dynamic_hover_color: load_saved_bool("dynamic_hover_color", true),
            animated_icons: saved_animated_icons,
            menu_glass_effect: load_saved_bool("menu_glass_effect", true),
            zen_mode_enabled: load_saved_bool("zen_mode_enabled", false),
            zen_hide_home_feed: load_saved_bool("zen_hide_home_feed", true),
            zen_hide_comments: load_saved_bool("zen_hide_comments", true),
            zen_hide_up_next: load_saved_bool("zen_hide_up_next", true),
            zen_hide_description: load_saved_bool("zen_hide_description", true),
            zen_hide_view_counts: load_saved_bool("zen_hide_view_counts", false),
            zen_hide_sidebar_home: load_saved_bool("zen_hide_sidebar_home", false),
            zen_hide_sidebar_subscriptions: load_saved_bool("zen_hide_sidebar_subscriptions", false),
            zen_hide_sidebar_playlists: load_saved_bool("zen_hide_sidebar_playlists", false),
            zen_hide_sidebar_downloads: load_saved_bool("zen_hide_sidebar_downloads", false),
            zen_hide_sidebar_history: load_saved_bool("zen_hide_sidebar_history", false),
            zen_hide_notifications_icon: load_saved_bool("zen_hide_notifications_icon", false),
            minimize_to_tray: saved_minimize_to_tray,
            sync_watch_history: saved_sync_watch_history,
            sidebar_order: load_sidebar_order(),
            dragging_sidebar_item: None,
            player_ui_bg: match load_saved_string("player_ui_bg", "solid").as_str() {
                "glass" => PlayerUiBg::Glass,
                "none" => PlayerUiBg::None,
                _ => PlayerUiBg::Solid,
            },
            quick_search_bg: match load_saved_string("quick_search_bg", "solid").as_str() {
                "blurred" => QuickSearchBg::Blurred,
                "translucent" => QuickSearchBg::Translucent,
                _ => QuickSearchBg::Solid,
            },
            quick_search_blur_enabled: load_saved_bool("quick_search_blur_enabled", true),
            quick_search_blur_intensity: saved_qs_blur_intensity,
            quick_search_blur_slider,
            logo_refresh_trigger: match load_saved_string("logo_refresh_trigger", "both").as_str() {
                "double_click" => LogoRefreshTrigger::DoubleClick,
                "right_click" => LogoRefreshTrigger::RightClick,
                _ => LogoRefreshTrigger::Both,
            },
            last_logo_click: None,
            ui_scale: load_saved_f32("ui_scale", 1.0).clamp(0.75, 1.5),
            up_next_width: load_saved_f32("up_next_width", 360.0).clamp(260.0, 560.0),
            resizing_up_next: false,
            downloads_split_layout: match load_saved_string("downloads_split_layout", "vertical")
                .as_str()
            {
                "horizontal" => DownloadsSplitLayout::Horizontal,
                _ => DownloadsSplitLayout::Vertical,
            },
            downloads_split_size: load_saved_f32("downloads_split_size", 380.0).clamp(160.0, 720.0),
            resizing_downloads_split: false,
            use_ytdlp_downloads: load_saved_bool("use_ytdlp_downloads", false),
            ytdlp_status: "Checking...".to_string(),
            ytdlp_installed: false,
            ytdlp_update_available: false,
            ytdlp_checking: false,
            ytdlp_installing: false,
            home_feed_cache_enabled: load_saved_bool("home_feed_cache_enabled", true),
            selectable_player_text: load_saved_bool("selectable_player_text", false),
            cache_size_bytes: 0,
            hover_prefetch_task: None,
            video_context_menu: None,
            play_next_queue: Vec::new(),
            show_save_playlist_modal: false,
            save_playlist_video_id: None,
            user_playlists: Vec::new(),
            playlists_loading: false,
            playlists_error: None,
            subscribed_channel_list: Vec::new(),
            subscriptions_videos: Vec::new(),
            subscriptions_loading: false,
            subscriptions_loading_more: false,
            subscriptions_error: None,
            subscriptions_continuation: None,
            subscriptions_scroll_handle: ScrollHandle::new(),
            subscriptions_channels_scroll_handle: ScrollHandle::new(),
            subscriptions_show_all_channels: false,
            recently_subscribed_channels: Vec::new(),
            seen_subscription_channels: HashSet::new(),
            selected_playlist: None,
            playlist_videos: Vec::new(),
            playlist_videos_loading: false,
            playlist_videos_error: None,
            playlists_scroll_handle: ScrollHandle::new(),
            saving_playlist: false,
            new_playlist_input,
            comment_input,
            reply_input,
            live_chat_input,
            live_chat_enabled: load_saved_bool("live_chat_enabled", true),
            live_chat_open: true,
            live_chat_messages: Vec::new(),
            live_chat_seen_ids: HashSet::new(),
            live_chat_continuation: None,
            live_chat_send_params: None,
            live_chat_loading: false,
            live_chat_sending: false,
            live_chat_error: None,
            live_chat_scroll_handle: ScrollHandle::new(),
            live_chat_task: None,
            replying_to_comment_id: None,
            posting_comment: false,
            posting_reply: false,
            liked_comments: HashSet::new(),
            expanded_comment_replies: HashSet::new(),
            loading_comment_replies: HashSet::new(),
            download_dir: load_saved_download_dir(),
            downloads: load_saved_downloads(),
            download_controls: HashMap::new(),
            download_modal: None,
            show_notifications_menu: false,
            show_logs_sidebar: false,
            logs_sidebar_last_seq: crate::log_sequence(),
            logs_sidebar_open_settle_frames: 0,
            logs_sidebar_stick_to_bottom: true,
            logs_sidebar_poll_task: None,
            notifications_loading: false,
            unseen_notifications_count: 0,
            notifications: Vec::new(),
            focus_handle,
            history: Vec::new(),
            hidden_video_ids: load_hidden_video_ids(),
            refresh_seen_ids: HashSet::new(),
            subscribed_channels: HashSet::new(),
            liked_videos: HashSet::new(),
            disliked_videos: HashSet::new(),
            watch_like_baseline: HashMap::new(),
            saved_video_playlists: HashMap::new(),
            pending_watch_sub_status: HashMap::new(),
            pending_watch_status: HashMap::new(),
            thumbnails: HashMap::new(),
            thumbnail_colors: HashMap::new(),
            channel_avatars: HashMap::new(),
            loading_thumbs: HashSet::new(),
            loading_channel_avatars: HashSet::new(),
            account: None,
            saved_accounts: accounts_store.accounts,
            active_account_id: accounts_store.active_id,
            confirm_logout_account: None,
            confirm_delete_download: None,
            login_in_progress: false,
            login_error: None,
            is_listening: false,
            voice_child: None,
            miniplayer_active: false,
            miniplayer_video: None,
            main_window_handle: Some(window.window_handle()),
            true_miniplayer_window: None,
            miniplayer_pos: None,
            miniplayer_snap_anim: None,
            miniplayer_drag_offset: None,
            miniplayer_drag_start: None,
            miniplayer_dragged: false,
            miniplayer_width: load_saved_f32("miniplayer_width", 340.0).clamp(260.0, 640.0),
            resizing_miniplayer: false,
            miniplayer_resize_start_x: 0.0,
            miniplayer_resize_start_w: 340.0,
            github_profile: None,
            github_profile_loading: false,
            update_info: None,
            update_checking: false,
            update_error: None,
            show_update_modal: false,
            updating_app: false,
            update_progress: None,
            update_stage_text: None,
            show_restart_modal: false,
            video_progress: load_video_progress(),
            last_progress_save: std::time::Instant::now(),
            sponsorblock_enabled: load_saved_bool("sponsorblock_enabled", true),
            sponsorblock_categories: load_sponsorblock_categories(),
            sponsor_segments: Vec::new(),
            skipped_sponsor_uuids: HashSet::new(),
            sponsor_skip_notice: None,
            startup_init_active: true,
            startup_init_dismissed: false,
            show_startup_notifications: load_saved_bool("show_startup_notifications", true),
            search_bar_bounds: std::cell::Cell::new((0.0, 520.0, 48.0)),
            toasts: Vec::new(),
            next_toast_id: 1,
            is_seeking: false,
            seek_preview_frac: None,
            seek_hover_frac: None,
            chapters_sidebar_open: false,
            speed_boost_active: false,
            speed_before_boost: 1.0,
            speed_hold_seq: 0,
            suppress_next_player_click: false,
            seek_bar_bounds: None,
            seek_dur_secs: 0.0,
            last_frame_seq: 0,
            last_pos_tenths: 0,
            last_is_buffering: false,
            last_is_loading: false,
            last_is_playing: false,
            last_has_error: false,
            _player_poll_task: poll_task,
            _account_refresh_task: account_refresh_task,
            _subscriptions: vec![
                search_sub,
                quick_search_sub,
                search_blink_sub,
                quick_search_blink_sub,
                seek_sub,
                vol_sub,
                auto_hide_sub,
                sub_size_sub,
                sub_opacity_sub,
                qs_blur_sub,
                live_chat_sub,
                swipe_sub,
            ],
        };

        if (app.ui_scale - 1.0).abs() > 0.01 {
            window.set_rem_size(px(16.0 * app.ui_scale));
        }

        for acc in &app.saved_accounts.clone() {
            if let Some(av_url) = &acc.avatar_url {
                if let Some(cached) = auth::load_cached_avatar_image(&acc.id) {
                    app.thumbnails.insert(av_url.clone(), cached);
                } else {
                    app.enqueue_image(av_url.clone(), cx);
                }
            }
        }
        if let Some(acc) = active_acc {
            app.account = Some(AccountProfile {
                name: acc.name.clone(),
                avatar_url: acc.avatar_url.clone(),
            });
        }
        if let Some(cached_pls) = load_playlists_cache(app.active_account_id.as_deref()) {
            for pl in &cached_pls {
                if let Some(u) = &pl.thumbnail_url {
                    app.enqueue_playlist_image(u.clone(), cx);
                }
            }
            app.user_playlists = cached_pls;
        }
        if let Some(cached_subs) = load_subscriptions_cache(app.active_account_id.as_deref()) {
            for ch in &cached_subs.channels {
                app.subscribed_channels.insert(ch.channel_id.clone());
                if let Some(u) = &ch.avatar_url {
                    app.enqueue_image(u.clone(), cx);
                }
            }
            app.enqueue_video_images(&cached_subs.videos, cx);
            app.subscribed_channel_list = cached_subs.channels;
            app.subscriptions_videos = cached_subs.videos;
        }
        if has_saved_cookie {
            app.refresh_account(cx);
            app.refresh_user_playlists(cx);
            app.refresh_subscriptions(cx);
        }
        let dl_urls: Vec<String> = app
            .downloads
            .iter()
            .flat_map(|d| d.thumbnail_url.iter().chain(d.avatar_url.iter()).cloned())
            .collect();
        for url in dl_urls {
            app.enqueue_image(url, cx);
        }
        let dl_cids: Vec<String> = app
            .downloads
            .iter()
            .filter(|d| d.avatar_url.is_none())
            .filter_map(|d| d.channel_id.clone())
            .collect();
        for cid in dl_cids {
            app.enqueue_channel_avatar(cid, cx);
        }
        app.history = load_history_cache(app.active_account_id.as_deref());
        if !app.history.is_empty() {
            let hist = app.history.clone();
            app.enqueue_video_images(&hist, cx);
        }
        app.sync_zen_service_flags();
        app.yt.set_stream_resolver_mode(app.stream_resolver_mode);
        if app.home_feed_cache_enabled && !app.is_zen_home_hidden() {
            if let Some(cached_home) = load_home_feed_cache(app.active_account_id.as_deref()) {
                if !cached_home.chips.is_empty() {
                    app.home_chips = cached_home.chips;
                }
                let mut videos = cached_home.videos;
                videos.retain(|v| !app.hidden_video_ids.contains(&v.video_id));
                if !videos.is_empty() {
                    app.prewarm_cached_video_images(&videos);
                    app.enqueue_video_images(&videos, cx);
                    app.feed_videos = videos;
                    app.home_continuation = cached_home.continuation_token;
                    app.feed_loading = false;
                    app.feed_error = None;
                    app.load_home_feed_bg(None, cx);
                } else {
                    app.load_home_feed(None, cx);
                }
            } else {
                app.load_home_feed(None, cx);
            }
        } else {
            app.load_home_feed(None, cx);
        }
        app.fetch_github_profile(cx);
        app.check_for_updates(false, cx);
        app.refresh_ytdlp_status(cx);
        app.refresh_cache_size(cx);
        app
    }

    fn register_window_close_handler(window: &mut Window, cx: &mut Context<Self>) {
        window.on_window_should_close(cx, |_, cx| {
            if MINIMIZE_TO_TRAY_ENABLED.load(Ordering::Relaxed)
                && !FORCE_QUIT_REQUESTED.load(Ordering::Relaxed)
            {
                cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
                #[cfg(target_os = "macos")]
                {
                    cx.hide();
                    return false;
                }
                #[cfg(not(target_os = "macos"))]
                {
                    return true;
                }
            }
            cx.set_quit_mode(gpui_kit::QuitMode::Default);
            true
        });
    }

    pub fn attach_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.main_window_handle = Some(window.window_handle());
        Self::register_window_close_handler(window, cx);
        self.focus_handle.focus(window, cx);
        self._player_poll_task = Self::spawn_player_poll_task(window, cx);
        cx.notify();
    }

    pub fn shutdown_for_quit(&mut self) {
        self.record_current_playback_progress(true);
        self.player.stop();
    }

    pub fn handle_tray_media_action(
        &mut self,
        action: crate::tray::TrayAction,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        match action {
            crate::tray::TrayAction::Play => self.player.set_paused(false),
            crate::tray::TrayAction::Pause => self.player.set_paused(true),
            crate::tray::TrayAction::PlayPause => self.player.toggle_play(),
            crate::tray::TrayAction::Stop => self.player.stop(),
            crate::tray::TrayAction::SeekDelta(delta) => {
                let pos = self.player.snapshot().position_secs;
                self.player.seek((pos + delta).max(0.0));
            }
            crate::tray::TrayAction::SetPositionSecs(pos) => {
                self.player.seek(pos.max(0.0));
            }
            crate::tray::TrayAction::Next => {
                if let Some(w) = window {
                    let next = if !self.play_next_queue.is_empty() {
                        Some(self.play_next_queue.remove(0))
                    } else {
                        self.watch_data
                            .as_ref()
                            .and_then(|d| d.related_videos.first().cloned())
                    };
                    if let Some(v) = next {
                        self.open_video(v, w, cx);
                    }
                }
            }
            crate::tray::TrayAction::Show | crate::tray::TrayAction::Quit => {}
        }
    }

    fn spawn_player_poll_task(window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;

                let should_continue = this
                    .update_in(cx, |app, window, cx| {
                        if !matches!(app.route, Route::Watch(_)) && !app.miniplayer_active {
                            return;
                        }
                        let snap = app.player.snapshot();
                        let pos_tenths = (snap.position_secs * 10.0) as u64;
                        let has_error = snap.error.is_some();
                        let changed = snap.frame_seq != app.last_frame_seq
                            || pos_tenths != app.last_pos_tenths
                            || snap.is_buffering != app.last_is_buffering
                            || snap.is_loading != app.last_is_loading
                            || snap.is_playing != app.last_is_playing
                            || has_error != app.last_has_error;

                        if snap.duration_secs > 0.0 && !app.is_seeking {
                            let max_dur = snap.duration_secs as f32;
                            let cur_pos = (snap.position_secs as f32).clamp(0.0, max_dur);
                            app.seek_slider.update(cx, |s, cx| {
                                if (s.max_value() - max_dur).abs() > 0.5 {
                                    s.set_max(max_dur, window, cx);
                                }
                                s.set_value(SliderValue::Single(cur_pos), window, cx);
                            });
                        }

                        // Auto quality adaptive step-down if genuine mid-playback buffering persists
                        let cooldown_ok = app
                            .last_quality_step_down
                            .is_none_or(|t| t.elapsed() >= Duration::from_secs(12));
                        if app.default_quality_pref == "auto"
                            && !app.manual_quality_override
                            && matches!(app.route, Route::Watch(_))
                            && !app.watch_loading
                            && !app.is_seeking
                            && !snap.is_loading
                            && cooldown_ok
                        {
                            if snap.is_buffering {
                                let since = *app.buffering_since.get_or_insert_with(std::time::Instant::now);
                                if since.elapsed() >= Duration::from_millis(6000) {
                                    app.buffering_since = None;
                                    app.step_down_auto_quality(cx);
                                }
                            } else {
                                app.buffering_since = None;
                            }
                        } else {
                            app.buffering_since = None;
                        }

                        if snap.error.is_none()
                            && snap.frame.is_some()
                            && snap.is_playing
                            && !app.stream_fallback_attempted
                            && !app.ytdlp_fallback_attempted
                        {
                            app.yt.report_innertube_playback_success();
                        }

                        // If mpv hit a playback error (e.g. HTTP 403 or stale prefetched/fast stream),
                        // recover immediately via fallback InnerTube clients or yt-dlp without waiting
                        // for comments/captions metadata fetches (both in Watch and active miniplayer).
                        if snap.error.is_some() {
                            if let Some(vid) = app.active_watch_video_id().map(str::to_string) {
                                if app.fast_stream_started {
                                    app.fast_stream_started = false;
                                }
                                app.trigger_watch_stream_recovery(vid, &snap, cx);
                            }
                        }

                        if snap.eof_seq != app.last_eof_seq {
                            app.last_eof_seq = snap.eof_seq;
                            if app.autoplay_next
                                && !app.loop_video
                                && !app.watch_loading
                                && snap.error.is_none()
                            {
                                let next = if !app.play_next_queue.is_empty() {
                                    Some(app.play_next_queue.remove(0))
                                } else {
                                    app.watch_data
                                        .as_ref()
                                        .and_then(|d| d.related_videos.first().cloned())
                                };
                                if let Some(next_video) = next {
                                    app.open_video(next_video, window, cx);
                                    return;
                                }
                            }
                        }

                        let should_hide = app.auto_hide_controls
                            && matches!(app.route, Route::Watch(_))
                            && !app.watch_loading
                            && snap.is_playing
                            && !snap.is_loading
                            && !app.is_seeking
                            && !app.show_quality_menu
                            && !app.show_speed_menu
                            && !app.show_player_settings
                            && app.last_player_activity.elapsed().as_secs_f32() >= app.auto_hide_delay_secs;
                        let hide_changed = should_hide != app.controls_auto_hidden;
                        app.controls_auto_hidden = should_hide;

                        let mut sponsor_changed = false;
                        if let Some(notice) = &app.sponsor_skip_notice {
                            if notice.shown_at.elapsed() >= Duration::from_secs(4) {
                                app.sponsor_skip_notice = None;
                                sponsor_changed = true;
                            }
                        }
                        if app.sponsorblock_enabled
                            && !app.is_seeking
                            && snap.frame.is_some()
                            && snap.is_playing
                            && !snap.is_loading
                            && matches!(app.route, Route::Watch(_))
                        {
                            if let Some(seg) = app
                                .sponsor_segments
                                .iter()
                                .find(|s| {
                                    let mode = app
                                        .sponsorblock_categories
                                        .get(&s.category)
                                        .map(String::as_str)
                                        .unwrap_or("auto");
                                    (mode == "auto" || mode == "manual")
                                        && !app.skipped_sponsor_uuids.contains(&s.uuid)
                                        && snap.position_secs >= s.start_secs
                                        && snap.position_secs < (s.end_secs - 0.35).max(s.start_secs)
                                })
                                .cloned()
                            {
                                let mode = app
                                    .sponsorblock_categories
                                    .get(&seg.category)
                                    .map(String::as_str)
                                    .unwrap_or("auto");
                                app.skipped_sponsor_uuids.insert(seg.uuid.clone());
                                let is_manual = mode == "manual";
                                if !is_manual {
                                    tracing::info!(
                                        category = %seg.category,
                                        start = seg.start_secs,
                                        end = seg.end_secs,
                                        pos = snap.position_secs,
                                        "SponsorBlock auto-skipping segment"
                                    );
                                    app.player.seek(seg.end_secs);
                                }
                                app.sponsor_skip_notice = Some(SponsorSkipNotice {
                                    category: seg.category,
                                    start_secs: seg.start_secs,
                                    end_secs: seg.end_secs,
                                    is_manual,
                                    shown_at: std::time::Instant::now(),
                                });
                                sponsor_changed = true;
                            }
                        }

                        if app.startup_init_active
                            && !app.feed_loading
                            && !app.playlists_loading
                            && !app.subscriptions_loading
                            && !app.update_checking
                            && !app.github_profile_loading
                        {
                            app.startup_init_active = false;
                            cx.notify();
                        }

                        if changed || hide_changed || sponsor_changed {
                            app.last_frame_seq = snap.frame_seq;
                            app.last_pos_tenths = pos_tenths;
                            app.last_is_buffering = snap.is_buffering;
                            app.last_is_loading = snap.is_loading;
                            app.last_is_playing = snap.is_playing;
                            app.last_has_error = has_error;
                            if pos_tenths > 0 {
                                app.record_current_playback_progress(false);
                            }
                            let mpris_title = app
                                .watch_data
                                .as_ref()
                                .map(|d| d.detail.title.clone())
                                .or_else(|| app.miniplayer_video.as_ref().map(|v| v.title.clone()))
                                .unwrap_or_default();
                            let mpris_artist = app
                                .watch_data
                                .as_ref()
                                .map(|d| d.detail.author.clone())
                                .or_else(|| app.miniplayer_video.as_ref().map(|v| v.author.clone()))
                                .unwrap_or_default();
                            let mpris_art = app
                                .watch_thumbnail_url
                                .clone()
                                .or_else(|| {
                                    app.miniplayer_video
                                        .as_ref()
                                        .and_then(|v| v.thumbnail_url.clone())
                                })
                                .unwrap_or_default();
                            let mpris_vid = app
                                .watch_data
                                .as_ref()
                                .map(|d| d.detail.video_id.clone())
                                .or_else(|| app.miniplayer_video.as_ref().map(|v| v.video_id.clone()))
                                .unwrap_or_default();
                            crate::tray::update_mpris_state(crate::tray::MprisState {
                                title: mpris_title,
                                artist: mpris_artist,
                                art_url: mpris_art,
                                video_id: mpris_vid,
                                is_playing: snap.is_playing,
                                has_track: app.watch_data.is_some()
                                    || app.miniplayer_video.is_some(),
                                duration_secs: snap.duration_secs,
                                position_secs: snap.position_secs,
                            });
                            cx.notify();
                        }
                    })
                    .is_ok();

                if !should_continue {
                    break;
                }
            }
        })
    }

    pub fn check_for_updates(&mut self, user_initiated: bool, cx: &mut Context<Self>) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_error = None;
        if user_initiated {
            cx.notify();
        }
        let yt = self.yt.clone();
        let current_ver = env!("CARGO_PKG_VERSION").to_string();
        let expected_suffix = expected_platform_asset_suffix();
        cx.spawn(async move |this, cx| {
            let res: Result<UpdateInfo, String> = cx
                .background_spawn(async move {
                    yt.runtime().block_on(async move {
                        let client = reqwest::Client::builder()
                            .user_agent("RustyTube-Updater")
                            .timeout(std::time::Duration::from_secs(12))
                            .build()
                            .map_err(|e| format!("Failed to build HTTP client: {e}"))?;
                        let resp = client
                            .get("https://api.github.com/repos/Hotaro26/rusty-tube/releases/latest")
                            .send()
                            .await
                            .map_err(|e| format!("Update check failed: {e}"))?;
                        if !resp.status().is_success() {
                            return Err(format!("GitHub API returned {}", resp.status()));
                        }
                        let text = resp
                            .text()
                            .await
                            .map_err(|e| format!("Failed to read release response: {e}"))?;
                        let v: serde_json::Value = serde_json::from_str(&text)
                            .map_err(|e| format!("Invalid release JSON: {e}"))?;
                        let tag = v
                            .get("tag_name")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .trim_start_matches(['v', 'V'])
                            .to_string();
                        let release_url = v
                            .get("html_url")
                            .and_then(|s| s.as_str())
                            .unwrap_or("https://github.com/Hotaro26/rusty-tube/releases/latest")
                            .to_string();
                        let mut download_url = None;
                        let mut asset_name = None;
                        if let Some(assets) = v.get("assets").and_then(|a| a.as_array()) {
                            for asset in assets {
                                let name = asset
                                    .get("name")
                                    .and_then(|s| s.as_str())
                                    .unwrap_or("");
                                if name.ends_with(expected_suffix) {
                                    asset_name = Some(name.to_string());
                                    download_url = asset
                                        .get("browser_download_url")
                                        .and_then(|s| s.as_str())
                                        .map(str::to_string);
                                    break;
                                }
                            }
                        }
                        let has_update = !tag.is_empty()
                            && is_newer_version(&tag, &current_ver)
                            && download_url.is_some();
                        Ok(UpdateInfo {
                            current_version: current_ver,
                            latest_version: tag,
                            release_url,
                            download_url,
                            asset_name,
                            has_update,
                        })
                    })
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.update_checking = false;
                match res {
                    Ok(info) => {
                        let has_update = info.has_update;
                        let latest = info.latest_version.clone();
                        app.update_info = Some(info);
                        if has_update {
                            app.show_update_modal = true;
                        } else if user_initiated {
                            app.show_toast(
                                format!("You're on the latest version (v{})", env!("CARGO_PKG_VERSION")),
                                cx,
                            );
                        }
                        let _ = latest;
                    }
                    Err(e) => {
                        app.update_error = Some(e.clone());
                        if user_initiated {
                            app.show_toast(e, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_app_update(&mut self, cx: &mut Context<Self>) {
        if self.updating_app {
            return;
        }
        #[cfg(target_os = "windows")]
        {
            if let Some(info) = &self.update_info {
                let target = info
                    .download_url
                    .as_deref()
                    .unwrap_or(&info.release_url);
                let _ = open_url_in_browser(target);
                self.show_update_modal = false;
                self.show_toast("Opened latest Windows release download in browser", cx);
                cx.notify();
            }
            return;
        }
        #[cfg(not(target_os = "windows"))]
        {
            self.updating_app = true;
            self.update_progress = Some(0.05);
            self.update_stage_text = Some("Preparing update…".to_string());
            cx.notify();

            let yt = self.yt.clone();
            let info = self.update_info.clone();
            let shared_state = std::sync::Arc::new(std::sync::Mutex::new((
                0.05f32,
                "Preparing update…".to_string(),
                None::<Result<(), String>>,
            )));
            let bg_state = shared_state.clone();

            cx.background_spawn(async move {
                let set_progress = |p: f32, msg: String| {
                    if let Ok(mut g) = bg_state.lock() {
                        g.0 = p.clamp(0.0, 1.0);
                        g.1 = msg;
                    }
                };
                let res: Result<(), String> = (|| {
                    if let Some(ref u) = info {
                        if let Some(ref dl_url) = u.download_url {
                            let ver = if u.latest_version.is_empty() {
                                "latest".to_string()
                            } else {
                                format!("v{}", u.latest_version)
                            };
                            let asset_name = u
                                .asset_name
                                .as_deref()
                                .unwrap_or(expected_platform_asset_suffix());
                            let tmp_dir = std::env::temp_dir().join(format!(
                                "rustytube-update-{}",
                                std::process::id()
                            ));
                            let _ = std::fs::remove_dir_all(&tmp_dir);
                            std::fs::create_dir_all(&tmp_dir)
                                .map_err(|e| format!("Failed to create temp dir: {e}"))?;
                            let archive_path = tmp_dir.join(asset_name);

                            set_progress(0.08, format!("Downloading {ver}…"));
                            let dl_url_owned = dl_url.clone();
                            let archive_clone = archive_path.clone();
                            let ver_clone = ver.clone();
                            let dl_res: Result<(), String> = yt.runtime().block_on(async {
                                let client = reqwest::Client::builder()
                                    .user_agent("RustyTube-Updater")
                                    .timeout(std::time::Duration::from_secs(180))
                                    .build()
                                    .map_err(|e| format!("Failed to build HTTP client: {e}"))?;
                                let mut resp = client
                                    .get(&dl_url_owned)
                                    .send()
                                    .await
                                    .map_err(|e| format!("Download failed: {e}"))?;
                                if !resp.status().is_success() {
                                    return Err(format!("Download returned HTTP {}", resp.status()));
                                }
                                let total = resp.content_length().unwrap_or(0);
                                let mut file = std::fs::File::create(&archive_clone)
                                    .map_err(|e| format!("Failed to create archive: {e}"))?;
                                let mut downloaded: u64 = 0;
                                while let Some(chunk) = resp
                                    .chunk()
                                    .await
                                    .map_err(|e| format!("Download stream error: {e}"))?
                                {
                                    use std::io::Write as _;
                                    file.write_all(&chunk)
                                        .map_err(|e| format!("Failed to write archive: {e}"))?;
                                    downloaded += chunk.len() as u64;
                                    if total > 0 {
                                        let frac = (downloaded as f32 / total as f32).clamp(0.0, 1.0);
                                        let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
                                        let tot_mb = total as f64 / (1024.0 * 1024.0);
                                        set_progress(
                                            0.10 + frac * 0.75,
                                            format!("Downloading {ver_clone} ({dl_mb:.1} / {tot_mb:.1} MB)…"),
                                        );
                                    } else {
                                        let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
                                        set_progress(
                                            0.45,
                                            format!("Downloading {ver_clone} ({dl_mb:.1} MB)…"),
                                        );
                                    }
                                }
                                Ok(())
                            });
                            if let Err(e) = dl_res {
                                let _ = std::fs::remove_dir_all(&tmp_dir);
                                return Err(e);
                            }

                            set_progress(0.90, format!("Installing {ver}…"));
                            #[cfg(target_os = "linux")]
                            {
                                let tar_out = std::process::Command::new("tar")
                                    .arg("-xzf")
                                    .arg(&archive_path)
                                    .arg("-C")
                                    .arg(&tmp_dir)
                                    .output()
                                    .map_err(|e| format!("Failed to extract archive: {e}"))?;
                                if !tar_out.status.success() {
                                    let err = String::from_utf8_lossy(&tar_out.stderr).trim().to_string();
                                    let _ = std::fs::remove_dir_all(&tmp_dir);
                                    return Err(if err.is_empty() {
                                        "Failed to extract update archive".to_string()
                                    } else {
                                        err
                                    });
                                }
                                let stage_dir = std::fs::read_dir(&tmp_dir)
                                    .ok()
                                    .and_then(|rd| {
                                        rd.filter_map(Result::ok)
                                            .map(|e| e.path())
                                            .find(|p| {
                                                p.is_dir()
                                                    && p.file_name()
                                                        .and_then(|n| n.to_str())
                                                        .is_some_and(|n| n.starts_with("rustytube-"))
                                            })
                                    });
                                let Some(stage) = stage_dir else {
                                    let _ = std::fs::remove_dir_all(&tmp_dir);
                                    return Err("Extracted archive missing rustytube directory".to_string());
                                };
                                let install_sh = stage.join("install.sh");
                                if !install_sh.exists() {
                                    let _ = std::fs::remove_dir_all(&tmp_dir);
                                    return Err("Extracted archive missing install.sh".to_string());
                                }
                                let inst_out = std::process::Command::new("bash")
                                    .arg(&install_sh)
                                    .output()
                                    .map_err(|e| format!("Failed to run install.sh: {e}"))?;
                                let _ = std::fs::remove_dir_all(&tmp_dir);
                                if !inst_out.status.success() {
                                    let err = String::from_utf8_lossy(&inst_out.stderr).trim().to_string();
                                    return Err(if err.is_empty() {
                                        "install.sh failed".to_string()
                                    } else {
                                        err
                                    });
                                }
                                return Ok(());
                            }
                            #[cfg(target_os = "macos")]
                            {
                                let extract_dir = tmp_dir.join("extracted");
                                let _ = std::fs::create_dir_all(&extract_dir);
                                let ditto_out = std::process::Command::new("ditto")
                                    .args(["-xk"])
                                    .arg(&archive_path)
                                    .arg(&extract_dir)
                                    .output()
                                    .map_err(|e| format!("Failed to extract archive: {e}"))?;
                                if !ditto_out.status.success() {
                                    let _ = std::fs::remove_dir_all(&tmp_dir);
                                    return Err("Failed to extract macOS update archive".to_string());
                                }
                                let app_src = std::fs::read_dir(&extract_dir)
                                    .ok()
                                    .and_then(|rd| {
                                        rd.filter_map(Result::ok)
                                            .map(|e| e.path())
                                            .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("RustyTube.app"))
                                    });
                                let Some(src_app) = app_src else {
                                    let _ = std::fs::remove_dir_all(&tmp_dir);
                                    return Err("Extracted archive missing RustyTube.app".to_string());
                                };
                                let target_app = std::path::Path::new("/Applications/RustyTube.app");
                                let _ = std::fs::remove_dir_all(target_app);
                                let cp_out = std::process::Command::new("cp")
                                    .arg("-R")
                                    .arg(&src_app)
                                    .arg(target_app)
                                    .output()
                                    .map_err(|e| format!("Failed to install RustyTube.app: {e}"))?;
                                let _ = std::fs::remove_dir_all(&tmp_dir);
                                if !cp_out.status.success() {
                                    return Err("Failed to copy RustyTube.app to /Applications".to_string());
                                }
                                return Ok(());
                            }
                        }
                    }

                    set_progress(0.45, "Updating via update.sh…".to_string());
                    if let Some(path) = find_local_update_script() {
                        let out = std::process::Command::new("bash")
                            .arg(&path)
                            .output()
                            .map_err(|e| format!("Failed to run update.sh: {e}"))?;
                        if out.status.success() {
                            return Ok(());
                        }
                        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        return Err(if err.is_empty() {
                            "update.sh failed".to_string()
                        } else {
                            err
                        });
                    }
                    Err("No download URL or local update.sh available".to_string())
                })();

                if let Ok(mut g) = bg_state.lock() {
                    if res.is_ok() {
                        g.0 = 1.0;
                        g.1 = "Update installed!".to_string();
                    }
                    g.2 = Some(res);
                }
            })
            .detach();

            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(80))
                        .await;
                    let snapshot = shared_state
                        .lock()
                        .map(|g| (g.0, g.1.clone(), g.2.clone()))
                        .unwrap_or((0.5, "Updating…".to_string(), None));
                    let finished = snapshot.2.is_some();
                    let ok = this.update(cx, |app, cx| {
                        app.update_progress = Some(snapshot.0);
                        app.update_stage_text = Some(snapshot.1.clone());
                        if let Some(done) = snapshot.2 {
                            app.updating_app = false;
                            match done {
                                Ok(()) => {
                                    app.show_update_modal = false;
                                    app.show_restart_modal = true;
                                }
                                Err(e) => {
                                    app.update_progress = None;
                                    app.update_stage_text = None;
                                    app.show_toast(format!("Update failed: {e}"), cx);
                                }
                            }
                        }
                        cx.notify();
                    });
                    if finished || ok.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    pub fn restart_app(&mut self, cx: &mut Context<Self>) {
        self.record_current_playback_progress(true);
        #[cfg(target_os = "macos")]
        {
            let app_bundle = std::path::Path::new("/Applications/RustyTube.app");
            if app_bundle.exists() {
                if let Err(e) = std::process::Command::new("open")
                    .args(["-n", "/Applications/RustyTube.app"])
                    .spawn()
                {
                    self.show_toast(format!("Failed to relaunch RustyTube: {e}"), cx);
                    return;
                }
                cx.quit();
                return;
            }
        }
        if let Some(exe) = resolve_restart_executable() {
            if let Err(e) = std::process::Command::new(&exe).spawn() {
                self.show_toast(format!("Failed to relaunch RustyTube: {e}"), cx);
                return;
            }
            cx.quit();
        } else {
            self.show_toast("Could not locate RustyTube executable to restart", cx);
        }
    }

    pub fn fetch_github_profile(&mut self, cx: &mut Context<Self>) {
        if self.github_profile_loading || self.github_profile.is_some() {
            return;
        }
        self.github_profile_loading = true;
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let fetched = cx
                .background_spawn(async move {
                    yt.runtime().block_on(async move {
                        let client = reqwest::Client::builder()
                            .user_agent("RustyTube/0.1")
                            .timeout(std::time::Duration::from_secs(10))
                            .build()
                            .ok()?;
                        let resp = client
                            .get("https://api.github.com/users/Hotaro26")
                            .send()
                            .await
                            .ok()?;
                        if !resp.status().is_success() {
                            return None;
                        }
                        let text = resp.text().await.ok()?;
                        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
                        Some(GitHubProfile {
                            login: v.get("login")?.as_str()?.to_string(),
                            name: v.get("name").and_then(|s| s.as_str()).map(str::to_string),
                            avatar_url: v.get("avatar_url").and_then(|s| s.as_str()).map(str::to_string),
                            html_url: v
                                .get("html_url")
                                .and_then(|s| s.as_str())
                                .unwrap_or("https://github.com/Hotaro26")
                                .to_string(),
                            bio: v.get("bio").and_then(|s| s.as_str()).map(str::to_string),
                            public_repos: v.get("public_repos").and_then(|n| n.as_u64()).unwrap_or(0),
                            followers: v.get("followers").and_then(|n| n.as_u64()).unwrap_or(0),
                        })
                    })
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.github_profile_loading = false;
                if let Some(profile) = fetched {
                    if let Some(av) = profile.avatar_url.clone() {
                        app.enqueue_image(av, cx);
                    }
                    app.github_profile = Some(profile);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cache_account_avatar(
        &mut self,
        account_id: String,
        url: String,
        cx: &mut Context<Self>,
    ) {
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let bytes_res = cx
                .background_spawn(async move {
                    let http = yt.http_client();
                    yt.runtime().block_on(async move {
                        let resp = http.get(&url).send().await.ok()?.error_for_status().ok()?;
                        let bytes = resp.bytes().await.ok()?;
                        Some((url, bytes.to_vec()))
                    })
                })
                .await;
            if let Some((url, bytes)) = bytes_res {
                auth::save_cached_avatar_bytes(&account_id, &bytes);
                if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                    let rgba = dyn_img.into_rgba8();
                    let render_img = Arc::new(gpui_kit::RenderImage::new(smallvec::smallvec![
                        image::Frame::new(rgba)
                    ]));
                    let _ = this.update(cx, |app, cx| {
                        app.thumbnails.insert(url, render_img);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn refresh_account(&mut self, cx: &mut Context<Self>) {
        let yt = self.yt.clone();
        let active_id = self.active_account_id.clone();
        let saved_av = auth::load_saved_avatar();
        if let Some(av) = &saved_av {
            if let Some(aid) = &active_id {
                if let Some(cached) = auth::load_cached_avatar_image(aid) {
                    self.thumbnails.insert(av.clone(), cached);
                } else {
                    self.enqueue_image(av.clone(), cx);
                }
            } else {
                self.enqueue_image(av.clone(), cx);
            }
            if self.account.is_none() {
                self.account = Some(AccountProfile {
                    name: "YouTube Account".to_string(),
                    avatar_url: Some(av.clone()),
                });
            }
        }
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_active_account_blocking() })
                .await;
            this.update(cx, |app, cx| {
                if let Ok(Some(mut profile)) = res {
                    if profile.avatar_url.is_none() {
                        profile.avatar_url = saved_av.clone();
                    }
                    let store = auth::update_active_account_meta(
                        &profile.name,
                        profile.avatar_url.as_deref(),
                    );
                    app.saved_accounts = store.accounts;
                    app.active_account_id = store.active_id.clone();
                    if let Some(av) = &profile.avatar_url {
                        if let Some(aid) = &store.active_id {
                            app.cache_account_avatar(aid.clone(), av.clone(), cx);
                        } else {
                            app.enqueue_image(av.clone(), cx);
                        }
                    }
                    app.account = Some(profile);
                    app.load_notifications(cx);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn load_notifications(&mut self, cx: &mut Context<Self>) {
        if self.account.is_none() || self.notifications_loading {
            return;
        }
        self.notifications_loading = true;
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_notifications_blocking() })
                .await;
            this.update(cx, |app, cx| {
                app.notifications_loading = false;
                if let Ok((unseen, items)) = res {
                    for n in &items {
                        if let Some(url) = &n.thumbnail_url {
                            app.enqueue_image(url.clone(), cx);
                        }
                    }
                    app.unseen_notifications_count = unseen;
                    app.notifications = items;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn start_webview_login(&mut self, cx: &mut Context<Self>) {
        self.start_webview_login_with_mode(false, cx);
    }

    pub fn start_add_account_login(&mut self, cx: &mut Context<Self>) {
        self.start_webview_login_with_mode(true, cx);
    }

    fn start_webview_login_with_mode(&mut self, fresh: bool, cx: &mut Context<Self>) {
        if self.login_in_progress {
            return;
        }
        self.login_in_progress = true;
        self.user_playlists.clear();
        self.subscribed_channel_list.clear();
        self.subscriptions_videos.clear();
        self.subscriptions_continuation = None;
        self.subscriptions_show_all_channels = false;
        self.recently_subscribed_channels.clear();
        self.seen_subscription_channels.clear();
        self.selected_playlist = None;
        self.playlist_videos.clear();
        self.saved_video_playlists.clear();
        self.subscribed_channels.clear();
        self.liked_videos.clear();
        self.disliked_videos.clear();
        self.watch_like_baseline.clear();
        self.liked_comments.clear();
        self.login_error = None;
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let (cookie, webview_avatar) = auth::launch_webview_login_blocking(fresh)?;
                    let mut profile = yt.set_cookie_blocking(Some(cookie.clone()))?;
                    if let Some(ref mut p) = profile {
                        if p.avatar_url.is_none() {
                            p.avatar_url = webview_avatar.clone();
                        }
                    } else if webview_avatar.is_some() {
                        profile = Some(AccountProfile {
                            name: "YouTube Account".to_string(),
                            avatar_url: webview_avatar,
                        });
                    }
                    let name = profile
                        .as_ref()
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "YouTube Account".to_string());
                    let av = profile.as_ref().and_then(|p| p.avatar_url.clone());
                    let store = auth::upsert_account(name, av, cookie);
                    Ok::<_, anyhow::Error>((profile, store))
                })
                .await;

            this.update(cx, |app, cx| {
                app.login_in_progress = false;
                match res {
                    Ok((profile, store)) => {
                        app.saved_accounts = store.accounts;
                        app.active_account_id = store.active_id.clone();
                        if let Some(p) = &profile {
                            if let Some(av) = &p.avatar_url {
                                if let Some(aid) = &app.active_account_id {
                                    app.cache_account_avatar(aid.clone(), av.clone(), cx);
                                } else {
                                    app.enqueue_image(av.clone(), cx);
                                }
                            }
                        }
                        app.account = profile.or_else(|| {
                            Some(AccountProfile {
                                name: "YouTube Account".to_string(),
                                avatar_url: None,
                            })
                        });
                        app.login_error = None;
                        app.notifications.clear();
                        app.unseen_notifications_count = 0;
                        app.load_notifications(cx);
                        app.refresh_user_playlists(cx);
                        app.history = load_history_cache(app.active_account_id.as_deref());
        if !app.history.is_empty() {
            let hist = app.history.clone();
            app.enqueue_video_images(&hist, cx);
        }
        app.sync_zen_service_flags();
        app.yt.set_stream_resolver_mode(app.stream_resolver_mode);
        app.load_home_feed(None, cx);
                    }
                    Err(e) => {
                        app.login_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn switch_account(&mut self, account_id: String, cx: &mut Context<Self>) {
        let Some((store, acc)) = auth::switch_active_account(&account_id) else {
            return;
        };
        self.saved_accounts = store.accounts;
        self.active_account_id = store.active_id;
        self.account = Some(AccountProfile {
            name: acc.name.clone(),
            avatar_url: acc.avatar_url.clone(),
        });
        if let Some(av) = &acc.avatar_url {
            if let Some(cached) = auth::load_cached_avatar_image(&acc.id) {
                self.thumbnails.insert(av.clone(), cached);
            } else {
                self.cache_account_avatar(acc.id.clone(), av.clone(), cx);
            }
        }
        self.notifications.clear();
        self.unseen_notifications_count = 0;
        self.user_playlists = load_playlists_cache(Some(&acc.id)).unwrap_or_default();
        let cached_pls = self.user_playlists.clone();
        for pl in &cached_pls {
            if let Some(u) = &pl.thumbnail_url {
                self.enqueue_playlist_image(u.clone(), cx);
            }
        }
        self.refresh_user_playlists(cx);
        if let Some(cached_subs) = load_subscriptions_cache(Some(&acc.id)) {
            for ch in &cached_subs.channels {
                self.subscribed_channels.insert(ch.channel_id.clone());
                if let Some(u) = &ch.avatar_url {
                    self.enqueue_image(u.clone(), cx);
                }
            }
            self.enqueue_video_images(&cached_subs.videos, cx);
            self.subscribed_channel_list = cached_subs.channels;
            self.subscriptions_videos = cached_subs.videos;
        } else {
            self.subscribed_channel_list.clear();
            self.subscriptions_videos.clear();
        }
        self.subscriptions_continuation = None;
        self.subscriptions_show_all_channels = false;
        self.seen_subscription_channels.clear();
        self.refresh_subscriptions(cx);
        self.history = load_history_cache(Some(&acc.id));
        if !self.history.is_empty() {
            let hist = self.history.clone();
            self.enqueue_video_images(&hist, cx);
        }
        self.selected_playlist = None;
        self.playlist_videos.clear();
        self.show_toast(format!("Switched to {}", acc.name), cx);
        cx.notify();

        let yt = self.yt.clone();
        let cookie = acc.cookie;
        cx.spawn(async move |this, cx| {
            let _ = cx
                .background_spawn(async move { yt.set_cookie_blocking(Some(cookie)) })
                .await;
            this.update(cx, |app, cx| {
                app.refresh_account(cx);
                app.refresh_user_playlists(cx);
                app.refresh_subscriptions(cx);
                app.history = load_history_cache(app.active_account_id.as_deref());
        if !app.history.is_empty() {
            let hist = app.history.clone();
            app.enqueue_video_images(&hist, cx);
        }
        app.sync_zen_service_flags();
        app.yt.set_stream_resolver_mode(app.stream_resolver_mode);
        app.load_home_feed(None, cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn remove_account(&mut self, account_id: String, cx: &mut Context<Self>) {
        let was_active = self.active_account_id.as_deref() == Some(account_id.as_str());
        let (store, next_active) = auth::remove_saved_account(&account_id);
        self.saved_accounts = store.accounts;
        self.active_account_id = store.active_id;
        if was_active {
            if let Some(acc) = next_active {
                self.switch_account(acc.id, cx);
            } else {
                self.sign_out(cx);
            }
        } else {
            self.show_toast("Removed account", cx);
            cx.notify();
        }
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        if let Some(aid) = self.active_account_id.clone() {
            let (store, next_active) = auth::remove_saved_account(&aid);
            self.saved_accounts = store.accounts;
            self.active_account_id = store.active_id;
            if let Some(next) = next_active {
                self.switch_account(next.id, cx);
                return;
            }
        }
        let _ = auth::clear_cookie();
        let yt = self.yt.clone();
        self.account = None;
        self.notifications.clear();
        self.unseen_notifications_count = 0;
        self.show_notifications_menu = false;
        self.user_playlists.clear();
        self.subscribed_channel_list.clear();
        self.subscriptions_videos.clear();
        self.subscriptions_continuation = None;
        self.subscriptions_show_all_channels = false;
        self.recently_subscribed_channels.clear();
        self.seen_subscription_channels.clear();
        self.selected_playlist = None;
        self.playlist_videos.clear();
        self.saved_video_playlists.clear();
        self.subscribed_channels.clear();
        self.liked_videos.clear();
        self.disliked_videos.clear();
        self.watch_like_baseline.clear();
        self.liked_comments.clear();
        self.login_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let _ = cx
                .background_spawn(async move { yt.set_cookie_blocking(None) })
                .await;
            this.update(cx, |app, cx| {
                app.history = load_history_cache(app.active_account_id.as_deref());
        if !app.history.is_empty() {
            let hist = app.history.clone();
            app.enqueue_video_images(&hist, cx);
        }
        app.sync_zen_service_flags();
        app.yt.set_stream_resolver_mode(app.stream_resolver_mode);
        app.load_home_feed(None, cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_voice_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wav_path = "/tmp/youtube-gpui-voice.wav";
        if self.is_listening {
            self.is_listening = false;
            if let Some(mut child) = self.voice_child.take() {
                let pid = child.id().to_string();
                let _ = std::process::Command::new("kill")
                    .args(["-INT", &pid])
                    .status();
                let _ = child.wait();
            }
            self.show_toast("Transcribing speech…", cx);
            cx.notify();

            let search_input = self.search_input.clone();
            let rt = self.yt.runtime();
            cx.spawn_in(window, async move |this, cx: &mut AsyncWindowContext| {
                let transcript = cx
                    .background_spawn(async move { transcribe_voice_file(wav_path, rt) })
                    .await;

                this.update_in(cx, |app, window, cx| match transcript {
                    Ok(text) if !text.trim().is_empty() => {
                        let q = text.trim().to_string();
                        search_input.update(cx, |input, cx| {
                            input.set_value(q.clone(), window, cx);
                        });
                        app.perform_search(q, cx);
                    }
                    Ok(_) => {
                        app.show_toast("No speech detected", cx);
                    }
                    Err(msg) => {
                        app.show_toast(msg, cx);
                    }
                })
                .ok();
            })
            .detach();
            return;
        }

        let _ = std::fs::remove_file(wav_path);
        match std::process::Command::new("pw-record")
            .args(["--rate=16000", "--channels=1", "--format=s16", wav_path])
            .spawn()
        {
            Ok(child) => {
                self.voice_child = Some(child);
                self.is_listening = true;
                self.show_toast("Listening… Click the mic button again to search", cx);
                cx.notify();
            }
            Err(e) => {
                self.show_toast(format!("Microphone recording unavailable: {e}"), cx);
            }
        }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        let id = self.next_toast_id;
        self.next_toast_id = self.next_toast_id.saturating_add(1);
        self.toasts.push(ToastItem {
            id,
            message: msg.into(),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(3600))
                .await;
            this.update(cx, |app, cx| {
                app.dismiss_toast(id, cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        let before = self.toasts.len();
        self.toasts.retain(|t| t.id != id);
        if self.toasts.len() != before {
            cx.notify();
        }
    }

    fn render_toasts(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut init_tasks: Vec<&'static str> = Vec::new();
        if self.show_startup_notifications && self.startup_init_active && !self.startup_init_dismissed {
            if self.feed_loading {
                init_tasks.push("Home feed");
            }
            if self.playlists_loading {
                init_tasks.push("Playlists");
            }
            if self.subscriptions_loading {
                init_tasks.push("Subscriptions");
            }
            if self.update_checking {
                init_tasks.push("Updates");
            }
            if self.github_profile_loading {
                init_tasks.push("Profile");
            }
        }
        let show_init = !init_tasks.is_empty();

        if self.toasts.is_empty() && !show_init {
            return div().into_any_element();
        }

        div()
            .id("top-toasts-container")
            .absolute()
            .top(px(64.))
            .right(px(16.))
            .flex()
            .flex_col()
            .items_end()
            .gap_2()
            .when(show_init, |container| {
                let summary = format!("Loading {}", init_tasks.join(" · "));
                container.child(
                    div()
                        .id("startup-init-toast")
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .max_w(px(360.))
                        .px_3p5()
                        .py_2()
                        .rounded(px(12.))
                        .backdrop_blur(px(24.))
                        .backdrop_saturate(1.35)
                        .bg(cx.theme().popover.opacity(0.88))
                        .shadow_lg()
                        .border_1()
                        .border_color(cx.theme().border.opacity(0.5))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(gpui_kit::component::spinner::Spinner::new())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child("Initializing RustyTube…"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(summary),
                                ),
                        )
                        .child(
                            div()
                                .id("dismiss-startup-init-toast")
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(px(20.))
                                .h(px(20.))
                                .rounded_full()
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().secondary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.startup_init_dismissed = true;
                                    cx.notify();
                                }))
                                .child(
                                    Icon::new(LucideIcon::X)
                                        .size(px(12.))
                                        .text_color(cx.theme().muted_foreground),
                                ),
                        ),
                )
            })
            .children(self.toasts.iter().map(|toast| {
                let tid = toast.id;
                div()
                    .id(SharedString::from(format!("toast-{tid}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .max_w(px(360.))
                    .px_3p5()
                    .py_2()
                    .rounded(px(12.))
                    .backdrop_blur(px(24.))
                    .backdrop_saturate(1.35)
                    .bg(cx.theme().popover.opacity(0.86))
                    .shadow_lg()
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.5))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        Icon::new(LucideIcon::Bell)
                            .size(px(14.))
                            .text_color(cx.theme().foreground),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .font_medium()
                            .text_color(cx.theme().foreground)
                            .child(toast.message.clone()),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("toast-close-{tid}")))
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(20.))
                            .h(px(20.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().secondary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dismiss_toast(tid, cx);
                            }))
                            .child(
                                Icon::new(LucideIcon::X)
                                    .size(px(13.))
                                    .text_color(cx.theme().muted_foreground),
                            ),
                    )
            }))
            .into_any_element()
    }

    pub fn set_route(&mut self, next: Route) {
        if self.route != next {
            self.back_stack.push(self.route.clone());
            if self.back_stack.len() > 50 {
                self.back_stack.remove(0);
            }
            self.forward_stack.clear();
            self.route = next;
            self.route_entrance = Some(std::time::Instant::now());
        }
    }

    pub fn can_go_back(&self) -> bool {
        !self.back_stack.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward_stack.is_empty()
    }

    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(prev) = self.back_stack.pop() {
            self.forward_stack.push(self.route.clone());
            self.restore_route(prev, window, cx);
        }
    }

    pub fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.forward_stack.pop() {
            self.back_stack.push(self.route.clone());
            self.restore_route(next, window, cx);
        }
    }

    fn restore_route(&mut self, target: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.route_entrance = Some(std::time::Instant::now());
        match target {
            Route::Feed(NavSection::Home) => {
                self.stop_player_if_away();
                self.route = Route::Feed(NavSection::Home);
                if self.feed_videos.is_empty() && !self.feed_loading {
                    self.load_home_feed(None, cx);
                }
                cx.notify();
            }
            Route::Feed(NavSection::Subscriptions) => {
                self.stop_player_if_away();
                self.route = Route::Feed(NavSection::Subscriptions);
                if self.account.is_some() && !self.subscriptions_loading {
                    self.refresh_subscriptions(cx);
                }
                cx.notify();
            }
            Route::Feed(NavSection::Playlists) => {
                self.stop_player_if_away();
                self.selected_playlist = None;
                self.playlist_videos.clear();
                self.route = Route::Feed(NavSection::Playlists);
                if self.account.is_some() && !self.playlists_loading {
                    self.refresh_user_playlists(cx);
                }
                cx.notify();
            }
            Route::Playlist(pl) => {
                self.stop_player_if_away();
                self.route = Route::Playlist(pl.clone());
                let already = self
                    .selected_playlist
                    .as_ref()
                    .is_some_and(|cur| cur.id == pl.id)
                    && !self.playlist_videos.is_empty();
                if !already {
                    self.load_playlist_videos(pl, cx);
                } else {
                    cx.notify();
                }
            }
            Route::Channel(cid) => {
                self.stop_player_if_away();
                self.route = Route::Channel(cid.clone());
                let already = self
                    .channel_data
                    .as_ref()
                    .is_some_and(|c| c.channel_id == cid);
                if !already && !self.channel_loading {
                    self.fetch_channel_page(cid, cx);
                } else {
                    cx.notify();
                }
            }
            Route::Feed(NavSection::Downloads) => {
                self.stop_player_if_away();
                self.route = Route::Feed(NavSection::Downloads);
                cx.notify();
            }
            Route::Feed(NavSection::History) => {
                self.stop_player_if_away();
                self.route = Route::Feed(NavSection::History);
                cx.notify();
            }
            Route::Search(q) => {
                self.stop_player_if_away();
                self.route = Route::Search(q.clone());
                if self.search_videos.is_empty() && !self.search_loading {
                    self.load_search_only(q, cx);
                }
                cx.notify();
            }
            Route::Watch(video_id) => {
                let already_loaded_or_loading = self
                    .watch_data
                    .as_ref()
                    .is_some_and(|w| w.detail.video_id == video_id)
                    || (self.watch_loading
                        && self
                            .miniplayer_video
                            .as_ref()
                            .is_some_and(|v| v.video_id == video_id));
                if already_loaded_or_loading {
                    self.miniplayer_active = false;
                    self.miniplayer_drag_offset = None;
                    self.route = Route::Watch(video_id);
                    cx.notify();
                } else if let Some(summary) = self
                    .history
                    .iter()
                    .find(|v| v.video_id == video_id)
                    .cloned()
                    .or_else(|| {
                        Some(VideoSummary {
                            video_id: video_id.clone(),
                            title: "Loading...".to_string(),
                            author: String::new(),
                            channel_id: None,
                            duration: None,
                            view_count: None,
                            published_time: None,
                            thumbnail_url: None,
                            avatar_url: None,
                            is_live: false,
                        })
                    })
                {
                    self.open_video_without_history_push(summary, window, cx);
                }
            }
            Route::Settings => {
                self.stop_player_if_away();
                self.route = Route::Settings;
                cx.notify();
            }
        }
    }

    #[allow(dead_code)]
    pub fn activate_miniplayer(&mut self, cx: &mut Context<Self>) {
        if matches!(self.route, Route::Watch(_)) {
            self.stop_player_if_away();
            self.set_route(Route::Feed(NavSection::Home));
            cx.notify();
        }
    }

    pub fn open_true_miniplayer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.route, Route::Watch(_)) && self.miniplayer_video.is_none() {
            return;
        }
        if let Some(watch) = &self.watch_data {
            self.miniplayer_video = Some(VideoSummary {
                video_id: watch.detail.video_id.clone(),
                title: watch.detail.title.clone(),
                author: watch.detail.author.clone(),
                channel_id: Some(watch.detail.channel_id.clone()),
                duration: None,
                view_count: watch.detail.view_count.clone(),
                published_time: None,
                thumbnail_url: None,
                avatar_url: watch.detail.author_avatar.clone(),
                is_live: false,
            });
        }
        self.main_window_handle = Some(window.window_handle());
        self.miniplayer_active = false;
        self.player_fullscreen = false;
        self.show_quality_menu = false;
        self.show_speed_menu = false;
        self.show_player_settings = false;

        if let Some(existing) = self.true_miniplayer_window {
            if existing
                .update(cx, |_, mini_win, _| {
                    mini_win.activate_window();
                })
                .is_ok()
            {
                cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
                self.main_window_handle = None;
                window.remove_window();
                cx.notify();
                return;
            }
            self.true_miniplayer_window = None;
        }

        let saved_w = load_saved_f32("miniplayer_win_w", 384.0).clamp(280.0, 960.0);
        let saved_h = load_saved_f32("miniplayer_win_h", 264.0).clamp(200.0, 720.0);
        let saved_x = load_saved_f32("miniplayer_win_x", -1.0);
        let saved_y = load_saved_f32("miniplayer_win_y", -1.0);
        let mini_size = gpui_kit::Size::new(px(saved_w), px(saved_h));
        let bounds = if let Some(display) = window.display(cx) {
            let db = display.bounds();
            let x = if saved_x >= 0.0 {
                px(saved_x).clamp(
                    db.origin.x,
                    (db.origin.x + db.size.width - mini_size.width).max(db.origin.x),
                )
            } else {
                (db.origin.x + db.size.width - mini_size.width - px(24.0)).max(db.origin.x)
            };
            let y = if saved_y >= 0.0 {
                px(saved_y).clamp(
                    db.origin.y,
                    (db.origin.y + db.size.height - mini_size.height).max(db.origin.y),
                )
            } else {
                (db.origin.y + db.size.height - mini_size.height - px(56.0)).max(db.origin.y)
            };
            gpui_kit::Bounds::new(point(x, y), mini_size)
        } else {
            gpui_kit::Bounds::centered(None, mini_size, cx)
        };

        #[cfg(target_os = "windows")]
        let kind = gpui_kit::WindowKind::PopUp;
        #[cfg(not(target_os = "windows"))]
        let kind = gpui_kit::WindowKind::Floating;

        let options = gpui_kit::WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::Windowed(bounds)),
            titlebar: None,
            window_decorations: Some(gpui_kit::WindowDecorations::Client),
            window_background: gpui_kit::WindowBackgroundAppearance::Transparent,
            kind,
            is_movable: true,
            is_resizable: true,
            is_minimizable: false,
            window_min_size: Some(gpui_kit::Size::new(px(280.0), px(200.0))),
            inactive_frame_interval: None,
            app_id: Some("com.hotaro26.rustytube.miniplayer".to_string()),
            ..Default::default()
        };

        cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
        let app_entity = cx.entity().clone();
        let main_win_to_close = window.window_handle();
        let open_task = gpui_kit::open_window(options, cx, move |mini_win, cx| {
            mini_win.resize(mini_size);
            cx.new(|cx| crate::app::miniplayer::TrueMiniplayerView::new(app_entity, mini_win, cx))
        });
        cx.spawn(async move |this, cx| {
            if let Ok((handle, _)) = open_task.await {
                let _ = handle.update(cx, |_, mini_win, _| {
                    mini_win.resize(mini_size);
                    mini_win.activate_window();
                });
                let _ = main_win_to_close.update(cx, |_, main_win, _| {
                    main_win.remove_window();
                });
                let _ = this.update(cx, |app, cx| {
                    app.main_window_handle = None;
                    app.true_miniplayer_window = Some(handle);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn prepare_return_from_true_miniplayer(&mut self, pause: bool, cx: &mut Context<Self>) {
        cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
        self.true_miniplayer_window = None;
        self.miniplayer_active = false;
        self.miniplayer_drag_offset = None;
        if pause {
            self.record_current_playback_progress(true);
            self.player.set_paused(true);
        }
        if let Some(v) = &self.miniplayer_video {
            let vid = v.video_id.clone();
            if !matches!(self.route, Route::Watch(ref cur) if cur == &vid) {
                self.set_route(Route::Watch(vid));
            }
        }
        cx.notify();
    }

    pub fn select_audio_track(
        &mut self,
        track: &crate::youtube::AudioTrackOption,
        cx: &mut Context<Self>,
    ) {
        self.selected_audio_label = track.label.clone();
        self.show_player_settings = false;
        self.player_settings_tab = PlayerSettingsTab::Root;
        self.player.set_audio_url(track.url.clone());
        cx.notify();
    }

    pub fn select_caption_track(
        &mut self,
        track: Option<&crate::youtube::CaptionTrackOption>,
        cx: &mut Context<Self>,
    ) {
        let Some(t) = track else {
            self.captions_enabled = false;
            save_bool_setting("captions_enabled", false);
            self.show_player_settings = false;
            self.player_settings_tab = PlayerSettingsTab::Root;
            cx.notify();
            return;
        };

        self.captions_enabled = true;
        save_bool_setting("captions_enabled", true);
        self.selected_caption_lang = Some(t.name.clone());
        self.show_player_settings = false;
        self.player_settings_tab = PlayerSettingsTab::Root;
        let base_url = t.base_url.clone();
        let lang_code = t.language_code.clone();
        let expected_vid = self
            .watch_data
            .as_ref()
            .map(|w| w.detail.video_id.clone());
        let vid_for_fetch = expected_vid.clone().unwrap_or_default();
        let yt = self.yt.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    yt.fetch_captions_track_blocking(vid_for_fetch, lang_code, base_url)
                })
                .await;
            this.update(cx, |app, cx| {
                match res {
                    Ok(cues) => {
                        if let Some(watch) = &mut app.watch_data {
                            if expected_vid.as_deref() == Some(watch.detail.video_id.as_str()) {
                                watch.captions = cues;
                            }
                        }
                    }
                    Err(e) => {
                        tracing::warn!("Failed to fetch selected caption track: {e}");
                        app.show_toast("Failed to load selected captions", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn stop_player_if_away(&mut self) {
        self.record_current_playback_progress(true);
        self.player_fullscreen = false;
        if matches!(self.route, Route::Watch(_)) {
            if let Some(watch) = &self.watch_data {
                self.miniplayer_video = Some(VideoSummary {
                    video_id: watch.detail.video_id.clone(),
                    title: watch.detail.title.clone(),
                    author: watch.detail.author.clone(),
                    channel_id: Some(watch.detail.channel_id.clone()),
                    duration: None,
                    view_count: watch.detail.view_count.clone(),
                    published_time: None,
                    thumbnail_url: None,
                    avatar_url: watch.detail.author_avatar.clone(),
                    is_live: false,
                });
                if self.true_miniplayer_window.is_none() {
                    self.miniplayer_active = true;
                }
            } else if self.miniplayer_video.is_some() && self.true_miniplayer_window.is_none() {
                self.miniplayer_active = true;
            }
            self.show_quality_menu = false;
            self.show_speed_menu = false;
            self.show_player_settings = false;
        }
    }

    pub fn close_miniplayer(&mut self, cx: &mut Context<Self>) {
        self.record_current_playback_progress(true);
        self.player.stop();
        self.miniplayer_active = false;
        self.miniplayer_video = None;
        self.miniplayer_drag_offset = None;
        self.watch_data = None;
        cx.notify();
    }

    fn saved_resume_position(&self, video_id: &str) -> Option<f64> {
        self.video_progress
            .get(video_id)
            .copied()
            .filter(|&p| p > 3.0)
    }

    fn record_current_playback_progress(&mut self, flush_disk: bool) {
        let active_vid = match &self.route {
            Route::Watch(vid) => Some(vid.clone()),
            _ if self.miniplayer_active => {
                self.miniplayer_video.as_ref().map(|v| v.video_id.clone())
            }
            _ => None,
        };
        let Some(vid) = active_vid else {
            return;
        };
        // Never attribute the previous video's player snapshot to a newly selected route.
        if !self
            .miniplayer_video
            .as_ref()
            .is_some_and(|v| v.video_id == vid)
            || self
                .watch_data
                .as_ref()
                .is_some_and(|w| w.detail.video_id != vid)
        {
            return;
        }
        if self.watch_data.as_ref().is_some_and(|w| w.detail.is_live) {
            return;
        }
        let snap = self.player.snapshot();
        if snap.frame.is_none() || snap.is_loading {
            return;
        }
        if flush_disk && self.sync_watch_history && self.account.is_some() && snap.position_secs > 2.0 {
            if let Some(w) = &self.watch_data {
                if let Some(wt_url) = &w.watchtime_url {
                    self.yt.report_watch_time(
                        wt_url.clone(),
                        w.playback_cpn.clone(),
                        snap.position_secs,
                    );
                }
            }
        }
        if snap.duration_secs > 15.0 && snap.position_secs >= snap.duration_secs - 5.0 {
            if self.video_progress.remove(&vid).is_some() {
                save_video_progress(&self.video_progress);
                self.last_progress_save = std::time::Instant::now();
            }
            return;
        }
        if snap.position_secs > 3.0 {
            self.video_progress.insert(vid, snap.position_secs);
            if flush_disk || self.last_progress_save.elapsed() >= Duration::from_secs(5) {
                save_video_progress(&self.video_progress);
                self.last_progress_save = std::time::Instant::now();
            }
        }
    }

    pub fn expand_miniplayer(&mut self, cx: &mut Context<Self>) {
        if let Some(v) = &self.miniplayer_video {
            let vid = v.video_id.clone();
            self.miniplayer_active = false;
            self.miniplayer_drag_offset = None;
            self.set_route(Route::Watch(vid));
            cx.notify();
        }
    }

    pub fn refresh_user_playlists(&mut self, cx: &mut Context<Self>) {
        if self.account.is_none() || self.playlists_loading {
            return;
        }
        self.playlists_loading = true;
        self.playlists_error = None;
        let yt = self.yt.clone();
        let acc_id = self.active_account_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_user_playlists_blocking() })
                .await;
            this.update(cx, |app, cx| {
                app.playlists_loading = false;
                match res {
                    Ok(list) => {
                        for pl in &list {
                            if let Some(u) = &pl.thumbnail_url {
                                app.enqueue_playlist_image(u.clone(), cx);
                            }
                        }
                        save_playlists_cache(acc_id.as_deref(), &list);
                        app.user_playlists = list;
                    }
                    Err(e) => {
                        if app.user_playlists.is_empty() {
                            app.playlists_error = Some(e.to_string());
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn refresh_subscriptions(&mut self, cx: &mut Context<Self>) {
        if self.account.is_none() || self.subscriptions_loading {
            return;
        }
        self.subscriptions_loading = true;
        self.subscriptions_error = None;
        let yt = self.yt.clone();
        let acc_id = self.active_account_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_subscriptions_blocking() })
                .await;
            this.update(cx, |app, cx| {
                app.subscriptions_loading = false;
                match res {
                    Ok(data) => {
                        for ch in &data.channels {
                            app.subscribed_channels.insert(ch.channel_id.clone());
                            if let Some(u) = &ch.avatar_url {
                                app.enqueue_image(u.clone(), cx);
                            }
                        }
                        app.enqueue_video_images(&data.videos, cx);
                        save_subscriptions_cache(acc_id.as_deref(), &data);
                        app.subscribed_channel_list = data.channels;
                        app.subscriptions_videos = data.videos;
                        app.subscriptions_continuation = data.continuation_token;
                    }
                    Err(e) => {
                        if app.subscribed_channel_list.is_empty() && app.subscriptions_videos.is_empty() {
                            app.subscriptions_error = Some(e.to_string());
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn load_more_subscriptions(&mut self, cx: &mut Context<Self>) {
        if self.subscriptions_loading || self.subscriptions_loading_more {
            return;
        }
        let Some(token) = self.subscriptions_continuation.clone() else {
            return;
        };
        self.subscriptions_loading_more = true;
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_subscriptions_more_blocking(token) })
                .await;
            this.update(cx, |app, cx| {
                app.subscriptions_loading_more = false;
                if let Ok((more, next_token)) = res {
                    app.enqueue_video_images(&more, cx);
                    let existing: HashSet<String> = app
                        .subscriptions_videos
                        .iter()
                        .map(|v| v.video_id.clone())
                        .collect();
                    let fresh: Vec<VideoSummary> = more
                        .into_iter()
                        .filter(|v| !existing.contains(&v.video_id))
                        .collect();
                    app.subscriptions_videos.extend(fresh);
                    app.subscriptions_continuation = next_token;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn ordered_subscribed_channels(
        &self,
    ) -> Vec<(crate::youtube::SubscribedChannel, bool)> {
        let mut latest_pos: HashMap<String, usize> = HashMap::new();
        let mut has_recent_upload: HashSet<String> = HashSet::new();

        for (idx, v) in self.subscriptions_videos.iter().enumerate() {
            if let Some(cid) = &v.channel_id {
                latest_pos.entry(cid.clone()).or_insert(idx);
                if is_recent_upload(v.published_time.as_deref(), v.is_live) {
                    has_recent_upload.insert(cid.clone());
                }
            }
        }

        let mut ranked: Vec<(usize, usize, crate::youtube::SubscribedChannel, bool)> = self
            .subscribed_channel_list
            .iter()
            .enumerate()
            .map(|(orig_idx, ch)| {
                let rec_sub_pos = self
                    .recently_subscribed_channels
                    .iter()
                    .position(|id| id == &ch.channel_id);
                let vid_pos = latest_pos.get(&ch.channel_id).copied();
                let show_dot = has_recent_upload.contains(&ch.channel_id)
                    && !self.seen_subscription_channels.contains(&ch.channel_id);

                let (tier, key) = if let Some(sp) = rec_sub_pos {
                    (0usize, sp)
                } else if let Some(vp) = vid_pos {
                    (1usize, vp)
                } else {
                    (2usize, orig_idx)
                };
                (tier, key, ch.clone(), show_dot)
            })
            .collect();

        ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        ranked
            .into_iter()
            .map(|(_, _, ch, dot)| (ch, dot))
            .collect()
    }

    pub fn open_playlist_view(&mut self, pl: PlaylistSummary, cx: &mut Context<Self>) {
        self.set_route(Route::Playlist(pl.clone()));
        self.load_playlist_videos(pl, cx);
    }

    fn load_playlist_videos(&mut self, pl: PlaylistSummary, cx: &mut Context<Self>) {
        let pid = pl.id.clone();
        self.selected_playlist = Some(pl);
        self.playlist_videos.clear();
        self.playlist_videos_loading = true;
        self.playlist_videos_error = None;
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_playlist_videos_blocking(pid) })
                .await;
            this.update(cx, |app, cx| {
                app.playlist_videos_loading = false;
                match res {
                    Ok(videos) => {
                        app.enqueue_video_images(&videos, cx);
                        app.playlist_videos = videos;
                    }
                    Err(e) => {
                        app.playlist_videos_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn open_channel(
        &mut self,
        channel_id: String,
        fallback_name: Option<String>,
        fallback_avatar: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if channel_id.is_empty() {
            return;
        }
        self.stop_player_if_away();
        self.set_route(Route::Channel(channel_id.clone()));
        if let Some(av) = &fallback_avatar {
            self.enqueue_image(av.clone(), cx);
        }
        self.channel_data = fallback_name.map(|title| ChannelPageData {
            channel_id: channel_id.clone(),
            title,
            description: None,
            subscriber_count: None,
            video_count: None,
            custom_url: None,
            avatar_url: fallback_avatar,
            banner_url: None,
            videos: Vec::new(),
            continuation_token: None,
        });
        self.channel_desc_expanded = false;
        self.channel_scroll_handle.set_offset(point(px(0.), px(0.)));
        self.fetch_channel_page(channel_id, cx);
    }

    fn fetch_channel_page(&mut self, channel_id: String, cx: &mut Context<Self>) {
        self.channel_loading = true;
        self.channel_loading_more = false;
        self.channel_error = None;
        cx.notify();

        let yt = self.yt.clone();
        let expected_id = channel_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_channel_page_blocking(channel_id) })
                .await;

            this.update(cx, |app, cx| {
                if !matches!(&app.route, Route::Channel(cur) if *cur == expected_id) {
                    return;
                }
                app.channel_loading = false;
                match res {
                    Ok(data) => {
                        if let Some(banner) = &data.banner_url {
                            app.enqueue_image(banner.clone(), cx);
                        }
                        if let Some(av) = &data.avatar_url {
                            app.enqueue_image(av.clone(), cx);
                        }
                        app.enqueue_video_images(&data.videos, cx);
                        app.channel_data = Some(data);
                    }
                    Err(e) => {
                        app.channel_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn load_more_channel_videos(&mut self, cx: &mut Context<Self>) {
        if self.channel_loading || self.channel_loading_more {
            return;
        }
        let Some(ch) = &self.channel_data else {
            return;
        };
        let Some(token) = ch.continuation_token.clone() else {
            return;
        };
        let cid = ch.channel_id.clone();
        let author = ch.title.clone();
        let avatar_url = ch.avatar_url.clone();
        self.channel_loading_more = true;
        cx.notify();

        let yt = self.yt.clone();
        let expected_cid = cid.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    yt.fetch_channel_videos_continuation_blocking(cid, author, avatar_url, token)
                })
                .await;

            this.update(cx, |app, cx| {
                app.channel_loading_more = false;
                if let Ok((videos, next_token)) = res {
                    let new_items = if let Some(ch) = &app.channel_data {
                        if ch.channel_id == expected_cid {
                            let existing: HashSet<String> =
                                ch.videos.iter().map(|v| v.video_id.clone()).collect();
                            videos
                                .into_iter()
                                .filter(|v| !existing.contains(&v.video_id))
                                .collect::<Vec<_>>()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                    if !new_items.is_empty() {
                        app.enqueue_video_images(&new_items, cx);
                    }
                    if let Some(ch) = &mut app.channel_data {
                        if ch.channel_id == expected_cid {
                            ch.videos.extend(new_items);
                            ch.continuation_token = next_token;
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn navigate_home(&mut self, cx: &mut Context<Self>) {
        self.stop_player_if_away();
        self.set_route(Route::Feed(NavSection::Home));
        if self.feed_videos.is_empty() && !self.feed_loading {
            self.load_home_feed(None, cx);
        }
        cx.notify();
    }

    pub fn refresh_home_feed(&mut self, cx: &mut Context<Self>) {
        for v in &self.feed_videos {
            self.refresh_seen_ids.insert(v.video_id.clone());
        }
        let chip = self.active_chip.clone();
        self.feed_videos.clear();
        self.feed_scroll_handle.set_offset(point(px(0.), px(0.)));
        self.load_home_feed(chip, cx);
    }

    pub fn navigate_downloads(&mut self, cx: &mut Context<Self>) {
        self.stop_player_if_away();
        self.set_route(Route::Feed(NavSection::Downloads));
        cx.notify();
    }

    pub fn load_home_feed(&mut self, chip_params: Option<String>, cx: &mut Context<Self>) {
        self.stop_player_if_away();
        self.set_route(Route::Feed(NavSection::Home));
        self.active_chip = chip_params.clone();
        if self.is_zen_home_hidden() {
            self.feed_loading = false;
            self.feed_error = None;
            cx.notify();
            return;
        }
        self.spawn_home_feed_fetch(chip_params, false, cx);
    }

    pub fn load_home_feed_bg(&mut self, chip_params: Option<String>, cx: &mut Context<Self>) {
        if self.is_zen_home_hidden() {
            return;
        }
        self.active_chip = chip_params.clone();
        self.spawn_home_feed_fetch(chip_params, !self.feed_videos.is_empty(), cx);
    }

    fn spawn_home_feed_fetch(
        &mut self,
        chip_params: Option<String>,
        keep_visible_while_loading: bool,
        cx: &mut Context<Self>,
    ) {
        if !keep_visible_while_loading {
            self.feed_loading = true;
            self.feed_error = None;
            cx.notify();
        }

        let is_default_home = chip_params.is_none();
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    if let Some(tab_p) = chip_params
                        .as_deref()
                        .and_then(|p| p.strip_prefix("trending:"))
                    {
                        yt.fetch_trending_tab_blocking(Some(tab_p.to_string()))
                    } else if chip_params.is_none() {
                        yt.fetch_home_fresh_blocking(None)
                    } else {
                        yt.fetch_home_blocking(chip_params)
                    }
                })
                .await;

            this.update(cx, |app, cx| {
                app.feed_loading = false;
                match res {
                    Ok(mut data) => {
                        if !data.chips.is_empty() {
                            app.home_chips = data.chips;
                            if !is_default_home {
                                if let Some(sel) = app
                                    .home_chips
                                    .iter()
                                    .find(|c| c.is_selected && c.params.is_some())
                                {
                                    app.active_chip = sel.params.clone();
                                }
                            }
                        }
                        if is_default_home {
                            crate::youtube::shuffle_videos(&mut data.videos);
                            if !app.refresh_seen_ids.is_empty() {
                                let (mut unseen, mut seen): (Vec<_>, Vec<_>) = data
                                    .videos
                                    .into_iter()
                                    .partition(|v| !app.refresh_seen_ids.contains(&v.video_id));
                                if !unseen.is_empty() {
                                    unseen.append(&mut seen);
                                    data.videos = unseen;
                                } else {
                                    data.videos = seen;
                                    app.refresh_seen_ids.clear();
                                }
                            }
                        }
                        app.enqueue_video_images(&data.videos, cx);
                        if is_default_home && app.home_feed_cache_enabled {
                            save_home_feed_cache(
                                app.active_account_id.as_deref(),
                                &data.videos,
                                &app.home_chips,
                                data.continuation_token.as_deref(),
                            );
                        }
                        let mut videos = data.videos;
                        videos.retain(|v| !app.hidden_video_ids.contains(&v.video_id));
                        app.feed_videos = videos;
                        app.home_continuation = data.continuation_token;
                        app.refresh_cache_size(cx);
                    }
                    Err(e) => {
                        if !keep_visible_while_loading || app.feed_videos.is_empty() {
                            app.feed_error = Some(e.to_string());
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn fetch_up_next_channel_videos(&mut self, channel_id: String, cx: &mut Context<Self>) {
        if channel_id.is_empty() || self.is_zen_up_next_hidden() {
            return;
        }
        let yt = self.yt.clone();
        let expected_vid = self.watch_data.as_ref().map(|w| w.detail.video_id.clone());
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_channel_page_blocking(channel_id) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let (Ok(ch), Some(watch)) = (res, &mut app.watch_data) {
                    if expected_vid.as_deref() != Some(watch.detail.video_id.as_str()) {
                        return;
                    }
                    let existing: HashSet<String> = watch
                        .related_videos
                        .iter()
                        .map(|v| v.video_id.clone())
                        .collect();
                    let fresh: Vec<VideoSummary> = ch
                        .videos
                        .into_iter()
                        .filter(|v| {
                            v.video_id != watch.detail.video_id
                                && !existing.contains(&v.video_id)
                                && !app.hidden_video_ids.contains(&v.video_id)
                        })
                        .take(15)
                        .collect();
                    if !fresh.is_empty() {
                        let to_img = fresh.clone();
                        watch.related_videos.extend(fresh);
                        app.enqueue_video_images(&to_img, cx);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn load_more_up_next(&mut self, cx: &mut Context<Self>) {
        if self.watch_loading || self.up_next_loading_more || self.is_zen_up_next_hidden() {
            return;
        }
        let Some(token) = self
            .up_next_continuation
            .as_ref()
            .filter(|t| !t.trim().is_empty())
            .cloned()
        else {
            return;
        };
        let Some(watch) = &self.watch_data else {
            return;
        };
        let vid = watch.detail.video_id.clone();
        self.up_next_loading_more = true;
        cx.notify();

        let yt = self.yt.clone();
        let expected_vid = vid.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_up_next_more_blocking(vid, Some(token)) })
                .await;

            this.update(cx, |app, cx| {
                app.up_next_loading_more = false;
                if let Ok((videos, next_token)) = res {
                    app.up_next_continuation = next_token;
                    let new_items = if let Some(watch) = &app.watch_data {
                        if watch.detail.video_id == expected_vid {
                            let existing: HashSet<String> = watch
                                .related_videos
                                .iter()
                                .map(|v| v.video_id.clone())
                                .collect();
                            videos
                                .into_iter()
                                .filter(|v| {
                                    v.video_id != expected_vid
                                        && !existing.contains(&v.video_id)
                                        && !app.hidden_video_ids.contains(&v.video_id)
                                })
                                .collect::<Vec<_>>()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };
                    if !new_items.is_empty() {
                        app.enqueue_video_images(&new_items, cx);
                        if let Some(watch) = &mut app.watch_data {
                            if watch.detail.video_id == expected_vid {
                                watch.related_videos.extend(new_items);
                            }
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn load_more_home_feed(&mut self, cx: &mut Context<Self>) {
        if self.feed_loading || self.feed_loading_more || self.is_zen_home_hidden() {
            return;
        }
        let Some(token) = self.home_continuation.clone() else {
            return;
        };
        self.feed_loading_more = true;
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_home_continuation_blocking(token) })
                .await;

            this.update(cx, |app, cx| {
                app.feed_loading_more = false;
                if let Ok(data) = res {
                    app.enqueue_video_images(&data.videos, cx);
                    for v in data.videos {
                        if !app.hidden_video_ids.contains(&v.video_id)
                            && !app
                                .feed_videos
                                .iter()
                                .any(|existing| existing.video_id == v.video_id)
                        {
                            app.feed_videos.push(v);
                        }
                    }
                    app.home_continuation = data.continuation_token;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn perform_search(&mut self, query: String, cx: &mut Context<Self>) {
        self.stop_player_if_away();
        self.show_search_suggestions = false;
        self.search_suggestions_task = None;
        self.search_suggestions_seq = self.search_suggestions_seq.wrapping_add(1);
        self.search_suggestions.clear();
        self.search_filter_key = "all";
        self.set_route(Route::Search(query.clone()));
        self.load_search_only(query, cx);
    }

    fn load_search_only(&mut self, query: String, cx: &mut Context<Self>) {
        self.search_query = query.clone();
        self.search_loading = true;
        self.search_loading_more = false;
        self.search_continuation = None;
        self.search_error = None;
        self.search_videos.clear();
        cx.notify();

        let filters = search_filters_for_key(self.search_filter_key);
        let expected_query = query.clone();
        let expected_filter = self.search_filter_key;
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.search_page_blocking(query, filters, None) })
                .await;

            this.update(cx, |app, cx| {
                if app.search_query != expected_query || app.search_filter_key != expected_filter {
                    return;
                }
                app.search_loading = false;
                match res {
                    Ok(data) => {
                        app.enqueue_video_images(&data.videos, cx);
                        app.search_videos = data.videos;
                        app.search_continuation = data.continuation_token;
                    }
                    Err(e) => {
                        app.search_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn load_more_search(&mut self, cx: &mut Context<Self>) {
        if self.search_loading || self.search_loading_more {
            return;
        }
        let Some(token) = self.search_continuation.clone() else {
            return;
        };
        self.search_loading_more = true;
        let query = self.search_query.clone();
        let expected_query = query.clone();
        let expected_filter = self.search_filter_key;
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.search_page_blocking(query, None, Some(token)) })
                .await;

            this.update(cx, |app, cx| {
                if app.search_query != expected_query || app.search_filter_key != expected_filter {
                    return;
                }
                app.search_loading_more = false;
                if let Ok(data) = res {
                    app.enqueue_video_images(&data.videos, cx);
                    let existing: HashSet<String> = app
                        .search_videos
                        .iter()
                        .map(|v| v.video_id.clone())
                        .collect();
                    let fresh: Vec<VideoSummary> = data
                        .videos
                        .into_iter()
                        .filter(|v| !existing.contains(&v.video_id))
                        .collect();
                    app.search_videos.extend(fresh);
                    app.search_continuation = data.continuation_token;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn active_watch_video_id(&self) -> Option<&str> {
        match &self.route {
            Route::Watch(vid) => Some(vid.as_str()),
            _ if self.miniplayer_active => {
                self.miniplayer_video.as_ref().map(|v| v.video_id.as_str())
            }
            _ => None,
        }
    }

    fn is_active_watch_request(&self, expected_id: &str, expected_seq: u64) -> bool {
        self.watch_request_seq == expected_seq
            && self.active_watch_video_id() == Some(expected_id)
    }

    pub fn open_video(
        &mut self,
        summary: VideoSummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_route(Route::Watch(summary.video_id.clone()));
        self.open_video_without_history_push(summary, window, cx);
    }

    fn open_video_without_history_push(
        &mut self,
        mut summary: VideoSummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let video_id = summary.video_id.clone();
        self.record_current_playback_progress(true);
        self.player.stop();
        self.watch_request_seq = self.watch_request_seq.wrapping_add(1);
        let req_seq = self.watch_request_seq;
        self.play_next_queue.retain(|v| v.video_id != video_id);
        self.miniplayer_active = false;
        self.miniplayer_drag_offset = None;
        self.manual_quality_override = false;
        self.stream_fallback_attempted = false;
        self.ytdlp_fallback_attempted = false;
        self.mid_playback_recovery_at = None;
        self.fast_stream_started = false;
        self.buffering_since = None;
        self.last_quality_step_down = None;
        self.last_player_activity = std::time::Instant::now();
        self.controls_auto_hidden = false;
        self.sponsor_segments.clear();
        self.skipped_sponsor_uuids.clear();
        self.sponsor_skip_notice = None;
        self.is_seeking = false;
        self.seek_preview_frac = None;
        self.seek_hover_frac = None;
        self.chapters_sidebar_open = false;
        self.speed_boost_active = false;
        self.speed_before_boost = 1.0;
        self.speed_hold_seq = self.speed_hold_seq.wrapping_add(1);
        self.suppress_next_player_click = false;

        if summary.thumbnail_url.is_none() && !video_id.is_empty() {
            summary.thumbnail_url = Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"));
        }
        self.watch_thumbnail_url = summary.thumbnail_url.clone();
        if let Some(t) = &self.watch_thumbnail_url {
            self.enqueue_image(t.clone(), cx);
        }
        if let Some(av) = &summary.avatar_url {
            self.enqueue_image(av.clone(), cx);
        }

        self.miniplayer_video = Some(summary.clone());
        self.history.retain(|v| v.video_id != video_id);
        self.history.insert(0, summary);
        self.focus_handle.focus(window, cx);
        if self.history.len() > 50 {
            self.history.truncate(50);
        }
        save_history_cache(self.active_account_id.as_deref(), &self.history);

        self.route = Route::Watch(video_id.clone());
        self.watch_loading = true;
        self.watch_error = None;
        self.watch_data = None;
        self.replying_to_comment_id = None;
        self.expanded_comment_replies.clear();
        self.loading_comment_replies.clear();
        self.up_next_continuation = None;
        self.up_next_loading_more = false;
        self.up_next_filter_key = "all";
        self.description_expanded = false;
        self.comments_expanded = false;
        self.stop_live_chat();
        self.watch_left_scroll_handle.set_offset(point(px(0.), px(0.)));
        self.watch_right_scroll_handle.set_offset(point(px(0.), px(0.)));
        self.seek_slider
            .update(cx, |s, cx| s.set_value(SliderValue::Single(0.0), window, cx));
        cx.notify();

        self.fetch_watch_account_status(video_id.clone(), cx);

        {
            let yt_sb = self.yt.clone();
            let sb_vid = video_id.clone();
            let sb_expected = video_id.clone();
            cx.spawn(async move |this, cx| {
                let segments = cx
                    .background_spawn(async move { yt_sb.fetch_sponsorblock_segments_blocking(sb_vid) })
                    .await;
                let _ = this.update(cx, |app, cx| {
                    if app.is_active_watch_request(&sb_expected, req_seq) {
                        app.sponsor_segments = segments;
                        cx.notify();
                    }
                });
            })
            .detach();
        }

        let yt_fast = self.yt.clone();
        let fast_vid = video_id.clone();
        let fast_expected = video_id.clone();
        let fast_pref = self.default_quality_pref.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt_fast.load_fast_streams_blocking(fast_vid) })
                .await;
            this.update(cx, |app, cx| {
                if !app.is_active_watch_request(&fast_expected, req_seq)
                    || app.fast_stream_started
                    || app.watch_data.is_some()
                {
                    return;
                }
                if let Ok((options, audio_url)) = res {
                    if let Some(opt) = pick_stream_for_pref(&options, &fast_pref).cloned() {
                        app.fast_stream_started = true;
                        app.selected_quality = opt.label.clone();
                        let audio = if opt.is_muxed { None } else { audio_url };
                        let resume = if opt.label.starts_with("Live") {
                            None
                        } else {
                            app.saved_resume_position(&fast_expected)
                        };
                        app.player.load(opt.url, audio, resume);
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();

        let yt = self.yt.clone();
        let expected_id = video_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.load_watch_blocking(video_id) })
                .await;

            this.update(cx, |app, cx| {
                if !app.is_active_watch_request(&expected_id, req_seq) {
                    return;
                }
                app.watch_loading = false;
                match res {
                    Ok(mut watch) => {
                        let recent_watched: HashSet<String> = app
                            .history
                            .iter()
                            .take(20)
                            .map(|v| v.video_id.clone())
                            .collect();
                        watch.related_videos = diversify_up_next_videos(
                            watch.related_videos,
                            &watch.detail.video_id,
                            &app.hidden_video_ids,
                            &recent_watched,
                        );
                        if !app.is_zen_up_next_hidden() {
                            app.enqueue_video_images(&watch.related_videos, cx);
                            if let Some(next_vid) = app
                                .play_next_queue
                                .first()
                                .or_else(|| watch.related_videos.first())
                                .map(|v| v.video_id.clone())
                            {
                                let yt_pre = app.yt.clone();
                                let yt_spawn = app.yt.clone();
                                let player_pre = app.player.clone();
                                let pref = app.default_quality_pref.clone();
                                yt_spawn.spawn_prefetch(move || {
                                    prefetch_and_prewarm_video(yt_pre, player_pre, pref, next_vid);
                                });
                            }
                        }
                        if watch.detail.author_avatar.is_none() {
                            watch.detail.author_avatar = app
                                .miniplayer_video
                                .as_ref()
                                .and_then(|v| v.avatar_url.clone());
                        }
                        if let Some(avatar) = &watch.detail.author_avatar {
                            app.enqueue_image(avatar.clone(), cx);
                        } else if !watch.detail.channel_id.is_empty() {
                            app.enqueue_channel_avatar(watch.detail.channel_id.clone(), cx);
                        }
                        if !app.is_zen_comments_hidden() {
                            for c in &watch.comments {
                                if let Some(av) = &c.avatar_url {
                                    app.enqueue_image(av.clone(), cx);
                                }
                            }
                        }

                        if !app.fast_stream_started
                            && !app.stream_fallback_attempted
                            && !app.ytdlp_fallback_attempted
                        {
                            let resume = if watch.detail.is_live {
                                None
                            } else {
                                app.saved_resume_position(&watch.detail.video_id)
                            };
                            if let Some(opt) =
                                pick_stream_for_pref(&watch.stream_options, &app.default_quality_pref)
                                    .cloned()
                            {
                                app.selected_quality = opt.label.clone();
                                let audio = if opt.is_muxed {
                                    None
                                } else {
                                    watch.audio_url.clone()
                                };
                                app.player.load(opt.url, audio, resume);
                            } else if let Some(url) = &watch.selected_video_url {
                                app.selected_quality = "Auto".to_string();
                                app.player.load(url.clone(), watch.audio_url.clone(), resume);
                            }
                        }
                        let app_lang = crate::youtube::detect_app_language();
                        let preferred_audio = crate::youtube::pick_preferred_audio_track(
                            &watch.audio_tracks,
                            &app_lang,
                        )
                        .cloned();
                        if app.fast_stream_started
                            && !app.stream_fallback_attempted
                            && !app.ytdlp_fallback_attempted
                            && watch.audio_tracks.len() > 1
                        {
                            if let Some(pref) = &preferred_audio {
                                if watch.audio_url.as_ref() == Some(&pref.url) {
                                    app.player.set_audio_url(pref.url.clone());
                                }
                            }
                        }
                        app.selected_audio_label = preferred_audio
                            .map(|a| a.label)
                            .unwrap_or_else(|| "Original".to_string());
                        app.selected_caption_lang = crate::youtube::pick_preferred_caption_track(
                            &watch.caption_tracks,
                            &app_lang,
                        )
                        .map(|t| t.name.clone());
                        if let Some(subbed) = app.pending_watch_sub_status.remove(&watch.detail.video_id) {
                            if !watch.detail.channel_id.is_empty() {
                                if subbed {
                                    app.subscribed_channels.insert(watch.detail.channel_id.clone());
                                } else {
                                    app.subscribed_channels.remove(&watch.detail.channel_id);
                                }
                            }
                        }
                        if let Some(pending_status) = app.pending_watch_status.remove(&watch.detail.video_id) {
                            Self::apply_watch_status_to_detail(&mut watch, &pending_status);
                        }
                        app.up_next_continuation = watch.up_next_continuation.clone();
                        let is_live = watch.detail.is_live;
                        let live_vid = watch.detail.video_id.clone();
                        app.watch_data = Some(watch);
                        if is_live && app.live_chat_enabled {
                            app.start_live_chat(live_vid, cx);
                        } else {
                            app.stop_live_chat();
                        }
                    }
                    Err(e) => {
                        tracing::warn!(video_id = %expected_id, error = %e, "Failed to load watch data");
                        app.watch_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn refresh_ytdlp_status(&mut self, cx: &mut Context<Self>) {
        if self.ytdlp_checking {
            return;
        }
        self.ytdlp_checking = true;
        cx.notify();
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let info = cx
                .background_spawn(async move { yt.check_ytdlp_status_blocking() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.ytdlp_checking = false;
                app.ytdlp_status = info.status_text;
                app.ytdlp_installed = info.installed;
                app.ytdlp_update_available = info.update_available;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn install_or_update_ytdlp(&mut self, cx: &mut Context<Self>) {
        if self.ytdlp_installing {
            return;
        }
        self.ytdlp_installing = true;
        cx.notify();
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.install_or_update_ytdlp_blocking() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.ytdlp_installing = false;
                match res {
                    Ok(info) => {
                        app.ytdlp_status = info.status_text;
                        app.ytdlp_installed = info.installed;
                        app.ytdlp_update_available = info.update_available;
                        app.show_toast("yt-dlp installed / updated", cx);
                    }
                    Err(e) => {
                        app.show_toast(format!("yt-dlp update failed: {e}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn build_diagnostics_report(&self) -> String {
        let logs = crate::captured_logs();
        format!(
            "RustyTube Diagnostics Report\nVersion: v{}\nOS: {} ({})\nPlayback Quality: {}\nStream Resolver: {}\nPlayer UI BG: {:?}\nQuick Search BG: {:?}\nAuto-Hide Controls: {} ({:.1}s)\nSigned In: {}\nyt-dlp: {}\n\n--- Logs ---\n{}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            self.default_quality_pref,
            self.stream_resolver_mode.display_label(),
            self.player_ui_bg,
            self.quick_search_bg,
            self.auto_hide_controls,
            self.auto_hide_delay_secs,
            self.account.is_some(),
            self.ytdlp_status,
            if logs.is_empty() {
                "(no logs recorded yet)".to_string()
            } else {
                logs
            }
        )
    }

    pub fn save_logs_to_file(&self) -> Result<std::path::PathBuf, String> {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let dir = std::path::PathBuf::from(&self.download_dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create log folder: {e}"))?;
        let path = dir.join(format!("rustytube-logs-{ts}.txt"));
        std::fs::write(&path, self.build_diagnostics_report())
            .map_err(|e| format!("Failed to write log file: {e}"))?;
        Ok(path)
    }

    pub fn set_and_save_volume(&mut self, volume: f64) {
        let clamped = volume.clamp(0.0, 100.0);
        self.player.set_volume(clamped);
        save_f32_setting("player_volume", clamped as f32);
    }

    pub fn set_and_save_mute(&mut self, muted: bool) {
        self.player.set_mute(muted);
        save_bool_setting("player_muted", muted);
    }

    fn apply_watch_status_to_detail(
        watch: &mut crate::youtube::WatchData,
        status: &crate::youtube::WatchAccountStatus,
    ) {
        if status.like_count.is_some() {
            watch.detail.like_count = status.like_count;
        }
        if status.like_count_text.is_some() {
            watch.detail.like_count_text = status.like_count_text.clone();
        }
        if watch.detail.view_count.is_none() && status.view_count_text.is_some() {
            watch.detail.view_count = status.view_count_text.clone();
        }
        if watch.detail.published_date.is_none() && status.published_date.is_some() {
            watch.detail.published_date = status.published_date.clone();
        }
        if !status.chapters.is_empty() {
            watch.chapters = status.chapters.clone();
        }
    }

    pub fn fetch_watch_account_status(&mut self, video_id: String, cx: &mut Context<Self>) {
        if video_id.is_empty() {
            return;
        }
        let yt = self.yt.clone();
        let expected_vid = video_id.clone();
        let is_signed_in = self.account.is_some();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_watch_account_status_blocking(video_id) })
                .await;
            this.update(cx, |app, cx| {
                if let Ok(status) = res {
                    if is_signed_in {
                        app.watch_like_baseline
                            .insert(expected_vid.clone(), status.is_liked);
                        if status.is_liked {
                            app.liked_videos.insert(expected_vid.clone());
                        } else {
                            app.liked_videos.remove(&expected_vid);
                        }
                        if status.is_disliked {
                            app.disliked_videos.insert(expected_vid.clone());
                        } else {
                            app.disliked_videos.remove(&expected_vid);
                        }
                        if let Some(watch) = &app.watch_data {
                            if watch.detail.video_id == expected_vid && !watch.detail.channel_id.is_empty() {
                                if status.is_subscribed {
                                    app.subscribed_channels.insert(watch.detail.channel_id.clone());
                                } else {
                                    app.subscribed_channels.remove(&watch.detail.channel_id);
                                }
                            } else {
                                app.pending_watch_sub_status
                                    .insert(expected_vid.clone(), status.is_subscribed);
                            }
                        } else {
                            app.pending_watch_sub_status
                                .insert(expected_vid.clone(), status.is_subscribed);
                            if let Some(h) = app.history.iter().find(|v| v.video_id == expected_vid) {
                                if let Some(cid) = &h.channel_id {
                                    if status.is_subscribed {
                                        app.subscribed_channels.insert(cid.clone());
                                    } else {
                                        app.subscribed_channels.remove(cid);
                                    }
                                }
                            }
                        }
                        let set: HashSet<String> = status.saved_playlist_ids.iter().cloned().collect();
                        app.saved_video_playlists.insert(expected_vid.clone(), set);
                    }
                    let chapter_thumbs: Vec<String> = status
                        .chapters
                        .iter()
                        .filter_map(|c| c.thumbnail_url.clone())
                        .collect();
                    let applied_to_watch = if let Some(watch) = &mut app.watch_data {
                        if watch.detail.video_id == expected_vid {
                            Self::apply_watch_status_to_detail(watch, &status);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if !applied_to_watch {
                        app.pending_watch_status.insert(expected_vid, status);
                    }
                    for thumb in chapter_thumbs {
                        app.enqueue_image(thumb, cx);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_watch_subscribe(&mut self, channel_id: String, cx: &mut Context<Self>) {
        let was_sub = self.subscribed_channels.contains(&channel_id);
        let next = !was_sub;
        if next {
            self.subscribed_channels.insert(channel_id.clone());
            self.recently_subscribed_channels
                .retain(|id| id != &channel_id);
            self.recently_subscribed_channels
                .insert(0, channel_id.clone());
        } else {
            self.subscribed_channels.remove(&channel_id);
            self.recently_subscribed_channels
                .retain(|id| id != &channel_id);
            self.subscribed_channel_list
                .retain(|ch| ch.channel_id != channel_id);
        }
        cx.notify();
        if self.account.is_none() || channel_id.is_empty() {
            return;
        }
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    yt.set_channel_subscription_blocking(channel_id, next)
                })
                .await;
            if let Err(e) = res {
                let _ = this.update(cx, |app, cx| {
                    app.show_toast(format!("Subscription sync failed: {e}"), cx);
                });
            }
        })
        .detach();
    }

    pub fn submit_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.posting_comment {
            return;
        }
        if self.account.is_none() {
            self.show_toast("Sign in to comment on videos", cx);
            return;
        }
        let Some(video_id) = self.watch_data.as_ref().map(|w| w.detail.video_id.clone()) else {
            return;
        };
        let text = self.comment_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.posting_comment = true;
        cx.notify();

        let yt = self.yt.clone();
        let author = self
            .account
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "You".to_string());
        let avatar_url = self.account.as_ref().and_then(|a| a.avatar_url.clone());
        let expected_vid = video_id.clone();
        let text_clone = text.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.create_comment_blocking(video_id, text_clone) })
                .await;
            this.update_in(cx, |app, window, cx| {
                app.posting_comment = false;
                match res {
                    Ok(cid) => {
                        app.comment_input
                            .update(cx, |input, cx| input.set_value("", window, cx));
                        if let Some(watch) = &mut app.watch_data {
                            if watch.detail.video_id == expected_vid {
                                watch.comments.insert(
                                    0,
                                    crate::youtube::CommentItem {
                                        id: cid,
                                        author,
                                        avatar_url,
                                        text,
                                        published_time: Some("Just now".to_string()),
                                        like_count: None,
                                        is_pinned: false,
                                        reply_count: 0,
                                        reply_continuation_token: None,
                                        replies: Vec::new(),
                                    },
                                );
                            }
                        }
                        app.show_toast("Comment posted", cx);
                    }
                    Err(e) => {
                        app.show_toast(format!("Failed to post comment: {e}"), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn stop_live_chat(&mut self) {
        self.live_chat_task = None;
        self.live_chat_messages.clear();
        self.live_chat_seen_ids.clear();
        self.live_chat_continuation = None;
        self.live_chat_send_params = None;
        self.live_chat_loading = false;
        self.live_chat_sending = false;
        self.live_chat_error = None;
    }

    fn reconcile_or_append_live_chat_item(
        &mut self,
        item: crate::youtube::LiveChatItem,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(cid) = item.client_id.as_deref() {
            if let Some(pos) = self
                .live_chat_messages
                .iter()
                .position(|m| m.client_id.as_deref() == Some(cid) || m.id == cid)
            {
                if !item.id.is_empty() {
                    self.live_chat_seen_ids.insert(item.id.clone());
                }
                self.live_chat_seen_ids.insert(cid.to_string());
                if let Some(url) = &item.author_avatar_url {
                    self.enqueue_image(url.clone(), cx);
                }
                self.live_chat_messages[pos] = item;
                return false;
            }
            if self.live_chat_seen_ids.contains(cid) {
                if !item.id.is_empty() {
                    self.live_chat_seen_ids.insert(item.id);
                }
                return false;
            }
        }
        if !item.id.is_empty() && self.live_chat_seen_ids.contains(&item.id) {
            return false;
        }
        // Fallback match for servers omitting clientId when reconciling our pending optimistic message.
        if item.client_id.is_none() {
            if let Some(pos) = self
                .live_chat_messages
                .iter()
                .rposition(|m| m.id.starts_with("rustytube-") && m.message == item.message)
            {
                if !item.id.is_empty() {
                    self.live_chat_seen_ids.insert(item.id.clone());
                }
                if let Some(url) = &item.author_avatar_url {
                    self.enqueue_image(url.clone(), cx);
                }
                self.live_chat_messages[pos] = item;
                return false;
            }
        }
        if !item.id.is_empty() {
            self.live_chat_seen_ids.insert(item.id.clone());
        }
        if let Some(cid) = &item.client_id {
            self.live_chat_seen_ids.insert(cid.clone());
        }
        if let Some(url) = &item.author_avatar_url {
            self.enqueue_image(url.clone(), cx);
        }
        self.live_chat_messages.push(item);
        true
    }

    fn apply_live_chat_batch(
        &mut self,
        batch: crate::youtube::LiveChatBatch,
        cx: &mut Context<Self>,
    ) {
        self.live_chat_continuation = batch.continuation_token;
        if batch.send_params.is_some() {
            self.live_chat_send_params = batch.send_params;
        }
        let mut added = false;
        for item in batch.messages {
            if self.reconcile_or_append_live_chat_item(item, cx) {
                added = true;
            }
        }
        const MAX_CHAT_ITEMS: usize = 200;
        if self.live_chat_messages.len() > MAX_CHAT_ITEMS {
            let excess = self.live_chat_messages.len() - MAX_CHAT_ITEMS;
            for old in self.live_chat_messages.drain(..excess) {
                self.live_chat_seen_ids.remove(&old.id);
                if let Some(cid) = old.client_id {
                    self.live_chat_seen_ids.remove(&cid);
                }
            }
        }
        if added {
            self.live_chat_scroll_handle.scroll_to_bottom();
        }
    }

    pub fn start_live_chat(&mut self, video_id: String, cx: &mut Context<Self>) {
        self.stop_live_chat();
        if !self.live_chat_enabled {
            return;
        }
        self.live_chat_open = true;
        self.live_chat_loading = true;
        let yt = self.yt.clone();
        self.live_chat_task = Some(cx.spawn(async move |this, cx| {
            let vid_init = video_id.clone();
            let yt_init = yt.clone();
            let init_res = cx
                .background_spawn(async move { yt_init.fetch_live_chat_initial_blocking(vid_init) })
                .await;

            let mut next_token: Option<String> = None;
            let mut poll_ms: u64 = 2500;
                let keep_going = this
                .update(cx, |app, cx| {
                    app.live_chat_loading = false;
                    if !app.live_chat_enabled
                        || !matches!(&app.route, Route::Watch(v) if v == &video_id)
                    {
                        return false;
                    }
                    match init_res {
                        Ok(Some(batch)) => {
                            poll_ms = batch.poll_timeout_ms.clamp(1200, 10000);
                            next_token = batch.continuation_token.clone();
                            app.apply_live_chat_batch(batch, cx);
                            cx.notify();
                            next_token.is_some()
                        }
                        Ok(None) => {
                            cx.notify();
                            false
                        }
                        Err(e) => {
                            app.live_chat_error = Some(e.to_string());
                            cx.notify();
                            false
                        }
                    }
                })
                .unwrap_or(false);

            if !keep_going {
                return;
            }

            while let Some(tok) = next_token.take() {
                cx.background_executor()
                    .timer(Duration::from_millis(poll_ms))
                    .await;

                let yt_poll = yt.clone();
                let poll_res = cx
                    .background_spawn(async move { yt_poll.fetch_live_chat_poll_blocking(tok) })
                    .await;

                let should_continue = this
                    .update(cx, |app, cx| {
                        if !app.live_chat_enabled
                            || !matches!(&app.route, Route::Watch(v) if v == &video_id)
                        {
                            return false;
                        }
                        if !app.live_chat_open {
                            return true;
                        }
                        match poll_res {
                            Ok(batch) => {
                                poll_ms = batch.poll_timeout_ms.clamp(1200, 10000);
                                next_token = batch.continuation_token.clone();
                                app.apply_live_chat_batch(batch, cx);
                                cx.notify();
                                next_token.is_some()
                            }
                            Err(_) => false,
                        }
                    })
                    .unwrap_or(false);

                if !should_continue {
                    break;
                }
            }
        }));
    }

    pub fn submit_live_chat_message(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.live_chat_sending {
            return;
        }
        if self.account.is_none() {
            self.show_toast("Sign in to chat in live streams", cx);
            return;
        }
        let Some(send_params) = self.live_chat_send_params.clone() else {
            self.show_toast("Live chat messaging is not available for this stream", cx);
            return;
        };
        let text = self.live_chat_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        let client_msg_id = format!(
            "rustytube-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        );
        self.live_chat_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.live_chat_sending = true;

        let author = self
            .account
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "You".to_string());
        let avatar_url = self.account.as_ref().and_then(|a| a.avatar_url.clone());
        self.live_chat_seen_ids.insert(client_msg_id.clone());
        self.live_chat_messages.push(crate::youtube::LiveChatItem {
            id: client_msg_id.clone(),
            client_id: Some(client_msg_id.clone()),
            author,
            author_avatar_url: avatar_url,
            message: text.clone(),
            is_owner: false,
            is_moderator: false,
            kind: crate::youtube::LiveChatKind::Text,
        });
        self.live_chat_scroll_handle.scroll_to_bottom();
        cx.notify();

        let yt = self.yt.clone();
        let sent_cid = client_msg_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    yt.send_live_chat_message_blocking(send_params, text, client_msg_id)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.live_chat_sending = false;
                match res {
                    Ok(Some(server_item)) => {
                        app.reconcile_or_append_live_chat_item(server_item, cx);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        app.live_chat_messages.retain(|m| m.id != sent_cid);
                        app.live_chat_seen_ids.remove(&sent_cid);
                        app.show_toast(format!("Live chat failed: {e}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn adjust_comment_like_count_in_watch(&mut self, comment_id: &str, delta: i64) {
        let Some(watch) = &mut self.watch_data else {
            return;
        };
        for c in &mut watch.comments {
            if c.id == comment_id {
                c.like_count = watch::adjust_compact_like_count(
                    c.like_count.as_deref(),
                    None,
                    delta,
                    true,
                );
            }
            for r in &mut c.replies {
                if r.id == comment_id {
                    r.like_count = watch::adjust_compact_like_count(
                        r.like_count.as_deref(),
                        None,
                        delta,
                        true,
                    );
                }
            }
        }
    }

    pub fn toggle_comment_like(
        &mut self,
        video_id: String,
        comment_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.account.is_none() {
            self.show_toast("Sign in to like comments", cx);
            return;
        }
        let was_liked = self.liked_comments.contains(&comment_id);
        let next = !was_liked;
        let delta = if next { 1 } else { -1 };
        if next {
            self.liked_comments.insert(comment_id.clone());
        } else {
            self.liked_comments.remove(&comment_id);
        }
        self.adjust_comment_like_count_in_watch(&comment_id, delta);
        cx.notify();

        let yt = self.yt.clone();
        let cid_err = comment_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.like_comment_blocking(video_id, comment_id, next) })
                .await;
            if let Err(e) = res {
                let _ = this.update(cx, |app, cx| {
                    if next {
                        app.liked_comments.remove(&cid_err);
                    } else {
                        app.liked_comments.insert(cid_err.clone());
                    }
                    app.adjust_comment_like_count_in_watch(&cid_err, -delta);
                    app.show_toast(format!("Comment like failed: {e}"), cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn submit_comment_reply(
        &mut self,
        video_id: String,
        comment_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.posting_reply {
            return;
        }
        if self.account.is_none() {
            self.show_toast("Sign in to reply to comments", cx);
            return;
        }
        let text = self.reply_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.posting_reply = true;
        cx.notify();

        let yt = self.yt.clone();
        let author = self
            .account
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "You".to_string());
        let avatar_url = self.account.as_ref().and_then(|a| a.avatar_url.clone());
        let expected_vid = video_id.clone();
        let parent_cid = comment_id.clone();
        let text_clone = text.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    yt.reply_to_comment_blocking(video_id, comment_id, text_clone)
                })
                .await;
            this.update_in(cx, |app, window, cx| {
                app.posting_reply = false;
                match res {
                    Ok(reply_id) => {
                        app.reply_input
                            .update(cx, |input, cx| input.set_value("", window, cx));
                        app.replying_to_comment_id = None;
                        app.expanded_comment_replies.insert(parent_cid.clone());
                        if let Some(watch) = &mut app.watch_data {
                            if watch.detail.video_id == expected_vid {
                                if let Some(parent) =
                                    watch.comments.iter_mut().find(|c| c.id == parent_cid)
                                {
                                    parent.reply_count = parent.reply_count.saturating_add(1);
                                    parent.replies.push(crate::youtube::CommentItem {
                                        id: reply_id,
                                        author,
                                        avatar_url,
                                        text,
                                        published_time: Some("Just now".to_string()),
                                        like_count: None,
                                        is_pinned: false,
                                        reply_count: 0,
                                        reply_continuation_token: None,
                                        replies: Vec::new(),
                                    });
                                }
                            }
                        }
                        app.show_toast("Reply posted", cx);
                    }
                    Err(e) => {
                        app.show_toast(format!("Failed to post reply: {e}"), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_comment_replies(
        &mut self,
        video_id: String,
        comment_id: String,
        token: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.expanded_comment_replies.contains(&comment_id) {
            self.expanded_comment_replies.remove(&comment_id);
            cx.notify();
            return;
        }
        self.expanded_comment_replies.insert(comment_id.clone());
        let already_loaded = self
            .watch_data
            .as_ref()
            .and_then(|w| w.comments.iter().find(|c| c.id == comment_id))
            .is_some_and(|c| !c.replies.is_empty());
        if already_loaded || self.loading_comment_replies.contains(&comment_id) {
            cx.notify();
            return;
        }
        self.loading_comment_replies.insert(comment_id.clone());
        cx.notify();

        let yt = self.yt.clone();
        let cid_for_fetch = comment_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    if let Some(tok) = token {
                        yt.fetch_comment_replies_blocking(tok)
                    } else {
                        yt.fetch_comment_replies_for_comment_blocking(video_id, cid_for_fetch)
                    }
                })
                .await;
            this.update(cx, |app, cx| {
                app.loading_comment_replies.remove(&comment_id);
                match res {
                    Ok(replies) if !replies.is_empty() => {
                        app.enqueue_comment_avatars(&replies, cx);
                        if let Some(watch) = &mut app.watch_data {
                            if let Some(parent) =
                                watch.comments.iter_mut().find(|c| c.id == comment_id)
                            {
                                parent.replies = replies;
                                parent.reply_continuation_token = None;
                            }
                        }
                    }
                    Ok(_) => {
                        tracing::warn!(comment_id = %comment_id, "Comment replies response contained 0 items");
                        app.show_toast("No replies returned for this comment", cx);
                    }
                    Err(e) => {
                        tracing::warn!(comment_id = %comment_id, "Failed to fetch comment replies: {e}");
                        app.show_toast("Failed to load replies", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn enqueue_comment_avatars(
        &mut self,
        comments: &[crate::youtube::CommentItem],
        cx: &mut Context<Self>,
    ) {
        for c in comments {
            if let Some(av) = &c.avatar_url {
                self.enqueue_image(av.clone(), cx);
            }
        }
    }

    pub fn toggle_watch_like(&mut self, video_id: String, cx: &mut Context<Self>) {
        let was_liked = self.liked_videos.contains(&video_id);
        let was_disliked = self.disliked_videos.contains(&video_id);
        let next = !was_liked;
        if next {
            self.liked_videos.insert(video_id.clone());
            self.disliked_videos.remove(&video_id);
        } else {
            self.liked_videos.remove(&video_id);
        }
        cx.notify();
        if self.account.is_none() || video_id.is_empty() {
            return;
        }
        let yt = self.yt.clone();
        let vid_err = video_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.set_video_like_blocking(video_id, next) })
                .await;
            if let Err(e) = res {
                let _ = this.update(cx, |app, cx| {
                    if next {
                        app.liked_videos.remove(&vid_err);
                    } else {
                        app.liked_videos.insert(vid_err.clone());
                    }
                    if was_disliked {
                        app.disliked_videos.insert(vid_err);
                    }
                    app.show_toast(format!("Like sync failed: {e}"), cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn toggle_watch_dislike(&mut self, video_id: String, cx: &mut Context<Self>) {
        let was_disliked = self.disliked_videos.contains(&video_id);
        let was_liked = self.liked_videos.contains(&video_id);
        let next = !was_disliked;
        if next {
            self.disliked_videos.insert(video_id.clone());
            self.liked_videos.remove(&video_id);
        } else {
            self.disliked_videos.remove(&video_id);
        }
        cx.notify();
        if self.account.is_none() || video_id.is_empty() {
            return;
        }
        let yt = self.yt.clone();
        let vid_err = video_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.set_video_dislike_blocking(video_id, next) })
                .await;
            if let Err(e) = res {
                let _ = this.update(cx, |app, cx| {
                    if next {
                        app.disliked_videos.remove(&vid_err);
                    } else {
                        app.disliked_videos.insert(vid_err.clone());
                    }
                    if was_liked {
                        app.liked_videos.insert(vid_err);
                    }
                    app.show_toast(format!("Dislike sync failed: {e}"), cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn apply_stream_recovery_result(
        &mut self,
        expected_id: &str,
        stage: &str,
        res: anyhow::Result<(Vec<crate::youtube::StreamOption>, Option<String>)>,
        cx: &mut Context<Self>,
    ) {
        if self.active_watch_video_id() != Some(expected_id) {
            return;
        }
        match res {
            Ok((options, audio_url)) => {
                let target_pref = if self.manual_quality_override
                    && !self.selected_quality.is_empty()
                    && self.selected_quality != "Auto"
                {
                    self.selected_quality.as_str()
                } else {
                    self.default_quality_pref.as_str()
                };
                let cur_pos = self.player.snapshot().position_secs;
                if let Some(opt) = pick_stream_for_pref(&options, target_pref).cloned() {
                    self.selected_quality = opt.label.clone();
                    let audio = if opt.is_muxed { None } else { audio_url.clone() };
                    let resume = if opt.label.starts_with("Live") {
                        None
                    } else if cur_pos > 1.0 {
                        Some(cur_pos)
                    } else {
                        self.saved_resume_position(expected_id)
                    };
                    self.player.load(opt.url, audio, resume);
                } else {
                    tracing::warn!(video_id = %expected_id, stage, "Stream recovery returned no matching formats");
                    self.player
                        .set_error("Playback failed: no playable video formats found".to_string());
                }
                if let Some(watch) = &mut self.watch_data {
                    watch.stream_options = options;
                    if audio_url.is_some() {
                        watch.audio_url = audio_url;
                    }
                }
                cx.notify();
            }
            Err(err) => {
                tracing::warn!(video_id = %expected_id, stage, error = %err, "Stream recovery failed");
                self.player
                    .set_error("Playback failed: stream unavailable or timed out".to_string());
                cx.notify();
            }
        }
    }

    /// Advances automatic playback recovery (InnerTube fallback -> yt-dlp fallback) after a stream error.
    fn trigger_watch_stream_recovery(
        &mut self,
        vid: String,
        snap: &crate::player::PlayerSnapshot,
        cx: &mut Context<Self>,
    ) {
        if self.stream_fallback_attempted
            && self.ytdlp_fallback_attempted
            && snap.position_secs > 1.0
            && self
                .mid_playback_recovery_at
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(15))
        {
            self.mid_playback_recovery_at = Some(std::time::Instant::now());
            self.stream_fallback_attempted = false;
            self.ytdlp_fallback_attempted = false;
        }
        if !self.stream_fallback_attempted {
            self.stream_fallback_attempted = true;
            match self.yt.stream_resolver_mode() {
                StreamResolverMode::InnertubeOnly => {
                    self.yt.report_innertube_playback_failure(&vid);
                    self.ytdlp_fallback_attempted = true;
                    self.retry_with_fallback_streams(vid, cx);
                }
                StreamResolverMode::YtdlpOnly => {
                    self.ytdlp_fallback_attempted = true;
                    self.retry_with_ytdlp_streams(vid, cx);
                }
                StreamResolverMode::Hybrid => {
                    self.yt.report_innertube_playback_failure(&vid);
                    if self.yt.is_ytdlp_primary() {
                        self.ytdlp_fallback_attempted = true;
                        self.retry_with_ytdlp_streams(vid, cx);
                    } else {
                        self.retry_with_fallback_streams(vid, cx);
                    }
                }
            }
        } else if !self.ytdlp_fallback_attempted {
            self.ytdlp_fallback_attempted = true;
            if self.yt.stream_resolver_mode() != StreamResolverMode::InnertubeOnly {
                self.retry_with_ytdlp_streams(vid, cx);
            }
        }
    }

    fn retry_with_fallback_streams(&mut self, video_id: String, cx: &mut Context<Self>) {
        self.player.clear_error_for_retry();
        self.yt.invalidate_stream_cache(&video_id);
        let yt = self.yt.clone();
        let expected_id = video_id.clone();
        tracing::info!(video_id = %video_id, "Retrying playback with fallback InnerTube client");
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let allow_ytdlp = yt.stream_resolver_mode() == StreamResolverMode::Hybrid;
                    let r = yt.fetch_fallback_streams_blocking(video_id.clone());
                    if allow_ytdlp {
                        r.or_else(|_| yt.fetch_ytdlp_streams_blocking(video_id))
                    } else {
                        r
                    }
                })
                .await;
            this.update(cx, |app, cx| {
                app.apply_stream_recovery_result(&expected_id, "innertube_fallback", res, cx);
            })
            .ok();
        })
        .detach();
    }

    fn retry_with_ytdlp_streams(&mut self, video_id: String, cx: &mut Context<Self>) {
        self.player.clear_error_for_retry();
        self.yt.invalidate_stream_cache(&video_id);
        let yt = self.yt.clone();
        let expected_id = video_id.clone();
        tracing::info!(video_id = %video_id, "Retrying playback with yt-dlp fallback");
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_ytdlp_streams_blocking(video_id) })
                .await;
            this.update(cx, |app, cx| {
                app.apply_stream_recovery_result(&expected_id, "ytdlp_fallback", res, cx);
            })
            .ok();
        })
        .detach();
    }

    fn step_down_auto_quality(&mut self, cx: &mut Context<Self>) {
        let Some(watch) = &self.watch_data else {
            return;
        };
        let Some(cur) = watch
            .stream_options
            .iter()
            .find(|o| o.label == self.selected_quality)
        else {
            return;
        };
        let cur_height = cur.height;
        let Some(next) = watch
            .stream_options
            .iter()
            .find(|o| o.height < cur_height)
            .cloned()
        else {
            return;
        };
        self.last_quality_step_down = Some(std::time::Instant::now());
        self.selected_quality = next.label.clone();
        let audio = if next.is_muxed {
            None
        } else {
            watch.audio_url.clone()
        };
        let pos = self.player.snapshot().position_secs;
        self.player.load(next.url, audio, Some(pos));
        self.show_toast(
            format!("Auto quality adjusted to {}", next.label),
            cx,
        );
    }

    pub fn select_quality(&mut self, option: &crate::youtube::StreamOption, cx: &mut Context<Self>) {
        let Some(watch) = &self.watch_data else {
            return;
        };
        self.manual_quality_override = true;
        self.stream_fallback_attempted = false;
        self.ytdlp_fallback_attempted = false;
        self.last_quality_step_down = None;
        self.selected_quality = option.label.clone();
        self.show_quality_menu = false;
        let audio = if option.is_muxed {
            None
        } else {
            watch.audio_url.clone()
        };
        let pos = self.player.snapshot().position_secs;
        self.player.load(option.url.clone(), audio, Some(pos));
        cx.notify();
    }

    pub fn perform_quick_search(&mut self, query: String, cx: &mut Context<Self>) {
        self.quick_search_seq = self.quick_search_seq.wrapping_add(1);
        let seq = self.quick_search_seq;
        self.quick_search_loading = true;
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.search_blocking(query) })
                .await;

            this.update(cx, |app, cx| {
                if app.quick_search_seq != seq {
                    return;
                }
                app.quick_search_loading = false;
                if let Ok(videos) = res {
                    app.enqueue_video_images(&videos, cx);
                    app.quick_search_results = videos;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn finish_pointer_interactions(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.dragging_sidebar_item.take().is_some() {
            save_sidebar_order(&self.sidebar_order);
            cx.notify();
        }
        if self.is_seeking {
            self.is_seeking = false;
            if let Some(frac) = self.seek_preview_frac.take() {
                if self.seek_dur_secs > 0.0 {
                    self.player.seek(self.seek_dur_secs * (frac as f64));
                }
            }
            cx.notify();
        }
        if self.miniplayer_drag_offset.take().is_some() && self.miniplayer_dragged {
            if let Some(pos) = self.miniplayer_pos {
                let vp = window.viewport_size();
                let vp_w: f32 = vp.width.into();
                let vp_h: f32 = vp.height.into();
                let card_w = self.miniplayer_width.clamp(260.0, (vp_w - 32.0).max(260.0));
                let card_h = (card_w * (9.0 / 16.0)).round() + 52.0;

                let cur_x: f32 = pos.x.into();
                let cur_y: f32 = pos.y.into();
                let left_x = 16.0_f32;
                let right_x = (vp_w - card_w - 16.0).max(16.0);
                let top_y = 68.0_f32;
                let bottom_y = (vp_h - card_h - 16.0).max(68.0);

                // Snap smoothly horizontally to nearest edge so it never stays in the center
                let center_x = cur_x + card_w * 0.5;
                let snap_x = if center_x < vp_w * 0.5 {
                    left_x
                } else {
                    right_x
                };
                let snap_y = cur_y.clamp(top_y, bottom_y);
                self.miniplayer_snap_anim = Some((
                    cur_x,
                    cur_y,
                    snap_x,
                    snap_y,
                    std::time::Instant::now(),
                ));
                cx.notify();
            }
        }
        self.miniplayer_drag_start = None;
        self.miniplayer_dragged = false;
        if self.resizing_miniplayer {
            self.resizing_miniplayer = false;
            save_f32_setting("miniplayer_width", self.miniplayer_width);
        }
        if self.resizing_up_next {
            self.resizing_up_next = false;
            save_f32_setting("up_next_width", self.up_next_width);
        }
        if self.resizing_downloads_split {
            self.resizing_downloads_split = false;
            save_f32_setting("downloads_split_size", self.downloads_split_size);
        }
    }

    pub fn toggle_player_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = !(self.player_fullscreen || window.is_fullscreen());
        self.player_fullscreen = next;
        if window.is_fullscreen() != next {
            window.toggle_fullscreen();
        }
        cx.notify();
    }

    pub fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();

        // Global Ctrl+K quick search from anywhere
        if event.keystroke.modifiers.control && key.eq_ignore_ascii_case("k") {
            self.show_quick_search = !self.show_quick_search;
            if self.show_quick_search {
                self.quick_search_input.update(cx, |input, cx| {
                    input.focus(window, cx);
                });
            } else {
                self.focus_handle.focus(window, cx);
            }
            cx.notify();
            return;
        }

        // Global Ctrl+R to refresh homepage
        if event.keystroke.modifiers.control && key.eq_ignore_ascii_case("r") {
            self.refresh_home_feed(cx);
            return;
        }

        if self.show_quick_search {
            if key == "escape" {
                self.show_quick_search = false;
                self.focus_handle.focus(window, cx);
                cx.notify();
            }
            return;
        }

        if self.show_save_playlist_modal {
            if key == "escape" {
                self.show_save_playlist_modal = false;
                self.focus_handle.focus(window, cx);
                cx.notify();
            }
            return;
        }

        if self.confirm_delete_download.is_some() {
            if key == "escape" {
                self.confirm_delete_download = None;
                self.focus_handle.focus(window, cx);
                cx.notify();
            }
            return;
        }

        if self.download_modal.is_some() {
            if key == "escape" {
                self.download_modal = None;
                self.focus_handle.focus(window, cx);
                cx.notify();
            }
            return;
        }

        if self.show_logs_sidebar && key == "escape" {
            self.toggle_logs_sidebar(Some(false), window, cx);
            return;
        }

        if self.video_context_menu.is_some() {
            if key == "escape" {
                self.video_context_menu = None;
                self.focus_handle.focus(window, cx);
                cx.notify();
            }
            return;
        }

        if self.search_input.read(cx).focus_handle(cx).is_focused(window)
            || self.new_playlist_input.read(cx).focus_handle(cx).is_focused(window)
            || self.comment_input.read(cx).focus_handle(cx).is_focused(window)
            || self.reply_input.read(cx).focus_handle(cx).is_focused(window)
            || self.live_chat_input.read(cx).focus_handle(cx).is_focused(window)
        {
            return;
        }

        if event.keystroke.modifiers.alt && key == "left" && self.can_go_back() {
            self.swipe_cue.update(cx, |cue, cx| {
                cue.trigger_launch(NavigationDirection::Back, cx);
            });
            self.go_back(window, cx);
            return;
        }
        if event.keystroke.modifiers.alt && key == "right" && self.can_go_forward() {
            self.swipe_cue.update(cx, |cue, cx| {
                cue.trigger_launch(NavigationDirection::Forward, cx);
            });
            self.go_forward(window, cx);
            return;
        }

        if key.eq_ignore_ascii_case("i")
            && self.miniplayer_active
            && !matches!(self.route, Route::Watch(_))
        {
            self.expand_miniplayer(cx);
            return;
        }

        if !matches!(self.route, Route::Watch(_)) {
            return;
        }

        let snap = self.player.snapshot();
        match key {
            "space" | "k" => {
                self.player.toggle_play();
                cx.notify();
            }
            "j" => {
                self.player.seek((snap.position_secs - 10.0).max(0.0));
                cx.notify();
            }
            "l" => {
                self.player.seek(snap.position_secs + 10.0);
                cx.notify();
            }
            "left" => {
                self.player.seek((snap.position_secs - 5.0).max(0.0));
                cx.notify();
            }
            "right" => {
                self.player.seek(snap.position_secs + 5.0);
                cx.notify();
            }
            "up" => {
                self.set_and_save_volume((snap.volume + 5.0).min(100.0));
                cx.notify();
            }
            "down" => {
                self.set_and_save_volume((snap.volume - 5.0).max(0.0));
                cx.notify();
            }
            "m" => {
                self.set_and_save_mute(!snap.muted);
                cx.notify();
            }
            "f" => {
                self.toggle_player_fullscreen(window, cx);
            }
            "t" => {
                self.theater_mode = !self.theater_mode;
                cx.notify();
            }
            "c" => {
                self.captions_enabled = !self.captions_enabled;
                save_bool_setting("captions_enabled", self.captions_enabled);
                cx.notify();
            }
            "i" => {
                if self.player_fullscreen || window.is_fullscreen() {
                    self.toggle_player_fullscreen(window, cx);
                }
                self.open_true_miniplayer(window, cx);
            }
            "escape" if self.player_fullscreen || window.is_fullscreen() => {
                self.toggle_player_fullscreen(window, cx);
            }
            ">" => {
                self.player.set_speed((snap.speed + 0.25).min(2.0));
                cx.notify();
            }
            "<" => {
                self.player.set_speed((snap.speed - 0.25).max(0.25));
                cx.notify();
            }
            k if k.len() == 1 && k.chars().next().is_some_and(|c| c.is_ascii_digit()) => {
                if let Some(d) = k.chars().next().and_then(|c| c.to_digit(10)) {
                    if snap.duration_secs > 0.0 {
                        let target = snap.duration_secs * (d as f64 / 10.0);
                        self.player.seek(target);
                        cx.notify();
                    }
                }
            }
            _ => {}
        }
    }

    fn enqueue_video_images(&mut self, videos: &[VideoSummary], cx: &mut Context<Self>) {
        for v in videos {
            if let Some(url) = &v.thumbnail_url {
                self.enqueue_image(url.clone(), cx);
            }
            if let Some(url) = &v.avatar_url {
                self.enqueue_image(url.clone(), cx);
            } else if let Some(cid) = &v.channel_id {
                self.enqueue_channel_avatar(cid.clone(), cx);
            }
        }
    }

    fn enqueue_channel_avatar(&mut self, channel_id: String, cx: &mut Context<Self>) {
        if self.channel_avatars.contains_key(&channel_id)
            || self.loading_channel_avatars.contains(&channel_id)
        {
            return;
        }
        if let Some(path) = channel_thumb_cache_path(&channel_id) {
            if let Some((img, _)) = crate::youtube::decode_cached_image_file(&path) {
                self.channel_avatars.insert(channel_id, img);
                return;
            }
        }
        self.loading_channel_avatars.insert(channel_id.clone());
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let cid_bg = channel_id.clone();
            let cache_path = channel_thumb_cache_path(&cid_bg);
            let res = cx
                .background_spawn(async move {
                    yt.fetch_channel_avatar_with_cache_blocking(cid_bg, cache_path)
                })
                .await;

            this.update(cx, |app, cx| {
                app.loading_channel_avatars.remove(&channel_id);
                if let Ok(Some(img)) = res {
                    app.channel_avatars.insert(channel_id, img);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn thumbnail_hover_color(&self, url: Option<&str>) -> Option<Hsla> {
        if !self.dynamic_hover_color {
            return None;
        }
        url.and_then(|u| self.thumbnail_colors.get(u)).copied()
    }

    pub fn video_hover_color(&self, video: &VideoSummary) -> Option<Hsla> {
        self.thumbnail_hover_color(video.thumbnail_url.as_deref())
    }

    fn enqueue_playlist_image(&mut self, url: String, cx: &mut Context<Self>) {
        if self.thumbnails.contains_key(&url) || self.loading_thumbs.contains(&url) {
            return;
        }
        let Some(cache_path) = playlist_thumb_cache_path(&url) else {
            self.enqueue_image(url, cx);
            return;
        };
        self.loading_thumbs.insert(url.clone());
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let url_bg = url.clone();
            let res = cx
                .background_spawn(async move {
                    yt.fetch_or_load_cached_image_with_color_blocking(url_bg, cache_path)
                })
                .await;

            this.update(cx, |app, cx| {
                app.loading_thumbs.remove(&url);
                if let Ok((img, color)) = res {
                    if let Some(c) = color {
                        app.thumbnail_colors.insert(url.clone(), c);
                    }
                    app.thumbnails.insert(url, img);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn schedule_hover_prefetch(&mut self, video_id: String, cx: &mut Context<Self>) {
        if video_id.is_empty() {
            return;
        }
        let yt = self.yt.clone();
        let player = self.player.clone();
        let pref = self.default_quality_pref.clone();
        self.hover_prefetch_task = Some(cx.spawn(async move |_, _cx| {
            _cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let yt_spawn = yt.clone();
            yt_spawn.spawn_prefetch(move || {
                prefetch_and_prewarm_video(yt, player, pref, video_id);
            });
        }));
    }

    fn make_hover_prefetch_handler(
        &self,
        video_id: &str,
        cx: &mut Context<Self>,
    ) -> Option<crate::app::cards::HoverPrefetchHandler> {
        let vid = video_id.to_string();
        Some(Box::new(cx.listener(move |this, hovered: &bool, _, cx| {
            if *hovered {
                this.schedule_hover_prefetch(vid.clone(), cx);
            }
        })))
    }

    pub fn refresh_cache_size(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let bytes = cx
                .background_spawn(async move {
                    trim_disk_cache_if_needed(200 * 1024 * 1024, 160 * 1024 * 1024);
                    compute_app_cache_size_bytes()
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.cache_size_bytes = bytes;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn clear_app_cache(&mut self, cx: &mut Context<Self>) {
        self.yt.clear_stream_cache();
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                clear_app_cache_files();
            })
            .await;
            let bytes = cx
                .background_spawn(async move { compute_app_cache_size_bytes() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.cache_size_bytes = bytes;
                app.show_toast("Cache cleared", cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn prewarm_cached_video_images(&mut self, videos: &[VideoSummary]) {
        for v in videos.iter().take(18) {
            for url in v.thumbnail_url.iter().chain(v.avatar_url.iter()) {
                if !self.thumbnails.contains_key(url) {
                    if let Some(path) = image_disk_cache_path(url) {
                        if let Some((img, color)) = crate::youtube::decode_cached_image_file(&path) {
                            if let Some(c) = color {
                                self.thumbnail_colors.insert(url.clone(), c);
                            }
                            self.thumbnails.insert(url.clone(), img);
                        }
                    }
                }
            }
            if v.avatar_url.is_none() {
                if let Some(cid) = &v.channel_id {
                    if !cid.is_empty() && !self.channel_avatars.contains_key(cid) {
                        if let Some(path) = channel_thumb_cache_path(cid) {
                            if let Some((img, _)) = crate::youtube::decode_cached_image_file(&path)
                            {
                                self.channel_avatars.insert(cid.clone(), img);
                            }
                        }
                    }
                }
            }
        }
    }

    fn enqueue_image(&mut self, url: String, cx: &mut Context<Self>) {
        if self.thumbnails.contains_key(&url) || self.loading_thumbs.contains(&url) {
            return;
        }
        if let Some(cache_path) = image_disk_cache_path(&url) {
            if let Some((img, color)) = crate::youtube::decode_cached_image_file(&cache_path) {
                if let Some(c) = color {
                    self.thumbnail_colors.insert(url.clone(), c);
                }
                self.thumbnails.insert(url, img);
                return;
            }
        }
        self.loading_thumbs.insert(url.clone());
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let url_bg = url.clone();
            let res = cx
                .background_spawn(async move {
                    if let Some(cache_path) = image_disk_cache_path(&url_bg) {
                        yt.fetch_or_load_cached_image_with_color_blocking(url_bg, cache_path)
                    } else {
                        yt.fetch_image_with_color_blocking(url_bg)
                    }
                })
                .await;

            this.update(cx, |app, cx| {
                app.loading_thumbs.remove(&url);
                if let Ok((img, color)) = res {
                    if let Some(c) = color {
                        app.thumbnail_colors.insert(url.clone(), c);
                    }
                    app.thumbnails.insert(url, img);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn render_header(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let sidebar_pop = pop_icon_scale("header-sidebar-pop", self.sidebar_collapsed, window, cx);
        let mic_pop = pop_icon_scale("header-mic-pop", self.is_listening, window, cx);
        let bell_pop = pop_icon_scale("header-bell-pop", self.show_notifications_menu, window, cx);

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(56.))
            .px_4()
            .gap_4()
            .bg(cx.theme().background)
            // Left: Hamburger + YouTube Logo
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id("toggle-sidebar")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(32.))
                            .h(px(32.))
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().secondary.opacity(0.7)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sidebar_collapsed = !this.sidebar_collapsed;
                                save_sidebar_collapsed(this.sidebar_collapsed);
                                cx.notify();
                            }))
                            .child(
                                Icon::new(if self.sidebar_collapsed {
                                    LucideIcon::PanelLeftOpen
                                } else {
                                    LucideIcon::PanelLeftClose
                                })
                                .size(px(16.0 * sidebar_pop))
                                .text_color(cx.theme().foreground),
                            ),
                    )
                    .child(
                        div()
                            .id("youtube-logo-home")
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, _, _window, cx| {
                                    if matches!(
                                        this.logo_refresh_trigger,
                                        LogoRefreshTrigger::RightClick | LogoRefreshTrigger::Both
                                    ) {
                                        this.refresh_home_feed(cx);
                                        this.show_toast("Refreshing home feed…", cx);
                                        cx.stop_propagation();
                                    }
                                }),
                            )
                            .on_click(cx.listener(|this, _, _window, cx| {
                                let now = std::time::Instant::now();
                                let allow_double = matches!(
                                    this.logo_refresh_trigger,
                                    LogoRefreshTrigger::DoubleClick | LogoRefreshTrigger::Both
                                );
                                let is_double = allow_double
                                    && this
                                        .last_logo_click
                                        .is_some_and(|prev| now.duration_since(prev).as_millis() < 420);
                                this.last_logo_click = Some(now);
                                if is_double {
                                    this.last_logo_click = None;
                                    this.refresh_home_feed(cx);
                                    this.show_toast("Refreshing home feed…", cx);
                                } else {
                                    this.navigate_home(cx);
                                }
                            }))
                            .child(render_youtube_logo(cx)),
                    ),
            )
            // Center: YouTube-style pill Search bar + Mic button
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_row()
                            .items_center()
                            .w(px(520.))
                            .max_w(px(620.))
                            .h(px(40.))
                            .rounded_full()
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().secondary.opacity(0.35))
                            .overflow_hidden()
                            .child(
                                gpui_kit::canvas(
                                    |bounds, _, _| bounds,
                                    {
                                        let ptr = &self.search_bar_bounds as *const std::cell::Cell<(f32, f32, f32)> as usize;
                                        move |bounds, _, _, _| {
                                            // SAFETY: `YouTubeApp` lives for the duration of paint; Cell updates on UI thread.
                                            let cell = unsafe { &*(ptr as *const std::cell::Cell<(f32, f32, f32)>) };
                                            let x: f32 = bounds.origin.x.into();
                                            let w: f32 = bounds.size.width.into();
                                            let b: f32 = (bounds.origin.y + bounds.size.height).into();
                                            cell.set((x, w, b));
                                        }
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .pl_3()
                                    .rounded_l_full()
                                    .overflow_hidden()
                                    .child(Input::new(&self.search_input).appearance(false)),
                            )
                            .child(
                                div()
                                    .id("search-submit")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(56.))
                                    .h_full()
                                    .rounded_r_full()
                                    .border_l_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().secondary.opacity(0.65))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(cx.theme().secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let q = this.search_input.read(cx).value().trim().to_string();
                                        if !q.is_empty() {
                                            this.perform_search(q, cx);
                                        }
                                    }))
                                    .child(
                                        Icon::new(LucideIcon::Search)
                                            .size(px(18.))
                                            .text_color(cx.theme().foreground),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("header-mic")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(40.))
                            .h(px(40.))
                            .rounded_full()
                            .when(self.is_listening, |s| s.bg(gpui_kit::rgb(0xff0033)))
                            .when(!self.is_listening, |s| {
                                s.bg(cx.theme().secondary.opacity(0.7))
                                    .hover(|h| h.bg(cx.theme().secondary))
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_voice_search(window, cx);
                            }))
                            .child(
                                Icon::new(LucideIcon::Mic)
                                    .size(px(18.0 * mic_pop))
                                    .text_color(if self.is_listening {
                                        gpui_kit::Hsla::from(gpui_kit::rgb(0xffffff))
                                    } else {
                                        cx.theme().foreground
                                    }),
                            ),
                    ),
            )
            // Right: optional + Create, Bell, and Profile vector/avatar
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .when(self.show_create_button, |this| {
                        this.child(
                            div()
                                .id("header-create")
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .px_3()
                                .h(px(36.))
                                .rounded_full()
                                .bg(cx.theme().secondary.opacity(0.7))
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().secondary))
                                .child(
                                    Icon::new(LucideIcon::Plus)
                                        .size(px(17.))
                                        .text_color(cx.theme().foreground),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(cx.theme().foreground)
                                        .child("Create"),
                                ),
                        )
                    })
                    .when(self.show_notifications_button && !self.is_zen_notifications_hidden(), |this| {
                        this.child(
                            div()
                                .id("header-notifications")
                                .relative()
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(px(36.))
                                .h(px(36.))
                                .rounded_full()
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().secondary.opacity(0.7)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_notifications_menu = !this.show_notifications_menu;
                                    if this.show_notifications_menu && this.notifications.is_empty() {
                                        this.load_notifications(cx);
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    Icon::new(LucideIcon::Bell)
                                        .size(px(19.0 * bell_pop))
                                        .text_color(cx.theme().foreground),
                                )
                                .when(self.unseen_notifications_count > 0, |bell| {
                                    let badge_text = if self.unseen_notifications_count > 9 {
                                        "9+".to_string()
                                    } else {
                                        self.unseen_notifications_count.to_string()
                                    };
                                    bell.child(
                                        div()
                                            .absolute()
                                            .top(px(2.))
                                            .right(px(0.))
                                            .px_1()
                                            .min_w(px(16.))
                                            .h(px(15.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded_full()
                                            .bg(rgb(0xff0033))
                                            .text_color(rgb(0xffffff))
                                            .text_xs()
                                            .font_bold()
                                            .child(badge_text),
                                    )
                                }),
                        )
                    })
                    .child({
                        let avatar_img = self
                            .account
                            .as_ref()
                            .and_then(|a| a.avatar_url.as_ref())
                            .and_then(|u| self.thumbnails.get(u))
                            .cloned();
                        let is_signed_in = self.account.is_some();

                        div()
                            .id("header-profile")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(34.))
                            .h(px(34.))
                            .rounded_full()
                            .overflow_hidden()
                            .bg(cx.theme().secondary)
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().secondary.opacity(0.75)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if is_signed_in {
                                    this.stop_player_if_away();
                                    this.set_route(Route::Settings);
                                    cx.notify();
                                } else {
                                    this.start_webview_login(cx);
                                }
                            }))
                            .when_some(avatar_img, |this, frame| {
                                this.child(
                                    img(frame)
                                        .w_full()
                                        .h_full()
                                        .rounded_full()
                                        .object_fit(ObjectFit::Cover),
                                )
                            })
                            .when(
                                self.account
                                    .as_ref()
                                    .and_then(|a| a.avatar_url.as_ref())
                                    .and_then(|u| self.thumbnails.get(u))
                                    .is_none(),
                                |this| {
                                    this.child(
                                        Icon::new(LucideIcon::User)
                                            .size(px(18.))
                                            .text_color(cx.theme().foreground),
                                    )
                                },
                            )
                    }),
            )
            .into_any_element()
    }

    fn render_sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let is_home = matches!(self.route, Route::Feed(NavSection::Home));
        let is_subscriptions = matches!(self.route, Route::Feed(NavSection::Subscriptions));
        let is_playlists = matches!(
            self.route,
            Route::Feed(NavSection::Playlists) | Route::Playlist(_)
        );
        let is_downloads = matches!(self.route, Route::Feed(NavSection::Downloads));
        let is_history = matches!(self.route, Route::Feed(NavSection::History));
        let is_settings = matches!(self.route, Route::Settings);
        let hide_home = self.zen_mode_enabled && self.zen_hide_sidebar_home;
        let hide_subs = self.zen_mode_enabled && self.zen_hide_sidebar_subscriptions;
        let hide_playlists = self.zen_mode_enabled && self.zen_hide_sidebar_playlists;
        let hide_downloads = self.zen_mode_enabled && self.zen_hide_sidebar_downloads;
        let hide_history = self.zen_mode_enabled && self.zen_hide_sidebar_history;

        let target_w = if self.sidebar_collapsed {
            52.0_f32
        } else {
            216.0_f32
        };
        let anim_w = gpui_kit::base::spring(
            "youtube-sidebar-width",
            target_w,
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );
        let show_mini = anim_w < 116.0;
        let dl_badge = match self.active_downloads_count() {
            0 => None,
            n => Some(n),
        };

        if show_mini {
            let attach_t = gpui_kit::base::spring(
                "youtube-sidebar-attached-t",
                if self.collapsed_sidebar_style == "attached" {
                    1.0_f32
                } else {
                    0.0_f32
                },
                cx.theme().motion_tokens().spring_control,
                window,
                cx,
            )
            .clamp(0.0, 1.0);
            let mut col = div()
                .flex()
                .flex_col()
                .items_start()
                .w(px(anim_w))
                .h_full()
                .overflow_hidden()
                .py_2()
                .gap_1()
                .bg(cx.theme().sidebar);
            for &sec in &self.sidebar_order {
                match sec {
                    NavSection::Home if !hide_home => {
                        col = col.child(self.render_mini_nav_item(
                            "mini-home",
                            "Home",
                            LucideIcon::House,
                            is_home,
                            attach_t,
                            None,
                            cx.listener(|this, _, _, cx| {
                                this.navigate_home(cx);
                            }),
                            window,
                            cx,
                        ));
                    }
                    NavSection::Subscriptions if !hide_subs => {
                        col = col.child(self.render_mini_nav_item(
                            "mini-subscriptions",
                            "Subscriptions",
                            LucideIcon::Tv,
                            is_subscriptions,
                            attach_t,
                            None,
                            cx.listener(|this, _, _, cx| {
                                this.stop_player_if_away();
                                this.set_route(Route::Feed(NavSection::Subscriptions));
                                if this.account.is_some() {
                                    this.refresh_subscriptions(cx);
                                }
                                cx.notify();
                            }),
                            window,
                            cx,
                        ));
                    }
                    NavSection::Playlists if !hide_playlists => {
                        col = col.child(self.render_mini_nav_item(
                            "mini-playlists",
                            "Playlists",
                            LucideIcon::Bookmark,
                            is_playlists,
                            attach_t,
                            None,
                            cx.listener(|this, _, _, cx| {
                                this.stop_player_if_away();
                                this.set_route(Route::Feed(NavSection::Playlists));
                                if this.account.is_some() {
                                    this.refresh_user_playlists(cx);
                                }
                                cx.notify();
                            }),
                            window,
                            cx,
                        ));
                    }
                    NavSection::Downloads if !hide_downloads => {
                        col = col.child(self.render_mini_nav_item(
                            "mini-downloads",
                            "Downloads",
                            LucideIcon::Download,
                            is_downloads,
                            attach_t,
                            dl_badge,
                            cx.listener(|this, _, _, cx| {
                                this.navigate_downloads(cx);
                            }),
                            window,
                            cx,
                        ));
                    }
                    NavSection::History if !hide_history => {
                        col = col.child(self.render_mini_nav_item(
                            "mini-history",
                            "History",
                            LucideIcon::Clock,
                            is_history,
                            attach_t,
                            None,
                            cx.listener(|this, _, _, cx| {
                                this.stop_player_if_away();
                                this.set_route(Route::Feed(NavSection::History));
                                cx.notify();
                            }),
                            window,
                            cx,
                        ));
                    }
                    _ => {}
                }
            }
            return col
                .child(self.render_mini_nav_item(
                    "mini-settings",
                    "Settings",
                    LucideIcon::Settings,
                    is_settings,
                    attach_t,
                    None,
                    cx.listener(|this, _, _, cx| {
                        this.stop_player_if_away();
                        this.set_route(Route::Settings);
                        cx.notify();
                    }),
                    window,
                    cx,
                ))
                .into_any_element();
        }

        let mut col = div()
            .flex()
            .flex_col()
            .w(px(anim_w))
            .h_full()
            .overflow_hidden()
            .px_2()
            .py_2()
            .gap_1()
            .bg(cx.theme().sidebar);
        for &sec in &self.sidebar_order {
            match sec {
                NavSection::Home if !hide_home => {
                    col = col.child(self.render_nav_item(
                        "nav-home",
                        "Home",
                        LucideIcon::House,
                        is_home,
                        None,
                        cx.listener(|this, _, _, cx| {
                            this.navigate_home(cx);
                        }),
                        window,
                        cx,
                    ));
                }
                NavSection::Subscriptions if !hide_subs => {
                    col = col.child(self.render_nav_item(
                        "nav-subscriptions",
                        "Subscriptions",
                        LucideIcon::Tv,
                        is_subscriptions,
                        None,
                        cx.listener(|this, _, _, cx| {
                            this.stop_player_if_away();
                            this.set_route(Route::Feed(NavSection::Subscriptions));
                            if this.account.is_some() {
                                this.refresh_subscriptions(cx);
                            }
                            cx.notify();
                        }),
                        window,
                        cx,
                    ));
                }
                NavSection::Playlists if !hide_playlists => {
                    col = col.child(self.render_nav_item(
                        "nav-playlists",
                        "Playlists",
                        LucideIcon::Bookmark,
                        is_playlists,
                        None,
                        cx.listener(|this, _, _, cx| {
                            this.stop_player_if_away();
                            this.set_route(Route::Feed(NavSection::Playlists));
                            if this.account.is_some() {
                                this.refresh_user_playlists(cx);
                            }
                            cx.notify();
                        }),
                        window,
                        cx,
                    ));
                }
                NavSection::Downloads if !hide_downloads => {
                    col = col.child(self.render_nav_item(
                        "nav-downloads",
                        "Downloads",
                        LucideIcon::Download,
                        is_downloads,
                        dl_badge,
                        cx.listener(|this, _, _, cx| {
                            this.navigate_downloads(cx);
                        }),
                        window,
                        cx,
                    ));
                }
                NavSection::History if !hide_history => {
                    col = col.child(self.render_nav_item(
                        "nav-history",
                        "History",
                        LucideIcon::Clock,
                        is_history,
                        None,
                        cx.listener(|this, _, _, cx| {
                            this.stop_player_if_away();
                            this.set_route(Route::Feed(NavSection::History));
                            cx.notify();
                        }),
                        window,
                        cx,
                    ));
                }
                _ => {}
            }
        }
        col.child(self.render_nav_item(
                "nav-settings",
                "Settings",
                LucideIcon::Settings,
                is_settings,
                None,
                cx.listener(|this, _, _, cx| {
                    this.stop_player_if_away();
                    this.set_route(Route::Settings);
                    cx.notify();
                }),
                window,
                cx,
            ))
            .into_any_element()
    }

fn sidebar_icon_path(id: &str, active: bool) -> Option<&'static str> {
    let pair = match id {
        "nav-home" | "mini-home" => ("home-outline.svg", "home-filled.svg"),
        "nav-subscriptions" | "mini-subscriptions" => {
            ("subscriptions-outline.svg", "subscriptions-filled.svg")
        }
        "nav-playlists" | "mini-playlists" => ("playlists-outline.svg", "playlists-filled.svg"),
        "nav-downloads" | "mini-downloads" => ("downloads-outline.svg", "downloads-filled.svg"),
        "nav-history" | "mini-history" => ("history-outline.svg", "history-filled.svg"),
        "nav-settings" | "mini-settings" => ("settings-outline.svg", "settings-filled.svg"),
        _ => return None,
    };
    Some(if active { pair.1 } else { pair.0 })
}

    #[allow(clippy::too_many_arguments)]
    fn render_nav_item<F>(
        &self,
        id: &'static str,
        label: &'static str,
        icon: LucideIcon,
        active: bool,
        badge: Option<usize>,
        on_click: F,
        window: &mut Window,
        cx: &mut gpui_kit::App,
    ) -> AnyElement
    where
        F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    {
        let pop = pop_icon_scale(
            SharedString::from(format!("{id}-pop")),
            active,
            window,
            cx,
        );
        div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px_3()
            .h(px(36.))
            .rounded(cx.theme().radius)
            .cursor_pointer()
            .when(active, |s| s.bg(cx.theme().primary.opacity(0.16)))
            .when(!active, |s| s.hover(|h| h.bg(cx.theme().secondary.opacity(0.55))))
            .on_click(on_click)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .child({
                        let icon_color = if active {
                            cx.theme().primary
                        } else {
                            cx.theme().muted_foreground
                        };
                        if let Some(svg_path) = Self::sidebar_icon_path(id, active) {
                            gpui_kit::svg()
                                .path(svg_path)
                                .size(px(16.0 * pop))
                                .text_color(icon_color)
                                .into_any_element()
                        } else {
                            Icon::new(icon)
                                .size(px(16.0 * pop))
                                .text_color(icon_color)
                                .into_any_element()
                        }
                    })
                    .child(
                        div()
                            .text_sm()
                            .when(active, |s| s.font_semibold())
                            .when(!active, |s| s.font_medium())
                            .text_color(if active {
                                cx.theme().foreground
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(label),
                    ),
            )
            .when_some(badge, |row, count| {
                let txt = if count > 9 {
                    "9+".to_string()
                } else {
                    count.to_string()
                };
                row.child(
                    div()
                        .px_1p5()
                        .min_w(px(18.))
                        .h(px(17.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(rgb(0xff0033))
                        .text_color(rgb(0xffffff))
                        .text_xs()
                        .font_bold()
                        .child(txt),
                )
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_mini_nav_item<F>(
        &self,
        id: &'static str,
        label: &'static str,
        icon: LucideIcon,
        active: bool,
        attach_t: f32,
        badge: Option<usize>,
        on_click: F,
        window: &mut Window,
        cx: &mut gpui_kit::App,
    ) -> AnyElement
    where
        F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    {
        use gpui_kit::component::tooltip::Tooltip;

        let pop = pop_icon_scale(
            SharedString::from(format!("{id}-pop")),
            active,
            window,
            cx,
        );
        let ml_val = 8.0 * (1.0 - attach_t);
        let w_val = 36.0 + 8.0 * attach_t;
        let h_val = 36.0 + 2.0 * attach_t;
        let left_r = 8.0 * (1.0 - attach_t);
        let right_r = 8.0 + 2.0 * attach_t;

        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .ml(px(ml_val))
            .w(px(w_val))
            .h(px(h_val))
            .rounded_tl(px(left_r))
            .rounded_bl(px(left_r))
            .rounded_tr(px(right_r))
            .rounded_br(px(right_r))
            .cursor_pointer()
            .when(active, |s| {
                s.bg(cx.theme().primary.opacity(0.16)).when(attach_t > 0.02, |s| {
                    s.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(8.))
                            .bottom(px(8.))
                            .w(px(3.0 * attach_t))
                            .rounded_r_full()
                            .bg(cx.theme().primary.opacity(attach_t)),
                    )
                })
            })
            .when(!active, |s| s.hover(|h| h.bg(cx.theme().secondary.opacity(0.55))))
            .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
            .on_click(on_click)
            .child({
                let icon_color = if active {
                    cx.theme().primary
                } else {
                    cx.theme().muted_foreground
                };
                if let Some(svg_path) = Self::sidebar_icon_path(id, active) {
                    gpui_kit::svg()
                        .path(svg_path)
                        .size(px(17.0 * pop))
                        .text_color(icon_color)
                        .into_any_element()
                } else {
                    Icon::new(icon)
                        .size(px(17.0 * pop))
                        .text_color(icon_color)
                        .into_any_element()
                }
            })
            .when_some(badge, |btn, count| {
                let txt = if count > 9 {
                    "9+".to_string()
                } else {
                    count.to_string()
                };
                btn.child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .right(px(1.))
                        .px_1()
                        .min_w(px(15.))
                        .h(px(14.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(rgb(0xff0033))
                        .text_color(rgb(0xffffff))
                        .text_xs()
                        .font_bold()
                        .child(txt),
                )
            })
            .into_any_element()
    }

    fn grid_layout(&self, window: &Window) -> (usize, f32) {
        let viewport_w: f32 = window.viewport_size().width.into();
        let sidebar_w: f32 = if self.sidebar_collapsed { 52.0 } else { 216.0 };
        let avail_w = (viewport_w - sidebar_w - 48.0).max(200.0);
        let cols = ((avail_w / 320.0).floor() as usize).max(1);
        let gap_total = (cols.saturating_sub(1) as f32) * 16.0;
        let card_w = ((avail_w - gap_total) / (cols as f32))
            .max(200.0)
            .min(avail_w);
        (cols, card_w)
    }

    fn render_feed_page(
        &mut self,
        section: NavSection,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if section == NavSection::Subscriptions {
            return self.render_subscriptions_page(window, cx);
        }
        if section == NavSection::Playlists {
            return self.render_playlists_page(window, cx);
        }
        if section == NavSection::History {
            return self.render_history_page(window, cx);
        }
        if section == NavSection::Downloads {
            return self.render_downloads_page(window, cx);
        }
        if section == NavSection::Home && self.is_zen_home_hidden() {
            return div()
                .id("zen-home-placeholder")
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .size_full()
                .p_8()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(56.))
                        .h(px(56.))
                        .rounded_full()
                        .bg(cx.theme().secondary)
                        .child(
                            Icon::new(LucideIcon::EyeOff)
                                .size(px(26.))
                                .text_color(cx.theme().muted_foreground),
                        ),
                )
                .child(
                    div()
                        .text_lg()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child("Zen Mode Active"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Home feed is hidden to block distractions. Use search above, visit Playlists/Downloads/History, or adjust Zen Mode in Settings."),
                )
                .into_any_element();
        }
        let (cols, card_w) = self.grid_layout(window);
        let skeleton_count = cols * 4;

        if section == NavSection::Home
            && !self.feed_loading
            && !self.feed_loading_more
            && self.home_continuation.is_some()
        {
            let offset_y: f32 = (-self.feed_scroll_handle.offset().y).into();
            let max_y: f32 = self.feed_scroll_handle.max_offset().y.into();
            if max_y > 0.0 && offset_y >= (max_y - 450.0) {
                self.load_more_home_feed(cx);
            }
        }

        let feed_inner = div()
            .id("feed-scroll")
            .track_scroll(&self.feed_scroll_handle)
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .p_5()
            .gap_4()
            .when(section == NavSection::Home && !self.home_chips.is_empty(), |this| {
                this.child(
                    div()
                        .id("category-chips")
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2p5()
                        .pb_1()
                        .children(self.home_chips.iter().take(14).enumerate().map(|(i, chip)| {
                            let is_all_chip = chip.text.eq_ignore_ascii_case("all");
                            let selected = if self.active_chip.is_none() {
                                chip.is_selected || is_all_chip
                            } else {
                                self.active_chip == chip.params
                            };
                            let params = chip.params.clone();
                            div()
                                .id(SharedString::from(format!("chip-{i}")))
                                .px_3p5()
                                .py_1p5()
                                .rounded_full()
                                .cursor_pointer()
                                .text_xs()
                                .font_semibold()
                                .when(selected, |s| {
                                    s.bg(cx.theme().foreground)
                                        .text_color(cx.theme().background)
                                })
                                .when(!selected, |s| {
                                    s.bg(cx.theme().secondary)
                                        .text_color(cx.theme().foreground)
                                        .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let target = if is_all_chip || selected {
                                        None
                                    } else {
                                        params.clone()
                                    };
                                    this.load_home_feed(target, cx);
                                }))
                                .child(chip.text.clone())
                        })),
                )
            })
            .when(self.feed_loading && self.show_skeletons, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .w_full()
                        .flex_shrink_0()
                        .gap_4()
                        .children((0..skeleton_count).map(|i| render_grid_skeleton_card(i, card_w, cx))),
                )
            })
            .when(self.feed_loading && !self.show_skeletons, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .py_12()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(gpui_kit::component::spinner::Spinner::new())
                        .child("Loading videos…"),
                )
            })
            .when_some(self.feed_error.clone(), |this, err| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_4()
                        .rounded(cx.theme().radius_lg)
                        .bg(cx.theme().secondary)
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(cx.theme().danger)
                                .child("Failed to load feed"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(err),
                        )
                        .child(
                            div().pt_1().child(
                                Button::new("retry-feed")
                                    .small()
                                    .label("Retry")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.load_home_feed(this.active_chip.clone(), cx);
                                    })),
                            ),
                        ),
                )
            })
            .when(!self.feed_loading && self.feed_error.is_none(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_start()
                        .gap_4()
                        .children(self.feed_videos.iter().map(|video| {
                            let thumb = video
                                .thumbnail_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u));
                            let avatar = video
                                .avatar_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u))
                                .or_else(|| {
                                    video
                                        .channel_id
                                        .as_ref()
                                        .and_then(|id| self.channel_avatars.get(id))
                                });
                            let v = video.clone();
                            let v_rc = video.clone();
                            let hover_c = self.video_hover_color(video);
                            let ch_click = video.channel_id.clone().map(|cid| {
                                let cname = video.author.clone();
                                let cav = video.avatar_url.clone();
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.open_channel(
                                        cid.clone(),
                                        Some(cname.clone()),
                                        cav.clone(),
                                        cx,
                                    );
                                })) as crate::app::cards::ChannelClickHandler
                            });
                            render_grid_video_card(
                                video,
                                card_w,
                                thumb,
                                avatar,
                                hover_c,
                                cx.listener(move |this, _, window, cx| {
                                    this.open_video(v.clone(), window, cx);
                                }),
                                Some(Box::new(cx.listener(
                                    move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                        this.open_video_context_menu(
                                            v_rc.clone(),
                                            ev.position,
                                            cx,
                                        );
                                    },
                                ))),
                                ch_click,
                                self.make_hover_prefetch_handler(&video.video_id, cx),
                                cx,
                            )
                        }))
                        .when(self.feed_loading_more && self.show_skeletons, |grid| {
                            grid.children((0..4).map(|i| {
                                render_grid_skeleton_card(1000 + i, card_w, cx)
                            }))
                        }),
                )
            })
            .when(
                section == NavSection::Home
                    && !self.feed_loading
                    && !self.feed_loading_more
                    && self.home_continuation.is_some(),
                |this| {
                    this.child(
                        div().flex().justify_center().py_3().child(
                            Button::new("load-more-home")
                                .outline()
                                .small()
                                .label("Load more videos")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.load_more_home_feed(cx);
                                })),
                        ),
                    )
                },
            );

        div()
            .relative()
            .size_full()
            .child(feed_inner)
            .when(self.show_scrollbars, |d| {
                d.child(Scrollbar::vertical(&self.feed_scroll_handle))
            })
            .into_any_element()
    }

    fn render_subscriptions_page(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (_cols, card_w) = self.grid_layout(window);
        let viewport_w: f32 = window.viewport_size().width.into();
        let sidebar_w: f32 = if self.sidebar_collapsed { 52.0 } else { 216.0 };
        let avail_w = (viewport_w - sidebar_w - 48.0).max(200.0);
        let ch_cols = ((avail_w / 280.0).floor() as usize).max(1);
        let ch_gap_total = (ch_cols.saturating_sub(1) as f32) * 12.0;
        let ch_card_w = ((avail_w - ch_gap_total) / (ch_cols as f32))
            .max(180.0)
            .min(avail_w);
        let is_signed_in = self.account.is_some();

        if is_signed_in
            && !self.subscriptions_show_all_channels
            && !self.subscriptions_loading
            && !self.subscriptions_loading_more
            && self.subscriptions_continuation.is_some()
        {
            let offset_y: f32 = (-self.subscriptions_scroll_handle.offset().y).into();
            let max_y: f32 = self.subscriptions_scroll_handle.max_offset().y.into();
            if max_y > 0.0 && offset_y >= (max_y - 450.0) {
                self.load_more_subscriptions(cx);
            }
        }

        let ordered_channels = self.ordered_subscribed_channels();

        let inner = div()
            .id("subscriptions-scroll")
            .track_scroll(&self.subscriptions_scroll_handle)
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .p_5()
            .gap_5()
            .when(!is_signed_in, |page| {
                page.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .py_16()
                        .gap_3()
                        .child(
                            Icon::new(LucideIcon::Tv)
                                .size(px(36.))
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child("Sign in to view your subscriptions"),
                        )
                        .child(
                            Button::new("subscriptions-signin")
                                .primary()
                                .small()
                                .label("Sign in with YouTube")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_webview_login(cx);
                                })),
                        ),
                )
            })
            .when(is_signed_in, |page| {
                page.when(!ordered_channels.is_empty(), |page| {
                    page.child(
                        div()
                            .id("subscriptions-channels-strip")
                            .track_scroll(&self.subscriptions_channels_scroll_handle)
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap_3()
                            .pb_2()
                            .overflow_x_scroll()
                            .children(ordered_channels.iter().enumerate().map(|(i, (ch, show_dot))| {
                                let cid = ch.channel_id.clone();
                                let cname = ch.title.clone();
                                let cav = ch.avatar_url.clone();
                                let avatar_img = ch
                                    .avatar_url
                                    .as_ref()
                                    .and_then(|u| self.thumbnails.get(u))
                                    .or_else(|| self.channel_avatars.get(&ch.channel_id))
                                    .cloned();
                                let initial = ch
                                    .title
                                    .chars()
                                    .next()
                                    .map(|c| c.to_uppercase().to_string())
                                    .unwrap_or_else(|| "C".to_string());
                                div()
                                    .id(SharedString::from(format!("sub-ch-pill-{i}")))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap_1p5()
                                    .w(px(68.))
                                    .flex_shrink_0()
                                    .p_1()
                                    .rounded(px(12.))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(cx.theme().secondary.opacity(0.45)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.seen_subscription_channels.insert(cid.clone());
                                        this.open_channel(
                                            cid.clone(),
                                            Some(cname.clone()),
                                            cav.clone(),
                                            cx,
                                        );
                                    }))
                                    .child(
                                        div()
                                            .relative()
                                            .w(px(54.))
                                            .h(px(54.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size_full()
                                                    .rounded_full()
                                                    .overflow_hidden()
                                                    .bg(cx.theme().secondary)
                                                    .when_some(avatar_img, |d, frame| {
                                                        d.child(
                                                            img(frame)
                                                                .size_full()
                                                                .rounded_full()
                                                                .object_fit(ObjectFit::Cover),
                                                        )
                                                    })
                                                    .when(
                                                        ch.avatar_url
                                                            .as_ref()
                                                            .and_then(|u| self.thumbnails.get(u))
                                                            .or_else(|| self.channel_avatars.get(&ch.channel_id))
                                                            .is_none(),
                                                        |d| {
                                                            d.text_sm()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .child(initial)
                                                        },
                                                    ),
                                            )
                                            .when(*show_dot, |d| {
                                                d.child(
                                                    div()
                                                        .absolute()
                                                        .bottom_0()
                                                        .right_0()
                                                        .w(px(12.))
                                                        .h(px(12.))
                                                        .rounded_full()
                                                        .border_2()
                                                        .border_color(cx.theme().background)
                                                        .bg(rgb(0x3ea6ff)),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .text_center()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(ch.title.clone()),
                                    )
                            })),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .w_full()
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child(if self.subscriptions_show_all_channels {
                                    "All subscriptions"
                                } else {
                                    "Latest"
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child({
                                    let active = self.subscriptions_show_all_channels;
                                    div()
                                        .id("toggle-all-subscriptions")
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .px_4()
                                        .h(px(36.))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .text_sm()
                                        .font_semibold()
                                        .when(active, |s| {
                                            s.bg(cx.theme().foreground)
                                                .text_color(cx.theme().background)
                                                .hover(|h| h.bg(cx.theme().foreground.opacity(0.85)))
                                        })
                                        .when(!active, |s| {
                                            s.bg(cx.theme().secondary)
                                                .text_color(cx.theme().foreground)
                                                .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.subscriptions_show_all_channels =
                                                !this.subscriptions_show_all_channels;
                                            cx.notify();
                                        }))
                                        .child(if active {
                                            "Latest videos"
                                        } else {
                                            "All subscriptions"
                                        })
                                })
                                .child(
                                    div()
                                        .id("refresh-subscriptions")
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_center()
                                        .gap_2()
                                        .px_4()
                                        .h(px(36.))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .text_sm()
                                        .font_semibold()
                                        .bg(cx.theme().secondary)
                                        .text_color(cx.theme().foreground)
                                        .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.refresh_subscriptions(cx);
                                        }))
                                        .when(self.subscriptions_loading, |d| {
                                            d.child(
                                                gpui_kit::component::spinner::Spinner::new(),
                                            )
                                        })
                                        .child("Refresh"),
                                ),
                        ),
                )
                .when(
                    self.subscriptions_loading
                        && self.subscriptions_videos.is_empty()
                        && ordered_channels.is_empty(),
                    |p| {
                        p.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .py_8()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(gpui_kit::component::spinner::Spinner::new())
                                .child("Loading subscriptions…"),
                        )
                    },
                )
                .when_some(self.subscriptions_error.clone(), |p, err| {
                    p.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(err),
                    )
                })
                .when(self.subscriptions_show_all_channels, |p| {
                    p.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_3()
                            .children(ordered_channels.iter().enumerate().map(|(i, (ch, show_dot))| {
                                let cid = ch.channel_id.clone();
                                let cname = ch.title.clone();
                                let cav = ch.avatar_url.clone();
                                let avatar_img = ch
                                    .avatar_url
                                    .as_ref()
                                    .and_then(|u| self.thumbnails.get(u))
                                    .or_else(|| self.channel_avatars.get(&ch.channel_id))
                                    .cloned();
                                let initial = ch
                                    .title
                                    .chars()
                                    .next()
                                    .map(|c| c.to_uppercase().to_string())
                                    .unwrap_or_else(|| "C".to_string());
                                div()
                                    .id(SharedString::from(format!("sub-ch-card-{i}")))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .w(px(ch_card_w))
                                    .p_3()
                                    .rounded(px(14.))
                                    .bg(cx.theme().secondary.opacity(0.35))
                                    .hover(|s| s.bg(cx.theme().secondary.opacity(0.65)))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.seen_subscription_channels.insert(cid.clone());
                                        this.open_channel(
                                            cid.clone(),
                                            Some(cname.clone()),
                                            cav.clone(),
                                            cx,
                                        );
                                    }))
                                    .child(
                                        div()
                                            .relative()
                                            .w(px(48.))
                                            .h(px(48.))
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size_full()
                                                    .rounded_full()
                                                    .overflow_hidden()
                                                    .bg(cx.theme().secondary)
                                                    .when_some(avatar_img, |d, frame| {
                                                        d.child(
                                                            img(frame)
                                                                .size_full()
                                                                .rounded_full()
                                                                .object_fit(ObjectFit::Cover),
                                                        )
                                                    })
                                                    .when(
                                                        ch.avatar_url
                                                            .as_ref()
                                                            .and_then(|u| self.thumbnails.get(u))
                                                            .or_else(|| self.channel_avatars.get(&ch.channel_id))
                                                            .is_none(),
                                                        |d| {
                                                            d.text_sm()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .child(initial)
                                                        },
                                                    ),
                                            )
                                            .when(*show_dot, |d| {
                                                d.child(
                                                    div()
                                                        .absolute()
                                                        .bottom_0()
                                                        .right_0()
                                                        .w(px(10.))
                                                        .h(px(10.))
                                                        .rounded_full()
                                                        .border_2()
                                                        .border_color(cx.theme().background)
                                                        .bg(rgb(0x3ea6ff)),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .truncate()
                                                    .child(ch.title.clone()),
                                            )
                                            .when_some(ch.subscriber_count.clone(), |d, subs| {
                                                d.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate()
                                                        .child(subs),
                                                )
                                            }),
                                    )
                            })),
                    )
                })
                .when(!self.subscriptions_show_all_channels && !self.subscriptions_videos.is_empty(), |p| {
                    p.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_start()
                            .gap_4()
                            .children(self.subscriptions_videos.iter().map(|video| {
                                let thumb = video
                                    .thumbnail_url
                                    .as_ref()
                                    .and_then(|u| self.thumbnails.get(u));
                                let avatar = video
                                    .avatar_url
                                    .as_ref()
                                    .and_then(|u| self.thumbnails.get(u))
                                    .or_else(|| {
                                        video
                                            .channel_id
                                            .as_ref()
                                            .and_then(|id| self.channel_avatars.get(id))
                                    });
                                let v = video.clone();
                                let v_rc = video.clone();
                                let hover_c = self.video_hover_color(video);
                                let ch_click = video.channel_id.clone().map(|cid| {
                                    let cname = video.author.clone();
                                    let cav = video.avatar_url.clone();
                                    Box::new(cx.listener(move |this, _, _, cx| {
                                        this.open_channel(
                                            cid.clone(),
                                            Some(cname.clone()),
                                            cav.clone(),
                                            cx,
                                        );
                                    })) as crate::app::cards::ChannelClickHandler
                                });
                                render_grid_video_card(
                                    video,
                                    card_w,
                                    thumb,
                                    avatar,
                                    hover_c,
                                    cx.listener(move |this, _, window, cx| {
                                        this.open_video(v.clone(), window, cx);
                                    }),
                                    Some(Box::new(cx.listener(
                                        move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                            this.open_video_context_menu(
                                                v_rc.clone(),
                                                ev.position,
                                                cx,
                                            );
                                        },
                                    ))),
                                    ch_click,
                                    self.make_hover_prefetch_handler(&video.video_id, cx),
                                    cx,
                                )
                            })),
                    )
                    .when(self.subscriptions_loading_more, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .py_4()
                                .gap_2()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(gpui_kit::component::spinner::Spinner::new())
                                .child("Loading more videos…"),
                        )
                    })
                })
            });

        div()
            .relative()
            .size_full()
            .child(inner)
            .when(self.show_scrollbars, |d| {
                d.child(Scrollbar::vertical(&self.subscriptions_scroll_handle))
            })
            .into_any_element()
    }

    fn render_playlists_page(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (_cols, card_w) = self.grid_layout(window);
        let is_signed_in = self.account.is_some();

        let inner = div()
            .id("playlists-scroll")
            .track_scroll(&self.playlists_scroll_handle)
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .p_5()
            .gap_4()
            .when(!is_signed_in, |page| {
                page.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .py_16()
                        .child(
                            Icon::new(LucideIcon::Bookmark)
                                .size(px(36.))
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child("Sign in to view your playlists"),
                        )
                        .child(
                            Button::new("playlists-signin")
                                .primary()
                                .small()
                                .label("Sign in with YouTube")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_webview_login(cx);
                                })),
                        ),
                )
            })
            .when(is_signed_in && self.selected_playlist.is_none(), |page| {
                page.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child("Playlists"),
                        )
                        .child(
                            Button::new("refresh-playlists")
                                .outline()
                                .xsmall()
                                .loading(self.playlists_loading)
                                .label("Refresh")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_user_playlists(cx);
                                })),
                        ),
                )
                .when(self.playlists_loading && self.user_playlists.is_empty(), |p| {
                    p.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .py_8()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(gpui_kit::component::spinner::Spinner::new())
                            .child("Loading playlists…"),
                    )
                })
                .when_some(self.playlists_error.clone(), |p, err| {
                    p.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(err),
                    )
                })
                .when(!self.user_playlists.is_empty(), |p| {
                    p.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_4()
                            .children(self.user_playlists.iter().enumerate().map(|(i, pl)| {
                                let pl_open = pl.clone();
                                let count_txt = pl
                                    .video_count
                                    .map(|c| format!("{c} videos"))
                                    .unwrap_or_else(|| "Playlist".to_string());
                                let thumb = pl
                                    .thumbnail_url
                                    .as_ref()
                                    .and_then(|u| self.thumbnails.get(u))
                                    .cloned();
                                let thumb_h = (card_w - 8.0) * (9.0 / 16.0);
                                let hover_bg = self
                                    .thumbnail_hover_color(pl.thumbnail_url.as_deref())
                                    .map(|c| c.opacity(0.22))
                                    .unwrap_or_else(|| cx.theme().secondary.opacity(0.45));
                                div()
                                    .id(SharedString::from(format!("pl-card-{i}")))
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .w(px(card_w))
                                    .p_1()
                                    .rounded(px(14.))
                                    .hover(move |s| s.bg(hover_bg))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_playlist_view(pl_open.clone(), cx);
                                    }))
                                    .child(
                                        div()
                                            .relative()
                                            .w_full()
                                            .h(px(thumb_h))
                                            .rounded(px(12.))
                                            .overflow_hidden()
                                            .bg(cx.theme().secondary)
                                            .when_some(thumb, |box_d, frame| {
                                                box_d.child(
                                                    img(frame)
                                                        .size_full()
                                                        .rounded(px(12.))
                                                        .object_fit(ObjectFit::Cover),
                                                )
                                            })
                                            .when(pl.thumbnail_url.is_none() || self.thumbnails.get(pl.thumbnail_url.as_deref().unwrap_or("")).is_none(), |box_d| {
                                                box_d.flex().items_center().justify_center().child(
                                                    Icon::new(LucideIcon::Bookmark)
                                                        .size(px(28.))
                                                        .text_color(cx.theme().muted_foreground),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .absolute()
                                                    .bottom_2()
                                                    .right_2()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded(px(6.))
                                                    .bg(rgb(0x000000).opacity(0.75))
                                                    .text_xs()
                                                    .font_medium()
                                                    .text_color(rgb(0xffffff))
                                                    .child(count_txt.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px_1()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .line_clamp(2)
                                            .child(pl.title.clone()),
                                    )
                            })),
                    )
                })
            })
            .when_some(self.selected_playlist.clone(), |page, pl| {
                page.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            Button::new("playlists-back")
                                .outline()
                                .xsmall()
                                .icon(LucideIcon::ChevronLeft)
                                .label("All Playlists")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.selected_playlist = None;
                                    this.playlist_videos.clear();
                                    this.set_route(Route::Feed(NavSection::Playlists));
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .text_lg()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child(pl.title),
                        ),
                )
                .when(self.playlist_videos_loading, |p| {
                    p.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .py_8()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(gpui_kit::component::spinner::Spinner::new())
                            .child("Loading playlist videos…"),
                    )
                })
                .when_some(self.playlist_videos_error.clone(), |p, err| {
                    p.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(err),
                    )
                })
                .when(!self.playlist_videos_loading && self.playlist_videos_error.is_none(), |p| {
                    p.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_4()
                            .children(self.playlist_videos.iter().map(|video| {
                                let thumb = video
                                    .thumbnail_url
                                    .as_ref()
                                    .and_then(|u| self.thumbnails.get(u));
                                let avatar = video
                                    .avatar_url
                                    .as_ref()
                                    .and_then(|u| self.thumbnails.get(u))
                                    .or_else(|| {
                                        video
                                            .channel_id
                                            .as_ref()
                                            .and_then(|id| self.channel_avatars.get(id))
                                    });
                                let v = video.clone();
                                let v_rc = video.clone();
                                let hover_c = self.video_hover_color(video);
                                let ch_click = video.channel_id.clone().map(|cid| {
                                    let cname = video.author.clone();
                                    let cav = video.avatar_url.clone();
                                    Box::new(cx.listener(move |this, _, _, cx| {
                                        this.open_channel(
                                            cid.clone(),
                                            Some(cname.clone()),
                                            cav.clone(),
                                            cx,
                                        );
                                    })) as crate::app::cards::ChannelClickHandler
                                });
                                render_grid_video_card(
                                    video,
                                    card_w,
                                    thumb,
                                    avatar,
                                    hover_c,
                                    cx.listener(move |this, _, window, cx| {
                                        this.open_video(v.clone(), window, cx);
                                    }),
                                    Some(Box::new(cx.listener(
                                        move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                            this.open_video_context_menu(
                                                v_rc.clone(),
                                                ev.position,
                                                cx,
                                            );
                                        },
                                    ))),
                                    ch_click,
                                    self.make_hover_prefetch_handler(&video.video_id, cx),
                                    cx,
                                )
                            })),
                    )
                })
            });

        div()
            .relative()
            .size_full()
            .child(inner)
            .when(self.show_scrollbars, |d| {
                d.child(Scrollbar::vertical(&self.playlists_scroll_handle))
            })
            .into_any_element()
    }

    fn render_channel_page(
        &mut self,
        channel_id: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (_, card_w) = self.grid_layout(window);
        if !self.channel_loading
            && !self.channel_loading_more
            && self
                .channel_data
                .as_ref()
                .is_some_and(|c| c.continuation_token.is_some())
        {
            let offset_y: f32 = (-self.channel_scroll_handle.offset().y).into();
            let max_y: f32 = self.channel_scroll_handle.max_offset().y.into();
            if max_y > 0.0 && offset_y >= (max_y - 450.0) {
                self.load_more_channel_videos(cx);
            }
        }

        let ch = self.channel_data.clone();
        let banner_frame = ch
            .as_ref()
            .and_then(|c| c.banner_url.as_ref())
            .and_then(|u| self.thumbnails.get(u))
            .cloned();
        let avatar_frame = ch
            .as_ref()
            .and_then(|c| c.avatar_url.as_ref())
            .and_then(|u| self.thumbnails.get(u))
            .cloned();
        let title = ch
            .as_ref()
            .map(|c| c.title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Channel".to_string());
        let initial = title
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "C".to_string());
        let cid_owned = channel_id.to_string();
        let is_subscribed = self.subscribed_channels.contains(&cid_owned);

        let mut meta_parts = Vec::new();
        if let Some(c) = &ch {
            if let Some(handle) = &c.custom_url {
                if !handle.is_empty() {
                    meta_parts.push(handle.clone());
                }
            }
            if let Some(subs) = &c.subscriber_count {
                if !subs.is_empty() {
                    meta_parts.push(subs.clone());
                }
            }
            if let Some(vc) = &c.video_count {
                if !vc.is_empty() {
                    meta_parts.push(vc.clone());
                }
            }
        }
        let meta_line = meta_parts.join(" • ");
        let desc = ch
            .as_ref()
            .and_then(|c| c.description.clone())
            .filter(|d| !d.trim().is_empty());

        let inner = div()
            .id("channel-scroll")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.channel_scroll_handle)
            .p_5()
            .gap_5()
            .when_some(banner_frame, |d, frame| {
                d.child(
                    div()
                        .w_full()
                        .h(px(176.))
                        .rounded(px(14.))
                        .overflow_hidden()
                        .bg(cx.theme().secondary)
                        .child(
                            img(frame)
                                .size_full()
                                .rounded(px(14.))
                                .object_fit(ObjectFit::Cover),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_4()
                    .child(render_avatar(avatar_frame.as_ref(), &initial, 72.0, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_bold()
                                    .text_color(cx.theme().foreground)
                                    .truncate()
                                    .child(title),
                            )
                            .when(!meta_line.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(meta_line),
                                )
                            })
                            .when_some(desc, |d, text| {
                                let expanded = self.channel_desc_expanded;
                                d.child(
                                    div()
                                        .id("channel-desc-toggle")
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .when(!expanded, |el| el.line_clamp(2))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.channel_desc_expanded = !this.channel_desc_expanded;
                                            cx.notify();
                                        }))
                                        .child(text),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("channel-subscribe")
                            .flex()
                            .items_center()
                            .justify_center()
                            .px_4()
                            .h(px(36.))
                            .rounded_full()
                            .cursor_pointer()
                            .text_sm()
                            .font_semibold()
                            .bg(if is_subscribed {
                                cx.theme().secondary
                            } else {
                                cx.theme().foreground
                            })
                            .text_color(if is_subscribed {
                                cx.theme().foreground
                            } else {
                                cx.theme().background
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_watch_subscribe(cid_owned.clone(), cx);
                            }))
                            .child(if is_subscribed {
                                "Subscribed"
                            } else {
                                "Subscribe"
                            }),
                    ),
            )
            .when(self.channel_loading && ch.as_ref().is_none_or(|c| c.videos.is_empty()), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_start()
                        .gap_4()
                        .children((0..8).map(|i| render_grid_skeleton_card(800 + i, card_w, cx))),
                )
            })
            .when_some(self.channel_error.clone(), |d, err| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(format!("Failed to load channel: {err}")),
                )
            })
            .when_some(ch, |d, c| {
                d.when(!c.videos.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .text_base()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child("Videos"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_4()
                                    .children(c.videos.iter().map(|video| {
                                        let thumb = video
                                            .thumbnail_url
                                            .as_ref()
                                            .and_then(|u| self.thumbnails.get(u));
                                        let av = video
                                            .avatar_url
                                            .as_ref()
                                            .and_then(|u| self.thumbnails.get(u));
                                        let v = video.clone();
                                        let v_rc = video.clone();
                                        let hover_c = self.video_hover_color(video);
                                        render_grid_video_card(
                                            video,
                                            card_w,
                                            thumb,
                                            av,
                                            hover_c,
                                            cx.listener(move |this, _, window, cx| {
                                                this.open_video(v.clone(), window, cx);
                                            }),
                                            Some(Box::new(cx.listener(
                                                move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                                    this.open_video_context_menu(
                                                        v_rc.clone(),
                                                        ev.position,
                                                        cx,
                                                    );
                                                },
                                            ))),
                                            None,
                                            self.make_hover_prefetch_handler(&video.video_id, cx),
                                            cx,
                                        )
                                    }))
                                    .when(self.channel_loading_more && self.show_skeletons, |grid| {
                                        grid.children((0..4).map(|i| {
                                            render_grid_skeleton_card(900 + i, card_w, cx)
                                        }))
                                    }),
                            ),
                    )
                })
            });

        div()
            .relative()
            .size_full()
            .child(inner)
            .when(self.show_scrollbars, |d| {
                d.child(Scrollbar::vertical(&self.channel_scroll_handle))
            })
            .into_any_element()
    }

    fn render_history_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (_, card_w) = self.grid_layout(window);
        let history_inner = div()
            .id("history-scroll")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.history_scroll_handle)
            .p_5()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_bold()
                    .text_color(cx.theme().foreground)
                    .child("Watch history"),
            )
            .when(self.history.is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Videos you watch in this session will appear here."),
                )
            })
            .when(!self.history.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_start()
                        .gap_4()
                        .children(self.history.iter().map(|video| {
                            let thumb = video
                                .thumbnail_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u));
                            let avatar = video
                                .avatar_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u))
                                .or_else(|| {
                                    video
                                        .channel_id
                                        .as_ref()
                                        .and_then(|id| self.channel_avatars.get(id))
                                });
                            let v = video.clone();
                            let v_rc = video.clone();
                            let hover_c = self.video_hover_color(video);
                            let ch_click = video.channel_id.clone().map(|cid| {
                                let cname = video.author.clone();
                                let cav = video.avatar_url.clone();
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.open_channel(
                                        cid.clone(),
                                        Some(cname.clone()),
                                        cav.clone(),
                                        cx,
                                    );
                                })) as crate::app::cards::ChannelClickHandler
                            });
                            render_grid_video_card(
                                video,
                                card_w,
                                thumb,
                                avatar,
                                hover_c,
                                cx.listener(move |this, _, window, cx| {
                                    this.open_video(v.clone(), window, cx);
                                }),
                                Some(Box::new(cx.listener(
                                    move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                        this.open_video_context_menu(
                                            v_rc.clone(),
                                            ev.position,
                                            cx,
                                        );
                                    },
                                ))),
                                ch_click,
                                self.make_hover_prefetch_handler(&video.video_id, cx),
                                cx,
                            )
                        })),
                )
            });

        div()
            .relative()
            .size_full()
            .child(history_inner)
            .when(self.show_scrollbars, |d| {
                d.child(Scrollbar::vertical(&self.history_scroll_handle))
            })
            .into_any_element()
    }

    fn render_search_page(&mut self, query: &str, cx: &mut Context<Self>) -> AnyElement {
        if !self.search_loading
            && !self.search_loading_more
            && self.search_continuation.is_some()
        {
            let offset_y: f32 = (-self.search_scroll_handle.offset().y).into();
            let max_y: f32 = self.search_scroll_handle.max_offset().y.into();
            if max_y > 0.0 && offset_y >= (max_y - 450.0) {
                self.load_more_search(cx);
            }
        }

        let query_owned = query.to_string();
        let search_inner = div()
            .id("search-scroll")
            .flex()
            .flex_col()
            .items_center()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.search_scroll_handle)
            .p_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .max_w(px(960.))
                    .gap_4()
                    .child(
                        div()
                            .text_base()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child(format!("Results for \"{query}\"")),
                    )
                    .child(
                        div()
                            .id("search-filter-chips")
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(SEARCH_FILTER_CATEGORIES.iter().map(|(key, label)| {
                                let selected = self.search_filter_key == *key;
                                let key_static: &'static str = key;
                                let q = query_owned.clone();
                                div()
                                    .id(SharedString::from(format!("search-pill-{key}")))
                                    .px_3p5()
                                    .py_1p5()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_semibold()
                                    .when(selected, |s| {
                                        s.bg(cx.theme().foreground)
                                            .text_color(cx.theme().background)
                                    })
                                    .when(!selected, |s| {
                                        s.bg(cx.theme().secondary)
                                            .text_color(cx.theme().foreground)
                                            .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.search_filter_key != key_static {
                                            this.search_filter_key = key_static;
                                            this.load_search_only(q.clone(), cx);
                                        }
                                    }))
                                    .child(*label)
                            })),
                    )
                    .when(self.search_loading, |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .w_full()
                                .children((0..6).map(|i| render_compact_skeleton_row(i, true, cx))),
                        )
                    })
                    .when_some(self.search_error.clone(), |this, err| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().danger)
                                .child(err),
                        )
                    })
                    .when(!self.search_loading && self.search_error.is_none(), |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .w_full()
                                .children(self.search_videos.iter().map(|video| {
                                    let thumb = video
                                        .thumbnail_url
                                        .as_ref()
                                        .and_then(|u| self.thumbnails.get(u));
                                    let v = video.clone();
                                    let v_rc = video.clone();
                                    let hover_c = self.video_hover_color(video);
                                    render_compact_video_row(
                                        "search-row",
                                        video,
                                        thumb,
                                        true,
                                        hover_c,
                                        cx.listener(move |this, _, window, cx| {
                                            this.open_video(v.clone(), window, cx);
                                        }),
                                        Some(Box::new(cx.listener(
                                            move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                                this.open_video_context_menu(
                                                    v_rc.clone(),
                                                    ev.position,
                                                    cx,
                                                );
                                            },
                                        ))),
                                        cx,
                                    )
                                })),
                        )
                        .when(self.search_loading_more, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .py_4()
                                    .gap_2()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(gpui_kit::component::spinner::Spinner::new())
                                    .child("Loading more results…"),
                            )
                        })
                    }),
            );

        div()
            .relative()
            .size_full()
            .child(search_inner)
            .when(self.show_scrollbars, |d| {
                d.child(Scrollbar::vertical(&self.search_scroll_handle))
            })
            .into_any_element()
    }

    fn render_notifications_sidebar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let target_w = if self.show_notifications_menu {
            340.0_f32
        } else {
            0.0_f32
        };
        let anim_w = gpui_kit::base::spring(
            "notifications-sidebar-width",
            target_w,
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );

        if anim_w < 2.0 {
            return div().w(px(0.)).into_any_element();
        }

        div()
            .id("notifications-sidebar")
            .flex()
            .flex_col()
            .w(px(anim_w))
            .h_full()
            .overflow_hidden()
            .bg(cx.theme().sidebar)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .h(px(48.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(LucideIcon::Bell)
                                    .size(px(16.))
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("Notifications ({})", self.notifications.len())),
                            ),
                    )
                    .child(
                        div()
                            .id("close-notifications-sidebar")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_notifications_menu = false;
                                cx.notify();
                            }))
                            .child(
                                Icon::new(LucideIcon::X)
                                    .size(px(15.))
                                    .text_color(cx.theme().muted_foreground),
                            ),
                    ),
            )
            .when(self.account.is_none(), |side| {
                side.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .p_6()
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Sign in to view all your YouTube notifications."),
                        )
                        .child(
                            Button::new("notif-sidebar-signin")
                                .primary()
                                .small()
                                .label("Sign in")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_notifications_menu = false;
                                    this.start_webview_login(cx);
                                })),
                        ),
                )
            })
            .when(self.account.is_some(), |side| {
                side.child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(
                            div()
                                .id("notifications-sidebar-list")
                                .flex()
                                .flex_col()
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.notifications_scroll_handle)
                                .on_scroll(|_, _, cx| cx.stop_propagation())
                        .when(self.notifications.is_empty(), |list| {
                            list.child(
                                div()
                                    .p_6()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if self.notifications_loading {
                                        "Loading notifications…"
                                    } else {
                                        "No notifications right now."
                                    }),
                            )
                        })
                        .children(self.notifications.iter().enumerate().map(|(i, n)| {
                            let thumb = n
                                .thumbnail_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u))
                                .cloned();
                            let vid = n.video_id.clone();
                            let title = n.title.clone();
                            let sent = n.sent_time.clone();
                            let unread = !n.is_read;

                            div()
                                .id(SharedString::from(format!("notif-side-{i}")))
                                .flex()
                                .flex_row()
                                .items_start()
                                .gap_2p5()
                                .px_3p5()
                                .py_2p5()
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().secondary.opacity(0.55)))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(id) = &vid {
                                        this.open_video(
                                            VideoSummary {
                                                video_id: id.clone(),
                                                title: title.clone(),
                                                author: String::new(),
                                                channel_id: None,
                                                duration: None,
                                                view_count: None,
                                                published_time: sent.clone(),
                                                thumbnail_url: None,
                                                avatar_url: None,
                                                is_live: false,
                                            },
                                            window,
                                            cx,
                                        );
                                    }
                                }))
                                .child(
                                    div()
                                        .mt_1p5()
                                        .w(px(6.))
                                        .h(px(6.))
                                        .rounded_full()
                                        .when(unread, |d| d.bg(rgb(0xff0033))),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .line_clamp(2)
                                                .child(n.title.clone()),
                                        )
                                        .when_some(n.sent_time.clone(), |col, t| {
                                            col.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(t),
                                            )
                                        }),
                                )
                                .when_some(thumb, |row, frame| {
                                    row.child(
                                        img(frame)
                                            .flex_shrink_0()
                                            .w(px(72.))
                                            .h(px(40.))
                                            .rounded(px(6.))
                                            .object_fit(ObjectFit::Cover),
                                    )
                                })
                        })),
                )
                .when(self.show_scrollbars, |d| {
                    d.child(Scrollbar::vertical(&self.notifications_scroll_handle))
                }),
            )
            })
            .into_any_element()
    }

    /// Toggles (or explicitly sets) the global live logs sidebar drawer.
    pub fn toggle_logs_sidebar(
        &mut self,
        open: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = open.unwrap_or(!self.show_logs_sidebar);
        if next == self.show_logs_sidebar {
            return;
        }
        self.show_logs_sidebar = next;
        if next {
            self.logs_sidebar_last_seq = crate::log_sequence();
            // Keep pinning to bottom across the width spring settle frames so opening always starts at latest logs.
            self.logs_sidebar_open_settle_frames = 2;
            self.logs_sidebar_stick_to_bottom = true;
            self.logs_sidebar_scroll_handle.scroll_to_bottom();
            self.logs_sidebar_poll_task = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                    let keep_going = this
                        .update(cx, |app, cx| {
                            if !app.show_logs_sidebar {
                                return false;
                            }
                            let seq = crate::log_sequence();
                            if seq != app.logs_sidebar_last_seq {
                                app.logs_sidebar_last_seq = seq;
                                let offset_y: f32 =
                                    (-app.logs_sidebar_scroll_handle.offset().y).into();
                                let max_y: f32 =
                                    app.logs_sidebar_scroll_handle.max_offset().y.into();
                                if app.logs_sidebar_stick_to_bottom
                                    || max_y <= 1.0
                                    || offset_y >= (max_y - 48.0).max(0.0)
                                {
                                    app.logs_sidebar_stick_to_bottom = true;
                                    app.logs_sidebar_scroll_handle.scroll_to_bottom();
                                }
                                cx.notify();
                            }
                            true
                        })
                        .unwrap_or(false);
                    if !keep_going {
                        break;
                    }
                }
            }));
        } else {
            self.logs_sidebar_poll_task = None;
            self.logs_sidebar_open_settle_frames = 0;
            self.focus_handle.focus(window, cx);
        }
        cx.notify();
    }

    /// Renders the global `Ctrl+L` live logs sidebar drawer with Copy, Save, and Clear controls.
    fn render_logs_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        const LIVE_LOGS_VIEW_LIMIT: usize = 500;
        let win_w: f32 = window.bounds().size.width.into();
        let expanded_w = (win_w - 32.0).clamp(320.0, 500.0);
        let target_w = if self.show_logs_sidebar {
            expanded_w
        } else {
            0.0_f32
        };
        let anim_w = gpui_kit::base::spring(
            "live-logs-sidebar-width",
            target_w,
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );

        if anim_w < 2.0 {
            return div().into_any_element();
        }

        if self.show_logs_sidebar && self.logs_sidebar_open_settle_frames > 0 {
            self.logs_sidebar_scroll_handle.scroll_to_bottom();
            if (expanded_w - anim_w).abs() < 0.5 {
                self.logs_sidebar_open_settle_frames =
                    self.logs_sidebar_open_settle_frames.saturating_sub(1);
                if self.logs_sidebar_open_settle_frames > 0 {
                    window.request_animation_frame();
                }
            }
        }

        let lines = crate::captured_log_lines();
        let total_lines = lines.len();
        let start_idx = total_lines.saturating_sub(LIVE_LOGS_VIEW_LIMIT);
        let visible_lines = lines[start_idx..].to_vec();
        let mono_font = cx.theme().semantic_tokens().typography.mono.clone();
        let glass = self.menu_glass_effect;
        let panel_bg = if glass {
            cx.theme().popover.opacity(0.90)
        } else {
            cx.theme().sidebar
        };

        div()
            .id("live-logs-sidebar")
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(px(anim_w))
            .h_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(panel_bg)
            .when(glass, |d| d.backdrop_blur(px(26.)).backdrop_saturate(1.4))
            .border_l_1()
            .border_color(cx.theme().border.opacity(0.6))
            .shadow_2xl()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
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
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(8.))
                                            .h(px(8.))
                                            .rounded_full()
                                            .bg(rgb(0x22c55e)),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child("Live Logs"),
                                    )
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_full()
                                            .bg(cx.theme().secondary)
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(if total_lines > LIVE_LOGS_VIEW_LIMIT {
                                                format!("last {LIVE_LOGS_VIEW_LIMIT} / {total_lines}")
                                            } else {
                                                format!("{total_lines} lines")
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(5.))
                                            .border_1()
                                            .border_color(cx.theme().border.opacity(0.6))
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("Ctrl+L"),
                                    )
                                    .child(
                                        div()
                                            .id("close-logs-sidebar")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(28.))
                                            .h(px(28.))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(cx.theme().secondary))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.toggle_logs_sidebar(Some(false), window, cx);
                                            }))
                                            .child(
                                                Icon::new(LucideIcon::X)
                                                    .size(px(15.))
                                                    .text_color(cx.theme().muted_foreground),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("live-logs-copy-btn")
                                    .rounded_full()
                                    .xsmall()
                                    .outline()
                                    .icon(LucideIcon::Copy)
                                    .label("Copy")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let report = this.build_diagnostics_report();
                                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                            report,
                                        ));
                                        this.show_toast("Logs copied to clipboard", cx);
                                    })),
                            )
                            .child(
                                Button::new("live-logs-save-btn")
                                    .rounded_full()
                                    .xsmall()
                                    .primary()
                                    .icon(LucideIcon::Download)
                                    .label("Save")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        match this.save_logs_to_file() {
                                            Ok(path) => {
                                                this.show_toast(
                                                    format!("Saved logs to {}", path.display()),
                                                    cx,
                                                );
                                            }
                                            Err(e) => {
                                                this.show_toast(e, cx);
                                            }
                                        }
                                    })),
                            )
                            .child(
                                Button::new("live-logs-clear-btn")
                                    .rounded_full()
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::Trash)
                                    .label("Clear")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        crate::clear_captured_logs();
                                        this.logs_sidebar_last_seq = crate::log_sequence();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("live-logs-bottom-btn")
                                    .rounded_full()
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::ChevronDown)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.logs_sidebar_stick_to_bottom = true;
                                        this.logs_sidebar_scroll_handle.scroll_to_bottom();
                                        cx.notify();
                                    })),
                            ),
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
                            .id("live-logs-scroll-list")
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .size_full()
                            .overflow_y_scroll()
                            .p_3()
                            .track_scroll(&self.logs_sidebar_scroll_handle)
                            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                                cx.stop_propagation();
                                let dy: f32 = ev.delta.pixel_delta(px(16.0)).y.into();
                                if dy > 0.5 {
                                    this.logs_sidebar_open_settle_frames = 0;
                                    this.logs_sidebar_stick_to_bottom = false;
                                } else if dy < -0.5 {
                                    let offset_y: f32 =
                                        (-this.logs_sidebar_scroll_handle.offset().y).into();
                                    let max_y: f32 =
                                        this.logs_sidebar_scroll_handle.max_offset().y.into();
                                    if offset_y >= (max_y - 48.0).max(0.0) {
                                        this.logs_sidebar_stick_to_bottom = true;
                                    }
                                }
                            }))
                            .when(visible_lines.is_empty(), |list| {
                                list.child(
                                    div()
                                        .py_6()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("No application logs captured yet."),
                                )
                            })
                            .children(visible_lines.into_iter().enumerate().map(|(i, line)| {
                                let line_color = if line.contains(" ERROR ") {
                                    rgb(0xf87171).into()
                                } else if line.contains(" WARN ") {
                                    rgb(0xfbbf24).into()
                                } else {
                                    cx.theme().foreground.opacity(0.88)
                                };
                                div()
                                    .id(SharedString::from(format!("live-log-line-{i}")))
                                    .w_full()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .hover(|s| s.bg(cx.theme().secondary.opacity(0.45)))
                                    .font_family(mono_font.clone())
                                    .text_xs()
                                    .line_height(px(17.))
                                    .text_color(line_color)
                                    .child(line)
                            })),
                    )
                    .when(self.show_scrollbars, |d| {
                        d.child(Scrollbar::vertical(&self.logs_sidebar_scroll_handle))
                    }),
            )
            .into_any_element()
    }

    fn render_quick_search_modal(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let target_p = if self.show_quick_search { 1.0_f32 } else { 0.0_f32 };
        let anim_p = gpui_kit::base::spring(
            "quick-search-modal-anim",
            target_p,
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );
        if anim_p <= 0.01 {
            return div().into_any_element();
        }
        let hidden = (1.0 - anim_p).clamp(0.0, 1.0);
        let top_pad = px(72.0 + 18.0 * hidden);
        let qs_bg = self.quick_search_bg;
        let qs_blur_on = self.quick_search_blur_enabled;
        let qs_blur_px = self.quick_search_blur_intensity;
        let qs_alpha = anim_p.clamp(0.0, 1.0);
        let qs_surface = match qs_bg {
            QuickSearchBg::Blurred => gpui_kit::Hsla::from(rgb(0x16161a)).opacity(0.68 * qs_alpha),
            QuickSearchBg::Translucent => cx.theme().popover.opacity(0.76 * qs_alpha),
            QuickSearchBg::Solid => cx.theme().popover.opacity(qs_alpha),
        };

        div()
            .id("quick-search-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_start()
            .justify_center()
            .pt(top_pad)
            .when(qs_blur_on, |d| {
                d.backdrop_blur(px(qs_blur_px * qs_alpha))
            })
            .bg(rgb(0x000000).opacity((if qs_blur_on { 0.45 } else { 0.62 }) * qs_alpha))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| {
                this.show_quick_search = false;
                this.focus_handle.focus(window, cx);
                cx.notify();
            }))
            .child(
                div()
                    .relative()
                    .w(px(620.))
                    .max_h(px(500.))
                    .rounded(px(18.))
                    .overflow_hidden()
                    .layer_scale(1.0 - 0.04 * hidden)
                    .opacity(qs_alpha)
                    .shadow_xl()
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(18.))
                            .when(qs_bg == QuickSearchBg::Blurred, |d| {
                                d.backdrop_blur(px(qs_blur_px * qs_alpha))
                                    .backdrop_saturate(1.4)
                            })
                            .bg(qs_surface),
                    )
                    .child(
                        div()
                            .id("quick-search-card")
                            .relative()
                            .flex()
                            .flex_col()
                            .w_full()
                            .max_h(px(500.))
                            .rounded(px(18.))
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_shrink_0()
                            .items_center()
                            .gap_2p5()
                            .px_4()
                            .h(px(52.))
                            .rounded_tl(px(18.))
                            .rounded_tr(px(18.))
                            .bg(rgb(0xffffff).opacity(0.045 * anim_p))
                            .border_b_1()
                            .border_color(rgb(0xffffff).opacity(0.08 * anim_p))
                            .child(
                                Icon::new(LucideIcon::Search)
                                    .size(px(18.))
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.quick_search_input).appearance(false)),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(6.))
                                    .bg(cx.theme().secondary)
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Esc"),
                            ),
                    )
                    .when(self.quick_search_loading && self.quick_search_results.is_empty(), |card| {
                        card.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .p_3()
                                .children((0..4).map(|i| render_compact_skeleton_row(i, false, cx))),
                        )
                    })
                    .when(!self.quick_search_results.is_empty(), |card| {
                        let current_query = self.quick_search_input.read(cx).value().trim().to_string();
                        card.child(
                            div()
                                .id("quick-search-results")
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .on_scroll(|_, _, cx| cx.stop_propagation())
                                .max_h(px(420.))
                                .p_2()
                                .gap_1()
                                .when(self.quick_search_loading, |list| {
                                    list.child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .px_3()
                                            .py_1()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(gpui_kit::component::spinner::Spinner::new())
                                            .child("Updating results…"),
                                    )
                                })
                                .children(self.quick_search_results.iter().take(12).map(|video| {
                                    let thumb = video
                                        .thumbnail_url
                                        .as_ref()
                                        .and_then(|u| self.thumbnails.get(u));
                                    let v = video.clone();
                                    let hover_c = self.video_hover_color(video);
                                    render_compact_video_row(
                                        "quick-search",
                                        video,
                                        thumb,
                                        false,
                                        hover_c,
                                        cx.listener(move |this, _, window, cx| {
                                            this.show_quick_search = false;
                                            this.focus_handle.focus(window, cx);
                                            this.open_video(v.clone(), window, cx);
                                        }),
                                        None,
                                        cx,
                                    )
                                }))
                                .when(!current_query.is_empty(), |list| {
                                    let q_open = current_query.clone();
                                    list.child(
                                        div()
                                            .id("quick-search-see-all")
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .px_3()
                                            .py_2()
                                            .mt_1()
                                            .rounded(px(10.))
                                            .cursor_pointer()
                                            .bg(cx.theme().secondary.opacity(0.45))
                                            .hover(|s| s.bg(cx.theme().secondary))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.show_quick_search = false;
                                                this.focus_handle.focus(window, cx);
                                                this.perform_search(q_open.clone(), cx);
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(Icon::new(LucideIcon::Search).size(px(14.)))
                                                    .child(format!("See all results for \"{current_query}\"")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Enter ↵"),
                                            ),
                                    )
                                }),
                        )
                    })
                    .when(
                        !self.quick_search_loading && self.quick_search_results.is_empty(),
                        |card| {
                            card.child(
                                div()
                                    .px_4()
                                    .py_5()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Type a query and press Enter to search YouTube from anywhere."),
                            )
                        },
                    ),
            ),
            )
            .into_any_element()
    }

    pub fn open_video_context_menu(
        &mut self,
        video: VideoSummary,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.video_context_menu = Some(VideoContextMenu {
            video,
            download_id: None,
            position,
        });
        cx.notify();
    }

    pub fn open_downloaded_video_context_menu(
        &mut self,
        video: VideoSummary,
        download_id: String,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.video_context_menu = Some(VideoContextMenu {
            video,
            download_id: Some(download_id),
            position,
        });
        cx.notify();
    }

    pub fn add_to_play_next(
        &mut self,
        video: VideoSummary,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.play_next_queue
            .retain(|v| v.video_id != video.video_id);
        self.play_next_queue.insert(0, video);
        self.show_toast("Added to Play Next", cx);
        cx.notify();
    }

    pub fn mark_not_interested(&mut self, video_id: String, cx: &mut Context<Self>) {
        if video_id.is_empty() {
            return;
        }
        self.hidden_video_ids.insert(video_id.clone());
        save_hidden_video_ids(&self.hidden_video_ids);
        self.feed_videos.retain(|v| v.video_id != video_id);
        self.subscriptions_videos.retain(|v| v.video_id != video_id);
        self.search_videos.retain(|v| v.video_id != video_id);
        self.quick_search_results.retain(|v| v.video_id != video_id);
        self.play_next_queue.retain(|v| v.video_id != video_id);
        if let Some(w) = &mut self.watch_data {
            w.related_videos.retain(|v| v.video_id != video_id);
        }
        self.show_toast("Marked as Not interested", cx);
        cx.notify();

        if self.account.is_some() {
            let source_video_id = match &self.route {
                Route::Watch(cur) if cur != &video_id => Some(cur.clone()),
                _ => None,
            };
            let yt = self.yt.clone();
            cx.spawn(async move |_, cx| {
                let _ = cx
                    .background_spawn(async move {
                        yt.mark_not_interested_blocking(video_id, source_video_id)
                    })
                    .await;
            })
            .detach();
        }
    }

    pub fn save_to_watch_later(&mut self, video_id: String, cx: &mut Context<Self>) {
        if self.account.is_none() {
            self.show_toast("Sign in to save videos to Watch Later", cx);
            return;
        }
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    yt.add_video_to_playlist_blocking("WL".to_string(), video_id)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(()) => app.show_toast("Saved to Watch Later", cx),
                    Err(e) => app.show_toast(format!("Watch Later failed: {e}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_video_context_menu(
        &self,
        menu: &VideoContextMenu,
        anim_p: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let vp = window.viewport_size();
        let vp_w: f32 = vp.width.into();
        let vp_h: f32 = vp.height.into();
        let raw_x: f32 = menu.position.x.into();
        let raw_y: f32 = menu.position.y.into();
        let menu_w = 210.0_f32;
        let menu_h = if menu.download_id.is_some() { 288.0_f32 } else { 248.0_f32 };
        let left = raw_x.clamp(8.0, (vp_w - menu_w - 8.0).max(8.0));
        let top = raw_y.clamp(8.0, (vp_h - menu_h - 8.0).max(8.0));

        let v_play_next = menu.video.clone();
        let v_watch_later = menu.video.video_id.clone();
        let v_save = menu.video.clone();
        let v_dl = menu.video.clone();
        let v_copy = menu.video.video_id.clone();
        let v_not_interested = menu.video.video_id.clone();
        let dl_delete_id = menu.download_id.clone();
        let glass = self.menu_glass_effect;
        let card_bg = if glass {
            cx.theme().popover.opacity(0.68)
        } else {
            cx.theme().popover
        };
        let hover_bg = if glass {
            cx.theme().secondary.opacity(0.65)
        } else {
            cx.theme().secondary
        };

        div()
            .id("video-context-backdrop")
            .absolute()
            .inset_0()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.video_context_menu = None;
                    this.focus_handle.focus(window, cx);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| {
                    this.video_context_menu = None;
                    this.focus_handle.focus(window, cx);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.video_context_menu = None;
                this.focus_handle.focus(window, cx);
                cx.stop_propagation();
                cx.notify();
            }))
            .child(
                div()
                    .id("video-context-menu")
                    .absolute()
                    .left(px(left))
                    .top(px(top - 6.0 + 6.0 * anim_p))
                    .opacity(anim_p)
                    .w(px(menu_w))
                    .p_1p5()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .rounded(px(14.))
                    .when(glass, |d| d.backdrop_blur(px(26.)).backdrop_saturate(1.4))
                    .bg(card_bg)
                    .shadow_xl()
                    .border_1()
                    .border_color(cx.theme().border.opacity(if glass { 0.35 } else { 0.8 }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .id("ctx-play-next")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .px_2p5()
                            .py_2()
                            .rounded(px(9.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.video_context_menu = None;
                                this.add_to_play_next(v_play_next.clone(), window, cx);
                            }))
                            .child(
                                Icon::new(LucideIcon::SkipForward)
                                    .size(px(15.))
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(cx.theme().foreground)
                                    .child("Play next"),
                            ),
                    )
                    .child(
                        div()
                            .id("ctx-watch-later")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .px_2p5()
                            .py_2()
                            .rounded(px(9.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.video_context_menu = None;
                                this.save_to_watch_later(v_watch_later.clone(), cx);
                            }))
                            .child(
                                Icon::new(LucideIcon::Clock)
                                    .size(px(15.))
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(cx.theme().foreground)
                                    .child("Save to Watch Later"),
                            ),
                    )
                    .child(
                        div()
                            .id("ctx-save-playlist")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .px_2p5()
                            .py_2()
                            .rounded(px(9.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.video_context_menu = None;
                                this.open_save_playlist_modal(
                                    v_save.video_id.clone(),
                                    window,
                                    cx,
                                );
                            }))
                            .child(
                                Icon::new(LucideIcon::Bookmark)
                                    .size(px(15.))
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(cx.theme().foreground)
                                    .child("Save to playlist"),
                            ),
                    )
                    .child(
                        div()
                            .id("ctx-download")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .px_2p5()
                            .py_2()
                            .rounded(px(9.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.video_context_menu = None;
                                this.open_download_modal(v_dl.clone(), cx);
                            }))
                            .child(
                                Icon::new(LucideIcon::Download)
                                    .size(px(15.))
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(cx.theme().foreground)
                                    .child("Download"),
                            ),
                    )
                    .child(
                        div()
                            .id("ctx-copy-link")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .px_2p5()
                            .py_2()
                            .rounded(px(9.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.video_context_menu = None;
                                let url = format!("https://www.youtube.com/watch?v={v_copy}");
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(url));
                                this.show_toast("Video link copied", cx);
                                cx.notify();
                            }))
                            .child(
                                Icon::new(LucideIcon::Share2)
                                    .size(px(15.))
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(cx.theme().foreground)
                                    .child("Copy link"),
                            ),
                    )
                    .child(
                        div()
                            .id("ctx-not-interested")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .px_2p5()
                            .py_2()
                            .rounded(px(9.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.video_context_menu = None;
                                this.mark_not_interested(v_not_interested.clone(), cx);
                            }))
                            .child(
                                Icon::new(LucideIcon::EyeOff)
                                    .size(px(15.))
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(cx.theme().foreground)
                                    .child("Not interested"),
                            ),
                    )
                    .when_some(dl_delete_id, |m, del_id| {
                        m.child(
                            div()
                                .id("ctx-delete-download")
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2p5()
                                .px_2p5()
                                .py_2()
                                .rounded(px(9.))
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.video_context_menu = None;
                                    this.request_delete_download(&del_id, cx);
                                }))
                                .child(
                                    Icon::new(LucideIcon::Trash)
                                        .size(px(15.))
                                        .text_color(cx.theme().danger),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(cx.theme().danger)
                                        .child("Delete download"),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }

    pub fn open_save_playlist_modal(
        &mut self,
        video_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_playlist_video_id = Some(video_id);
        self.show_save_playlist_modal = true;
        self.playlists_error = None;
        self.new_playlist_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        if self.account.is_some() {
            if self.user_playlists.is_empty() {
                self.playlists_loading = true;
            }
            cx.notify();
            let yt = self.yt.clone();
            let acc_id = self.active_account_id.clone();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_spawn(async move { yt.fetch_user_playlists_blocking() })
                    .await;
                this.update(cx, |app, cx| {
                    app.playlists_loading = false;
                    match res {
                        Ok(list) => {
                            for pl in &list {
                                if let Some(u) = &pl.thumbnail_url {
                                    app.enqueue_playlist_image(u.clone(), cx);
                                }
                            }
                            save_playlists_cache(acc_id.as_deref(), &list);
                            app.user_playlists = list;
                        }
                        Err(e) => {
                            if app.user_playlists.is_empty() {
                                app.playlists_error = Some(e.to_string());
                            }
                        }
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        } else {
            cx.notify();
        }
    }

    pub fn add_to_existing_playlist(
        &mut self,
        playlist_id: String,
        playlist_title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(video_id) = self.save_playlist_video_id.clone() else {
            return;
        };
        if self.saving_playlist {
            return;
        }
        self.saving_playlist = true;
        cx.notify();

        let yt = self.yt.clone();
        let pid = playlist_id.clone();
        let pid_save = playlist_id;
        let vid_save = video_id.clone();
        let ptitle = playlist_title.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.add_video_to_playlist_blocking(pid, video_id) })
                .await;
            this.update_in(cx, |app, _window, cx| {
                app.saving_playlist = false;
                match res {
                    Ok(()) => {
                        app.saved_video_playlists
                            .entry(vid_save)
                            .or_default()
                            .insert(pid_save);
                        app.show_save_playlist_modal = false;
                        app.show_toast(format!("Saved to {ptitle}"), cx);
                    }
                    Err(e) => {
                        app.playlists_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn create_and_save_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(video_id) = self.save_playlist_video_id.clone() else {
            return;
        };
        let title = self.new_playlist_input.read(cx).value().trim().to_string();
        if title.is_empty() || self.saving_playlist {
            return;
        }
        self.saving_playlist = true;
        self.playlists_error = None;
        cx.notify();

        let yt = self.yt.clone();
        let t = title.clone();
        let vid_save = video_id.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.create_playlist_with_video_blocking(t, video_id) })
                .await;
            this.update_in(cx, |app, _window, cx| {
                app.saving_playlist = false;
                match res {
                    Ok(new_id) => {
                        if !new_id.is_empty() {
                            app.saved_video_playlists
                                .entry(vid_save)
                                .or_default()
                                .insert(new_id.clone());
                            app.user_playlists.insert(
                                0,
                                PlaylistSummary {
                                    id: new_id,
                                    title: title.clone(),
                                    video_count: Some(1),
                                    thumbnail_url: None,
                                },
                            );
                        }
                        app.show_save_playlist_modal = false;
                        app.show_toast(format!("Created & saved to {title}"), cx);
                    }
                    Err(e) => {
                        app.playlists_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn render_save_playlist_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_signed_in = self.account.is_some();
        div()
            .id("save-playlist-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x000000).opacity(0.68))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_save_playlist_modal = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("save-playlist-card")
                    .flex()
                    .flex_col()
                    .w(px(380.))
                    .max_h(px(460.))
                    .p_4()
                    .gap_3()
                    .rounded(px(16.))
                    .bg(cx.theme().popover)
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
                                    .text_base()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child("Save to playlist"),
                            )
                            .child(
                                div()
                                    .id("save-playlist-close")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(cx.theme().secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_save_playlist_modal = false;
                                        cx.notify();
                                    }))
                                    .child(
                                        Icon::new(LucideIcon::X)
                                            .size(px(16.))
                                            .text_color(cx.theme().foreground),
                                    ),
                            ),
                    )
                    .when(!is_signed_in, |card| {
                        card.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .py_4()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Sign in to your YouTube account to save videos to playlists."),
                                )
                                .child(
                                    Button::new("save-playlist-signin")
                                        .primary()
                                        .small()
                                        .label("Sign in with YouTube")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_save_playlist_modal = false;
                                            this.start_webview_login(cx);
                                        })),
                                ),
                        )
                    })
                    .when(is_signed_in, |card| {
                        card.when_some(self.playlists_error.clone(), |c, err| {
                            c.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().danger)
                                    .child(err),
                            )
                        })
                        .when(self.playlists_loading, |c| {
                            c.child(
                                div()
                                    .py_4()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Loading playlists..."),
                            )
                        })
                        .when(!self.playlists_loading, |c| {
                            c.child(
                                div()
                                    .id("save-playlist-list")
                                    .flex()
                                    .flex_col()
                                    .max_h(px(220.))
                                    .overflow_y_scroll()
                                    .on_scroll(|_, _, cx| cx.stop_propagation())
                                    .gap_1()
                                    .when(self.user_playlists.is_empty(), |l| {
                                        l.child(
                                            div()
                                                .py_2()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("No playlists found. Create one below."),
                                        )
                                    })
                                    .children(self.user_playlists.iter().enumerate().map(|(i, pl)| {
                                        let pid = pl.id.clone();
                                        let ptitle = pl.title.clone();
                                        let already_saved = self
                                            .save_playlist_video_id
                                            .as_ref()
                                            .and_then(|vid| self.saved_video_playlists.get(vid))
                                            .is_some_and(|set| set.contains(&pid));
                                        div()
                                            .id(SharedString::from(format!("pl-row-{i}")))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .px_3()
                                            .py_2()
                                            .rounded(px(10.))
                                            .cursor_pointer()
                                            .when(already_saved, |s| s.bg(cx.theme().secondary.opacity(0.6)))
                                            .hover(|s| s.bg(cx.theme().secondary))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.add_to_existing_playlist(
                                                    pid.clone(),
                                                    ptitle.clone(),
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .child({
                                                let thumb = pl
                                                    .thumbnail_url
                                                    .as_ref()
                                                    .and_then(|u| self.thumbnails.get(u))
                                                    .cloned();
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2p5()
                                                    .min_w_0()
                                                    .flex_1()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .w(px(48.))
                                                            .h(px(28.))
                                                            .flex_shrink_0()
                                                            .rounded(px(6.))
                                                            .overflow_hidden()
                                                            .bg(cx.theme().secondary)
                                                            .when_some(thumb, |box_d, frame| {
                                                                box_d.child(
                                                                    img(frame)
                                                                        .size_full()
                                                                        .object_fit(ObjectFit::Cover),
                                                                )
                                                            })
                                                            .when(
                                                                pl.thumbnail_url
                                                                    .as_ref()
                                                                    .and_then(|u| self.thumbnails.get(u))
                                                                    .is_none(),
                                                                |box_d| {
                                                                    box_d.child(
                                                                        Icon::new(LucideIcon::ListVideo)
                                                                            .size(px(14.))
                                                                            .text_color(cx.theme().muted_foreground),
                                                                    )
                                                                },
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_medium()
                                                            .text_color(cx.theme().foreground)
                                                            .truncate()
                                                            .child(pl.title.clone()),
                                                    )
                                            })
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2()
                                                    .flex_shrink_0()
                                                    .when_some(pl.video_count, |r, cnt| {
                                                        r.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .child(format!("{cnt}")),
                                                        )
                                                    })
                                                    .when(already_saved, |r| {
                                                        r.child(
                                                            Icon::new(LucideIcon::Check)
                                                                .size(px(15.))
                                                                .text_color(cx.theme().primary),
                                                        )
                                                    }),
                                            )
                                    })),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .pt_2()
                                .border_t_1()
                                .border_color(cx.theme().border.opacity(0.5))
                                .child(
                                    div()
                                        .flex_1()
                                        .px_2p5()
                                        .py_1()
                                        .rounded_full()
                                        .bg(cx.theme().secondary.opacity(0.6))
                                        .child(Input::new(&self.new_playlist_input).appearance(false)),
                                )
                                .child(
                                    Button::new("save-playlist-create")
                                        .primary()
                                        .small()
                                        .loading(self.saving_playlist)
                                        .label("Create")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.create_and_save_playlist(window, cx);
                                        })),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_miniplayer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some((from_x, from_y, to_x, to_y, started)) = self.miniplayer_snap_anim {
            let t = (started.elapsed().as_secs_f32() / 0.28).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(3);
            self.miniplayer_pos = Some(point(
                px(from_x + (to_x - from_x) * ease),
                px(from_y + (to_y - from_y) * ease),
            ));
            if t < 1.0 {
                window.request_animation_frame();
            } else {
                self.miniplayer_snap_anim = None;
            }
        }
        let snap = self.player.snapshot();
        let mini_play_pop = pop_icon_scale("mini-play-pop", snap.is_playing, window, cx);
        let mini_mute_pop = pop_icon_scale("mini-mute-pop", snap.muted, window, cx);
        let vp = window.viewport_size();
        let vp_w: f32 = vp.width.into();
        let vp_h: f32 = vp.height.into();
        let card_w = self.miniplayer_width.clamp(260.0, (vp_w - 32.0).max(260.0));
        let preview_h = (card_w * (9.0 / 16.0)).round();
        let card_h = preview_h + 52.0;

        let pos = self.miniplayer_pos.unwrap_or_else(|| {
            point(px((vp_w - card_w - 20.0).max(16.0)), px((vp_h - card_h - 20.0).max(64.0)))
        });
        let cur_x: f32 = pos.x.into();
        let cur_y: f32 = pos.y.into();

        let title = self
            .miniplayer_video
            .as_ref()
            .map(|v| v.title.clone())
            .unwrap_or_else(|| "Playing video".to_string());
        let pos_str = format_duration(snap.position_secs);
        let dur_str = format_duration(snap.duration_secs);
        let progress = if snap.duration_secs > 0.0 {
            (snap.position_secs / snap.duration_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        div()
            .id("miniplayer-card")
            .relative()
            .absolute()
            .left(px(cur_x.clamp(12.0, (vp_w - card_w - 12.0).max(12.0))))
            .top(px(cur_y.clamp(68.0, (vp_h - card_h - 12.0).max(68.0))))
            .w(px(card_w))
            .max_w(px(card_w))
            .flex()
            .flex_col()
            .rounded(px(14.))
            .overflow_hidden()
            .bg(cx.theme().popover)
            .shadow_xl()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                    this.miniplayer_snap_anim = None;
                    let cur = this.miniplayer_pos.unwrap_or(point(px(cur_x), px(cur_y)));
                    this.miniplayer_drag_offset = Some(point(ev.position.x - cur.x, ev.position.y - cur.y));
                    this.miniplayer_drag_start = Some(ev.position);
                    this.miniplayer_dragged = false;
                    cx.stop_propagation();
                }),
            )
            // Video preview (click to pause/play)
            .child(
                div()
                    .id("miniplayer-preview-click")
                    .relative()
                    .flex_shrink_0()
                    .w_full()
                    .h(px(preview_h))
                    .rounded_t(px(14.))
                    .overflow_hidden()
                    .cursor_pointer()
                    .bg(rgb(0x0f0f0f))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.miniplayer_dragged {
                            this.player.toggle_play();
                            cx.notify();
                        }
                    }))
                    .when_some(snap.frame.clone(), |this, frame| {
                        this.child(
                            img(frame)
                                .size_full()
                                .rounded_t(px(14.))
                                .object_fit(ObjectFit::Cover),
                        )
                    })
                    .child(
                        div()
                            .id("miniplayer-expand")
                            .absolute()
                            .top_2()
                            .left_2()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded_full()
                            .bg(rgb(0x000000).opacity(0.65))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x000000).opacity(0.85)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.expand_miniplayer(cx);
                            }))
                            .child(
                                Icon::new(LucideIcon::Maximize)
                                    .size(px(15.))
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(
                        div()
                            .id("miniplayer-close")
                            .absolute()
                            .top_2()
                            .right_2()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded_full()
                            .bg(rgb(0x000000).opacity(0.65))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0xff0033).opacity(0.9)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_miniplayer(cx);
                            }))
                            .child(
                                Icon::new(LucideIcon::X)
                                    .size(px(15.))
                                    .text_color(rgb(0xffffff)),
                            ),
                    ),
            )
            // Mini controls bar
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .w_full()
                    .overflow_hidden()
                    .gap_1p5()
                    .px_2p5()
                    .py_2()
                    .child(
                        div()
                            .id("miniplayer-play-pause")
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().secondary))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player.toggle_play();
                                cx.notify();
                            }))
                            .child(
                                Icon::new(if snap.is_playing {
                                    LucideIcon::Pause
                                } else {
                                    LucideIcon::Play
                                })
                                .size(px(16.0 * mini_play_pop))
                                .text_color(cx.theme().foreground),
                            ),
                    )
                    .child(
                        div()
                            .id("miniplayer-mute")
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().secondary))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let m = this.player.snapshot().muted;
                                this.set_and_save_mute(!m);
                                cx.notify();
                            }))
                            .child(
                                Icon::new(if snap.muted {
                                    LucideIcon::VolumeX
                                } else {
                                    LucideIcon::Volume2
                                })
                                .size(px(16.0 * mini_mute_pop))
                                .text_color(cx.theme().foreground),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .truncate()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(format!("{pos_str} / {dur_str}")),
                            ),
                    ),
            )
            // Thin bottom progress bar (caged inside rounded card) + corner resize handle
            .child(
                div()
                    .w_full()
                    .px_2p5()
                    .pb_2()
                    .child(
                        div()
                            .w_full()
                            .h(px(3.))
                            .rounded_full()
                            .overflow_hidden()
                            .bg(cx.theme().secondary)
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .w(relative(progress))
                                    .bg(rgb(0xff0033)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("miniplayer-resize-handle")
                    .absolute()
                    .bottom_0()
                    .right_0()
                    .w(px(14.))
                    .h(px(14.))
                    .cursor_nwse_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                            this.resizing_miniplayer = true;
                            this.miniplayer_resize_start_x = ev.position.x.into();
                            this.miniplayer_resize_start_w = card_w;
                            this.miniplayer_drag_offset = None;
                            cx.stop_propagation();
                        }),
                    ),
            )
            .into_any_element()
    }

    fn render_settings_page(&mut self, anim_p: f32, cx: &mut Context<Self>) -> AnyElement {
        if self.github_profile.is_none() && !self.github_profile_loading {
            self.fetch_github_profile(cx);
        }
        let gh_profile = self.github_profile.clone();
        let gh_loading = self.github_profile_loading;
        let gh_avatar = gh_profile
            .as_ref()
            .and_then(|p| p.avatar_url.as_ref())
            .and_then(|u| self.thumbnails.get(u))
            .cloned();
        let app_entity = cx.entity();
        let account_app = app_entity.clone();
        let theme_app = app_entity.clone();
        let scale_app = app_entity.clone();
        let player_bg_read = app_entity.clone();
        let player_bg_write = app_entity.clone();
        let qual_pref_read = app_entity.clone();
        let qual_pref_write = app_entity.clone();
        let resolver_read = app_entity.clone();
        let resolver_write = app_entity.clone();
        let cc_read = app_entity.clone();
        let cc_write = app_entity.clone();
        let sb_read = app_entity.clone();
        let sb_write = app_entity.clone();
        let create_read = app_entity.clone();
        let create_write = app_entity.clone();
        let notif_read = app_entity.clone();
        let notif_write = app_entity.clone();
        let scroll_read = app_entity.clone();
        let scroll_write = app_entity.clone();
        let menu_glass_read = app_entity.clone();
        let menu_glass_write = app_entity.clone();
        let qs_bg_read = app_entity.clone();
        let qs_bg_write = app_entity.clone();
        let logo_trig_read = app_entity.clone();
        let logo_trig_write = app_entity.clone();
        let dl_dir_read = app_entity.clone();
        let dl_dir_write = app_entity.clone();
        let dl_layout_read = app_entity.clone();
        let dl_layout_write = app_entity.clone();
        let ytdlp_dl_read = app_entity.clone();
        let ytdlp_dl_write = app_entity.clone();

        let settings_el = Settings::new("rustytube-settings")
            .with_group_variant(GroupBoxVariant::Outline)
            .pages([
                SettingPage::new("Account")
                    .icon(LucideIcon::User)
                    .default_open(true)
                    .resettable(false)
                    .description("Manage your YouTube sign-in session and account cookies.")
                    .group(
                        SettingGroup::new()
                            .title("YouTube Session")
                            .item(SettingItem::render(move |_, _, cx| {
                                let app = account_app.read(cx);
                                let is_signed_in = app.account.is_some();
                                let account_name = app
                                    .account
                                    .as_ref()
                                    .map(|a| a.name.clone())
                                    .unwrap_or_else(|| "Not signed in".to_string());
                                let login_in_progress = app.login_in_progress;
                                let login_error = app.login_error.clone();
                                let btn_app = account_app.clone();

                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .w_full()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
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
                                                            .text_sm()
                                                            .font_medium()
                                                            .text_color(cx.theme().foreground)
                                                            .child(if is_signed_in {
                                                                format!("Signed in as {account_name}")
                                                            } else {
                                                                "Not signed in".to_string()
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child("Sign in via WebView to load personalized feeds, playlists, and notifications."),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2()
                                                    .when(!is_signed_in, |row| {
                                                        row.child(
                                                            Button::new("settings-login")
                                                                .primary()
                                                                .small()
                                                                .loading(login_in_progress)
                                                                .icon(LucideIcon::User)
                                                                .label(if login_in_progress {
                                                                    "Signing in..."
                                                                } else {
                                                                    "Sign in with YouTube"
                                                                })
                                                                .on_click({
                                                                    let b = btn_app.clone();
                                                                    move |_, _, cx| {
                                                                        b.update(cx, |this, cx| {
                                                                            this.start_webview_login(cx);
                                                                        });
                                                                    }
                                                                }),
                                                        )
                                                    })
                                                    .when(is_signed_in, |row| {
                                                        row.child(
                                                            Button::new("settings-add-account")
                                                                .outline()
                                                                .small()
                                                                .loading(login_in_progress)
                                                                .icon(LucideIcon::Plus)
                                                                .label("Add Account")
                                                                .on_click({
                                                                    let b = btn_app.clone();
                                                                    move |_, _, cx| {
                                                                        b.update(cx, |this, cx| {
                                                                            this.start_add_account_login(cx);
                                                                        });
                                                                    }
                                                                }),
                                                        )
                                                        .child(
                                                            Button::new("settings-logout")
                                                                .outline()
                                                                .small()
                                                                .label("Sign out")
                                                                .on_click({
                                                                    let b = btn_app.clone();
                                                                    move |_, _, cx| {
                                                                        b.update(cx, |this, cx| {
                                                                            this.sign_out(cx);
                                                                        });
                                                                    }
                                                                }),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .when_some(login_error, |this, err| {
                                        this.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().danger)
                                                .child(err),
                                        )
                                    })
                            })),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Saved Accounts")
                            .item(SettingItem::render({
                                let acc_list_app = app_entity.clone();
                                move |_, _, cx| {
                                    let app = acc_list_app.read(cx);
                                    let accounts = app.saved_accounts.clone();
                                    let active_id = app.active_account_id.clone();
                                    if accounts.is_empty() {
                                        return div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("No saved accounts yet. Sign in to add your first account.")
                                            .into_any_element();
                                    }
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .w_full()
                                        .children(accounts.into_iter().enumerate().map(|(idx, acc)| {
                                            let is_active = active_id.as_deref() == Some(acc.id.as_str());
                                            let av = acc
                                                .avatar_url
                                                .as_ref()
                                                .and_then(|u| app.thumbnails.get(u))
                                                .cloned();
                                            let init = acc
                                                .name
                                                .chars()
                                                .next()
                                                .map(|c| c.to_uppercase().to_string())
                                                .unwrap_or_else(|| "U".to_string());
                                            let switch_app = acc_list_app.clone();
                                            let rem_app = acc_list_app.clone();
                                            let switch_id = acc.id.clone();
                                            let rem_id = acc.id.clone();
                                            let rem_name = acc.name.clone();
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap_3()
                                                .p_2()
                                                .rounded(px(10.))
                                                .bg(cx.theme().secondary.opacity(if is_active { 0.6 } else { 0.3 }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_2p5()
                                                        .child(crate::app::cards::render_avatar(av.as_ref(), &init, 32.0, cx))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .child(
                                                                    div()
                                                                        .text_sm()
                                                                        .font_medium()
                                                                        .text_color(cx.theme().foreground)
                                                                        .child(acc.name),
                                                                )
                                                                .when(is_active, |c| {
                                                                    c.child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(cx.theme().muted_foreground)
                                                                            .child("Active session"),
                                                                    )
                                                                }),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .when(!is_active, |r| {
                                                            r.child(
                                                                Button::new(SharedString::from(format!("acc-switch-{idx}")))
                                                                    .primary()
                                                                    .xsmall()
                                                                    .label("Switch")
                                                                    .on_click(move |_, _, cx| {
                                                                        switch_app.update(cx, |this, cx| {
                                                                            this.switch_account(switch_id.clone(), cx);
                                                                        });
                                                                    }),
                                                            )
                                                        })
                                                        .child(
                                                            Button::new(SharedString::from(format!("acc-del-{idx}")))
                                                                .ghost()
                                                                .xsmall()
                                                                .icon(LucideIcon::LogOut)
                                                                .on_click(move |_, _, cx| {
                                                                    rem_app.update(cx, |this, cx| {
                                                                        this.confirm_logout_account =
                                                                            Some((rem_id.clone(), rem_name.clone()));
                                                                        cx.notify();
                                                                    });
                                                                }),
                                                        ),
                                                )
                                        }))
                                        .into_any_element()
                                }
                            })),
                    ),
                SettingPage::new("Appearance")
                    .icon(LucideIcon::Sun)
                    .resettable(false)
                    .description("Customize theme mode and global UI scaling.")
                    .group(
                        SettingGroup::new()
                            .title("Theme & Scale")
                            .item(SettingItem::render(move |_, _, cx| {
                                let is_dark = cx.theme().mode.is_dark();
                                let _ = &theme_app;
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .w_full()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_medium()
                                                    .text_color(cx.theme().foreground)
                                                    .child("Color Theme"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Switch between Dark and Light mode"),
                                            ),
                                    )
                                    .child(
                                        Button::new("settings-toggle-theme")
                                            .outline()
                                            .small()
                                            .icon(if is_dark {
                                                LucideIcon::Sun
                                            } else {
                                                LucideIcon::Moon
                                            })
                                            .label(if is_dark {
                                                "Switch to Light"
                                            } else {
                                                "Switch to Dark"
                                            })
                                            .on_click(|_, window, cx| {
                                                let next = if cx.theme().mode.is_dark() {
                                                    save_string_setting("theme_mode", "light");
                                                    ThemeMode::Light
                                                } else {
                                                    save_string_setting("theme_mode", "dark");
                                                    ThemeMode::Dark
                                                };
                                                Theme::change(next, Some(window), cx);
                                            }),
                                    )
                            }))
                            .item(
                                SettingItem::new(
                                    "Dynamic Hover Color",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).dynamic_hover_color
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("dynamic_hover_color", val);
                                                w.update(cx, |this, cx| {
                                                    this.dynamic_hover_color = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Extract a lighter accent color from each video thumbnail for hover highlights."),
                            )
                            .item(
                                SettingItem::new(
                                    "Animated Vector Icons",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).animated_icons
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("animated_icons", val);
                                                set_animated_icons_enabled(val);
                                                w.update(cx, |this, cx| {
                                                    this.animated_icons = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Animate vector icons with spring pop transitions across the app."),
                            )
                            .item(SettingItem::render(move |_, _, cx| {
                                let cur_scale = scale_app.read(cx).ui_scale;
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .w_full()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_medium()
                                                    .text_color(cx.theme().foreground)
                                                    .child("UI Scale"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(format!(
                                                        "Current scale: {}%",
                                                        (cur_scale * 100.0).round() as i32
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .children([0.85_f32, 1.0, 1.15, 1.25].into_iter().enumerate().map(|(i, scale)| {
                                                let active = (cur_scale - scale).abs() < 0.02;
                                                let label = format!("{}%", (scale * 100.0).round() as i32);
                                                let app_c = scale_app.clone();
                                                Button::new(SharedString::from(format!("ui-scale-{i}")))
                                                    .rounded_full()
                                                    .xsmall()
                                                    .when(active, |b| b.primary())
                                                    .when(!active, |b| b.outline())
                                                    .label(label)
                                                    .on_click(move |_, window, cx| {
                                                        save_f32_setting("ui_scale", scale);
                                                        app_c.update(cx, |this, cx| {
                                                            this.ui_scale = scale;
                                                            window.set_rem_size(px(16.0 * scale));
                                                            cx.notify();
                                                        });
                                                    })
                                            })),
                                    )
                            })),
                    ),
                SettingPage::new("Player")
                    .icon(LucideIcon::Play)
                    .description("Configure video player overlay appearance and playback defaults.")
                    .group(
                        SettingGroup::new()
                            .title("Player Controls")
                            .item(
                                SettingItem::new(
                                    "Playback Quality",
                                    SettingField::dropdown(
                                        vec![
                                            ("auto".into(), "Auto (Adaptive)".into()),
                                            ("1080".into(), "1080p".into()),
                                            ("720".into(), "720p".into()),
                                            ("480".into(), "480p".into()),
                                            ("360".into(), "360p".into()),
                                        ],
                                        move |cx| qual_pref_read.read(cx).default_quality_pref.clone().into(),
                                        move |val, cx| {
                                            save_string_setting("default_quality_pref", val.as_ref());
                                            qual_pref_write.update(cx, |this, cx| {
                                                this.default_quality_pref = val.to_string();
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value("auto"),
                                )
                                .description("Auto adjusts quality based on buffering/network for smooth playback."),
                            )
                            .item(
                                SettingItem::new(
                                    "Stream Resolver",
                                    SettingField::dropdown(
                                        vec![
                                            ("hybrid".into(), "Hybrid (Recommended)".into()),
                                            ("ytdlp".into(), "yt-dlp Only".into()),
                                            ("innertube".into(), "InnerTube Only".into()),
                                        ],
                                        move |cx| resolver_read.read(cx).stream_resolver_mode.as_setting().into(),
                                        move |val, cx| {
                                            let next = StreamResolverMode::from_setting(val.as_ref());
                                            save_string_setting("stream_resolver_mode", next.as_setting());
                                            resolver_write.update(cx, |this, cx| {
                                                this.stream_resolver_mode = next;
                                                this.yt.set_stream_resolver_mode(next);
                                                if next == StreamResolverMode::YtdlpOnly && !this.ytdlp_installed {
                                                    this.show_toast(
                                                        "yt-dlp Only selected, but yt-dlp is not installed yet",
                                                        cx,
                                                    );
                                                }
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value("hybrid"),
                                )
                                .description("Hybrid uses fast native InnerTube and auto-switches to yt-dlp on 403s. Pick yt-dlp Only or InnerTube Only if one breaks."),
                            )
                            .item(
                                SettingItem::new(
                                    "Player UI Background",
                                    SettingField::dropdown(
                                        vec![
                                            ("solid".into(), "Solid (Theme)".into()),
                                            ("glass".into(), "Glass".into()),
                                            ("none".into(), "None (No Pill)".into()),
                                        ],
                                        move |cx| match player_bg_read.read(cx).player_ui_bg {
                                            PlayerUiBg::Solid => "solid".into(),
                                            PlayerUiBg::Glass => "glass".into(),
                                            PlayerUiBg::None => "none".into(),
                                        },
                                        move |val, cx| {
                                            let next = match val.as_ref() {
                                                "glass" => PlayerUiBg::Glass,
                                                "none" => PlayerUiBg::None,
                                                _ => PlayerUiBg::Solid,
                                            };
                                            save_string_setting("player_ui_bg", val.as_ref());
                                            player_bg_write.update(cx, |this, cx| {
                                                this.player_ui_bg = next;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value("solid"),
                                )
                                .description("Choose solid theme-colored pills, translucent glass, or no background pill."),
                            )
                            .item(
                                SettingItem::new(
                                    "SponsorBlock",
                                    SettingField::switch(
                                        {
                                            let app_r = app_entity.clone();
                                            move |cx| app_r.read(cx).sponsorblock_enabled
                                        },
                                        {
                                            let app_w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("sponsorblock_enabled", val);
                                                app_w.update(cx, |this, cx| {
                                                    this.sponsorblock_enabled = val;
                                                    if !val {
                                                        this.sponsor_skip_notice = None;
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Automatically skip sponsored segments, intros, outros, and self-promotions with colored timeline markers."),
                            )
                            .item(
                                SettingItem::new(
                                    "Auto-Hide Player Controls",
                                    SettingField::switch(
                                        {
                                            let app_r = app_entity.clone();
                                            move |cx| app_r.read(cx).auto_hide_controls
                                        },
                                        {
                                            let app_w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("auto_hide_controls", val);
                                                app_w.update(cx, |this, cx| {
                                                    this.auto_hide_controls = val;
                                                    if !val {
                                                        this.controls_auto_hidden = false;
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Automatically hide player controls while video is playing."),
                            )
                            .item(SettingItem::render({
                                let delay_app = app_entity.clone();
                                move |_, _, cx| {
                                    let cur_delay = delay_app.read(cx).auto_hide_delay_secs;
                                    let slider = delay_app.read(cx).auto_hide_slider.clone();
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Auto-Hide Delay"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!(
                                                            "Hide controls after {:.1}s of inactivity",
                                                            cur_delay
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w(px(180.))
                                                .child(gpui_kit::component::slider::Slider::new(&slider)),
                                        )
                                }
                            }))
                            .item(
                                SettingItem::new(
                                    "Subtitle Position",
                                    SettingField::dropdown(
                                        vec![
                                            ("bottom".into(), "Bottom".into()),
                                            ("middle".into(), "Center".into()),
                                            ("top".into(), "Top".into()),
                                        ],
                                        {
                                            let pos_r = app_entity.clone();
                                            move |cx| pos_r.read(cx).subtitle_position.clone().into()
                                        },
                                        {
                                            let pos_w = app_entity.clone();
                                            move |val, cx| {
                                                save_string_setting("subtitle_position", val.as_ref());
                                                pos_w.update(cx, |this, cx| {
                                                    this.subtitle_position = val.to_string();
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value("bottom"),
                                )
                                .description("Choose where live subtitles appear on the video player."),
                            )
                            .item(
                                SettingItem::new(
                                    "Selectable Text (Description & Comments)",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).selectable_player_text
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("selectable_player_text", val);
                                                w.update(cx, |this, cx| {
                                                    this.selectable_player_text = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Allow selecting and copying text in video descriptions, comments, and replies."),
                            )
                            .item(
                                SettingItem::new(
                                    "Live Chat",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).live_chat_enabled
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("live_chat_enabled", val);
                                                w.update(cx, |this, cx| {
                                                    this.live_chat_enabled = val;
                                                    if !val {
                                                        this.stop_live_chat();
                                                    } else if let Route::Watch(vid) = this.route.clone() {
                                                        if this
                                                            .watch_data
                                                            .as_ref()
                                                            .is_some_and(|w| w.detail.is_live)
                                                        {
                                                            this.start_live_chat(vid, cx);
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Show Live Chat on live streams and poll for new messages. Turn off to save network and CPU."),
                            ),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Subtitles")
                            .item(
                                SettingItem::new(
                                    "Captions Enabled",
                                    SettingField::switch(
                                        move |cx| cc_read.read(cx).captions_enabled,
                                        move |val, cx| {
                                            save_bool_setting("captions_enabled", val);
                                            cc_write.update(cx, |this, cx| {
                                                this.captions_enabled = val;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Show timed subtitles/captions when available."),
                            )
                            .item(SettingItem::render({
                                let sz_app = app_entity.clone();
                                move |_, _, cx| {
                                    let cur_sz = sz_app.read(cx).subtitle_font_size;
                                    let slider = sz_app.read(cx).subtitle_size_slider.clone();
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Subtitle Size"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!("Font size: {:.0}px", cur_sz)),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w(px(180.))
                                                .child(gpui_kit::component::slider::Slider::new(&slider)),
                                        )
                                }
                            }))
                            .item(
                                SettingItem::new(
                                    "Subtitle Background",
                                    SettingField::switch(
                                        {
                                            let app_r = app_entity.clone();
                                            move |cx| app_r.read(cx).subtitle_bg_enabled
                                        },
                                        {
                                            let app_w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("subtitle_bg_enabled", val);
                                                app_w.update(cx, |this, cx| {
                                                    this.subtitle_bg_enabled = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Show a dark backdrop box behind subtitle text."),
                            )
                            .item(SettingItem::render({
                                let op_app = app_entity.clone();
                                move |_, _, cx| {
                                    let cur_op = op_app.read(cx).subtitle_bg_opacity;
                                    let slider = op_app.read(cx).subtitle_opacity_slider.clone();
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Background Opacity"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!(
                                                            "Opacity: {}%",
                                                            (cur_op * 100.0).round() as i32
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w(px(180.))
                                                .child(gpui_kit::component::slider::Slider::new(&slider)),
                                        )
                                }
                            }))
                            .item(
                                SettingItem::new(
                                    "Subtitle Position",
                                    SettingField::dropdown(
                                        vec![
                                            ("bottom".into(), "Bottom".into()),
                                            ("middle".into(), "Center".into()),
                                            ("top".into(), "Top".into()),
                                        ],
                                        {
                                            let pos_r = app_entity.clone();
                                            move |cx| pos_r.read(cx).subtitle_position.clone().into()
                                        },
                                        {
                                            let pos_w = app_entity.clone();
                                            move |val, cx| {
                                                save_string_setting("subtitle_position", val.as_ref());
                                                pos_w.update(cx, |this, cx| {
                                                    this.subtitle_position = val.to_string();
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value("bottom"),
                                )
                                .description("Choose where live subtitles appear on the video player."),
                            )
                            .item(
                                SettingItem::new(
                                    "Selectable Text (Description & Comments)",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).selectable_player_text
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("selectable_player_text", val);
                                                w.update(cx, |this, cx| {
                                                    this.selectable_player_text = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Allow selecting and copying text in video descriptions, comments, and replies."),
                            )
                            .item(
                                SettingItem::new(
                                    "Live Chat",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).live_chat_enabled
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("live_chat_enabled", val);
                                                w.update(cx, |this, cx| {
                                                    this.live_chat_enabled = val;
                                                    if !val {
                                                        this.stop_live_chat();
                                                    } else if let Route::Watch(vid) = this.route.clone() {
                                                        if this
                                                            .watch_data
                                                            .as_ref()
                                                            .is_some_and(|w| w.detail.is_live)
                                                        {
                                                            this.start_live_chat(vid, cx);
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Show Live Chat on live streams and poll for new messages. Turn off to save network and CPU."),
                            ),
                    )
                    .group(
                        SettingGroup::new()
                            .title("SponsorBlock Categories")
                            .items(SPONSORBLOCK_CATEGORY_KEYS.iter().map(|&(cat_key, cat_label)| {
                                let r = app_entity.clone();
                                let w = app_entity.clone();
                                SettingItem::new(
                                    cat_label,
                                    SettingField::dropdown(
                                        vec![
                                            ("auto".into(), "Auto-skip".into()),
                                            ("manual".into(), "Manual skip button".into()),
                                            ("marker".into(), "Timeline marker only".into()),
                                            ("off".into(), "Off".into()),
                                        ],
                                        move |cx| {
                                            r.read(cx)
                                                .sponsorblock_categories
                                                .get(cat_key)
                                                .cloned()
                                                .unwrap_or_else(|| "auto".to_string())
                                                .into()
                                        },
                                        move |val, cx| {
                                            save_string_setting(
                                                &format!("sponsorblock_cat_{cat_key}"),
                                                val.as_ref(),
                                            );
                                            w.update(cx, |this, cx| {
                                                this.sponsorblock_categories
                                                    .insert(cat_key.to_string(), val.to_string());
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value("auto"),
                                )
                            })),
                    ),
                SettingPage::new("Home Feed")
                    .icon(LucideIcon::House)
                    .resettable(false)
                    .description("Configure homepage loading skeletons and caching.")
                    .group(
                        SettingGroup::new()
                            .title("Loading Display")
                            .item(
                                SettingItem::new(
                                    "Show Loading Skeletons",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).show_skeletons
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("show_skeletons", val);
                                                w.update(cx, |this, cx| {
                                                    this.show_skeletons = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Display skeleton card placeholders while loading homepage feeds."),
                            )
                            .item(
                                SettingItem::new(
                                    "Cache Home Feed",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).home_feed_cache_enabled
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("home_feed_cache_enabled", val);
                                                w.update(cx, |this, cx| {
                                                    this.home_feed_cache_enabled = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Show cached Home Feed instantly on startup while refreshing in the background. Turn off to load feeds without cache."),
                            ),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Cache")
                            .item(SettingItem::render({
                                let cache_app = app_entity.clone();
                                move |_, _, cx| {
                                    let clear_app = cache_app.clone();
                                    let size_label = format_cache_size(cache_app.read(cx).cache_size_bytes);
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Disk Cache"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!(
                                                            "Accumulated thumbnails & feed cache: {size_label}"
                                                        )),
                                                ),
                                        )
                                        .child(
                                            Button::new("clear-app-cache-btn")
                                                .rounded_full()
                                                .small()
                                                .outline()
                                                .icon(LucideIcon::Trash)
                                                .label("Clear Cache")
                                                .on_click(move |_, _, cx| {
                                                    clear_app.update(cx, |this, cx| {
                                                        this.clear_app_cache(cx);
                                                    });
                                                }),
                                        )
                                }
                            })),
                    ),
                SettingPage::new("Interface")
                    .icon(LucideIcon::Settings)
                    .description("Control sidebar and top bar visibility.")
                    .group(
                        SettingGroup::new()
                            .title("Navigation & Toolbar")
                            .item(
                                SettingItem::new(
                                    "Collapse Sidebar",
                                    SettingField::switch(
                                        move |cx| sb_read.read(cx).sidebar_collapsed,
                                        move |val, cx| {
                                            save_sidebar_collapsed(val);
                                            sb_write.update(cx, |this, cx| {
                                                this.sidebar_collapsed = val;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Saved automatically across restarts."),
                            )
                            .item(
                                SettingItem::new(
                                    "Collapsed Sidebar Style",
                                    SettingField::dropdown(
                                        vec![
                                            ("attached".into(), "Attached (left edge)".into()),
                                            ("detached".into(), "Detached (centered)".into()),
                                        ],
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).collapsed_sidebar_style.clone().into()
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_string_setting("collapsed_sidebar_style", val.as_ref());
                                                w.update(cx, |this, cx| {
                                                    this.collapsed_sidebar_style = val.to_string();
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value("attached"),
                                )
                                .description("Choose whether the collapsed sidebar active pill is centered or attached to the left edge."),
                            )
                            .item(
                                SettingItem::new(
                                    "Show Create Button",
                                    SettingField::switch(
                                        move |cx| create_read.read(cx).show_create_button,
                                        move |val, cx| {
                                            save_bool_setting("show_create_button", val);
                                            create_write.update(cx, |this, cx| {
                                                this.show_create_button = val;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Display the + Create pill in the top bar."),
                            )
                            .item(
                                SettingItem::new(
                                    "Show Notifications",
                                    SettingField::switch(
                                        move |cx| notif_read.read(cx).show_notifications_button,
                                        move |val, cx| {
                                            save_bool_setting("show_notifications_button", val);
                                            notif_write.update(cx, |this, cx| {
                                                this.show_notifications_button = val;
                                                if !val {
                                                    this.show_notifications_menu = false;
                                                }
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Display the notifications bell and drawer."),
                            )
                            .item(
                                SettingItem::new(
                                    "Minimize to Tray",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).minimize_to_tray
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("minimize_to_tray", val);
                                                MINIMIZE_TO_TRAY_ENABLED.store(val, Ordering::Relaxed);
                                                cx.set_quit_mode(if val {
                                                    gpui_kit::QuitMode::Explicit
                                                } else {
                                                    gpui_kit::QuitMode::Default
                                                });
                                                w.update(cx, |this, cx| {
                                                    this.minimize_to_tray = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Keep RustyTube running in the background and minimize instead of exiting when closing the window."),
                            )
                            .item(
                                SettingItem::new(
                                    "Sync Watch History & Recap",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).sync_watch_history
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("sync_watch_history", val);
                                                w.update(cx, |this, cx| {
                                                    this.sync_watch_history = val;
                                                    this.yt.set_sync_watch_history(val);
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Report playback and watch time to your signed-in YouTube account so recommendations and year-end Recap stay accurate."),
                            )
                            .item(
                                SettingItem::new(
                                    "Startup Progress Notification",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).show_startup_notifications
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("show_startup_notifications", val);
                                                w.update(cx, |this, cx| {
                                                    this.show_startup_notifications = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Show a live initializing notification while background tasks sync on startup."),
                            )
                            .item(
                                SettingItem::new(
                                    "Show Scrollbars",
                                    SettingField::switch(
                                        move |cx| scroll_read.read(cx).show_scrollbars,
                                        move |val, cx| {
                                            save_bool_setting("show_scrollbars", val);
                                            scroll_write.update(cx, |this, cx| {
                                                this.show_scrollbars = val;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Show gpui-kit scrollbars along scrollable pages."),
                            )
                            .item(
                                SettingItem::new(
                                    "Glass Context Menu",
                                    SettingField::switch(
                                        move |cx| menu_glass_read.read(cx).menu_glass_effect,
                                        move |val, cx| {
                                            save_bool_setting("menu_glass_effect", val);
                                            menu_glass_write.update(cx, |this, cx| {
                                                this.menu_glass_effect = val;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Use frosted backdrop blur and theme glass on right-click menus."),
                            )
                            .item(
                                SettingItem::new(
                                    "Logo Refresh Gesture",
                                    SettingField::dropdown(
                                        vec![
                                            ("both".into(), "Both (Right & Double Click)".into()),
                                            ("double_click".into(), "Double Click".into()),
                                            ("right_click".into(), "Right Click".into()),
                                        ],
                                        move |cx| match logo_trig_read.read(cx).logo_refresh_trigger {
                                            LogoRefreshTrigger::Both => "both".into(),
                                            LogoRefreshTrigger::DoubleClick => "double_click".into(),
                                            LogoRefreshTrigger::RightClick => "right_click".into(),
                                        },
                                        move |val, cx| {
                                            let next = match val.as_ref() {
                                                "double_click" => LogoRefreshTrigger::DoubleClick,
                                                "right_click" => LogoRefreshTrigger::RightClick,
                                                _ => LogoRefreshTrigger::Both,
                                            };
                                            save_string_setting("logo_refresh_trigger", val.as_ref());
                                            logo_trig_write.update(cx, |this, cx| {
                                                this.logo_refresh_trigger = next;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value("both"),
                                )
                                .description("Choose how clicking the RustyTube header logo refreshes the homepage."),
                            ),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Sidebar Order")
                            .item(SettingItem::render({
                                let ord_app = app_entity.clone();
                                move |_, _, cx| {
                                    let order = ord_app.read(cx).sidebar_order.clone();
                                    let dragging = ord_app.read(cx).dragging_sidebar_item;
                                    let len = order.len();
                                    let reset_app = ord_app.clone();
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("Drag rows or use arrows to reorder left sidebar windows."),
                                                )
                                                .child(
                                                    Button::new("reset-sidebar-order")
                                                        .rounded_full()
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Reset")
                                                        .on_click(move |_, _, cx| {
                                                            reset_app.update(cx, |this, cx| {
                                                                this.sidebar_order = default_sidebar_order();
                                                                save_sidebar_order(&this.sidebar_order);
                                                                cx.notify();
                                                            });
                                                        }),
                                                ),
                                        )
                                        .children(order.into_iter().enumerate().map(|(idx, sec)| {
                                            let is_dragged = dragging == Some(idx);
                                            let label = sidebar_section_label(sec);
                                            let drag_app = ord_app.clone();
                                            let hover_app = ord_app.clone();
                                            let up_app = ord_app.clone();
                                            let down_app = ord_app.clone();
                                            div()
                                                .id(SharedString::from(format!("sb-order-row-{idx}")))
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .px_3()
                                                .py_2()
                                                .rounded(px(10.))
                                                .bg(if is_dragged {
                                                    cx.theme().primary.opacity(0.16)
                                                } else {
                                                    cx.theme().secondary.opacity(0.45)
                                                })
                                                .border_1()
                                                .border_color(if is_dragged {
                                                    cx.theme().primary.opacity(0.55)
                                                } else {
                                                    cx.theme().border.opacity(0.35)
                                                })
                                                .cursor_grab()
                                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                    drag_app.update(cx, |this, cx| {
                                                        this.dragging_sidebar_item = Some(idx);
                                                        cx.notify();
                                                    });
                                                })
                                                .on_hover(move |hovered, _, cx| {
                                                    if *hovered {
                                                        hover_app.update(cx, |this, cx| {
                                                            if let Some(from) = this.dragging_sidebar_item {
                                                                if from != idx && from < this.sidebar_order.len() {
                                                                    let item = this.sidebar_order.remove(from);
                                                                    this.sidebar_order.insert(idx, item);
                                                                    this.dragging_sidebar_item = Some(idx);
                                                                    save_sidebar_order(&this.sidebar_order);
                                                                    cx.notify();
                                                                }
                                                            }
                                                        });
                                                    }
                                                })
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_2p5()
                                                        .child(
                                                            Icon::new(LucideIcon::Menu)
                                                                .size(px(14.))
                                                                .text_color(cx.theme().muted_foreground),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_medium()
                                                                .text_color(cx.theme().foreground)
                                                                .child(label),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(
                                                            Button::new(SharedString::from(format!("sb-up-{idx}")))
                                                                .ghost()
                                                                .xsmall()
                                                                .rounded_full()
                                                                .icon(LucideIcon::ChevronUp)
                                                                .disabled(idx == 0)
                                                                .on_click(move |_, _, cx| {
                                                                    up_app.update(cx, |this, cx| {
                                                                        if idx > 0 && idx < this.sidebar_order.len() {
                                                                            this.sidebar_order.swap(idx, idx - 1);
                                                                            save_sidebar_order(&this.sidebar_order);
                                                                            cx.notify();
                                                                        }
                                                                    });
                                                                }),
                                                        )
                                                        .child(
                                                            Button::new(SharedString::from(format!("sb-down-{idx}")))
                                                                .ghost()
                                                                .xsmall()
                                                                .rounded_full()
                                                                .icon(LucideIcon::ChevronDown)
                                                                .disabled(idx + 1 >= len)
                                                                .on_click(move |_, _, cx| {
                                                                    down_app.update(cx, |this, cx| {
                                                                        if idx + 1 < this.sidebar_order.len() {
                                                                            this.sidebar_order.swap(idx, idx + 1);
                                                                            save_sidebar_order(&this.sidebar_order);
                                                                            cx.notify();
                                                                        }
                                                                    });
                                                                }),
                                                        ),
                                                )
                                        }))
                                }
                            })),
                    ),
                SettingPage::new("Zen Mode")
                    .icon(LucideIcon::EyeOff)
                    .description("Block distracting recommendations, feeds, comments, and metadata.")
                    .group(
                        SettingGroup::new()
                            .title("Zen Mode")
                            .item(
                                SettingItem::new(
                                    "Enable Zen Mode",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_mode_enabled
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_mode_enabled", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_mode_enabled = val;
                                                    this.on_zen_settings_changed(cx);
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Activate Zen Mode to apply the distraction-blocking toggles below."),
                            ),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Distraction Blockers")
                            .item(
                                SettingItem::new(
                                    "Hide Home Feed",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_home_feed
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_hide_home_feed", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_home_feed = val;
                                                    this.on_zen_settings_changed(cx);
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Replace the homepage feed and category chips with a calm Zen screen."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide Comments",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_comments
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_hide_comments", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_comments = val;
                                                    this.on_zen_settings_changed(cx);
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Hide the comments section on the video player screen."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide Up Next",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_up_next
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_hide_up_next", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_up_next = val;
                                                    this.on_zen_settings_changed(cx);
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Hide the Up Next recommendations sidebar and expand the player."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide Descriptions",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_description
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_hide_description", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_description = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Hide the video description card below the player."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide View Counts",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_view_counts
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_hide_view_counts", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_view_counts = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Hide view counts on the video player screen."),
                            ),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Sidebar Features")
                            .item(
                                SettingItem::new(
                                    "Hide Home in Sidebar",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_sidebar_home
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_hide_sidebar_home", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_sidebar_home = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Hide Home from the left sidebar while Zen Mode is active."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide Subscriptions in Sidebar",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_sidebar_subscriptions
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting(
                                                    "zen_hide_sidebar_subscriptions",
                                                    val,
                                                );
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_sidebar_subscriptions = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Hide Subscriptions from the left sidebar while Zen Mode is active."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide Playlists in Sidebar",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_sidebar_playlists
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting(
                                                    "zen_hide_sidebar_playlists",
                                                    val,
                                                );
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_sidebar_playlists = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Hide Playlists from the left sidebar while Zen Mode is active."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide Downloads in Sidebar",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_sidebar_downloads
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting(
                                                    "zen_hide_sidebar_downloads",
                                                    val,
                                                );
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_sidebar_downloads = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Hide Downloads from the left sidebar while Zen Mode is active."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide History in Sidebar",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_sidebar_history
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_hide_sidebar_history", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_sidebar_history = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Hide History from the left sidebar while Zen Mode is active."),
                            )
                            .item(
                                SettingItem::new(
                                    "Hide Notifications Icon",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).zen_hide_notifications_icon
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("zen_hide_notifications_icon", val);
                                                w.update(cx, |this, cx| {
                                                    this.zen_hide_notifications_icon = val;
                                                    if val && this.zen_mode_enabled {
                                                        this.show_notifications_menu = false;
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Hide the notifications bell icon and drawer while Zen Mode is active."),
                            )
                            .item(
                                SettingItem::new(
                                    "Quick Search Background",
                                    SettingField::dropdown(
                                        vec![
                                            ("blurred".into(), "Blurred".into()),
                                            ("translucent".into(), "Translucent".into()),
                                            ("solid".into(), "Solid".into()),
                                        ],
                                        move |cx| match qs_bg_read.read(cx).quick_search_bg {
                                            QuickSearchBg::Blurred => "blurred".into(),
                                            QuickSearchBg::Translucent => "translucent".into(),
                                            QuickSearchBg::Solid => "solid".into(),
                                        },
                                        move |val, cx| {
                                            let next = match val.as_ref() {
                                                "blurred" => QuickSearchBg::Blurred,
                                                "translucent" => QuickSearchBg::Translucent,
                                                _ => QuickSearchBg::Solid,
                                            };
                                            save_string_setting("quick_search_bg", val.as_ref());
                                            qs_bg_write.update(cx, |this, cx| {
                                                this.quick_search_bg = next;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value("solid"),
                                )
                                .description("Choose blurred glass, translucent, or solid background for Ctrl+K Quick Search."),
                            )
                            .item(
                                SettingItem::new(
                                    "Quick Search Background Blur",
                                    SettingField::switch(
                                        {
                                            let r = app_entity.clone();
                                            move |cx| r.read(cx).quick_search_blur_enabled
                                        },
                                        {
                                            let w = app_entity.clone();
                                            move |val, cx| {
                                                save_bool_setting("quick_search_blur_enabled", val);
                                                w.update(cx, |this, cx| {
                                                    this.quick_search_blur_enabled = val;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )
                                    .default_value(true),
                                )
                                .description("Blur the screen behind Ctrl+K Quick Search with a smooth spring transition."),
                            )
                            .item(
                                SettingItem::new(
                                    "Quick Search Blur Intensity",
                                    SettingField::render({
                                        let qs_blur_app = app_entity.clone();
                                        move |_, _, cx| {
                                            let cur_px =
                                                qs_blur_app.read(cx).quick_search_blur_intensity;
                                            let slider =
                                                qs_blur_app.read(cx).quick_search_blur_slider.clone();
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!("{:.0}px", cur_px)),
                                                )
                                                .child(
                                                    div()
                                                        .w(px(160.))
                                                        .child(gpui_kit::component::slider::Slider::new(&slider)),
                                                )
                                        }
                                    }),
                                )
                                .description("Adjust the backdrop blur radius (4px to 48px) for Quick Search."),
                            ),
                    ),
                SettingPage::new("Downloads")
                    .icon(LucideIcon::Download)
                    .description("Configure where downloaded videos and subtitles are stored.")
                    .group(
                        SettingGroup::new()
                            .title("Storage")
                            .item(
                                SettingItem::new(
                                    "Download Directory",
                                    SettingField::input(
                                        move |cx| dl_dir_read.read(cx).download_dir.clone().into(),
                                        move |val, cx| {
                                            let next = if val.trim().is_empty() {
                                                default_download_dir()
                                            } else {
                                                val.trim().to_string()
                                            };
                                            save_download_dir(&next);
                                            dl_dir_write.update(cx, |this, cx| {
                                                this.download_dir = next.clone();
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value(default_download_dir()),
                                )
                                .description("Folder path where downloaded videos are saved (defaults to ~/Downloads/RustyTube)."),
                            )
                            .item(
                                SettingItem::new(
                                    "Downloads Split Separator",
                                    SettingField::dropdown(
                                        vec![
                                            ("vertical".into(), "Vertical (Side by Side)".into()),
                                            ("horizontal".into(), "Horizontal (Stacked)".into()),
                                        ],
                                        move |cx| match dl_layout_read.read(cx).downloads_split_layout {
                                            DownloadsSplitLayout::Vertical => "vertical".into(),
                                            DownloadsSplitLayout::Horizontal => "horizontal".into(),
                                        },
                                        move |val, cx| {
                                            let next = match val.as_ref() {
                                                "horizontal" => DownloadsSplitLayout::Horizontal,
                                                _ => DownloadsSplitLayout::Vertical,
                                            };
                                            save_string_setting("downloads_split_layout", val.as_ref());
                                            dl_layout_write.update(cx, |this, cx| {
                                                this.downloads_split_layout = next;
                                                this.downloads_split_size = match next {
                                                    DownloadsSplitLayout::Vertical => 380.0,
                                                    DownloadsSplitLayout::Horizontal => 240.0,
                                                };
                                                save_f32_setting(
                                                    "downloads_split_size",
                                                    this.downloads_split_size,
                                                );
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value("vertical"),
                                )
                                .description("Layout for separating active downloads from downloaded videos (drag the separator to resize)."),
                            )
                            .item(
                                SettingItem::new(
                                    "Use yt-dlp for Downloads",
                                    SettingField::switch(
                                        move |cx| ytdlp_dl_read.read(cx).use_ytdlp_downloads,
                                        move |val, cx| {
                                            save_bool_setting("use_ytdlp_downloads", val);
                                            ytdlp_dl_write.update(cx, |this, cx| {
                                                this.use_ytdlp_downloads = val;
                                                cx.notify();
                                            });
                                        },
                                    )
                                    .default_value(false),
                                )
                                .description("Download videos using yt-dlp directly when enabled. When off (default), RustyTube uses direct downloads and automatically falls back to yt-dlp if needed."),
                            ),
                    ),
                SettingPage::new("About")
                    .icon(LucideIcon::Info)
                    .resettable(false)
                    .description("About RustyTube, contributors, and open-source acknowledgments.")
                    .group(
                        SettingGroup::new()
                            .item(SettingItem::render({
                                let pill_app = app_entity.clone();
                                move |_, _, cx| {
                                    let app = pill_app.read(cx);
                                    let build_kind = if cfg!(debug_assertions) {
                                        "Debug"
                                    } else {
                                        "Prebuilt"
                                    };
                                    let has_update = app.update_info.as_ref().is_some_and(|u| u.has_update);
                                    let pill_label = if app.update_checking {
                                        format!("v{} · {} · Checking…", env!("CARGO_PKG_VERSION"), build_kind)
                                    } else if let Some(ref u) = app.update_info {
                                        if u.has_update {
                                            format!(
                                                "v{} · {} · Update v{} available",
                                                u.current_version, build_kind, u.latest_version
                                            )
                                        } else if !u.latest_version.is_empty() {
                                            format!("v{} · {} · Up to date", u.current_version, build_kind)
                                        } else {
                                            format!("v{} · {}", u.current_version, build_kind)
                                        }
                                    } else {
                                        format!("v{} · {}", env!("CARGO_PKG_VERSION"), build_kind)
                                    };
                                    let click_app = pill_app.clone();
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_4()
                                        .py_1()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .w(px(64.))
                                                .h(px(64.))
                                                .rounded(px(16.))
                                                .bg(cx.theme().secondary.opacity(0.65))
                                                .child(
                                                    gpui_kit::svg()
                                                        .path("rustytube-logo.svg")
                                                        .w(px(46.))
                                                        .h(px(32.))
                                                        .text_color(cx.theme().foreground),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .text_lg()
                                                                .font_bold()
                                                                .text_color(cx.theme().foreground)
                                                                .child("RustyTube"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("about-version-pill")
                                                                .px_2p5()
                                                                .py_0p5()
                                                                .rounded_full()
                                                                .cursor_pointer()
                                                                .bg(if has_update {
                                                                    cx.theme().primary.opacity(0.18)
                                                                } else {
                                                                    cx.theme().secondary
                                                                })
                                                                .hover(|s| {
                                                                    s.bg(if has_update {
                                                                        cx.theme().primary.opacity(0.28)
                                                                    } else {
                                                                        cx.theme().secondary.opacity(0.8)
                                                                    })
                                                                })
                                                                .text_xs()
                                                                .font_medium()
                                                                .text_color(if has_update {
                                                                    cx.theme().primary
                                                                } else {
                                                                    cx.theme().muted_foreground
                                                                })
                                                                .on_click(move |_, _, cx| {
                                                                    click_app.update(cx, |this, cx| {
                                                                        if this.update_info.as_ref().is_some_and(|u| u.has_update) {
                                                                            this.show_update_modal = true;
                                                                            cx.notify();
                                                                        } else {
                                                                            this.check_for_updates(true, cx);
                                                                        }
                                                                    });
                                                                })
                                                                .child(pill_label),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("Native GPU-accelerated YouTube desktop client built in Rust."),
                                                ),
                                        )
                                }
                            })),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Updates")
                            .item(SettingItem::render({
                                let upd_app = app_entity.clone();
                                move |_, _, cx| {
                                    let app = upd_app.read(cx);
                                    let checking = app.update_checking;
                                    let updating = app.updating_app;
                                    let progress = app.update_progress.unwrap_or(0.0);
                                    let stage_text = app.update_stage_text.clone();
                                    let info = app.update_info.clone();
                                    let err = app.update_error.clone();
                                    let status_text = if updating {
                                        stage_text.unwrap_or_else(|| "Updating RustyTube…".to_string())
                                    } else if checking {
                                        "Checking GitHub Releases…".to_string()
                                    } else if let Some(ref u) = info {
                                        if u.has_update {
                                            format!(
                                                "Update available: v{} (current v{})",
                                                u.latest_version, u.current_version
                                            )
                                        } else if !u.latest_version.is_empty() {
                                            format!(
                                                "You're up to date (v{})",
                                                u.current_version
                                            )
                                        } else {
                                            format!("Current version: v{}", u.current_version)
                                        }
                                    } else if let Some(ref e) = err {
                                        e.clone()
                                    } else {
                                        format!("Current build: v{}", env!("CARGO_PKG_VERSION"))
                                    };
                                    let has_update = info.as_ref().is_some_and(|u| u.has_update);
                                    let check_app = upd_app.clone();
                                    let run_app = upd_app.clone();
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap_3()
                                                .w_full()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_medium()
                                                                .text_color(cx.theme().foreground)
                                                                .child("Software Update"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(if has_update || updating {
                                                                    cx.theme().primary
                                                                } else {
                                                                    cx.theme().muted_foreground
                                                                })
                                                                .child(status_text),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(
                                                            Button::new("settings-check-update-btn")
                                                                .rounded_full()
                                                                .small()
                                                                .outline()
                                                                .loading(checking)
                                                                .label("Check for Updates")
                                                                .on_click(move |_, _, cx| {
                                                                    check_app.update(cx, |this, cx| {
                                                                        if !this.updating_app {
                                                                            this.check_for_updates(true, cx);
                                                                        }
                                                                    });
                                                                }),
                                                        )
                                                        .when(has_update, |row| {
                                                            row.child(
                                                                Button::new("settings-install-update-btn")
                                                                    .rounded_full()
                                                                    .small()
                                                                    .primary()
                                                                    .loading(updating)
                                                                    .icon(LucideIcon::Download)
                                                                    .label(if updating { "Updating…" } else { "Update" })
                                                                    .on_click(move |_, _, cx| {
                                                                        run_app.update(cx, |this, cx| {
                                                                            this.run_app_update(cx);
                                                                        });
                                                                    }),
                                                            )
                                                        }),
                                                ),
                                        )
                                        .when(updating, |col| {
                                            col.child(
                                                div()
                                                    .w_full()
                                                    .h(px(6.))
                                                    .rounded_full()
                                                    .overflow_hidden()
                                                    .bg(cx.theme().muted)
                                                    .child(
                                                        div()
                                                            .h_full()
                                                            .rounded_full()
                                                            .w(gpui_kit::relative(progress.clamp(0.02, 1.0)))
                                                            .bg(cx.theme().primary),
                                                    ),
                                            )
                                        })
                                }
                            })),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Team")
                            .item(SettingItem::render(move |_, _, cx| {
                                let display_name = gh_profile
                                    .as_ref()
                                    .and_then(|p| p.name.as_deref())
                                    .filter(|n| !n.trim().is_empty())
                                    .map(|n| format!("{n} (@Hotaro26)"))
                                    .unwrap_or_else(|| "Hotaro (@Hotaro26)".to_string());
                                let bio_text = gh_profile
                                    .as_ref()
                                    .and_then(|p| p.bio.as_deref())
                                    .filter(|b| !b.trim().is_empty())
                                    .map(|b| b.to_string())
                                    .unwrap_or_else(|| {
                                        "Building native Rust desktop apps & open-source tools.".to_string()
                                    });
                                let stats_text = if let Some(p) = &gh_profile {
                                    format!("{} repos · {} followers", p.public_repos, p.followers)
                                } else if gh_loading {
                                    "Syncing GitHub profile…".to_string()
                                } else {
                                    "Lead Developer & Maintainer".to_string()
                                };
                                let github_url = gh_profile
                                    .as_ref()
                                    .map(|p| p.html_url.clone())
                                    .unwrap_or_else(|| "https://github.com/Hotaro26".to_string());
                                let av = gh_avatar.clone();
                                let has_av = av.is_some();

                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2p5()
                                    .w_full()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap_3()
                                            .w_full()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_3()
                                                    .when_some(av, |row, frame| {
                                                        row.child(
                                                            img(frame)
                                                                .w(px(40.))
                                                                .h(px(40.))
                                                                .rounded_full()
                                                                .object_fit(ObjectFit::Cover),
                                                        )
                                                    })
                                                    .when(!has_av, |row| {
                                                        row.child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .w(px(40.))
                                                                .h(px(40.))
                                                                .rounded_full()
                                                                .bg(rgb(0xff0033))
                                                                .text_sm()
                                                                .font_bold()
                                                                .text_color(rgb(0xffffff))
                                                                .child("H"),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_0p5()
                                                            .child(
                                                                div()
                                                                    .text_sm()
                                                                    .font_semibold()
                                                                    .text_color(cx.theme().foreground)
                                                                    .child(display_name),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(cx.theme().muted_foreground)
                                                                    .child(format!("Lead Developer · {stats_text}")),
                                                            ),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id("about-github-link")
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_full()
                                                    .bg(cx.theme().secondary)
                                                    .hover(|s| s.bg(cx.theme().secondary.opacity(0.75)))
                                                    .cursor_pointer()
                                                    .on_click(move |_, _, cx| {
                                                        cx.open_url(&github_url);
                                                    })
                                                    .child(
                                                        Icon::new(LucideIcon::ExternalLink)
                                                            .size(px(12.))
                                                            .text_color(cx.theme().foreground),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(cx.theme().foreground)
                                                            .child("github.com/Hotaro26"),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(bio_text),
                                    )
                            })),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Acknowledgments")
                            .item(SettingItem::render(|_, _, cx| {
                                let acks = [
                                    ("gpui-kit & GPUI", "Native GPU UI framework & component library"),
                                    ("Sonora (sonorahq/gpui)", "Backdrop blur shader, swipe cue & motion design"),
                                    ("innertube-rs", "YouTube InnerTube API & stream extraction"),
                                    ("libmpv & FFmpeg", "Hardware video/audio decoding & stream muxing"),
                                    ("whisper-rs & whisper.cpp", "Offline on-device voice search transcription"),
                                ];
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .w_full()
                                    .children(acks.into_iter().map(|(name, desc)| {
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap_3()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(name),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(desc),
                                            )
                                    }))
                            })),
                    )
                    .group(
                        SettingGroup::new()
                            .title("Diagnostics")
                            .item(SettingItem::render({
                                let ytdlp_app = app_entity.clone();
                                move |_, _, cx| {
                                    let refresh_app = ytdlp_app.clone();
                                    let install_app = ytdlp_app.clone();
                                    let app_state = ytdlp_app.read(cx);
                                    let status = app_state.ytdlp_status.clone();
                                    let installed = app_state.ytdlp_installed || status.starts_with("Installed");
                                    let update_available = app_state.ytdlp_update_available;
                                    let checking = app_state.ytdlp_checking;
                                    let installing = app_state.ytdlp_installing;
                                    let show_action = (!checking && !installed && status != "Checking...")
                                        || update_available
                                        || installing;
                                    let action_label = if installing {
                                        "Working..."
                                    } else if installed {
                                        "Update"
                                    } else {
                                        "Install"
                                    };
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(cx.theme().foreground)
                                                        .child("yt-dlp Status"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(if installed {
                                                            cx.theme().primary
                                                        } else {
                                                            cx.theme().muted_foreground
                                                        })
                                                        .child(status),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2()
                                                .when(show_action, |row| {
                                                    row.child(
                                                        Button::new("install-ytdlp-btn")
                                                            .rounded_full()
                                                            .small()
                                                            .primary()
                                                            .disabled(installing)
                                                            .icon(LucideIcon::Download)
                                                            .label(action_label)
                                                            .on_click(move |_, _, cx| {
                                                                install_app.update(cx, |this, cx| {
                                                                    this.install_or_update_ytdlp(cx);
                                                                });
                                                            }),
                                                    )
                                                })
                                                .child(
                                                    Button::new("refresh-ytdlp-status-btn")
                                                        .rounded_full()
                                                        .small()
                                                        .outline()
                                                        .disabled(checking || installing)
                                                        .icon(LucideIcon::RefreshCw)
                                                        .label(if checking { "Checking..." } else { "Recheck" })
                                                        .on_click(move |_, _, cx| {
                                                            refresh_app.update(cx, |this, cx| {
                                                                this.refresh_ytdlp_status(cx);
                                                            });
                                                        }),
                                                ),
                                        )
                                }
                            }))
                            .item(SettingItem::render({
                                let logs_app = app_entity.clone();
                                move |_, _, cx| {
                                    let save_app = logs_app.clone();
                                    let copy_app = logs_app.clone();
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .w_full()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Save Application Logs"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("Export runtime & player logs to share when reporting issues."),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    Button::new("copy-logs-btn")
                                                        .rounded_full()
                                                        .small()
                                                        .outline()
                                                        .icon(LucideIcon::Copy)
                                                        .label("Copy")
                                                        .on_click(move |_, _, cx| {
                                                            copy_app.update(cx, |this, cx| {
                                                                let report = this.build_diagnostics_report();
                                                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(report));
                                                                this.show_toast("Logs copied to clipboard", cx);
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    Button::new("save-logs-btn")
                                                        .rounded_full()
                                                        .small()
                                                        .primary()
                                                        .icon(LucideIcon::Download)
                                                        .label("Save Logs")
                                                        .on_click(move |_, _, cx| {
                                                            save_app.update(cx, |this, cx| {
                                                                match this.save_logs_to_file() {
                                                                    Ok(path) => {
                                                                        this.show_toast(
                                                                            format!("Saved logs to {}", path.display()),
                                                                            cx,
                                                                        );
                                                                    }
                                                                    Err(e) => {
                                                                        this.show_toast(e, cx);
                                                                    }
                                                                }
                                                            });
                                                        }),
                                                ),
                                        )
                                }
                            })),
                    ),
            ])
            .into_any_element();
        let hidden = (1.0 - anim_p).clamp(0.0, 1.0);
        div()
            .size_full()
            .opacity(anim_p.clamp(0.0, 1.0))
            .pt(px(14.0 * hidden))
            .child(settings_el)
            .into_any_element()
    }

    pub(crate) fn sync_zen_service_flags(&self) {
        self.yt
            .set_zen_fetch_skips(self.is_zen_comments_hidden(), self.is_zen_up_next_hidden());
    }

    pub(crate) fn on_zen_settings_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_zen_service_flags();
        if !self.is_zen_home_hidden() && self.feed_videos.is_empty() && !self.feed_loading {
            self.load_home_feed_bg(self.active_chip.clone(), cx);
        }
        if !self.is_zen_up_next_hidden() {
            if let Some(watch) = &self.watch_data {
                if watch.related_videos.is_empty() && !self.up_next_loading_more {
                    self.load_more_up_next(cx);
                }
            }
        }
        if !self.is_zen_comments_hidden() {
            if let Some(watch) = &self.watch_data {
                if watch.comments.is_empty() {
                    let vid = watch.detail.video_id.clone();
                    let expected_vid = vid.clone();
                    let yt = self.yt.clone();
                    cx.spawn(async move |this, cx| {
                        let res = cx
                            .background_spawn(async move { yt.fetch_video_comments_blocking(vid) })
                            .await;
                        if let Ok((comments, total_text)) = res {
                            let _ = this.update(cx, |app, cx| {
                                for c in &comments {
                                    if let Some(av) = &c.avatar_url {
                                        app.enqueue_image(av.clone(), cx);
                                    }
                                }
                                if let Some(watch) = &mut app.watch_data {
                                    if watch.detail.video_id == expected_vid
                                        && watch.comments.is_empty()
                                    {
                                        watch.comments = comments;
                                        if total_text.is_some() {
                                            watch.total_comments_text = total_text;
                                        }
                                        cx.notify();
                                    }
                                }
                            });
                        }
                    })
                    .detach();
                }
            }
        }
    }

    pub(crate) fn is_zen_home_hidden(&self) -> bool {
        self.zen_mode_enabled && self.zen_hide_home_feed
    }

    pub(crate) fn is_zen_comments_hidden(&self) -> bool {
        self.zen_mode_enabled && self.zen_hide_comments
    }

    pub(crate) fn is_zen_up_next_hidden(&self) -> bool {
        self.zen_mode_enabled && self.zen_hide_up_next
    }

    pub(crate) fn is_zen_description_hidden(&self) -> bool {
        self.zen_mode_enabled && self.zen_hide_description
    }

    pub(crate) fn is_zen_views_hidden(&self) -> bool {
        self.zen_mode_enabled && self.zen_hide_view_counts
    }

    pub(crate) fn is_zen_notifications_hidden(&self) -> bool {
        self.zen_mode_enabled && self.zen_hide_notifications_icon
    }
}

impl Render for YouTubeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_fullscreen_watch =
            (self.player_fullscreen || window.is_fullscreen()) && matches!(self.route, Route::Watch(_));
        let settings_p = gpui_kit::base::spring(
            "settings-page-enter-anim",
            if matches!(self.route, Route::Settings) {
                1.0_f32
            } else {
                0.0_f32
            },
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );
        let content = match self.route.clone() {
            Route::Feed(section) => self.render_feed_page(section, window, cx),
            Route::Playlist(_) => self.render_playlists_page(window, cx),
            Route::Channel(cid) => self.render_channel_page(&cid, window, cx),
            Route::Search(q) => self.render_search_page(&q, cx),
            Route::Watch(_) => self.render_watch_page(window, cx),
            Route::Settings => self.render_settings_page(settings_p, cx),
        };

        div()
            .id("youtube-root")
            .relative()
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.control
                    && event.keystroke.key.eq_ignore_ascii_case("l")
                {
                    this.toggle_logs_sidebar(None, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, window, cx| {
                    if this.can_go_back() {
                        this.swipe_cue.update(cx, |cue, cx| {
                            cue.trigger_launch(NavigationDirection::Back, cx);
                        });
                        this.go_back(window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, _, window, cx| {
                    if this.can_go_forward() {
                        this.swipe_cue.update(cx, |cue, cx| {
                            cue.trigger_launch(NavigationDirection::Forward, cx);
                        });
                        this.go_forward(window, cx);
                    }
                }),
            )
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, window, cx| {
                let can_back = this.can_go_back();
                let can_forward = this.can_go_forward();
                let turned = this
                    .swipe_cue
                    .update(cx, |cue, cx| cue.follow(ev, can_back, can_forward, cx));
                if let Some(dir) = turned {
                    match dir {
                        NavigationDirection::Back => this.go_back(window, cx),
                        NavigationDirection::Forward => this.go_forward(window, cx),
                    }
                }
            }))
            .on_mouse_move(cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, window, cx| {
                if ev.pressed_button != Some(MouseButton::Left) {
                    if this.is_seeking
                        || this.miniplayer_drag_offset.is_some()
                        || this.resizing_miniplayer
                        || this.resizing_up_next
                        || this.resizing_downloads_split
                        || this.dragging_sidebar_item.is_some()
                    {
                        this.finish_pointer_interactions(window, cx);
                    }
                    return;
                }
                if this.is_seeking {
                    if let Some((left, width)) = this.seek_bar_bounds {
                        let move_x: f32 = ev.position.x.into();
                        let frac = ((move_x - left) / width.max(1.0)).clamp(0.0, 1.0);
                        this.seek_preview_frac = Some(frac);
                        this.last_player_activity = std::time::Instant::now();
                        cx.notify();
                    }
                }
                if let Some(offset) = this.miniplayer_drag_offset {
                    if let Some(start) = this.miniplayer_drag_start {
                        let dx: f32 = (ev.position.x - start.x).into();
                        let dy: f32 = (ev.position.y - start.y).into();
                        if dx.abs() > 4.0 || dy.abs() > 4.0 {
                            this.miniplayer_dragged = true;
                        }
                    }
                    this.miniplayer_pos =
                        Some(point(ev.position.x - offset.x, ev.position.y - offset.y));
                    cx.notify();
                }
                if this.resizing_miniplayer {
                    let vp_w: f32 = window.viewport_size().width.into();
                    let ev_x: f32 = ev.position.x.into();
                    let delta = ev_x - this.miniplayer_resize_start_x;
                    this.miniplayer_width =
                        (this.miniplayer_resize_start_w + delta).clamp(260.0, (vp_w - 32.0).max(260.0).min(640.0));
                    cx.notify();
                }
                if this.resizing_up_next {
                    let vp_w: f32 = window.viewport_size().width.into();
                    let ev_x: f32 = ev.position.x.into();
                    let max_w = (vp_w * 0.48).clamp(320.0, 560.0);
                    this.up_next_width = (vp_w - ev_x - 24.0).clamp(260.0, max_w);
                    cx.notify();
                }
                if this.resizing_downloads_split {
                    let sidebar_w: f32 = if this.sidebar_collapsed { 52.0 } else { 216.0 };
                    match this.downloads_split_layout {
                        DownloadsSplitLayout::Vertical => {
                            let vp_w: f32 = window.viewport_size().width.into();
                            let ev_x: f32 = ev.position.x.into();
                            let max_w = (vp_w - sidebar_w - 320.0).max(260.0);
                            this.downloads_split_size =
                                (ev_x - sidebar_w - 20.0).clamp(240.0, max_w);
                        }
                        DownloadsSplitLayout::Horizontal => {
                            let vp_h: f32 = window.viewport_size().height.into();
                            let ev_y: f32 = ev.position.y.into();
                            let max_h = (vp_h - 260.0).max(160.0);
                            this.downloads_split_size = (ev_y - 120.0).clamp(140.0, max_h);
                        }
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.finish_pointer_interactions(window, cx);
                }),
            )
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .when(!is_fullscreen_watch, |this| this.child(self.render_header(window, cx)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .when(!is_fullscreen_watch, |this| this.child(self.render_sidebar(window, cx)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .when(!is_fullscreen_watch, |this| {
                        this.rounded_tl(px(14.))
                            .border_t_1()
                            .border_l_1()
                            .when(self.show_notifications_button && !self.is_zen_notifications_hidden(), |d| {
                                d.rounded_tr(px(14.)).border_r_1()
                            })
                            .border_color(cx.theme().border.opacity(0.45))
                    })
                    .child({
                        let hidden = if let Some(started) = self.route_entrance {
                            let span = 0.16_f32;
                            let elapsed = started.elapsed().as_secs_f32();
                            if elapsed < span {
                                window.request_animation_frame();
                                let t = (elapsed / span).clamp(0.0, 1.0);
                                let ease = 1.0 - (1.0 - t).powi(3);
                                1.0 - ease
                            } else {
                                0.0
                            }
                        } else {
                            0.0
                        };
                        div()
                            .size_full()
                            .opacity((1.0 - hidden).clamp(0.0, 1.0))
                            .pt(px(8.0 * hidden))
                            .child(content)
                    })
                    .child(self.swipe_cue.clone()),
            )
            .when(!is_fullscreen_watch && self.show_notifications_button && !self.is_zen_notifications_hidden(), |this| {
                this.child(self.render_notifications_sidebar(window, cx))
            }),
            )
            .child(self.render_quick_search_modal(window, cx))
            .when(
                {
                    let show_sug = !is_fullscreen_watch
                        && self.show_search_suggestions
                        && !self.search_suggestions.is_empty();
                    let sug_p = gpui_kit::base::spring(
                        "search-suggestions-pop",
                        if show_sug { 1.0 } else { 0.0 },
                        cx.theme().motion_tokens().spring_control,
                        window,
                        cx,
                    );
                    sug_p > 0.04 && show_sug
                },
                |this| {
                    let sug_p = gpui_kit::base::spring(
                        "search-suggestions-pop",
                        1.0,
                        cx.theme().motion_tokens().spring_control,
                        window,
                        cx,
                    );
                    let suggestions = self.search_suggestions.clone();
                    let (bar_x, bar_w, bar_bottom) = self.search_bar_bounds.get();
                    let has_bounds = bar_w > 40.0 && bar_x > 0.0;
                    this.child(
                        div()
                            .id("search-suggestions-overlay")
                            .absolute()
                            .inset_0()
                            .when(has_bounds, |d| {
                                d.child(
                                    div()
                                        .id("search-suggestions-card")
                                        .absolute()
                                        .left(px(bar_x))
                                        .top(px(bar_bottom + 2.0 + 4.0 * sug_p))
                                        .opacity(sug_p)
                                        .w(px(bar_w))
                                        .py_2()
                                        .rounded(px(16.))
                                        .bg(cx.theme().popover)
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .shadow_xl()
                                        .flex()
                                        .flex_col()
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .children(suggestions.iter().enumerate().map(|(i, sug)| {
                                            let sug_click = sug.clone();
                                            div()
                                                .id(SharedString::from(format!("search-sug-{i}")))
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_3()
                                                .px_4()
                                                .py_2()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(cx.theme().secondary.opacity(0.65)))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, window, cx| {
                                                        cx.stop_propagation();
                                                        let q = sug_click.clone();
                                                        this.search_input.update(cx, |input, cx| {
                                                            input.set_value(q.clone(), window, cx);
                                                        });
                                                        this.show_search_suggestions = false;
                                                        this.focus_handle.focus(window, cx);
                                                        this.perform_search(q, cx);
                                                    }),
                                                )
                                                .child(
                                                    Icon::new(LucideIcon::Search)
                                                        .size(px(15.))
                                                        .text_color(cx.theme().muted_foreground),
                                                )
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(sug.clone()),
                                                )
                                        })),
                                )
                            }),
                    )
                },
            )
            .when(self.show_save_playlist_modal, |this| {
                this.child(self.render_save_playlist_modal(cx))
            })
            .when(self.download_modal.is_some(), |this| {
                this.child(self.render_download_modal(cx))
            })
            .when(
                {
                    let ctx_p = gpui_kit::base::spring(
                        "video-context-menu-pop",
                        if self.video_context_menu.is_some() {
                            1.0
                        } else {
                            0.0
                        },
                        cx.theme().motion_tokens().spring_control,
                        window,
                        cx,
                    );
                    ctx_p > 0.04 && self.video_context_menu.is_some()
                },
                |this| {
                    let ctx_p = gpui_kit::base::spring(
                        "video-context-menu-pop",
                        1.0,
                        cx.theme().motion_tokens().spring_control,
                        window,
                        cx,
                    );
                    if let Some(menu) = self.video_context_menu.as_ref() {
                        this.child(self.render_video_context_menu(menu, ctx_p, window, cx))
                    } else {
                        this
                    }
                },
            )
            .when_some(self.confirm_delete_download.clone(), |this, (dl_id, dl_title)| {
                let id_confirm = dl_id;
                this.child(
                    div()
                        .id("delete-download-confirm-backdrop")
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(0x000000).opacity(0.55))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_delete_download = None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("delete-download-confirm-dialog")
                                .w(px(380.))
                                .p_5()
                                .rounded(px(16.))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .shadow_xl()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child("Delete downloaded video?"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "\"{dl_title}\" will be permanently removed from your downloads and deleted from disk."
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("cancel-delete-dl-btn")
                                                .outline()
                                                .small()
                                                .label("Cancel")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.confirm_delete_download = None;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("confirm-delete-dl-btn")
                                                .danger()
                                                .small()
                                                .icon(LucideIcon::Trash)
                                                .label("Delete")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.confirm_delete_download = None;
                                                    this.delete_downloaded_item(&id_confirm, cx);
                                                })),
                                        ),
                                ),
                        ),
                )
            })
            .when_some(self.confirm_logout_account.clone(), |this, (acc_id, acc_name)| {
                let id_confirm = acc_id;
                this.child(
                    div()
                        .id("logout-confirm-backdrop")
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(0x000000).opacity(0.55))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_logout_account = None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("logout-confirm-dialog")
                                .w(px(360.))
                                .p_5()
                                .rounded(px(16.))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .shadow_xl()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(format!("Log out of {acc_name}?")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("This will sign out and remove this saved account session from RustyTube."),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("cancel-logout-btn")
                                                .outline()
                                                .small()
                                                .label("Cancel")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.confirm_logout_account = None;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("confirm-logout-btn")
                                                .danger()
                                                .small()
                                                .icon(LucideIcon::LogOut)
                                                .label("Log out")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.confirm_logout_account = None;
                                                    this.remove_account(id_confirm.clone(), cx);
                                                })),
                                        ),
                                ),
                        ),
                )
            })
            .when(self.show_update_modal, |this| {
                let info = self.update_info.clone();
                let updating = self.updating_app;
                let progress = self.update_progress.unwrap_or(0.0);
                let stage_text = self
                    .update_stage_text
                    .clone()
                    .unwrap_or_else(|| "Updating RustyTube…".to_string());
                let latest = info
                    .as_ref()
                    .map(|u| u.latest_version.clone())
                    .unwrap_or_default();
                let current = info
                    .as_ref()
                    .map(|u| u.current_version.clone())
                    .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
                let asset = info
                    .as_ref()
                    .and_then(|u| u.asset_name.clone())
                    .unwrap_or_else(|| expected_platform_asset_suffix().to_string());
                let release_url = info
                    .as_ref()
                    .map(|u| u.release_url.clone())
                    .unwrap_or_else(|| "https://github.com/Hotaro26/rusty-tube/releases/latest".to_string());
                this.child(
                    div()
                        .id("update-modal-backdrop")
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(0x000000).opacity(0.55))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.updating_app {
                                this.show_update_modal = false;
                                cx.notify();
                            }
                        }))
                        .child(
                            div()
                                .id("update-modal-card")
                                .w(px(400.))
                                .p_5()
                                .rounded(px(16.))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .shadow_xl()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2p5()
                                        .child(
                                            Icon::new(LucideIcon::Download)
                                                .size(px(18.))
                                                .text_color(cx.theme().primary),
                                        )
                                        .child(
                                            div()
                                                .text_base()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(format!("RustyTube v{latest} is available")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "You are running v{current}. Ready to update {asset}."
                                        )),
                                )
                                .when(updating, |card| {
                                    let pct = (progress * 100.0).round() as u32;
                                    card.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .pt_1()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .text_color(cx.theme().foreground)
                                                            .font_medium()
                                                            .child(stage_text.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(format!("{pct}%")),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .h(px(7.))
                                                    .rounded_full()
                                                    .overflow_hidden()
                                                    .bg(cx.theme().muted)
                                                    .child(
                                                        div()
                                                            .h_full()
                                                            .rounded_full()
                                                            .w(gpui_kit::relative(progress.clamp(0.02, 1.0)))
                                                            .bg(cx.theme().primary),
                                                    ),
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
                                        .when(!updating, |row| {
                                            row.child(
                                                Button::new("update-later-btn")
                                                    .rounded_full()
                                                    .ghost()
                                                    .small()
                                                    .label("Later")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.show_update_modal = false;
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .child(
                                            Button::new("update-release-btn")
                                                .rounded_full()
                                                .outline()
                                                .small()
                                                .label("View Release")
                                                .on_click(move |_, _, _| {
                                                    let _ = open_url_in_browser(&release_url);
                                                }),
                                        )
                                        .child(
                                            Button::new("update-now-btn")
                                                .rounded_full()
                                                .primary()
                                                .small()
                                                .loading(updating)
                                                .icon(LucideIcon::Download)
                                                .label(if updating { "Updating…" } else { "Update" })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_app_update(cx);
                                                })),
                                        ),
                                ),
                        ),
                )
            })
            .when(self.show_restart_modal, |this| {
                let latest = self
                    .update_info
                    .as_ref()
                    .map(|u| u.latest_version.clone())
                    .filter(|v| !v.is_empty());
                let title = match latest {
                    Some(v) => format!("RustyTube v{v} Installed"),
                    None => "Update Installed".to_string(),
                };
                this.child(
                    div()
                        .id("restart-modal-backdrop")
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(0x000000).opacity(0.55))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_restart_modal = false;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("restart-modal-card")
                                .w(px(380.))
                                .p_5()
                                .rounded(px(16.))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .shadow_xl()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2p5()
                                        .child(
                                            Icon::new(LucideIcon::RefreshCw)
                                                .size(px(18.))
                                                .text_color(cx.theme().primary),
                                        )
                                        .child(
                                            div()
                                                .text_base()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(title),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("The update is complete. Restart RustyTube now to launch the new version?"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("restart-later-btn")
                                                .rounded_full()
                                                .ghost()
                                                .small()
                                                .label("Later")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.show_restart_modal = false;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("restart-now-btn")
                                                .rounded_full()
                                                .primary()
                                                .small()
                                                .icon(LucideIcon::RefreshCw)
                                                .label("Restart Now")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.restart_app(cx);
                                                })),
                                        ),
                                ),
                        ),
                )
            })
            .when(
                !is_fullscreen_watch && self.miniplayer_active && !matches!(self.route, Route::Watch(_)),
                |this| this.child(self.render_miniplayer(window, cx)),
            )
            .child(self.render_logs_sidebar(window, cx))
            .child(self.render_toasts(cx))
    }
}

fn transcribe_voice_file(
    wav_path: &str,
    rt: Arc<tokio::runtime::Runtime>,
) -> Result<String, String> {
    if !std::path::Path::new(wav_path).exists() {
        return Err("No audio captured from microphone".to_string());
    }

    if let Ok(out) = std::process::Command::new("whisper-cli")
        .args(["-nt", "-f", wav_path])
        .output()
    {
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).to_string());
        }
    }

    if let Ok(out) = std::process::Command::new("vosk-transcriber")
        .args(["-i", wav_path])
        .output()
    {
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).to_string());
        }
    }

    transcribe_with_whisper_rs(wav_path, &rt)
}

fn prefetch_and_prewarm_video(
    yt: Arc<YouTubeService>,
    player: Arc<MpvPlayer>,
    pref: String,
    video_id: String,
) {
    if let Ok((options, audio)) = yt.load_prefetch_streams_blocking(video_id) {
        if let Some(opt) = pick_stream_for_pref(&options, &pref) {
            player.prewarm_stream(&opt.url);
            if !opt.is_muxed {
                if let Some(au) = &audio {
                    player.prewarm_stream(au);
                }
            }
        }
    }
}

fn parse_quality_label_height(label: &str) -> Option<u32> {
    let digits: String = label
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<u32>().ok()
    }
}

fn pick_stream_for_pref<'a>(
    options: &'a [crate::youtube::StreamOption],
    pref: &str,
) -> Option<&'a crate::youtube::StreamOption> {
    if options.is_empty() {
        return None;
    }
    if let Some(exact) = options.iter().find(|o| o.label == pref) {
        return Some(exact);
    }
    let target_h: u32 = match pref {
        "1080" => 1080,
        "480" => 480,
        "360" => 360,
        // "auto" or "720": start at 720p (or best <= 720p) for fast smooth start
        "auto" | "720" => 720,
        other => parse_quality_label_height(other).unwrap_or(720),
    };
    options
        .iter()
        .filter(|o| parse_quality_label_height(&o.label).unwrap_or(o.height) <= target_h)
        .max_by_key(|o| parse_quality_label_height(&o.label).unwrap_or(o.height))
        .or_else(|| options.last())
}

fn ensure_whisper_model(rt: &tokio::runtime::Runtime) -> Result<std::path::PathBuf, String> {
    let home = std::env::var_os("HOME")
        .ok_or_else(|| "HOME environment variable is not set".to_string())?;
    let models_dir = std::path::PathBuf::from(home)
        .join(".config")
        .join("youtube-gpui")
        .join("models");
    let model_path = models_dir.join("ggml-tiny.en.bin");
    if model_path.exists() && std::fs::metadata(&model_path).is_ok_and(|m| m.len() > 1_000_000) {
        return Ok(model_path);
    }

    std::fs::create_dir_all(&models_dir)
        .map_err(|e| format!("Failed to create models dir: {e}"))?;

    let url = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin";
    let bytes = rt
        .block_on(async {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .build()?;
            let resp = client.get(url).send().await?.error_for_status()?;
            resp.bytes().await
        })
        .map_err(|e| format!("Failed to download Whisper model: {e}"))?;

    let tmp_path = models_dir.join("ggml-tiny.en.bin.part");
    std::fs::write(&tmp_path, &bytes)
        .map_err(|e| format!("Failed to write Whisper model: {e}"))?;
    std::fs::rename(&tmp_path, &model_path)
        .map_err(|e| format!("Failed to finalize Whisper model: {e}"))?;
    Ok(model_path)
}

fn read_wav_16k_mono_f32(wav_path: &str) -> Result<Vec<f32>, String> {
    let data = std::fs::read(wav_path).map_err(|e| format!("Failed to read WAV: {e}"))?;
    if data.len() < 44 {
        return Err("Recorded audio is empty".to_string());
    }
    // Locate the "data" RIFF chunk rather than assuming fixed 44-byte header
    let mut pos = 12usize;
    let mut pcm_start = 44usize;
    let mut pcm_len = data.len().saturating_sub(44);
    while pos + 8 <= data.len() {
        let chunk_id = &data[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            data[pos + 4],
            data[pos + 5],
            data[pos + 6],
            data[pos + 7],
        ]) as usize;
        if chunk_id == b"data" {
            pcm_start = pos + 8;
            let remaining = data.len().saturating_sub(pcm_start);
            pcm_len = if chunk_size == 0 || chunk_size > remaining {
                remaining
            } else {
                chunk_size
            };
            break;
        }
        pos = pos.saturating_add(8).saturating_add(chunk_size);
    }

    let pcm = &data[pcm_start..pcm_start + pcm_len];
    let samples: Vec<f32> = pcm
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
        .collect();
    if samples.is_empty() {
        return Err("No audio samples captured".to_string());
    }
    Ok(samples)
}

fn transcribe_with_whisper_rs(
    wav_path: &str,
    rt: &tokio::runtime::Runtime,
) -> Result<String, String> {
    let model_path = ensure_whisper_model(rt)?;
    let samples = read_wav_16k_mono_f32(wav_path)?;

    let ctx = whisper_rs::WhisperContext::new_with_params(
        model_path
            .to_str()
            .ok_or_else(|| "Invalid model path".to_string())?,
        whisper_rs::WhisperContextParameters::default(),
    )
    .map_err(|e| format!("Failed to load Whisper model: {e}"))?;

    let mut state = ctx
        .create_state()
        .map_err(|e| format!("Failed to create Whisper state: {e}"))?;
    let mut params =
        whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("en"));
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    state
        .full(params, &samples)
        .map_err(|e| format!("Whisper transcription failed: {e}"))?;

    let mut out = String::new();
    for seg in state.as_iter() {
        if let Ok(text) = seg.to_str_lossy() {
            out.push_str(&text);
        }
    }
    Ok(out.trim().to_string())
}

fn settings_file_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| {
        std::path::PathBuf::from(h)
            .join(".config")
            .join("youtube-gpui")
            .join("settings.json")
    })
}

fn load_saved_sidebar_collapsed() -> bool {
    load_saved_bool("sidebar_collapsed", false)
}

fn save_sidebar_collapsed(collapsed: bool) {
    save_bool_setting("sidebar_collapsed", collapsed);
}

fn load_saved_string(key: &str, default: &str) -> String {
    let Some(path) = settings_file_path() else {
        return default.to_string();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return default.to_string();
    };
    serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|v| v.get(key).and_then(|s| s.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| default.to_string())
}

fn save_string_setting(key: &str, value: &str) {
    let Some(path) = settings_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut obj = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    obj.insert(
        key.to_string(),
        serde_json::Value::String(value.to_string()),
    );
    if let Ok(json) = serde_json::to_string_pretty(&serde_json::Value::Object(obj)) {
        let _ = std::fs::write(path, json);
    }
}

pub fn load_saved_theme_dark() -> bool {
    load_saved_string("theme_mode", "dark") != "light"
}

fn load_saved_f32(key: &str, default: f32) -> f32 {
    let Some(path) = settings_file_path() else {
        return default;
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return default;
    };
    serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|v| v.get(key).and_then(|n| n.as_f64()))
        .map(|f| f as f32)
        .unwrap_or(default)
}

fn save_f32_setting(key: &str, value: f32) {
    let Some(path) = settings_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut obj = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    if let Some(num) = serde_json::Number::from_f64(value as f64) {
        obj.insert(key.to_string(), serde_json::Value::Number(num));
    }
    if let Ok(json) = serde_json::to_string_pretty(&serde_json::Value::Object(obj)) {
        let _ = std::fs::write(path, json);
    }
}

pub(crate) fn load_saved_bool(key: &str, default: bool) -> bool {
    let Some(path) = settings_file_path() else {
        return default;
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return default;
    };
    serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|v| v.get(key).and_then(|b| b.as_bool()))
        .unwrap_or(default)
}

pub(crate) fn save_bool_setting(key: &str, value: bool) {
    let Some(path) = settings_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut obj = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    obj.insert(key.to_string(), serde_json::Value::Bool(value));
    if let Ok(json) = serde_json::to_string_pretty(&serde_json::Value::Object(obj)) {
        let _ = std::fs::write(path, json);
    }
}

pub(crate) fn save_true_miniplayer_bounds(window: &Window) {
    let b = window.bounds();
    let x: f32 = b.origin.x.into();
    let y: f32 = b.origin.y.into();
    let w: f32 = b.size.width.into();
    let h: f32 = b.size.height.into();
    if w >= 200.0 && h >= 150.0 {
        save_f32_setting("miniplayer_win_x", x);
        save_f32_setting("miniplayer_win_y", y);
        save_f32_setting("miniplayer_win_w", w);
        save_f32_setting("miniplayer_win_h", h);
    }
}

fn trim_disk_cache_if_needed(max_bytes: u64, target_bytes: u64) {
    let Some(base) = settings_file_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) else {
        return;
    };
    let mut entries_list: Vec<(std::time::SystemTime, u64, std::path::PathBuf)> = Vec::new();
    let mut total = 0u64;
    for dir_name in ["thumb_cache", "channel_thumbs", "playlist_thumbs"] {
        if let Ok(entries) = std::fs::read_dir(base.join(dir_name)) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        let len = meta.len();
                        let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                        total += len;
                        entries_list.push((mtime, len, entry.path()));
                    }
                }
            }
        }
    }
    if total <= max_bytes {
        return;
    }
    entries_list.sort_by_key(|(mtime, _, _)| *mtime);
    for (_, len, path) in entries_list {
        if total <= target_bytes {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

fn hashed_thumb_cache_path(subdir: &str, url: &str) -> Option<std::path::PathBuf> {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in url.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    settings_file_path().map(|p| p.with_file_name(subdir).join(format!("{hash:016x}.img")))
}

fn playlist_thumb_cache_path(url: &str) -> Option<std::path::PathBuf> {
    hashed_thumb_cache_path("playlist_thumbs", url)
}

fn image_disk_cache_path(url: &str) -> Option<std::path::PathBuf> {
    hashed_thumb_cache_path("thumb_cache", url)
}

fn channel_thumb_cache_path(channel_id: &str) -> Option<std::path::PathBuf> {
    hashed_thumb_cache_path("channel_thumbs", channel_id)
}

fn dir_size_bytes(path: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total += dir_size_bytes(&p);
        } else if let Ok(meta) = entry.metadata() {
            total += meta.len();
        }
    }
    total
}

fn compute_app_cache_size_bytes() -> u64 {
    let Some(base) = settings_file_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) else {
        return 0;
    };
    let mut total = dir_size_bytes(&base.join("thumb_cache"))
        + dir_size_bytes(&base.join("channel_thumbs"))
        + dir_size_bytes(&base.join("playlist_thumbs"));
    if let Ok(entries) = std::fs::read_dir(&base) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with("home_feed_cache_")
                || s.starts_with("subscriptions_cache_")
                || s.starts_with("playlists_cache_")
            {
                if let Ok(meta) = entry.metadata() {
                    total += meta.len();
                }
            }
        }
    }
    total
}

fn clear_app_cache_files() {
    let Some(base) = settings_file_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) else {
        return;
    };
    let _ = std::fs::remove_dir_all(base.join("thumb_cache"));
    let _ = std::fs::remove_dir_all(base.join("channel_thumbs"));
    let _ = std::fs::remove_dir_all(base.join("playlist_thumbs"));
    if let Ok(entries) = std::fs::read_dir(&base) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with("home_feed_cache_")
                || s.starts_with("subscriptions_cache_")
                || s.starts_with("playlists_cache_")
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

fn format_cache_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn home_feed_cache_path(account_id: Option<&str>) -> Option<std::path::PathBuf> {
    let key = account_id.unwrap_or("anon");
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    settings_file_path().map(|p| p.with_file_name(format!("home_feed_cache_{safe}.json")))
}

fn save_home_feed_cache(
    account_id: Option<&str>,
    videos: &[VideoSummary],
    chips: &[CategoryChip],
    continuation_token: Option<&str>,
) {
    let Some(path) = home_feed_cache_path(account_id) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::json!({
        "continuation_token": continuation_token,
        "chips": chips.iter().map(|c| serde_json::json!({
            "text": c.text,
            "params": c.params,
            "is_selected": c.is_selected,
        })).collect::<Vec<_>>(),
        "videos": videos.iter().take(60).map(|v| serde_json::json!({
            "video_id": v.video_id,
            "title": v.title,
            "author": v.author,
            "channel_id": v.channel_id,
            "duration": v.duration,
            "view_count": v.view_count,
            "published_time": v.published_time,
            "thumbnail_url": v.thumbnail_url,
            "avatar_url": v.avatar_url,
            "is_live": v.is_live,
        })).collect::<Vec<_>>(),
    });
    if let Ok(text) = serde_json::to_string(&json) {
        let _ = std::fs::write(path, text);
    }
}

fn load_home_feed_cache(account_id: Option<&str>) -> Option<crate::youtube::HomeData> {
    let path = home_feed_cache_path(account_id)?;
    let raw = std::fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let chips = val
        .get("chips")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    Some(CategoryChip {
                        text: c.get("text")?.as_str()?.to_string(),
                        params: c
                            .get("params")
                            .and_then(|v| v.as_str())
                            .map(str::to_string),
                        is_selected: c
                            .get("is_selected")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let videos = val
        .get("videos")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some(VideoSummary {
                        video_id: v.get("video_id")?.as_str()?.to_string(),
                        title: v.get("title")?.as_str()?.to_string(),
                        author: v.get("author")?.as_str()?.to_string(),
                        channel_id: v
                            .get("channel_id")
                            .and_then(|x| x.as_str())
                            .map(str::to_string),
                        duration: v
                            .get("duration")
                            .and_then(|x| x.as_str())
                            .map(str::to_string),
                        view_count: v
                            .get("view_count")
                            .and_then(|x| x.as_str())
                            .map(str::to_string),
                        published_time: v
                            .get("published_time")
                            .and_then(|x| x.as_str())
                            .map(str::to_string),
                        thumbnail_url: v
                            .get("thumbnail_url")
                            .and_then(|x| x.as_str())
                            .map(str::to_string),
                        avatar_url: v
                            .get("avatar_url")
                            .and_then(|x| x.as_str())
                            .map(str::to_string),
                        is_live: v.get("is_live").and_then(|x| x.as_bool()).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let continuation_token = val
        .get("continuation_token")
        .and_then(|x| x.as_str())
        .map(str::to_string);
    Some(crate::youtube::HomeData {
        videos,
        chips,
        continuation_token,
    })
}

const SEARCH_FILTER_CATEGORIES: &[(&str, &str)] = &[
    ("all", "All"),
    ("videos", "Videos"),
    ("live", "Live"),
    ("today", "Today"),
    ("week", "This week"),
    ("shorts", "Shorts"),
    ("short_dur", "Under 4 min"),
    ("med_dur", "4–20 min"),
    ("long_dur", "Over 20 min"),
    ("4k", "4K"),
    ("popular", "Popular"),
];

fn search_filters_for_key(key: &str) -> Option<innertube_rs::SearchFilters> {
    use innertube_rs::{
        DurationFilter, FeatureFilter, SearchFilters, SearchPrioritize, SearchTypeFilter,
        UploadDateFilter,
    };
    let mut f = SearchFilters::default();
    match key {
        "videos" => f.search_type = Some(SearchTypeFilter::Video),
        "live" => f.features.push(FeatureFilter::Live),
        "today" => f.upload_date = Some(UploadDateFilter::Today),
        "week" => f.upload_date = Some(UploadDateFilter::Week),
        "shorts" => f.search_type = Some(SearchTypeFilter::Shorts),
        "short_dur" => f.duration = Some(DurationFilter::UnderThreeMins),
        "med_dur" => f.duration = Some(DurationFilter::ThreeToTwentyMins),
        "long_dur" => f.duration = Some(DurationFilter::OverTwentyMins),
        "4k" => f.features.push(FeatureFilter::Feature4k),
        "popular" => f.prioritize = Some(SearchPrioritize::Popularity),
        _ => return None,
    }
    Some(f)
}

fn is_recent_upload(published_time: Option<&str>, is_live: bool) -> bool {
    if is_live {
        return true;
    }
    let Some(raw) = published_time else {
        return false;
    };
    let lower = raw.to_ascii_lowercase();
    lower.contains("just now")
        || lower.contains("second")
        || lower.contains("minute")
        || lower.contains("hour")
        || lower.contains("1 day")
        || lower.contains("today")
}

fn subscriptions_cache_path(account_id: Option<&str>) -> Option<std::path::PathBuf> {
    let key = account_id.unwrap_or("default");
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    settings_file_path().map(|p| p.with_file_name(format!("subscriptions_cache_{safe}.json")))
}

fn save_subscriptions_cache(
    account_id: Option<&str>,
    data: &crate::youtube::SubscriptionsData,
) {
    let Some(path) = subscriptions_cache_path(account_id) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::json!({
        "channels": data.channels.iter().map(|c| serde_json::json!({
            "channel_id": c.channel_id,
            "title": c.title,
            "avatar_url": c.avatar_url,
            "subscriber_count": c.subscriber_count,
        })).collect::<Vec<_>>(),
        "videos": data.videos.iter().take(60).map(|v| serde_json::json!({
            "video_id": v.video_id,
            "title": v.title,
            "author": v.author,
            "channel_id": v.channel_id,
            "duration": v.duration,
            "view_count": v.view_count,
            "published_time": v.published_time,
            "thumbnail_url": v.thumbnail_url,
            "avatar_url": v.avatar_url,
            "is_live": v.is_live,
        })).collect::<Vec<_>>(),
    });
    if let Ok(text) = serde_json::to_string(&json) {
        let _ = std::fs::write(path, text);
    }
}

fn load_subscriptions_cache(account_id: Option<&str>) -> Option<crate::youtube::SubscriptionsData> {
    let path = subscriptions_cache_path(account_id)?;
    let raw = std::fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let channels = val
        .get("channels")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    Some(crate::youtube::SubscribedChannel {
                        channel_id: c.get("channel_id")?.as_str()?.to_string(),
                        title: c.get("title")?.as_str()?.to_string(),
                        avatar_url: c
                            .get("avatar_url")
                            .and_then(|v| v.as_str())
                            .map(str::to_string),
                        subscriber_count: c
                            .get("subscriber_count")
                            .and_then(|v| v.as_str())
                            .map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let videos = val
        .get("videos")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some(VideoSummary {
                        video_id: v.get("video_id")?.as_str()?.to_string(),
                        title: v.get("title")?.as_str()?.to_string(),
                        author: v
                            .get("author")
                            .and_then(|a| a.as_str())
                            .unwrap_or("Unknown")
                            .to_string(),
                        channel_id: v
                            .get("channel_id")
                            .and_then(|s| s.as_str())
                            .map(str::to_string),
                        duration: v
                            .get("duration")
                            .and_then(|s| s.as_str())
                            .map(str::to_string),
                        view_count: v
                            .get("view_count")
                            .and_then(|s| s.as_str())
                            .map(str::to_string),
                        published_time: v
                            .get("published_time")
                            .and_then(|s| s.as_str())
                            .map(str::to_string),
                        thumbnail_url: v
                            .get("thumbnail_url")
                            .and_then(|s| s.as_str())
                            .map(str::to_string),
                        avatar_url: v
                            .get("avatar_url")
                            .and_then(|s| s.as_str())
                            .map(str::to_string),
                        is_live: v.get("is_live").and_then(|b| b.as_bool()).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(crate::youtube::SubscriptionsData {
        channels,
        videos,
        continuation_token: None,
    })
}

fn playlists_cache_path(account_id: Option<&str>) -> Option<std::path::PathBuf> {
    let key = account_id.unwrap_or("default");
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    settings_file_path().map(|p| p.with_file_name(format!("playlists_cache_{safe}.json")))
}

fn save_playlists_cache(account_id: Option<&str>, playlists: &[PlaylistSummary]) {
    let Some(path) = playlists_cache_path(account_id) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::json!(playlists.iter().map(|p| serde_json::json!({
        "id": p.id,
        "title": p.title,
        "video_count": p.video_count,
        "thumbnail_url": p.thumbnail_url,
    })).collect::<Vec<_>>());
    if let Ok(text) = serde_json::to_string(&json) {
        let _ = std::fs::write(path, text);
    }
}

fn load_playlists_cache(account_id: Option<&str>) -> Option<Vec<PlaylistSummary>> {
    let path = playlists_cache_path(account_id)?;
    let raw = std::fs::read_to_string(path).ok()?;
    let arr: Vec<serde_json::Value> = serde_json::from_str(&raw).ok()?;
    Some(
        arr.into_iter()
            .filter_map(|p| {
                Some(PlaylistSummary {
                    id: p.get("id")?.as_str()?.to_string(),
                    title: p.get("title")?.as_str()?.to_string(),
                    video_count: p
                        .get("video_count")
                        .and_then(|v| v.as_u64())
                        .map(|n| n as u32),
                    thumbnail_url: p
                        .get("thumbnail_url")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                })
            })
            .collect(),
    )
}

fn history_cache_path(account_id: Option<&str>) -> Option<std::path::PathBuf> {
    let suffix = account_id
        .filter(|id| !id.trim().is_empty())
        .map(|id| {
            id.chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect::<String>()
        })
        .unwrap_or_else(|| "anon".to_string());
    settings_file_path().map(|p| p.with_file_name(format!("history_{suffix}.json")))
}

fn save_history_cache(account_id: Option<&str>, history: &[VideoSummary]) {
    let Some(path) = history_cache_path(account_id) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::json!(history.iter().take(50).map(|v| serde_json::json!({
        "video_id": v.video_id,
        "title": v.title,
        "author": v.author,
        "channel_id": v.channel_id,
        "duration": v.duration,
        "view_count": v.view_count,
        "published_time": v.published_time,
        "thumbnail_url": v.thumbnail_url,
        "avatar_url": v.avatar_url,
        "is_live": v.is_live,
    })).collect::<Vec<_>>());
    if let Ok(text) = serde_json::to_string(&json) {
        let _ = std::fs::write(path, text);
    }
}

fn hidden_videos_path() -> Option<std::path::PathBuf> {
    settings_file_path().and_then(|p| p.parent().map(|d| d.join("hidden_videos.json")))
}

fn load_hidden_video_ids() -> HashSet<String> {
    let Some(path) = hidden_videos_path() else {
        return HashSet::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return HashSet::new();
    };
    serde_json::from_str::<Vec<String>>(&raw)
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

fn save_hidden_video_ids(ids: &HashSet<String>) {
    let Some(path) = hidden_videos_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let list: Vec<&str> = ids.iter().map(String::as_str).collect();
    if let Ok(text) = serde_json::to_string(&list) {
        let _ = std::fs::write(path, text);
    }
}

fn load_history_cache(account_id: Option<&str>) -> Vec<VideoSummary> {
    let Some(path) = history_cache_path(account_id) else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) else {
        return Vec::new();
    };
    arr.into_iter()
        .filter_map(|v| {
            Some(VideoSummary {
                video_id: v.get("video_id")?.as_str()?.to_string(),
                title: v.get("title")?.as_str()?.to_string(),
                author: v
                    .get("author")
                    .and_then(|s| s.as_str())
                    .unwrap_or("Unknown")
                    .to_string(),
                channel_id: v
                    .get("channel_id")
                    .and_then(|s| s.as_str())
                    .map(str::to_string),
                duration: v
                    .get("duration")
                    .and_then(|s| s.as_str())
                    .map(str::to_string),
                view_count: v
                    .get("view_count")
                    .and_then(|s| s.as_str())
                    .map(str::to_string),
                published_time: v
                    .get("published_time")
                    .and_then(|s| s.as_str())
                    .map(str::to_string),
                thumbnail_url: v
                    .get("thumbnail_url")
                    .and_then(|s| s.as_str())
                    .map(str::to_string),
                avatar_url: v
                    .get("avatar_url")
                    .and_then(|s| s.as_str())
                    .map(str::to_string),
                is_live: v.get("is_live").and_then(|b| b.as_bool()).unwrap_or(false),
            })
        })
        .collect()
}

fn video_progress_path() -> Option<std::path::PathBuf> {
    settings_file_path().map(|p| p.with_file_name("video_progress.json"))
}

fn load_video_progress() -> HashMap<String, f64> {
    let Some(path) = video_progress_path() else {
        return HashMap::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str::<HashMap<String, f64>>(&raw).unwrap_or_default()
}

fn save_video_progress(progress: &HashMap<String, f64>) {
    let Some(path) = video_progress_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(progress) {
        let _ = std::fs::write(path, text);
    }
}

fn expected_platform_asset_suffix() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "windows-x86_64.zip"
    }
    #[cfg(target_os = "macos")]
    {
        "macos-arm64.zip"
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        "linux-x86_64.tar.gz"
    }
}

fn parse_semver_tuple(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let core = clean.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver_tuple(latest), parse_semver_tuple(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

#[cfg(not(target_os = "windows"))]
fn find_local_update_script() -> Option<std::path::PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("update.sh");
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let installed = std::path::PathBuf::from(home).join(".local/share/rustytube/update.sh");
        if installed.is_file() {
            return Some(installed);
        }
    }
    let repo_script = std::path::PathBuf::from("packaging/linux/update.sh");
    if repo_script.is_file() {
        return Some(repo_script);
    }
    None
}

fn resolve_restart_executable() -> Option<std::path::PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        let s = exe.to_string_lossy();
        if let Some(clean) = s.strip_suffix(" (deleted)") {
            let p = std::path::PathBuf::from(clean);
            if p.exists() {
                return Some(p);
            }
        } else if exe.exists() {
            return Some(exe);
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = std::env::var_os("HOME") {
        let local_bin = std::path::PathBuf::from(home).join(".local/bin/youtube-gpui");
        if local_bin.exists() {
            return Some(local_bin);
        }
    }
    None
}

fn open_url_in_browser(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
        Ok(())
    }
}

const SPONSORBLOCK_CATEGORY_KEYS: &[(&str, &str)] = &[
    ("sponsor", "Sponsor"),
    ("selfpromo", "Self-Promotion"),
    ("interaction", "Interaction Reminder"),
    ("intro", "Intro"),
    ("outro", "Outro"),
    ("preview", "Preview / Recap"),
    ("music_offtopic", "Non-Music Section"),
    ("filler", "Filler / Tangent"),
];

fn load_sponsorblock_categories() -> HashMap<String, String> {
    let mut map = HashMap::new();
    for &(key, _) in SPONSORBLOCK_CATEGORY_KEYS {
        let mode = load_saved_string(&format!("sponsorblock_cat_{key}"), "auto");
        map.insert(key.to_string(), mode);
    }
    map
}

fn default_sidebar_order() -> Vec<NavSection> {
    vec![
        NavSection::Home,
        NavSection::Subscriptions,
        NavSection::Playlists,
        NavSection::Downloads,
        NavSection::History,
    ]
}

fn sidebar_section_key(s: NavSection) -> &'static str {
    match s {
        NavSection::Home => "home",
        NavSection::Subscriptions => "subscriptions",
        NavSection::Playlists => "playlists",
        NavSection::Downloads => "downloads",
        NavSection::History => "history",
    }
}

fn sidebar_section_label(s: NavSection) -> &'static str {
    match s {
        NavSection::Home => "Home",
        NavSection::Subscriptions => "Subscriptions",
        NavSection::Playlists => "Playlists",
        NavSection::Downloads => "Downloads",
        NavSection::History => "History",
    }
}

fn load_sidebar_order() -> Vec<NavSection> {
    let raw = load_saved_string("sidebar_order", "");
    let mut order = Vec::new();
    for part in raw.split(',') {
        let sec = match part.trim() {
            "home" => Some(NavSection::Home),
            "subscriptions" => Some(NavSection::Subscriptions),
            "playlists" => Some(NavSection::Playlists),
            "downloads" => Some(NavSection::Downloads),
            "history" => Some(NavSection::History),
            _ => None,
        };
        if let Some(s) = sec {
            if !order.contains(&s) {
                order.push(s);
            }
        }
    }
    for s in default_sidebar_order() {
        if !order.contains(&s) {
            order.push(s);
        }
    }
    order
}

fn save_sidebar_order(order: &[NavSection]) {
    let serialized: Vec<&str> = order.iter().map(|s| sidebar_section_key(*s)).collect();
    save_string_setting("sidebar_order", &serialized.join(","));
}

/// Removes hidden, duplicate, and current-video entries from Up Next, sinks recently watched
/// videos below unseen ones, and interleaves channels so top recommendations feel varied.
fn diversify_up_next_videos(
    candidates: Vec<VideoSummary>,
    current_video_id: &str,
    hidden_ids: &HashSet<String>,
    recent_watched_ids: &HashSet<String>,
) -> Vec<VideoSummary> {
    let mut seen_ids = HashSet::new();
    let mut unseen = Vec::new();
    let mut watched = Vec::new();
    for v in candidates {
        if v.video_id.is_empty()
            || v.video_id == current_video_id
            || hidden_ids.contains(&v.video_id)
            || !seen_ids.insert(v.video_id.clone())
        {
            continue;
        }
        if recent_watched_ids.contains(&v.video_id) {
            watched.push(v);
        } else {
            unseen.push(v);
        }
    }

    let mut seen_channels = HashSet::new();
    let mut primary = Vec::with_capacity(unseen.len());
    let mut deferred = Vec::new();
    for v in unseen {
        let ch_key = v
            .channel_id
            .as_deref()
            .filter(|c| !c.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| v.author.to_ascii_lowercase());
        if ch_key.is_empty() || seen_channels.insert(ch_key) {
            primary.push(v);
        } else {
            deferred.push(v);
        }
    }

    primary.extend(deferred);
    primary.extend(watched);
    primary
}

#[cfg(test)]
mod update_tests {
    use super::{VideoSummary, diversify_up_next_videos, is_newer_version, pick_stream_for_pref};
    use crate::youtube::StreamOption;
    use std::collections::HashSet;

    fn dummy_video(id: &str, channel: &str) -> VideoSummary {
        VideoSummary {
            video_id: id.to_string(),
            title: format!("Title {id}"),
            author: channel.to_string(),
            channel_id: Some(channel.to_string()),
            duration: None,
            view_count: None,
            published_time: None,
            thumbnail_url: None,
            avatar_url: None,
            is_live: false,
        }
    }

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("0.1.9", "0.1.8"));
        assert!(is_newer_version("v0.2.0", "0.1.8"));
        assert!(!is_newer_version("0.1.8", "0.1.8"));
        assert!(!is_newer_version("0.1.7", "0.1.8"));
    }

    #[test]
    fn up_next_filters_hidden_dedupes_and_diversifies() {
        let input = vec![
            dummy_video("cur", "chA"),
            dummy_video("v1", "chA"),
            dummy_video("v2", "chA"),
            dummy_video("hidden1", "chB"),
            dummy_video("watched1", "chC"),
            dummy_video("v3", "chB"),
            dummy_video("v1", "chA"),
        ];
        let hidden = HashSet::from(["hidden1".to_string()]);
        let watched = HashSet::from(["watched1".to_string()]);
        let out = diversify_up_next_videos(input, "cur", &hidden, &watched);
        let ids: Vec<&str> = out.iter().map(|v| v.video_id.as_str()).collect();
        assert_eq!(ids, vec!["v1", "v3", "v2", "watched1"]);
    }

    #[test]
    fn picks_ultrawide_quality_by_label_tier() {
        let opts = vec![
            StreamOption {
                label: "1080p".into(),
                url: "u1080".into(),
                height: 802,
                is_muxed: false,
            },
            StreamOption {
                label: "720p".into(),
                url: "u720".into(),
                height: 534,
                is_muxed: false,
            },
            StreamOption {
                label: "480p".into(),
                url: "u480".into(),
                height: 356,
                is_muxed: false,
            },
            StreamOption {
                label: "360p".into(),
                url: "u360".into(),
                height: 268,
                is_muxed: false,
            },
        ];
        assert_eq!(pick_stream_for_pref(&opts, "360").unwrap().label, "360p");
        assert_eq!(pick_stream_for_pref(&opts, "720p").unwrap().label, "720p");
        assert_eq!(pick_stream_for_pref(&opts, "1080p60").unwrap().label, "1080p");
    }
}

