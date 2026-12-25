pub mod cards;
pub mod watch;

use crate::app::cards::{
    render_compact_skeleton_row, render_compact_video_row, render_grid_skeleton_card,
    render_grid_video_card, render_youtube_logo,
};
use crate::auth;
use crate::player::MpvPlayer;
use crate::youtube::{AccountProfile, CategoryChip, VideoSummary, WatchData, YouTubeService};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarGroup, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::component::{ActiveTheme, Icon, Sizable as _, StyledExt as _, Theme, ThemeMode};
use gpui_kit::{
    AnyElement, AppContext as _, AsyncWindowContext, Context, Entity, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, Render, RenderImage, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription, Task, Window,
    div, img, prelude::FluentBuilder as _, px,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Home,
    Trending,
    History,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Feed(NavSection),
    Search(String),
    Watch(String),
    Settings,
}

pub struct YouTubeApp {
    pub yt: Arc<YouTubeService>,
    pub player: Arc<MpvPlayer>,
    pub sidebar_collapsed: bool,
    pub route: Route,

    pub search_input: Entity<InputState>,
    pub seek_slider: Entity<SliderState>,
    pub volume_slider: Entity<SliderState>,

    pub home_chips: Vec<CategoryChip>,
    pub active_chip: Option<String>,
    pub feed_videos: Vec<VideoSummary>,
    pub feed_loading: bool,
    pub feed_error: Option<String>,

    pub search_videos: Vec<VideoSummary>,
    pub search_loading: bool,
    pub search_error: Option<String>,

    pub watch_data: Option<WatchData>,
    pub watch_loading: bool,
    pub watch_error: Option<String>,
    pub description_expanded: bool,
    pub theater_mode: bool,
    pub selected_quality: String,

    pub history: Vec<VideoSummary>,
    pub subscribed_channels: HashSet<String>,
    pub liked_videos: HashSet<String>,
    pub thumbnails: HashMap<String, Arc<RenderImage>>,
    pub channel_avatars: HashMap<String, Arc<RenderImage>>,
    loading_thumbs: HashSet<String>,
    loading_channel_avatars: HashSet<String>,

    pub account: Option<AccountProfile>,
    pub login_in_progress: bool,
    pub login_error: Option<String>,

    is_seeking: bool,
    last_frame_seq: u64,
    last_pos_tenths: u64,
    _player_poll_task: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl YouTubeApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved_cookie = auth::load_saved_cookie();
        let has_saved_cookie = saved_cookie.is_some();
        let yt = Arc::new(
            YouTubeService::new(saved_cookie).expect("Failed to initialize YouTubeService"),
        );
        let player = Arc::new(MpvPlayer::new());

        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search YouTube"));
        let seek_slider = cx.new(|_| SliderState::new().min(0.0).max(100.0).step(0.5));
        let volume_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(85.0)
        });

        let search_sub = cx.subscribe_in(&search_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let query = state.read(cx).value().trim().to_string();
                if !query.is_empty() {
                    this.perform_search(query, cx);
                }
            }
        });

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
            this.player.set_volume(val.start() as f64);
            cx.notify();
        });

        let poll_task = cx.spawn_in(window, async move |this, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;

                let should_continue = this
                    .update_in(cx, |app, window, cx| {
                        if !matches!(app.route, Route::Watch(_)) {
                            return;
                        }
                        let snap = app.player.snapshot();
                        let pos_tenths = (snap.position_secs * 10.0) as u64;
                        let changed = snap.frame_seq != app.last_frame_seq
                            || pos_tenths != app.last_pos_tenths;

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

                        if changed {
                            app.last_frame_seq = snap.frame_seq;
                            app.last_pos_tenths = pos_tenths;
                            cx.notify();
                        }
                    })
                    .is_ok();

                if !should_continue {
                    break;
                }
            }
        });

        let mut app = Self {
            yt,
            player,
            sidebar_collapsed: false,
            route: Route::Feed(NavSection::Home),
            search_input,
            seek_slider,
            volume_slider,
            home_chips: Vec::new(),
            active_chip: None,
            feed_videos: Vec::new(),
            feed_loading: true,
            feed_error: None,
            search_videos: Vec::new(),
            search_loading: false,
            search_error: None,
            watch_data: None,
            watch_loading: false,
            watch_error: None,
            description_expanded: false,
            theater_mode: false,
            selected_quality: "Auto".to_string(),
            history: Vec::new(),
            subscribed_channels: HashSet::new(),
            liked_videos: HashSet::new(),
            thumbnails: HashMap::new(),
            channel_avatars: HashMap::new(),
            loading_thumbs: HashSet::new(),
            loading_channel_avatars: HashSet::new(),
            account: None,
            login_in_progress: false,
            login_error: None,
            is_seeking: false,
            last_frame_seq: 0,
            last_pos_tenths: 0,
            _player_poll_task: poll_task,
            _subscriptions: vec![search_sub, seek_sub, vol_sub],
        };

        if has_saved_cookie {
            app.refresh_account(cx);
        }
        app.load_home_feed(None, cx);
        app
    }

    pub fn refresh_account(&mut self, cx: &mut Context<Self>) {
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_active_account_blocking() })
                .await;
            this.update(cx, |app, cx| {
                if let Ok(Some(profile)) = res {
                    if let Some(av) = &profile.avatar_url {
                        app.enqueue_image(av.clone(), cx);
                    }
                    app.account = Some(profile);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn start_webview_login(&mut self, cx: &mut Context<Self>) {
        if self.login_in_progress {
            return;
        }
        self.login_in_progress = true;
        self.login_error = None;
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let cookie = auth::launch_webview_login_blocking()?;
                    let profile = yt.set_cookie_blocking(Some(cookie))?;
                    Ok::<_, anyhow::Error>(profile)
                })
                .await;

            this.update(cx, |app, cx| {
                app.login_in_progress = false;
                match res {
                    Ok(profile) => {
                        if let Some(p) = &profile {
                            if let Some(av) = &p.avatar_url {
                                app.enqueue_image(av.clone(), cx);
                            }
                        }
                        app.account = profile.or_else(|| {
                            Some(AccountProfile {
                                name: "YouTube Account".to_string(),
                                avatar_url: None,
                            })
                        });
                        app.login_error = None;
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

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        let _ = auth::clear_cookie();
        let yt = self.yt.clone();
        self.account = None;
        self.login_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let _ = cx
                .background_spawn(async move { yt.set_cookie_blocking(None) })
                .await;
            this.update(cx, |app, cx| {
                app.load_home_feed(None, cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn navigate_home(&mut self, cx: &mut Context<Self>) {
        self.route = Route::Feed(NavSection::Home);
        if self.feed_videos.is_empty() && !self.feed_loading {
            self.load_home_feed(None, cx);
        }
        cx.notify();
    }

    pub fn navigate_trending(&mut self, cx: &mut Context<Self>) {
        self.route = Route::Feed(NavSection::Trending);
        self.feed_loading = true;
        self.feed_error = None;
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.fetch_trending_blocking() })
                .await;

            this.update(cx, |app, cx| {
                app.feed_loading = false;
                match res {
                    Ok(videos) => {
                        app.enqueue_video_images(&videos, cx);
                        app.feed_videos = videos;
                    }
                    Err(e) => {
                        app.feed_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn load_home_feed(&mut self, chip_params: Option<String>, cx: &mut Context<Self>) {
        self.route = Route::Feed(NavSection::Home);
        self.active_chip = chip_params.clone();
        self.feed_loading = true;
        self.feed_error = None;
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    if let Some(tab_p) = chip_params
                        .as_deref()
                        .and_then(|p| p.strip_prefix("trending:"))
                    {
                        yt.fetch_trending_tab_blocking(Some(tab_p.to_string()))
                    } else {
                        yt.fetch_home_blocking(chip_params)
                    }
                })
                .await;

            this.update(cx, |app, cx| {
                app.feed_loading = false;
                match res {
                    Ok(data) => {
                        if !data.chips.is_empty() {
                            app.home_chips = data.chips;
                        }
                        app.enqueue_video_images(&data.videos, cx);
                        app.feed_videos = data.videos;
                    }
                    Err(e) => {
                        app.feed_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn perform_search(&mut self, query: String, cx: &mut Context<Self>) {
        self.route = Route::Search(query.clone());
        self.search_loading = true;
        self.search_error = None;
        self.search_videos.clear();
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.search_blocking(query) })
                .await;

            this.update(cx, |app, cx| {
                app.search_loading = false;
                match res {
                    Ok(videos) => {
                        app.enqueue_video_images(&videos, cx);
                        app.search_videos = videos;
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

    pub fn open_video(
        &mut self,
        summary: VideoSummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let video_id = summary.video_id.clone();
        self.history.retain(|v| v.video_id != video_id);
        self.history.insert(0, summary);
        if self.history.len() > 50 {
            self.history.truncate(50);
        }

        self.route = Route::Watch(video_id.clone());
        self.watch_loading = true;
        self.watch_error = None;
        self.watch_data = None;
        self.description_expanded = false;
        self.seek_slider
            .update(cx, |s, cx| s.set_value(SliderValue::Single(0.0), window, cx));
        cx.notify();

        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { yt.load_watch_blocking(video_id) })
                .await;

            this.update(cx, |app, cx| {
                app.watch_loading = false;
                match res {
                    Ok(watch) => {
                        app.enqueue_video_images(&watch.related_videos, cx);
                        if let Some(avatar) = &watch.detail.author_avatar {
                            app.enqueue_image(avatar.clone(), cx);
                        }
                        for c in &watch.comments {
                            if let Some(av) = &c.avatar_url {
                                app.enqueue_image(av.clone(), cx);
                            }
                        }

                        if let Some(url) = &watch.selected_video_url {
                            let label = watch
                                .stream_options
                                .iter()
                                .find(|o| &o.url == url)
                                .map(|o| o.label.clone())
                                .unwrap_or_else(|| "Auto".to_string());
                            app.selected_quality = label;
                            app.player.load(url.clone(), watch.audio_url.clone());
                        }
                        app.watch_data = Some(watch);
                    }
                    Err(e) => {
                        app.watch_error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn cycle_quality(&mut self, cx: &mut Context<Self>) {
        let Some(watch) = &self.watch_data else {
            return;
        };
        if watch.stream_options.is_empty() {
            return;
        }
        let cur_idx = watch
            .stream_options
            .iter()
            .position(|o| o.label == self.selected_quality)
            .unwrap_or(0);
        let next = &watch.stream_options[(cur_idx + 1) % watch.stream_options.len()];
        self.selected_quality = next.label.clone();
        let audio = if next.is_muxed {
            None
        } else {
            watch.audio_url.clone()
        };
        let pos = self.player.snapshot().position_secs;
        self.player.load(next.url.clone(), audio);
        if pos > 1.0 {
            self.player.seek(pos);
        }
        cx.notify();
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
        self.loading_channel_avatars.insert(channel_id.clone());
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let cid_bg = channel_id.clone();
            let res = cx
                .background_spawn(async move { yt.fetch_channel_avatar_blocking(cid_bg) })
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

    fn enqueue_image(&mut self, url: String, cx: &mut Context<Self>) {
        if self.thumbnails.contains_key(&url) || self.loading_thumbs.contains(&url) {
            return;
        }
        self.loading_thumbs.insert(url.clone());
        let yt = self.yt.clone();
        cx.spawn(async move |this, cx| {
            let url_bg = url.clone();
            let res = cx
                .background_spawn(async move { yt.fetch_image_blocking(url_bg) })
                .await;

            this.update(cx, |app, cx| {
                app.loading_thumbs.remove(&url);
                if let Ok(img) = res {
                    app.thumbnails.insert(url, img);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn render_header(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(56.))
            .px_4()
            .gap_4()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            // Left: Hamburger + YouTube Logo
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        Button::new("toggle-sidebar")
                            .ghost()
                            .small()
                            .icon(LucideIcon::Menu)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sidebar_collapsed = !this.sidebar_collapsed;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("youtube-logo-home")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate_home(cx);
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
                                div()
                                    .flex_1()
                                    .pl_3()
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
                            .bg(cx.theme().secondary.opacity(0.7))
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().secondary))
                            .child(
                                Icon::new(LucideIcon::Mic)
                                    .size(px(18.))
                                    .text_color(cx.theme().foreground),
                            ),
                    ),
            )
            // Right: + Create, Bell, and Profile vector/avatar
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .child(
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
                    .child(
                        div()
                            .id("header-notifications")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(36.))
                            .h(px(36.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().secondary.opacity(0.7)))
                            .child(
                                Icon::new(LucideIcon::Bell)
                                    .size(px(19.))
                                    .text_color(cx.theme().foreground),
                            ),
                    )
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
                                    this.route = Route::Settings;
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

    fn render_sidebar(&self, _cx_unused: &mut Context<Self>) -> AnyElement {
        let is_home = matches!(self.route, Route::Feed(NavSection::Home));
        let is_trending = matches!(self.route, Route::Feed(NavSection::Trending));
        let is_history = matches!(self.route, Route::Feed(NavSection::History));
        let is_settings = matches!(self.route, Route::Settings);

        Sidebar::new("youtube-sidebar")
            .w(px(220.))
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(self.sidebar_collapsed)
            .child(
                SidebarGroup::new("Browse").child(
                    SidebarMenu::new()
                        .child(
                            SidebarMenuItem::new("Home")
                                .icon(LucideIcon::House)
                                .active(is_home)
                                .on_click(_cx_unused.listener(|this, _, _, cx| {
                                    this.navigate_home(cx);
                                })),
                        )
                        .child(
                            SidebarMenuItem::new("Trending")
                                .icon(LucideIcon::Flame)
                                .active(is_trending)
                                .on_click(_cx_unused.listener(|this, _, _, cx| {
                                    this.navigate_trending(cx);
                                })),
                        ),
                ),
            )
            .child(
                SidebarGroup::new("You").child(
                    SidebarMenu::new()
                        .child(
                            SidebarMenuItem::new("History")
                                .icon(LucideIcon::Clock)
                                .active(is_history)
                                .on_click(_cx_unused.listener(|this, _, _, cx| {
                                    this.route = Route::Feed(NavSection::History);
                                    cx.notify();
                                })),
                        )
                        .child(
                            SidebarMenuItem::new("Settings")
                                .icon(LucideIcon::Settings)
                                .active(is_settings)
                                .on_click(_cx_unused.listener(|this, _, _, cx| {
                                    this.route = Route::Settings;
                                    cx.notify();
                                })),
                        ),
                ),
            )
            .into_any_element()
    }

    fn grid_card_width(&self, window: &Window) -> f32 {
        let viewport_w: f32 = window.viewport_size().width.into();
        let sidebar_w: f32 = if self.sidebar_collapsed { 56.0 } else { 220.0 };
        let avail_w = (viewport_w - sidebar_w - 48.0).max(300.0);
        let cols = ((avail_w / 300.0).floor() as usize).max(1);
        let gap_total = (cols.saturating_sub(1) as f32) * 16.0;
        ((avail_w - gap_total) / (cols as f32)).max(240.0)
    }

    fn render_feed_page(
        &self,
        section: NavSection,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if section == NavSection::History {
            return self.render_history_page(window, cx);
        }
        let card_w = self.grid_card_width(window);

        div()
            .id("feed-scroll")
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
                            let selected = self.active_chip == chip.params
                                || (self.active_chip.is_none() && chip.is_selected);
                            let params = chip.params.clone();
                            div()
                                .id(SharedString::from(format!("chip-{i}")))
                                .px_3()
                                .py_1p5()
                                .rounded(px(8.))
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
                                    this.load_home_feed(params.clone(), cx);
                                }))
                                .child(chip.text.clone())
                        })),
                )
            })
            .when(section == NavSection::Trending, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .text_xl()
                        .font_bold()
                        .text_color(cx.theme().foreground)
                        .child("Trending"),
                )
            })
            .when(self.feed_loading, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_4()
                        .children((0..12).map(|i| render_grid_skeleton_card(i, card_w, cx))),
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
                                        if section == NavSection::Trending {
                                            this.navigate_trending(cx);
                                        } else {
                                            this.load_home_feed(this.active_chip.clone(), cx);
                                        }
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
                            render_grid_video_card(
                                video,
                                card_w,
                                thumb,
                                avatar,
                                cx.listener(move |this, _, window, cx| {
                                    this.open_video(v.clone(), window, cx);
                                }),
                                cx,
                            )
                        })),
                )
            })
            .into_any_element()
    }

    fn render_history_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let card_w = self.grid_card_width(window);
        div()
            .id("history-scroll")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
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
                            render_grid_video_card(
                                video,
                                card_w,
                                thumb,
                                avatar,
                                cx.listener(move |this, _, window, cx| {
                                    this.open_video(v.clone(), window, cx);
                                }),
                                cx,
                            )
                        })),
                )
            })
            .into_any_element()
    }

    fn render_search_page(&self, query: &str, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("search-scroll")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .p_5()
            .gap_4()
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .child(format!("Results for \"{query}\"")),
            )
            .when(self.search_loading, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .max_w(px(960.))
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
                        .max_w(px(960.))
                        .children(self.search_videos.iter().map(|video| {
                            let thumb = video
                                .thumbnail_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u));
                            let v = video.clone();
                            render_compact_video_row(
                                "search-row",
                                video,
                                thumb,
                                true,
                                cx.listener(move |this, _, window, cx| {
                                    this.open_video(v.clone(), window, cx);
                                }),
                                cx,
                            )
                        })),
                )
            })
            .into_any_element()
    }

    fn render_settings_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_dark = cx.theme().mode.is_dark();
        let is_signed_in = self.account.is_some();
        let account_name = self
            .account
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "Not signed in".to_string());

        div()
            .id("settings-scroll")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .gap_5()
            .max_w(px(720.))
            .child(
                div()
                    .text_xl()
                    .font_bold()
                    .text_color(cx.theme().foreground)
                    .child("Settings"),
            )
            // Account / YouTube Login Card
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .rounded(cx.theme().radius_lg)
                    .bg(cx.theme().secondary.opacity(0.5))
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
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child("YouTube Account"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(if is_signed_in {
                                                format!("Signed in as {account_name}")
                                            } else {
                                                "Sign in via WebView to load personalized feed and account cookies".to_string()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .when(!is_signed_in, |this| {
                                        this.child(
                                            Button::new("settings-login")
                                                .primary()
                                                .small()
                                                .loading(self.login_in_progress)
                                                .icon(LucideIcon::User)
                                                .label(if self.login_in_progress {
                                                    "Signing in…"
                                                } else {
                                                    "Sign in with YouTube"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.start_webview_login(cx);
                                                })),
                                        )
                                    })
                                    .when(is_signed_in, |this| {
                                        this.child(
                                            Button::new("settings-logout")
                                                .outline()
                                                .small()
                                                .label("Sign out")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.sign_out(cx);
                                                })),
                                        )
                                    }),
                            ),
                    )
                    .when_some(self.login_error.clone(), |this, err| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(err),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .p_4()
                    .rounded(cx.theme().radius_lg)
                    .bg(cx.theme().secondary.opacity(0.5))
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
                                    .child("Appearance"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Switch between Dark and Light theme"),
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
                                    ThemeMode::Light
                                } else {
                                    ThemeMode::Dark
                                };
                                Theme::change(next, Some(window), cx);
                            }),
                    ),
            )
            .into_any_element()
    }
}

impl Render for YouTubeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.route.clone() {
            Route::Feed(section) => self.render_feed_page(section, window, cx),
            Route::Search(q) => self.render_search_page(&q, cx),
            Route::Watch(_) => self.render_watch_page(window, cx),
            Route::Settings => self.render_settings_page(cx),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_header(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(div().flex_1().min_w_0().min_h_0().child(content)),
            )
    }
}
