use crate::app::{PlayerSettingsTab, PlayerUiBg, YouTubeApp, save_bool_setting};
use crate::app::cards::{render_avatar, render_compact_skeleton_row, render_compact_video_row};
use crate::app::swipe_cue::{hover_bar_height, pop_icon_scale};
use crate::player::format_duration;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::base::Disableable as _;
use gpui_kit::Focusable as _;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme, Icon, Sizable as _, StyledExt as _};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, Bounds, Context, Corners, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ObjectFit, ParentElement as _, PathBuilder,
    Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window,
    canvas, div, ease_in_out, img, PaintQuad, point, prelude::FluentBuilder as _, px, rgb, size,
};

impl YouTubeApp {
    fn watch_layout_metrics(&self, window: &Window) -> (bool, f32, f32, gpui_kit::Pixels) {
        let theater = self.theater_mode;
        let viewport_w: f32 = window.viewport_size().width.into();
        let sidebar_w: f32 = if self.sidebar_collapsed { 52.0 } else { 216.0 };
        let stacked = theater || viewport_w < 1020.0;
        let hide_up_next = self.is_zen_up_next_hidden();
        let up_next_col_w: f32 = if stacked || hide_up_next {
            0.0
        } else {
            let max_w = (viewport_w * 0.48).clamp(320.0, 560.0);
            self.up_next_width.clamp(260.0, max_w)
        };
        let up_next_total_w: f32 = if stacked || hide_up_next {
            0.0
        } else {
            up_next_col_w + 24.0
        };
        let padding_w: f32 = 40.0;
        let raw_player_w = (viewport_w - sidebar_w - up_next_total_w - padding_w).max(280.0);
        let player_w = if hide_up_next && !theater {
            raw_player_w.min(960.0)
        } else {
            raw_player_w
        };
        let player_height = px((player_w * (9.0 / 16.0)).clamp(200.0, 760.0));
        (stacked, up_next_col_w, player_w, player_height)
    }

    pub fn render_watch_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let is_fullscreen = self.player_fullscreen || window.is_fullscreen();
        if self.watch_loading && self.watch_data.is_none() {
            let (stacked, up_next_col_w, player_w, player_h) = self.watch_layout_metrics(window);
            let zen_centered = self.is_zen_up_next_hidden() && !self.theater_mode;
            let snapshot = self.player.snapshot();
            let fallback_watch = crate::youtube::WatchData {
                detail: crate::youtube::VideoDetail {
                    video_id: self
                        .miniplayer_video
                        .as_ref()
                        .map(|v| v.video_id.clone())
                        .unwrap_or_default(),
                    title: self
                        .miniplayer_video
                        .as_ref()
                        .map(|v| v.title.clone())
                        .unwrap_or_default(),
                    author: self
                        .miniplayer_video
                        .as_ref()
                        .map(|v| v.author.clone())
                        .unwrap_or_default(),
                    channel_id: self
                        .miniplayer_video
                        .as_ref()
                        .and_then(|v| v.channel_id.clone())
                        .unwrap_or_default(),
                    author_avatar: self
                        .miniplayer_video
                        .as_ref()
                        .and_then(|v| v.avatar_url.clone()),
                    view_count: self
                        .miniplayer_video
                        .as_ref()
                        .and_then(|v| v.view_count.clone()),
                    published_date: self
                        .miniplayer_video
                        .as_ref()
                        .and_then(|v| v.published_time.clone()),
                    like_count: None,
                    like_count_text: None,
                    description: String::new(),
                    duration_seconds: 0,
                    is_live: self
                        .miniplayer_video
                        .as_ref()
                        .is_some_and(|v| v.is_live),
                },
                stream_options: Vec::new(),
                selected_video_url: None,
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
            };

            if is_fullscreen {
                let vp_w: f32 = window.viewport_size().width.into();
                return div()
                    .size_full()
                    .bg(rgb(0x000000))
                    .child(self.render_player_viewport(
                        &snapshot,
                        &fallback_watch,
                        vp_w,
                        None,
                        true,
                        window,
                        cx,
                    ))
                    .into_any_element();
            }

            let player_viewport = self.render_player_viewport(
                &snapshot,
                &fallback_watch,
                player_w,
                Some(player_h),
                false,
                window,
                cx,
            );

            let left_col = div()
                .flex()
                .flex_col()
                .map(|d| {
                    if zen_centered {
                        d.w(px(player_w)).mx_auto()
                    } else {
                        d.flex_1().min_w_0()
                    }
                })
                .gap_4()
                .child(player_viewport)
                .child(Skeleton::new().w(px(460.)).h(px(24.)).rounded(cx.theme().radius))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(Skeleton::new().w(px(40.)).h(px(40.)).rounded_full())
                        .child(
                            Skeleton::new()
                                .w(px(180.))
                                .h(px(16.))
                                .rounded(cx.theme().radius),
                        ),
                )
                .child(
                    Skeleton::new()
                        .w_full()
                        .h(px(96.))
                        .rounded(cx.theme().radius_lg),
                );

            if stacked {
                return div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .p_5()
                    .gap_6()
                    .child(left_col)
                    .when(!self.is_zen_up_next_hidden(), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .w_full()
                                .gap_2()
                                .children((0..6).map(|i| render_compact_skeleton_row(i, false, cx))),
                        )
                    })
                    .into_any_element();
            }

            return div()
                .flex()
                .flex_row()
                .items_start()
                .size_full()
                .p_5()
                .gap_3()
                .child(left_col)
                .when(!self.is_zen_up_next_hidden(), |d| {
                    d.child(div().w(px(8.)).flex_shrink_0()).child(
                        div()
                            .flex()
                            .flex_col()
                            .w(px(up_next_col_w))
                            .flex_shrink_0()
                            .gap_2()
                            .children((0..6).map(|i| render_compact_skeleton_row(i, false, cx))),
                    )
                })
                .into_any_element();
        }

        if let Some(err) = &self.watch_error {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .size_full()
                .gap_3()
                .p_8()
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .text_color(cx.theme().danger)
                        .child("Could not load video"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(err.clone()),
                )
                .child(
                    Button::new("watch-back-home")
                        .label("Back to Home")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate_home(cx);
                        })),
                )
                .into_any_element();
        }

        let Some(watch) = self.watch_data.clone() else {
            return div().into_any_element();
        };

        let snapshot = self.player.snapshot();

        if is_fullscreen {
            let vp_w: f32 = window.viewport_size().width.into();
            return div()
                .size_full()
                .bg(rgb(0x000000))
                .child(self.render_player_viewport(
                    &snapshot,
                    &watch,
                    vp_w,
                    None,
                    true,
                    window,
                    cx,
                ))
                .into_any_element();
        }

        let (stacked, up_next_col_w, player_w, player_height) = self.watch_layout_metrics(window);

        if !self.watch_loading
            && !self.up_next_loading_more
            && self.up_next_continuation.is_some()
            && !self.is_zen_up_next_hidden()
        {
            let handle = if stacked {
                &self.watch_left_scroll_handle
            } else {
                &self.watch_right_scroll_handle
            };
            let offset_y: f32 = (-handle.offset().y).into();
            let max_y: f32 = handle.max_offset().y.into();
            if max_y > 0.0 && offset_y >= (max_y - 350.0) {
                self.load_more_up_next(cx);
            }
        }

        let player_viewport =
            self.render_player_viewport(&snapshot, &watch, player_w, Some(player_height), false, window, cx);
        let metadata_and_comments = self.render_watch_metadata(&watch, window, cx);
        let hide_up_next = self.is_zen_up_next_hidden();
        let chapters_for_col = parse_video_chapters(&watch.detail.description);
        let show_chapters_only = hide_up_next && self.chapters_sidebar_open && !chapters_for_col.is_empty();
        let zen_centered = hide_up_next && !show_chapters_only && !self.theater_mode;
        let related_column = if !hide_up_next {
            Some(self.render_up_next(&watch, window, cx))
        } else if show_chapters_only {
            Some(self.render_chapters_panel(&watch, false, cx))
        } else {
            None
        };

        if stacked || zen_centered {
            let watch_inner = div()
                .id("watch-scroll")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.watch_left_scroll_handle)
                .p_5()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_6()
                        .map(|d| {
                            if zen_centered {
                                d.w(px(player_w)).mx_auto()
                            } else {
                                d.w_full()
                            }
                        })
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .child(player_viewport)
                                .child(metadata_and_comments),
                        )
                        .when_some(related_column, |d, col| d.child(div().w_full().child(col))),
                );

            return div()
                .relative()
                .size_full()
                .child(watch_inner)
                .when(self.show_scrollbars, |d| {
                    d.child(Scrollbar::vertical(&self.watch_left_scroll_handle))
                })
                .into_any_element();
        }

        div()
            .id("watch-split")
            .flex()
            .flex_row()
            .size_full()
            .gap_3()
            .p_5()
            .overflow_hidden()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(
                        div()
                            .id("watch-left-scroll")
                            .flex()
                            .flex_col()
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.watch_left_scroll_handle)
                            .gap_4()
                            .child(player_viewport)
                            .child(metadata_and_comments),
                    )
                    .when(self.show_scrollbars, |d| {
                        d.child(Scrollbar::vertical(&self.watch_left_scroll_handle))
                    }),
            )
            .when_some(related_column, |d, col| {
                d.child(
                    div()
                        .id("watch-split-resizer")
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
                                this.resizing_up_next = true;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .w(px(if self.resizing_up_next { 3. } else { 2. }))
                                .h(px(if self.resizing_up_next { 48. } else { 32. }))
                                .rounded_full()
                                .bg(if self.resizing_up_next {
                                    cx.theme().primary.opacity(0.75)
                                } else {
                                    cx.theme().border.opacity(0.55)
                                }),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .w(px(up_next_col_w))
                        .flex_shrink_0()
                        .h_full()
                        .rounded(px(14.))
                        .border_1()
                        .border_color(cx.theme().border.opacity(0.45))
                        .overflow_hidden()
                        .child(
                            div()
                                .id("watch-right-scroll")
                                .size_full()
                                .p_3()
                                .overflow_y_scroll()
                                .track_scroll(&self.watch_right_scroll_handle)
                                .child(col),
                        )
                        .when(self.show_scrollbars, |d| {
                            d.child(Scrollbar::vertical(&self.watch_right_scroll_handle))
                        }),
                )
            })
            .into_any_element()
    }

    fn render_player_viewport(
        &self,
        snapshot: &crate::player::PlayerSnapshot,
        watch: &crate::youtube::WatchData,
        player_width: f32,
        height: Option<gpui_kit::Pixels>,
        is_fullscreen: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let play_pop = pop_icon_scale("player-play-pop", snapshot.is_playing, window, cx);
        let mute_pop = pop_icon_scale("player-mute-pop", snapshot.muted, window, cx);
        let cc_pop = pop_icon_scale("player-cc-pop", self.captions_enabled, window, cx);
        let settings_pop = pop_icon_scale("player-settings-pop", self.show_player_settings, window, cx);
        let theater_pop = pop_icon_scale("player-theater-pop", self.theater_mode, window, cx);
        let fs_pop = pop_icon_scale("player-fs-pop", is_fullscreen, window, cx);

        let ui_bg = self.player_ui_bg;
        let is_no_pill = ui_bg == PlayerUiBg::None;
        let pill_bg = match ui_bg {
            PlayerUiBg::Solid => cx.theme().popover,
            PlayerUiBg::Glass => Hsla::from(rgb(0xffffff)).opacity(0.14),
            PlayerUiBg::None => Hsla::from(rgb(0x000000)).opacity(0.0),
        };
        let popup_bg = match ui_bg {
            PlayerUiBg::Solid => cx.theme().popover,
            PlayerUiBg::Glass => Hsla::from(rgb(0x16161a)).opacity(0.65),
            PlayerUiBg::None => Hsla::from(rgb(0x16161a)).opacity(0.92),
        };
        let ctrl_fg = match ui_bg {
            PlayerUiBg::Solid => cx.theme().foreground,
            PlayerUiBg::Glass | PlayerUiBg::None => Hsla::from(rgb(0xffffff)),
        };
        let ctrl_muted = match ui_bg {
            PlayerUiBg::Solid => cx.theme().muted_foreground,
            PlayerUiBg::Glass | PlayerUiBg::None => Hsla::from(rgb(0xcccccc)),
        };
        let ctrl_hover = match ui_bg {
            PlayerUiBg::Solid => cx.theme().secondary,
            PlayerUiBg::Glass | PlayerUiBg::None => Hsla::from(rgb(0xffffff)).opacity(0.16),
        };
        let ctrl_active_bg = match ui_bg {
            PlayerUiBg::Solid => cx.theme().secondary,
            PlayerUiBg::Glass | PlayerUiBg::None => Hsla::from(rgb(0xffffff)).opacity(0.22),
        };
        let vol_frac = if snapshot.muted {
            0.0_f32
        } else {
            (snapshot.volume as f32 / 100.0).clamp(0.0, 1.0)
        };
        let vol_bounds = std::rc::Rc::new(std::cell::Cell::new((0.0_f32, 72.0_f32)));
        let vol_bounds_canvas = vol_bounds.clone();
        let vol_bounds_down = vol_bounds.clone();
        let vol_bounds_move = vol_bounds.clone();
        let (seek_h, seek_hovered) = hover_bar_height("seek-bar-thick", 4.0, 9.0, window, cx);
        let (vol_h, vol_hovered) = hover_bar_height("vol-bar-thick", 4.0, 9.0, window, cx);
        let dur_secs = if snapshot.duration_secs > 0.0 {
            snapshot.duration_secs
        } else {
            watch.detail.duration_seconds as f64
        };
        let dur_str = format_duration(dur_secs);
        let is_playing = snapshot.is_playing;
        let is_muted = snapshot.muted;
        let speed_label = format!("{}x", snapshot.speed);
        let quality_label = self.selected_quality.clone();
        let next_video = self
            .play_next_queue
            .first()
            .cloned()
            .or_else(|| watch.related_videos.first().cloned());
        let is_live = watch.detail.is_live || self.selected_quality.starts_with("Live");
        let progress = if is_live {
            1.0
        } else if let Some(preview) = self.seek_preview_frac.filter(|_| self.is_seeking) {
            preview.clamp(0.0, 1.0)
        } else if dur_secs > 0.0 {
            (snapshot.position_secs / dur_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let buffered_progress = if dur_secs > 0.0 {
            (snapshot.buffered_secs / dur_secs).clamp(progress as f64, 1.0) as f32
        } else {
            progress
        };
        let display_pos_secs = if let Some(preview) = self.seek_preview_frac.filter(|_| self.is_seeking) {
            dur_secs * (preview as f64)
        } else {
            snapshot.position_secs
        };
        let pos_str = format_duration(display_pos_secs);
        let seek_bounds_cell = std::rc::Rc::new(std::cell::Cell::new((0.0_f32, 1.0_f32)));
        let seek_bounds_canvas = seek_bounds_cell.clone();
        let seek_bounds_down = seek_bounds_cell.clone();
        let seek_bounds_move = seek_bounds_cell.clone();
        let chapters = parse_video_chapters(&watch.detail.description);
        let active_hover_frac = if self.is_seeking {
            self.seek_preview_frac
        } else {
            self.seek_hover_frac
        };
        let sidebar_w: f32 = if is_fullscreen {
            0.0
        } else if self.sidebar_collapsed {
            52.0
        } else {
            216.0
        };
        let bar_left = if is_fullscreen {
            14.0
        } else {
            sidebar_w + 20.0 + 14.0
        };
        let bar_width = (player_width - 28.0).max(120.0);
        let pos_ms = (snapshot.position_secs * 1000.0) as u64;
        let active_caption = if self.captions_enabled {
            watch
                .captions
                .iter()
                .rfind(|c| pos_ms >= c.start_ms && pos_ms <= c.end_ms)
                .map(|c| c.text.clone())
        } else {
            None
        };
        let has_captions = !watch.captions.is_empty();
        let preferred_caption_track = self
            .selected_caption_lang
            .as_deref()
            .and_then(|name| watch.caption_tracks.iter().find(|t| t.name == name))
            .or_else(|| {
                let app_lang = crate::youtube::detect_app_language();
                crate::youtube::pick_preferred_caption_track(&watch.caption_tracks, &app_lang)
            })
            .cloned();
        let controls_visible = !self.auto_hide_controls
            || !snapshot.is_playing
            || snapshot.is_loading
            || self.is_seeking
            || self.show_quality_menu
            || self.show_speed_menu
            || self.show_player_settings
            || self.last_player_activity.elapsed().as_secs_f32() < self.auto_hide_delay_secs;

        div()
            .id("youtube-player-box")
            .relative()
            .flex_shrink_0()
            .w_full()
            .when_some(height, |s, h| s.h(h))
            .when(height.is_none(), |s| s.h_full())
            .when(!is_fullscreen, |s| s.rounded(px(12.)))
            .overflow_hidden()
            .bg(rgb(0x0f0f0f))
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                let was_hidden = this.controls_auto_hidden;
                this.last_player_activity = std::time::Instant::now();
                this.controls_auto_hidden = false;
                if was_hidden {
                    cx.notify();
                }
            }))
            .child(
                div()
                    .id("video-surface-click")
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                        this.speed_hold_seq = this.speed_hold_seq.wrapping_add(1);
                        if ev.click_count >= 2 {
                            if !this.speed_boost_active {
                                this.speed_before_boost = this.player.snapshot().speed;
                                this.speed_boost_active = true;
                                this.player.set_speed(2.0);
                            }
                            this.suppress_next_player_click = true;
                            cx.notify();
                            return;
                        }
                        let seq = this.speed_hold_seq;
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(300))
                                .await;
                            let _ = this.update(cx, |app, cx| {
                                if app.speed_hold_seq == seq && !app.speed_boost_active {
                                    app.speed_before_boost = app.player.snapshot().speed;
                                    app.speed_boost_active = true;
                                    app.player.set_speed(2.0);
                                    app.suppress_next_player_click = true;
                                    cx.notify();
                                }
                            });
                        })
                        .detach();
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        this.speed_hold_seq = this.speed_hold_seq.wrapping_add(1);
                        if this.speed_boost_active {
                            this.speed_boost_active = false;
                            this.player.set_speed(this.speed_before_boost);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.suppress_next_player_click {
                            this.suppress_next_player_click = false;
                            return;
                        }
                        this.show_quality_menu = false;
                        this.show_speed_menu = false;
                        this.show_player_settings = false;
                        this.player.toggle_play();
                        cx.notify();
                    }))
                    .when_some(snapshot.frame.clone(), |this, frame| {
                        this.child(
                            img(frame)
                                .size_full()
                                .when(!is_fullscreen, |i| i.rounded(px(12.)))
                                .object_fit(if is_fullscreen {
                                    ObjectFit::Contain
                                } else {
                                    ObjectFit::Cover
                                }),
                        )
                    })
                    .when(snapshot.frame.is_none(), |this| {
                        let thumb_frame = self
                            .watch_thumbnail_url
                            .as_ref()
                            .and_then(|u| self.thumbnails.get(u))
                            .cloned();
                        this.when_some(thumb_frame, |box_div, frame| {
                            box_div.child(
                                img(frame)
                                    .size_full()
                                    .when(!is_fullscreen, |i| i.rounded(px(12.)))
                                    .object_fit(ObjectFit::Cover),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .bg(rgb(0x000000).opacity(0.28))
                                .text_color(rgb(0xffffff))
                                .child(youtube_loading_ring("yt-watch-frame-loader", 46.0))
                                .when(
                                    !self.watch_loading
                                        && self.stream_fallback_attempted
                                        && self.ytdlp_fallback_attempted,
                                    |d| {
                                        d.when_some(snapshot.error.clone(), |d, err| {
                                            d.child(div().text_xs().child(err))
                                        })
                                    },
                                ),
                        )
                    }),
            )
            // YouTube-style centered circular buffering spinner during seeking or re-buffering
            .when(
                snapshot.frame.is_some() && snapshot.is_buffering && !self.is_seeking,
                |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(youtube_loading_ring("yt-watch-buffer-loader", 46.0)),
                    )
                },
            )
            // Center play badge when paused
            .when(
                !is_playing && !snapshot.is_loading && !snapshot.is_buffering && snapshot.frame.is_some(),
                |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .id("player-center-play")
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(px(64.))
                                .h(px(64.))
                                .rounded_full()
                                .backdrop_blur(px(22.))
                                .backdrop_saturate(1.35)
                                .bg(rgb(0xffffff).opacity(0.16))
                                .shadow_lg()
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0xffffff).opacity(0.28)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.player.toggle_play();
                                    cx.notify();
                                }))
                                .child(
                                    Icon::new(LucideIcon::Play)
                                        .size(px(28.))
                                        .text_color(rgb(0xffffff)),
                                ),
                        ),
                )
            })
            // SponsorBlock skipped segment popup
            .when_some(
                self.sponsor_skip_notice.clone().filter(|n| {
                    self.sponsorblock_enabled && n.shown_at.elapsed() < std::time::Duration::from_secs(4)
                }),
                |this, notice| {
                    let (cat_label, hex_color) = sponsor_category_meta(&notice.category);
                    let start_str = format_duration(notice.start_secs);
                    let end_str = format_duration(notice.end_secs);
                    let is_manual = notice.is_manual;
                    let target_secs = if is_manual {
                        notice.end_secs
                    } else {
                        notice.start_secs
                    };
                    this.child(
                        div()
                            .id("sponsorblock-skip-popup")
                            .absolute()
                            .top_3()
                            .right_3()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .px_3p5()
                            .py_2()
                            .rounded_full()
                            .bg(popup_bg)
                            .when(ui_bg == PlayerUiBg::Glass, |s| {
                                s.backdrop_blur(px(22.)).backdrop_saturate(1.35)
                            })
                            .border_1()
                            .border_color(rgb(hex_color).opacity(0.55))
                            .shadow_lg()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                div()
                                    .w(px(8.))
                                    .h(px(8.))
                                    .rounded_full()
                                    .bg(rgb(hex_color)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(ctrl_fg)
                                    .child(if is_manual {
                                        format!("{cat_label} ({start_str} → {end_str})")
                                    } else {
                                        format!("Skipped {cat_label} ({start_str} → {end_str})")
                                    }),
                            )
                            .child(
                                div()
                                    .id("sponsorblock-undo-btn")
                                    .px_2p5()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(ctrl_hover)
                                    .hover(|h| h.opacity(0.8))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(ctrl_fg)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.player.seek(target_secs);
                                        this.sponsor_skip_notice = None;
                                        cx.notify();
                                    }))
                                    .child(if is_manual { "Skip" } else { "Undo" }),
                            ),
                    )
                },
            )
            // Live captions overlay
            .when_some(active_caption, |this, text| {
                let sub_size = self.subtitle_font_size;
                let sub_bg_on = self.subtitle_bg_enabled;
                let sub_bg_op = self.subtitle_bg_opacity;
                let sub_pos = self.subtitle_position.as_str();
                this.child(
                    div()
                        .absolute()
                        .when(sub_pos == "top", |d| d.top(px(24.)))
                        .when(sub_pos == "middle", |d| d.top_0().bottom_0().items_center())
                        .when(sub_pos != "top" && sub_pos != "middle", |d| {
                            d.bottom(px(if controls_visible { 82. } else { 28. }))
                        })
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .px_6()
                        .child(
                            div()
                                .px_3()
                                .py_1p5()
                                .rounded(px(6.))
                                .when(sub_bg_on, |d| d.bg(rgb(0x000000).opacity(sub_bg_op)))
                                .text_color(rgb(0xffffff))
                                .text_size(px(sub_size))
                                .font_medium()
                                .child(text),
                        ),
                )
            })
            // Bottom YouTube-style floating glossy pill controls (auto-hides when playing)
            .when(controls_visible, |this| {
                this.child(
                div()
                    .id("player-controls-bar")
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .px_3p5()
                    .pb_3()
                    .pt_4()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Clean dot-free clickable & smoothly draggable progress bar
                    .child(
                        div()
                            .id("seek-bar-track")
                            .relative()
                            .w_full()
                            .py_1p5()
                            .cursor_pointer()
                            .on_hover(cx.listener(move |this, h, _, cx| {
                                seek_hovered.update(cx, |v, cx| {
                                    *v = *h;
                                    cx.notify();
                                });
                                if !*h {
                                    this.seek_hover_frac = None;
                                    cx.notify();
                                }
                            }))
                            .on_mouse_move(cx.listener(move |this, ev: &gpui_kit::MouseMoveEvent, _, cx| {
                                let (left, width) = seek_bounds_move.get();
                                let (eff_left, eff_width) = if width > 4.0 {
                                    (left, width)
                                } else {
                                    (bar_left, bar_width)
                                };
                                let move_x: f32 = ev.position.x.into();
                                let frac = ((move_x - eff_left) / eff_width.max(1.0)).clamp(0.0, 1.0);
                                this.seek_hover_frac = Some(frac);
                                cx.notify();
                            }))
                            .when_some(
                                active_hover_frac.filter(|_| dur_secs > 0.0 && !is_live),
                                |track, frac| {
                                    let hover_secs = dur_secs * (frac as f64);
                                    let hover_time = format_duration(hover_secs);
                                    let chap_title = chapters
                                        .iter()
                                        .rfind(|(s, _)| hover_secs >= *s)
                                        .map(|(_, t)| t.clone());
                                    let label = if let Some(t) = chap_title {
                                        format!("{hover_time} · {t}")
                                    } else {
                                        hover_time
                                    };
                                    let px_left = (frac * (player_width - 28.0) - 48.0)
                                        .clamp(0.0, (player_width - 140.0).max(0.0));
                                    track.child(
                                        div()
                                            .absolute()
                                            .bottom(px(18.))
                                            .left(px(px_left))
                                            .px_2p5()
                                            .py_1()
                                            .rounded(px(8.))
                                            .when(ui_bg == PlayerUiBg::Glass, |d| {
                                                d.backdrop_blur(px(18.))
                                                    .backdrop_saturate(1.35)
                                                    .bg(Hsla::from(rgb(0x16161a)).opacity(0.28))
                                                    .border_1()
                                                    .border_color(rgb(0xffffff).opacity(0.16))
                                                    .shadow_md()
                                            })
                                            .when(ui_bg == PlayerUiBg::Solid, |d| {
                                                d.backdrop_blur(px(14.))
                                                    .bg(cx.theme().popover.opacity(0.75))
                                                    .border_1()
                                                    .border_color(cx.theme().border)
                                                    .shadow_md()
                                            })
                                            .when(ui_bg == PlayerUiBg::None, |d| {
                                                d.backdrop_blur(px(14.))
                                                    .bg(Hsla::from(rgb(0x16161a)).opacity(0.32))
                                            })
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(ctrl_fg)
                                            .child(label),
                                    )
                                },
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                    let (left, width) = seek_bounds_down.get();
                                    let (eff_left, eff_width) = if width > 4.0 {
                                        (left, width)
                                    } else {
                                        (bar_left, bar_width)
                                    };
                                    let click_x: f32 = ev.position.x.into();
                                    let frac = ((click_x - eff_left) / eff_width.max(1.0)).clamp(0.0, 1.0);
                                    this.is_seeking = true;
                                    this.seek_bar_bounds = Some((eff_left, eff_width));
                                    this.seek_dur_secs = dur_secs;
                                    this.seek_preview_frac = Some(frac);
                                    this.last_player_activity = std::time::Instant::now();
                                    cx.notify();
                                    cx.stop_propagation();
                                }),
                            )
                            .child(
                                canvas(
                                    move |bounds, _, _| {
                                        let left: f32 = bounds.origin.x.into();
                                        let width: f32 = bounds.size.width.into();
                                        seek_bounds_canvas.set((left, width));
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(if self.is_seeking { 9.0 } else { seek_h }))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .backdrop_blur(px(16.))
                                    .backdrop_saturate(1.35)
                                    .bg(rgb(0xffffff).opacity(0.16))
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .left_0()
                                            .h_full()
                                            .rounded_full()
                                            .w(gpui_kit::relative(buffered_progress))
                                            .bg(rgb(0xffffff).opacity(0.26)),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .h_full()
                                            .rounded_full()
                                            .w(gpui_kit::relative(progress))
                                            .bg(rgb(0xff0033)),
                                    )
                                    .when(dur_secs > 0.0 && !is_live && !chapters.is_empty(), |bar| {
                                        bar.children(chapters.iter().filter_map(|(start_s, _)| {
                                            if *start_s <= 0.5 || *start_s >= dur_secs {
                                                return None;
                                            }
                                            let f = (*start_s / dur_secs).clamp(0.0, 1.0) as f32;
                                            Some(
                                                div()
                                                    .absolute()
                                                    .top_0()
                                                    .h_full()
                                                    .w(px(2.))
                                                    .left(gpui_kit::relative(f))
                                                    .bg(rgb(0x000000).opacity(0.75)),
                                            )
                                        }))
                                    })
                                    .when(self.sponsorblock_enabled && dur_secs > 0.0 && !is_live, |bar| {
                                        bar.children(self.sponsor_segments.iter().filter_map(|seg| {
                                            let mode = self
                                                .sponsorblock_categories
                                                .get(&seg.category)
                                                .map(String::as_str)
                                                .unwrap_or("auto");
                                            if mode == "off" {
                                                return None;
                                            }
                                            let start_frac = (seg.start_secs / dur_secs).clamp(0.0, 1.0) as f32;
                                            let end_frac = (seg.end_secs / dur_secs).clamp(0.0, 1.0) as f32;
                                            let width_frac = (end_frac - start_frac).max(0.004);
                                            if end_frac <= start_frac {
                                                return None;
                                            }
                                            let (_, hex_color) = sponsor_category_meta(&seg.category);
                                            Some(
                                                div()
                                                    .absolute()
                                                    .top_0()
                                                    .h_full()
                                                    .left(gpui_kit::relative(start_frac))
                                                    .w(gpui_kit::relative(width_frac))
                                                    .bg(rgb(hex_color).opacity(0.92)),
                                            )
                                        }))
                                    }),
                            ),
                    )
                    // Left & Right glossy frosted pill clusters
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
                                    .gap_1()
                                    .px_2()
                                    .h(px(38.))
                                    .rounded_full()
                                    .bg(pill_bg)
                                    .when(ui_bg == PlayerUiBg::Glass, |s| {
                                        s.backdrop_blur(px(22.)).backdrop_saturate(1.35)
                                    })
                                    .when(!is_no_pill, |s| s.shadow_md())
                                    .child(
                                        div()
                                            .id("player-play-pause")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(32.))
                                            .h(px(32.))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.player.toggle_play();
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(if is_playing {
                                                    LucideIcon::Pause
                                                } else {
                                                    LucideIcon::Play
                                                })
                                                .size(px(17.0 * play_pop))
                                                .text_color(ctrl_fg),
                                            ),
                                    )
                                    .when_some(next_video, |this, next| {
                                        this.child(
                                            div()
                                                .id("player-next")
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .w(px(32.))
                                                .h(px(32.))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .hover(move |s| s.bg(ctrl_hover))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.open_video(next.clone(), window, cx);
                                                }))
                                                .child(
                                                    Icon::new(LucideIcon::SkipForward)
                                                        .size(px(17.))
                                                        .text_color(ctrl_fg),
                                                ),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("player-mute")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(32.))
                                            .h(px(32.))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let muted = this.player.snapshot().muted;
                                                this.set_and_save_mute(!muted);
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(if is_muted {
                                                    LucideIcon::VolumeX
                                                } else {
                                                    LucideIcon::Volume2
                                                })
                                                .size(px(17.0 * mute_pop))
                                                .text_color(ctrl_fg),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("player-volume-bar")
                                            .relative()
                                            .w(px(72.))
                                            .py_2()
                                            .px_1()
                                            .cursor_pointer()
                                            .on_hover(move |h, _, cx| {
                                                vol_hovered.update(cx, |v, cx| {
                                                    *v = *h;
                                                    cx.notify();
                                                });
                                            })
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                                    let (left, width) = vol_bounds_down.get();
                                                    let click_x: f32 = ev.position.x.into();
                                                    let frac = ((click_x - left) / width.max(1.0)).clamp(0.0, 1.0);
                                                    this.set_and_save_mute(false);
                                                    this.set_and_save_volume((frac * 100.0) as f64);
                                                    cx.notify();
                                                    cx.stop_propagation();
                                                }),
                                            )
                                            .on_mouse_move(
                                                cx.listener(move |this, ev: &gpui_kit::MouseMoveEvent, _, cx| {
                                                    if ev.pressed_button == Some(MouseButton::Left) {
                                                        let (left, width) = vol_bounds_move.get();
                                                        let move_x: f32 = ev.position.x.into();
                                                        let frac = ((move_x - left) / width.max(1.0)).clamp(0.0, 1.0);
                                                        this.set_and_save_mute(false);
                                                        this.set_and_save_volume((frac * 100.0) as f64);
                                                        cx.notify();
                                                    }
                                                }),
                                            )
                                            .child(
                                                canvas(
                                                    move |bounds, _, _| {
                                                        vol_bounds_canvas.set((
                                                            bounds.origin.x.into(),
                                                            bounds.size.width.into(),
                                                        ));
                                                    },
                                                    |_, _, _, _| {},
                                                )
                                                .absolute()
                                                .inset_0(),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .h(px(vol_h))
                                                    .rounded_full()
                                                    .overflow_hidden()
                                                    .bg(ctrl_fg.opacity(0.24))
                                                    .child(
                                                        div()
                                                            .h_full()
                                                            .rounded_full()
                                                            .w(gpui_kit::relative(vol_frac))
                                                            .bg(ctrl_fg),
                                                    ),
                                            ),
                                    )
                                    .when(is_live, |d| {
                                        d.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .pl_1()
                                                .pr_2()
                                                .child(
                                                    div()
                                                        .w(px(7.))
                                                        .h(px(7.))
                                                        .rounded_full()
                                                        .bg(rgb(0xff0033)),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(ctrl_fg)
                                                        .child("LIVE"),
                                                ),
                                        )
                                    })
                                    .when(!is_live, |d| {
                                        let active_chap = chapters
                                            .iter()
                                            .rfind(|(s, _)| display_pos_secs >= *s)
                                            .or_else(|| chapters.first())
                                            .map(|(_, t)| t.clone());
                                        d.child(
                                            div()
                                                .pl_1()
                                                .pr_2()
                                                .text_xs()
                                                .font_medium()
                                                .text_color(ctrl_fg)
                                                .child(format!("{pos_str} / {dur_str}")),
                                        )
                                        .when_some(active_chap, |d, chap_title| {
                                            d.child(
                                                div()
                                                    .id("player-chapter-pill")
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1()
                                                    .px_2p5()
                                                    .py_1()
                                                    .max_w(px(210.))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(if self.chapters_sidebar_open {
                                                        ctrl_hover
                                                    } else {
                                                        ctrl_hover.opacity(0.45)
                                                    })
                                                    .hover(move |s| s.bg(ctrl_hover))
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                        cx.stop_propagation();
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.chapters_sidebar_open =
                                                            !this.chapters_sidebar_open;
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(ctrl_fg.opacity(0.7))
                                                            .child("•"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(ctrl_fg)
                                                            .truncate()
                                                            .child(chap_title),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(ctrl_fg.opacity(0.75))
                                                            .child("›"),
                                                    ),
                                            )
                                        })
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .px_2()
                                    .h(px(38.))
                                    .rounded_full()
                                    .bg(pill_bg)
                                    .when(ui_bg == PlayerUiBg::Glass, |s| {
                                        s.backdrop_blur(px(22.)).backdrop_saturate(1.35)
                                    })
                                    .when(!is_no_pill, |s| s.shadow_md())
                                    .child(
                                        div()
                                            .id("player-captions")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(32.))
                                            .h(px(32.))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .when(self.captions_enabled, |s| {
                                                s.bg(ctrl_active_bg)
                                            })
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(move |this, _, _window, cx| {
                                                if this.captions_enabled {
                                                    this.captions_enabled = false;
                                                    save_bool_setting("captions_enabled", false);
                                                } else if has_captions {
                                                    this.captions_enabled = true;
                                                    save_bool_setting("captions_enabled", true);
                                                } else if let Some(track) = &preferred_caption_track {
                                                    save_bool_setting("captions_enabled", true);
                                                    this.select_caption_track(Some(track), cx);
                                                    return;
                                                } else {
                                                    this.show_toast("No captions available for this video", cx);
                                                }
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .items_center()
                                                    .justify_center()
                                                    .gap_0p5()
                                                    .child(
                                                        Icon::new(LucideIcon::Captions)
                                                            .size(px(16.0 * cc_pop))
                                                            .text_color(if self.captions_enabled {
                                                                ctrl_fg
                                                            } else {
                                                                ctrl_muted
                                                            }),
                                                    )
                                                    .when(self.captions_enabled, |col| {
                                                        col.child(
                                                            div()
                                                                .w(px(14.))
                                                                .h(px(2.))
                                                                .rounded_full()
                                                                .bg(ctrl_fg),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("player-speed")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(ctrl_fg)
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_speed_menu = !this.show_speed_menu;
                                                this.show_quality_menu = false;
                                                this.show_player_settings = false;
                                                cx.notify();
                                            }))
                                            .child(speed_label),
                                    )
                                    .child(
                                        div()
                                            .id("player-quality")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(ctrl_fg)
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_quality_menu = !this.show_quality_menu;
                                                this.show_speed_menu = false;
                                                this.show_player_settings = false;
                                                cx.notify();
                                            }))
                                            .child(quality_label),
                                    )
                                    .child(
                                        div()
                                            .id("player-settings-gear")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(32.))
                                            .h(px(32.))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .when(self.show_player_settings, |s| {
                                                s.bg(ctrl_active_bg)
                                            })
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_player_settings = !this.show_player_settings;
                                                this.player_settings_tab = PlayerSettingsTab::Root;
                                                this.show_quality_menu = false;
                                                this.show_speed_menu = false;
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(LucideIcon::Settings)
                                                    .size(px(16.0 * settings_pop))
                                                    .text_color(ctrl_fg),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("player-miniplayer")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(32.))
                                            .h(px(32.))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_true_miniplayer(window, cx);
                                            }))
                                            .child(
                                                Icon::new(LucideIcon::PictureInPicture2)
                                                    .size(px(15.))
                                                    .text_color(ctrl_fg),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("player-theater")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(32.))
                                            .h(px(32.))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.theater_mode = !this.theater_mode;
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(LucideIcon::Tv)
                                                    .size(px(15.0 * theater_pop))
                                                    .text_color(ctrl_fg),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("player-fullscreen")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(32.))
                                            .h(px(32.))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(ctrl_hover))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.toggle_player_fullscreen(window, cx);
                                            }))
                                            .child(
                                                Icon::new(if is_fullscreen {
                                                    LucideIcon::Minimize
                                                } else {
                                                    LucideIcon::Maximize
                                                })
                                                .size(px(16.0 * fs_pop))
                                                .text_color(ctrl_fg),
                                            ),
                                    ),
                            ),
                    ),
                )
            })
            // Speed selector popover menu (painted above controls)
            .when(
                gpui_kit::base::spring(
                    "player-speed-menu-pop",
                    if self.show_speed_menu { 1.0 } else { 0.0 },
                    cx.theme().motion_tokens().spring_control,
                    window,
                    cx,
                ) > 0.04,
                |this| {
                    let speed_menu_p = gpui_kit::base::spring(
                        "player-speed-menu-pop",
                        if self.show_speed_menu { 1.0 } else { 0.0 },
                        cx.theme().motion_tokens().spring_control,
                        window,
                        cx,
                    );
                    let speeds = [0.25_f64, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
                    let cur_speed = self.player.snapshot().speed;
                    this.child(
                        div()
                            .id("speed-menu-popup")
                            .absolute()
                            .bottom(px(50.0 + 10.0 * speed_menu_p))
                            .right(px(120.))
                            .opacity(speed_menu_p)
                        .flex()
                        .flex_col()
                        .min_w(px(110.))
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(10.))
                        .bg(popup_bg)
                        .when(ui_bg == PlayerUiBg::Glass, |s| {
                            s.backdrop_blur(px(26.)).backdrop_saturate(1.35)
                        })
                        .shadow_xl()
                        .on_scroll(|_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(speeds.into_iter().enumerate().map(|(idx, spd)| {
                            let is_active = (spd - cur_speed).abs() < 0.05;
                            let label = if (spd - 1.0).abs() < 0.01 {
                                "Normal".to_string()
                            } else {
                                format!("{spd}x")
                            };
                            div()
                                .id(SharedString::from(format!("speed-opt-{idx}")))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px_2p5()
                                .py_1p5()
                                .rounded(px(6.))
                                .cursor_pointer()
                                .when(is_active, |s| s.bg(ctrl_active_bg))
                                .hover(move |s| s.bg(ctrl_hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.player.set_speed(spd);
                                    this.show_speed_menu = false;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(ctrl_fg)
                                        .child(label),
                                )
                                .when(is_active, |s| {
                                    s.child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0xff0033))
                                            .child("●"),
                                    )
                                })
                        })),
                )
            })
            // Quality selector popover menu (painted above controls)
            .when(
                gpui_kit::base::spring(
                    "player-quality-menu-pop",
                    if self.show_quality_menu && !watch.stream_options.is_empty() {
                        1.0
                    } else {
                        0.0
                    },
                    cx.theme().motion_tokens().spring_control,
                    window,
                    cx,
                ) > 0.04
                    && !watch.stream_options.is_empty(),
                |this| {
                    let qual_menu_p = gpui_kit::base::spring(
                        "player-quality-menu-pop",
                        if self.show_quality_menu { 1.0 } else { 0.0 },
                        cx.theme().motion_tokens().spring_control,
                        window,
                        cx,
                    );
                    this.child(
                        div()
                            .id("quality-menu-popup")
                            .absolute()
                            .bottom(px(50.0 + 10.0 * qual_menu_p))
                            .right_4()
                            .opacity(qual_menu_p)
                        .flex()
                        .flex_col()
                        .min_w(px(120.))
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(10.))
                        .bg(popup_bg)
                        .when(ui_bg == PlayerUiBg::Glass, |s| {
                            s.backdrop_blur(px(26.)).backdrop_saturate(1.35)
                        })
                        .shadow_xl()
                        .on_scroll(|_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(watch.stream_options.iter().enumerate().map(|(idx, opt)| {
                            let is_active = opt.label == self.selected_quality;
                            let opt_clone = opt.clone();
                            div()
                                .id(SharedString::from(format!("quality-opt-{idx}")))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px_2p5()
                                .py_1p5()
                                .rounded(px(6.))
                                .cursor_pointer()
                                .when(is_active, |s| s.bg(ctrl_active_bg))
                                .hover(move |s| s.bg(ctrl_hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_quality(&opt_clone, cx);
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(ctrl_fg)
                                        .child(opt.label.clone()),
                                )
                                .when(is_active, |s| {
                                    s.child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0xff0033))
                                            .child("●"),
                                    )
                                })
                        })),
                )
            })
            // Unified Player Settings Gear Popup (Audio, Subtitles, Speed, Quality)
            .when(
                gpui_kit::base::spring(
                    "player-settings-menu-pop",
                    if self.show_player_settings { 1.0 } else { 0.0 },
                    cx.theme().motion_tokens().spring_control,
                    window,
                    cx,
                ) > 0.04,
                |this| {
                    let settings_menu_p = gpui_kit::base::spring(
                        "player-settings-menu-pop",
                        if self.show_player_settings { 1.0 } else { 0.0 },
                        cx.theme().motion_tokens().spring_control,
                        window,
                        cx,
                    );
                    let tab = self.player_settings_tab;
                    let cur_speed = self.player.snapshot().speed;
                    let speed_text = if (cur_speed - 1.0).abs() < 0.01 {
                        "Normal".to_string()
                    } else {
                        format!("{cur_speed}x")
                    };
                    let caption_text = if self.captions_enabled {
                        self.selected_caption_lang
                            .clone()
                            .unwrap_or_else(|| "On".to_string())
                    } else {
                        "Off".to_string()
                    };
                    let audio_text = self.selected_audio_label.clone();
                    let qual_text = self.selected_quality.clone();

                    this.child(
                        div()
                            .id("player-settings-popup")
                            .absolute()
                            .bottom(px(50.0 + 10.0 * settings_menu_p))
                            .right_4()
                            .opacity(settings_menu_p)
                        .flex()
                        .flex_col()
                        .w(px(250.))
                        .max_h(px(320.))
                        .overflow_y_scroll()
                        .on_scroll(|_, _, cx| cx.stop_propagation())
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(12.))
                        .bg(popup_bg)
                        .when(ui_bg == PlayerUiBg::Glass, |s| {
                            s.backdrop_blur(px(26.)).backdrop_saturate(1.35)
                        })
                        .shadow_xl()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .when(tab == PlayerSettingsTab::Root, |menu| {
                            menu.child(
                                settings_row("ps-quality", "Quality", &qual_text, ctrl_fg, ctrl_muted, ctrl_hover, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Quality;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-speed", "Playback speed", &speed_text, ctrl_fg, ctrl_muted, ctrl_hover, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Speed;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-audio", "Audio track", &audio_text, ctrl_fg, ctrl_muted, ctrl_hover, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Audio;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-subs", "Subtitles / CC", &caption_text, ctrl_fg, ctrl_muted, ctrl_hover, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Subtitles;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_toggle_row("ps-loop", "Loop video", self.loop_video, ctrl_fg, ctrl_hover, popup_bg, cx.listener(|this, _, _, cx| {
                                    let next = !this.loop_video;
                                    this.loop_video = next;
                                    save_bool_setting("loop_video", next);
                                    this.player.set_loop(next);
                                    if next && this.autoplay_next {
                                        this.autoplay_next = false;
                                        save_bool_setting("autoplay_next", false);
                                    }
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_toggle_row("ps-autoplay", "Autoplay next", self.autoplay_next, ctrl_fg, ctrl_hover, popup_bg, cx.listener(|this, _, _, cx| {
                                    let next = !this.autoplay_next;
                                    this.autoplay_next = next;
                                    save_bool_setting("autoplay_next", next);
                                    if next && this.loop_video {
                                        this.loop_video = false;
                                        save_bool_setting("loop_video", false);
                                        this.player.set_loop(false);
                                    }
                                    cx.notify();
                                })),
                            )
                        })
                        .when(tab == PlayerSettingsTab::Quality, |menu| {
                            menu.child(settings_back("Quality", ctrl_fg, ctrl_hover, cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .children(watch.stream_options.iter().enumerate().map(|(i, opt)| {
                                let active = opt.label == self.selected_quality;
                                let opt_c = opt.clone();
                                settings_opt(
                                    SharedString::from(format!("ps-q-{i}")),
                                    opt.label.clone(),
                                    active,
                                    ctrl_fg,
                                    ctrl_hover,
                                    ctrl_active_bg,
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_quality(&opt_c, cx);
                                        this.show_player_settings = false;
                                        this.player_settings_tab = PlayerSettingsTab::Root;
                                    }),
                                )
                            }))
                        })
                        .when(tab == PlayerSettingsTab::Speed, |menu| {
                            let speeds = [0.25_f64, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
                            menu.child(settings_back("Playback speed", ctrl_fg, ctrl_hover, cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .children(speeds.into_iter().enumerate().map(|(i, spd)| {
                                let active = (spd - cur_speed).abs() < 0.05;
                                let lbl = if (spd - 1.0).abs() < 0.01 {
                                    "Normal".to_string()
                                } else {
                                    format!("{spd}x")
                                };
                                settings_opt(
                                    SharedString::from(format!("ps-s-{i}")),
                                    lbl,
                                    active,
                                    ctrl_fg,
                                    ctrl_hover,
                                    ctrl_active_bg,
                                    cx.listener(move |this, _, _, cx| {
                                        this.player.set_speed(spd);
                                        this.show_player_settings = false;
                                        this.player_settings_tab = PlayerSettingsTab::Root;
                                        cx.notify();
                                    }),
                                )
                            }))
                        })
                        .when(tab == PlayerSettingsTab::Audio, |menu| {
                            menu.child(settings_back("Audio track", ctrl_fg, ctrl_hover, cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .when(watch.audio_tracks.is_empty(), |m| {
                                m.child(
                                    div()
                                        .px_2p5()
                                        .py_2()
                                        .text_xs()
                                        .text_color(ctrl_muted)
                                        .child("Default audio track"),
                                )
                            })
                            .children(watch.audio_tracks.iter().enumerate().map(|(i, trk)| {
                                let active = trk.label == self.selected_audio_label;
                                let trk_c = trk.clone();
                                settings_opt(
                                    SharedString::from(format!("ps-a-{i}")),
                                    trk.label.clone(),
                                    active,
                                    ctrl_fg,
                                    ctrl_hover,
                                    ctrl_active_bg,
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_audio_track(&trk_c, cx);
                                    }),
                                )
                            }))
                        })
                        .when(tab == PlayerSettingsTab::Subtitles, |menu| {
                            menu.child(settings_back("Subtitles / CC", ctrl_fg, ctrl_hover, cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .child(settings_opt(
                                "ps-sub-off",
                                "Off".to_string(),
                                !self.captions_enabled,
                                ctrl_fg,
                                ctrl_hover,
                                ctrl_active_bg,
                                cx.listener(|this, _, _, cx| {
                                    this.select_caption_track(None, cx);
                                }),
                            ))
                            .children(watch.caption_tracks.iter().enumerate().map(|(i, trk)| {
                                let active = self.captions_enabled
                                    && self.selected_caption_lang.as_deref() == Some(trk.name.as_str());
                                let trk_c = trk.clone();
                                settings_opt(
                                    SharedString::from(format!("ps-sub-{i}")),
                                    trk.name.clone(),
                                    active,
                                    ctrl_fg,
                                    ctrl_hover,
                                    ctrl_active_bg,
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_caption_track(Some(&trk_c), cx);
                                    }),
                                )
                            }))
                        }),
                )
            })
            .when(
                gpui_kit::base::spring(
                    "player-2x-pill-pop",
                    if self.speed_boost_active { 1.0 } else { 0.0 },
                    cx.theme().motion_tokens().spring_control,
                    window,
                    cx,
                ) > 0.04,
                |this| {
                    let boost_p = gpui_kit::base::spring(
                        "player-2x-pill-pop",
                        if self.speed_boost_active { 1.0 } else { 0.0 },
                        cx.theme().motion_tokens().spring_control,
                        window,
                        cx,
                    );
                    let speed_bg = match ui_bg {
                        PlayerUiBg::Solid => cx.theme().popover,
                        PlayerUiBg::Glass => Hsla::from(rgb(0xffffff)).opacity(0.14),
                        PlayerUiBg::None => Hsla::from(rgb(0x111111)).opacity(0.55),
                    };
                    this.child(
                        div()
                            .absolute()
                            .top(px(8.0 + 8.0 * boost_p))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .opacity(boost_p)
                        .child(
                            div()
                                .px_3p5()
                                .py_1p5()
                                .rounded_full()
                                .bg(speed_bg)
                                .when(ui_bg == PlayerUiBg::Glass, |s| {
                                    s.backdrop_blur(px(22.)).backdrop_saturate(1.35)
                                })
                                .when(ui_bg == PlayerUiBg::Solid, |s| {
                                    s.border_1().border_color(cx.theme().border)
                                })
                                .text_xs()
                                .font_semibold()
                                .text_color(ctrl_fg)
                                .child("2x Speed »"),
                        ),
                )
            })
            .when(is_fullscreen, |this| {
                let target_w = if self.chapters_sidebar_open {
                    340.0_f32
                } else {
                    0.0_f32
                };
                let anim_w = gpui_kit::base::spring(
                    "fullscreen-chapters-sidebar-width",
                    target_w,
                    cx.theme().motion_tokens().spring_control,
                    window,
                    cx,
                );
                this.when(anim_w >= 2.0, |this| {
                    this.child(
                        div()
                            .id("fullscreen-chapters-sidebar")
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .w(px(anim_w))
                            .overflow_hidden()
                            .bg(cx.theme().sidebar)
                            .border_l_1()
                            .border_color(cx.theme().border.opacity(0.45))
                            .shadow_xl()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .child(self.render_chapters_panel(watch, true, cx)),
                    )
                })
            })
            .into_any_element()
    }

    fn render_watch_metadata(
        &self,
        watch: &crate::youtube::WatchData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let detail = &watch.detail;
        let avatar = detail
            .author_avatar
            .as_ref()
            .and_then(|u| self.thumbnails.get(u))
            .or_else(|| self.channel_avatars.get(&detail.channel_id))
            .or_else(|| {
                self.miniplayer_video
                    .as_ref()
                    .and_then(|v| v.avatar_url.as_ref())
                    .and_then(|u| self.thumbnails.get(u))
            });
        let initial = detail
            .author
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "C".to_string());
        let is_subscribed = self.subscribed_channels.contains(&detail.channel_id);
        let is_liked = self.liked_videos.contains(&detail.video_id);
        let is_disliked = self.disliked_videos.contains(&detail.video_id);
        let initial_liked = self
            .watch_like_baseline
            .get(&detail.video_id)
            .copied()
            .unwrap_or(false);
        let like_delta = (if is_liked { 1_i64 } else { 0 }) - (if initial_liked { 1_i64 } else { 0 });
        let displayed_like_count = adjust_compact_like_count(
            detail.like_count_text.as_deref(),
            detail.like_count,
            like_delta,
            true,
        );
        let is_saved = self
            .saved_video_playlists
            .get(&detail.video_id)
            .is_some_and(|s| !s.is_empty());
        let video_id = detail.video_id.clone();
        let channel_id = detail.channel_id.clone();

        div()
            .flex()
            .flex_col()
            .gap_3()
            // Title
            .child(
                div()
                    .text_xl()
                    .font_bold()
                    .text_color(cx.theme().foreground)
                    .child(detail.title.clone()),
            )
            // Channel & actions bar
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child({
                                let ch_id = channel_id.clone();
                                let ch_name = detail.author.clone();
                                let ch_avatar = detail.author_avatar.clone();
                                let can_open_ch = !ch_id.is_empty();
                                div()
                                    .id("watch-channel-open")
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .when(can_open_ch, |d| {
                                        d.cursor_pointer().on_click(cx.listener(
                                            move |this, _, _, cx| {
                                                this.open_channel(
                                                    ch_id.clone(),
                                                    Some(ch_name.clone()),
                                                    ch_avatar.clone(),
                                                    cx,
                                                );
                                            },
                                        ))
                                    })
                                    .child(render_avatar(avatar, &initial, 40.0, cx))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(detail.author.clone()),
                                            )
                                            .when(!self.is_zen_views_hidden(), |this| {
                                                this.when_some(detail.view_count.clone(), |this, views| {
                                                    let formatted = format_compact_views(&views);
                                                    this.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(format!("{formatted} views")),
                                                    )
                                                })
                                            }),
                                    )
                            })
                            .child(
                                div()
                                    .id("watch-subscribe")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .px_4()
                                    .h(px(36.))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_sm()
                                    .font_semibold()
                                    .when(!is_subscribed, |s| {
                                        s.bg(cx.theme().foreground)
                                            .text_color(cx.theme().background)
                                            .hover(|h| h.bg(cx.theme().foreground.opacity(0.85)))
                                    })
                                    .when(is_subscribed, |s| {
                                        s.bg(cx.theme().secondary)
                                            .text_color(cx.theme().foreground)
                                            .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_watch_subscribe(channel_id.clone(), cx);
                                    }))
                                    .child(if is_subscribed {
                                        "Subscribed"
                                    } else {
                                        "Subscribe"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("watch-like-dislike-pill")
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .h(px(36.))
                                    .rounded_full()
                                    .bg(cx.theme().secondary)
                                    .child(
                                        div()
                                            .id("watch-like")
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .pl_3p5()
                                            .pr_3()
                                            .h_full()
                                            .rounded_l_full()
                                            .cursor_pointer()
                                            .text_sm()
                                            .font_medium()
                                            .when(is_liked, |s| {
                                                s.bg(cx.theme().foreground.opacity(0.14))
                                                    .text_color(cx.theme().foreground)
                                            })
                                            .when(!is_liked, |s| {
                                                s.text_color(cx.theme().foreground)
                                                    .hover(|h| h.bg(cx.theme().foreground.opacity(0.08)))
                                            })
                                            .on_click({
                                                let vid = video_id.clone();
                                                cx.listener(move |this, _, _, cx| {
                                                    this.toggle_watch_like(vid.clone(), cx);
                                                })
                                            })
                                            .child({
                                                let like_pop =
                                                    pop_icon_scale("watch-like-pop", is_liked, window, cx);
                                                let icon_color = if is_liked {
                                                    cx.theme().primary
                                                } else {
                                                    cx.theme().foreground
                                                };
                                                render_thumb_icon(false, is_liked, 16.0 * like_pop, icon_color)
                                            })
                                            .when_some(displayed_like_count.clone(), |d, count| {
                                                d.child(
                                                    div()
                                                        .font_semibold()
                                                        .text_color(if is_liked {
                                                            cx.theme().primary
                                                        } else {
                                                            cx.theme().foreground
                                                        })
                                                        .child(count),
                                                )
                                            })
                                            .when(displayed_like_count.is_none(), |d| {
                                                d.child(if is_liked { "1" } else { "Like" })
                                            }),
                                    )
                                    .child(
                                        div()
                                            .w(px(1.))
                                            .h(px(18.))
                                            .bg(cx.theme().border.opacity(0.75)),
                                    )
                                    .child(
                                        div()
                                            .id("watch-dislike")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .pl_3()
                                            .pr_3p5()
                                            .h_full()
                                            .rounded_r_full()
                                            .cursor_pointer()
                                            .when(is_disliked, |s| {
                                                s.bg(cx.theme().foreground.opacity(0.14))
                                            })
                                            .when(!is_disliked, |s| {
                                                s.hover(|h| h.bg(cx.theme().foreground.opacity(0.08)))
                                            })
                                            .on_click({
                                                let vid = video_id.clone();
                                                cx.listener(move |this, _, _, cx| {
                                                    this.toggle_watch_dislike(vid.clone(), cx);
                                                })
                                            })
                                            .child({
                                                let dislike_pop = pop_icon_scale(
                                                    "watch-dislike-pop",
                                                    is_disliked,
                                                    window,
                                                    cx,
                                                );
                                                let icon_color = if is_disliked {
                                                    cx.theme().primary
                                                } else {
                                                    cx.theme().foreground
                                                };
                                                render_thumb_icon(true, is_disliked, 16.0 * dislike_pop, icon_color)
                                            }),
                                    ),
                            )
                            .child({
                                let save_video_id = detail.video_id.clone();
                                div()
                                    .id("watch-save")
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .px_4()
                                    .h(px(36.))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_sm()
                                    .font_medium()
                                    .when(is_saved, |s| {
                                        s.bg(cx.theme().foreground)
                                            .text_color(cx.theme().background)
                                    })
                                    .when(!is_saved, |s| {
                                        s.bg(cx.theme().secondary)
                                            .text_color(cx.theme().foreground)
                                            .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_save_playlist_modal(save_video_id.clone(), window, cx);
                                    }))
                                    .child(
                                        Icon::new(if is_saved {
                                            LucideIcon::Check
                                        } else {
                                            LucideIcon::Bookmark
                                        })
                                        .size(px(16.))
                                        .text_color(if is_saved {
                                            cx.theme().background
                                        } else {
                                            cx.theme().foreground
                                        }),
                                    )
                                    .child(if is_saved { "Saved" } else { "Save" })
                            })
                            .child({
                                let dl_summary = crate::youtube::VideoSummary {
                                    video_id: detail.video_id.clone(),
                                    title: detail.title.clone(),
                                    author: detail.author.clone(),
                                    channel_id: Some(detail.channel_id.clone()),
                                    duration: None,
                                    view_count: detail.view_count.clone(),
                                    published_time: None,
                                    thumbnail_url: None,
                                    avatar_url: detail.author_avatar.clone(),
                                    is_live: false,
                                };
                                div()
                                    .id("watch-download")
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .px_4()
                                    .h(px(36.))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_sm()
                                    .font_medium()
                                    .bg(cx.theme().secondary)
                                    .text_color(cx.theme().foreground)
                                    .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_download_modal(dl_summary.clone(), cx);
                                    }))
                                    .child(
                                        Icon::new(LucideIcon::Download)
                                            .size(px(16.))
                                            .text_color(cx.theme().foreground),
                                    )
                                    .child("Download")
                            })
                            .child(
                                div()
                                    .id("watch-copy-url")
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .px_4()
                                    .h(px(36.))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_sm()
                                    .font_medium()
                                    .bg(cx.theme().secondary)
                                    .text_color(cx.theme().foreground)
                                    .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        if let Some(w) = &this.watch_data {
                                            let url = format!(
                                                "https://www.youtube.com/watch?v={}",
                                                w.detail.video_id
                                            );
                                            cx.write_to_clipboard(
                                                gpui_kit::ClipboardItem::new_string(url),
                                            );
                                            this.show_toast("Video link copied to clipboard", cx);
                                        }
                                    }))
                                    .child(
                                        Icon::new(LucideIcon::Share2)
                                            .size(px(16.))
                                            .text_color(cx.theme().foreground),
                                    )
                                    .child("Copy Link"),
                            ),
                    ),
            )
            // Collapsible description card (collapsed by default)
            .when(!self.is_zen_description_hidden(), |outer| {
                let desc_p = gpui_kit::base::spring(
                    "watch-desc-expand-anim",
                    if self.description_expanded { 1.0_f32 } else { 0.0_f32 },
                    cx.theme().motion_tokens().spring_control,
                    window,
                    cx,
                );
                let desc_open = desc_p > 0.01;
                outer.child(
                    div()
                        .id("description-card")
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded(px(12.))
                        .bg(cx.theme().secondary.opacity(0.55))
                        .when(!self.description_expanded && !desc_open, |this| {
                            this.cursor_pointer()
                                .hover(|s| s.bg(cx.theme().secondary.opacity(0.75)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.description_expanded = true;
                                    cx.notify();
                                }))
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
                                                .when(!self.is_zen_views_hidden(), |s| {
                                                    s.when_some(detail.view_count.clone(), |s, views| {
                                                        let formatted = format_compact_views(&views);
                                                        s.child(
                                                            div()
                                                                .text_xs()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .child(format!("{formatted} views")),
                                                        )
                                                    })
                                                })
                                                .when_some(detail.published_date.clone(), |s, date| {
                                                    s.child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(cx.theme().foreground)
                                                            .child(date),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("Description"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child("Show more")
                                                .child(Icon::new(LucideIcon::ChevronDown).size(px(14.))),
                                        ),
                                )
                        })
                        .when(desc_open, |this| {
                            let chapters = parse_video_chapters(&detail.description);
                            let has_desc_header = (!self.is_zen_views_hidden()
                                && detail.view_count.is_some())
                                || detail.published_date.is_some();
                            let desc_body = div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .opacity(desc_p.clamp(0.0, 1.0))
                                .mt(px(-6.0 + 6.0 * desc_p))
                                .when(desc_p < 0.99, |d| {
                                    d.max_h(px(1400.0 * desc_p.clamp(0.0, 1.0))).overflow_hidden()
                                })
                                .when(has_desc_header, |d| {
                                    d.child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_2()
                                            .when(!self.is_zen_views_hidden(), |row| {
                                                row.when_some(detail.view_count.clone(), |row, views| {
                                                    let formatted = format_compact_views(&views);
                                                    row.child(
                                                        div()
                                                            .text_xs()
                                                            .font_semibold()
                                                            .text_color(cx.theme().foreground)
                                                            .child(format!("{formatted} views")),
                                                    )
                                                })
                                            })
                                            .when_some(detail.published_date.clone(), |row, date| {
                                                row.child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(date),
                                                )
                                            }),
                                    )
                                })
                                .when(!chapters.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .pb_2()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Chapters"),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .gap_1p5()
                                                    .children(chapters.into_iter().enumerate().map(|(ci, (start_s, title))| {
                                                        let ts = format_duration(start_s);
                                                        div()
                                                            .id(SharedString::from(format!("desc-chapter-{ci}")))
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .px_2p5()
                                                            .py_1()
                                                            .rounded_full()
                                                            .bg(cx.theme().secondary)
                                                            .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.player.seek(start_s);
                                                                cx.notify();
                                                            }))
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_semibold()
                                                                    .text_color(cx.theme().primary)
                                                                    .child(ts),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(cx.theme().foreground)
                                                                    .child(title),
                                                            )
                                                    })),
                                            ),
                                    )
                                })
                                .child({
                                    let desc_text = if detail.description.is_empty() {
                                        "No description available."
                                    } else {
                                        detail.description.as_str()
                                    };
                                    render_player_rich_text(
                                        SharedString::from("watch-description-text"),
                                        desc_text,
                                        self.selectable_player_text,
                                        false,
                                        self.player.clone(),
                                        cx,
                                    )
                                })
                                .child(
                                    div().flex().justify_start().child(
                                        Button::new("toggle-description")
                                            .ghost()
                                            .xsmall()
                                            .icon(LucideIcon::ChevronUp)
                                            .label("Show less")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.description_expanded = false;
                                                cx.notify();
                                            })),
                                    ),
                                );
                            this.child(desc_body)
                        }),
                )
            })
            // Comments section (collapsible on smaller viewports just like description)
            .when(!self.is_zen_comments_hidden(), |outer| {
                outer.child({
                let is_small_view = f32::from(window.viewport_size().width) < 1020.0;
                let comments_p = gpui_kit::base::spring(
                    "watch-comments-expand-anim",
                    if !is_small_view || self.comments_expanded {
                        1.0_f32
                    } else {
                        0.0_f32
                    },
                    cx.theme().motion_tokens().spring_control,
                    window,
                    cx,
                );
                let comments_title = watch
                    .total_comments_text
                    .clone()
                    .unwrap_or_else(|| format!("{} Comments", watch.comments.len()));

                if is_small_view && !self.comments_expanded && comments_p <= 0.01 {
                    let preview_comment = watch.comments.first().cloned();
                    div()
                        .id("comments-card")
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .p_3()
                        .rounded(px(12.))
                        .bg(cx.theme().secondary.opacity(0.55))
                        .cursor_pointer()
                        .hover(|s| s.bg(cx.theme().secondary.opacity(0.75)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.comments_expanded = true;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(comments_title),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child("Show more")
                                        .child(Icon::new(LucideIcon::ChevronDown).size(px(14.))),
                                ),
                        )
                        .when_some(preview_comment, |card, first| {
                            let c_avatar = first
                                .avatar_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u));
                            let c_init = first
                                .author
                                .chars()
                                .next()
                                .map(|c| c.to_uppercase().to_string())
                                .unwrap_or_else(|| "U".to_string());
                            card.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(render_avatar(c_avatar, &c_init, 22.0, cx))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(first.text),
                                    ),
                            )
                        })
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .pt_2()
                        .opacity(comments_p.clamp(0.0, 1.0))
                        .mt(px(-6.0 + 6.0 * comments_p))
                        .when(comments_p < 0.99, |d| {
                            d.max_h(px(1400.0 * comments_p.clamp(0.0, 1.0))).overflow_hidden()
                        })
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
                                        .child(comments_title),
                                )
                                .when(is_small_view && self.comments_expanded, |hdr| {
                                    hdr.child(
                                        Button::new("toggle-comments")
                                            .ghost()
                                            .xsmall()
                                            .icon(LucideIcon::ChevronUp)
                                            .label("Show less")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.comments_expanded = false;
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
                        .when(self.account.is_some(), |col| {
                            let acc_avatar = self
                                .account
                                .as_ref()
                                .and_then(|a| a.avatar_url.as_ref())
                                .and_then(|u| self.thumbnails.get(u));
                            let acc_init = self
                                .account
                                .as_ref()
                                .and_then(|a| a.name.chars().next())
                                .map(|c| c.to_uppercase().to_string())
                                .unwrap_or_else(|| "U".to_string());
                            let posting = self.posting_comment;
                            let comment_focused = self
                                .comment_input
                                .read(cx)
                                .focus_handle(cx)
                                .is_focused(window);
                            let comment_text = self.comment_input.read(cx).value().trim().to_string();
                            let has_comment_text = !comment_text.is_empty();
                            let show_comment_actions = comment_focused || has_comment_text || posting;
                            col.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .gap_3p5()
                                    .pb_3()
                                    .child(render_avatar(acc_avatar, &acc_init, 40.0, cx))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .w_full()
                                                    .pb_0p5()
                                                    .map(|d| {
                                                        if comment_focused {
                                                            d.border_b_2()
                                                                .border_color(cx.theme().foreground)
                                                        } else {
                                                            d.border_b_1().border_color(
                                                                cx.theme().border.opacity(0.65),
                                                            )
                                                        }
                                                    })
                                                    .child(
                                                        Input::new(&self.comment_input)
                                                            .appearance(false),
                                                    ),
                                            )
                                            .when(show_comment_actions, |d| {
                                                d.child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_end()
                                                        .gap_2()
                                                        .child(
                                                            Button::new("cancel-comment-btn")
                                                                .ghost()
                                                                .small()
                                                                .rounded_full()
                                                                .label("Cancel")
                                                                .on_click(cx.listener(
                                                                    |this, _, window, cx| {
                                                                        this.comment_input.update(
                                                                            cx,
                                                                            |input, cx| {
                                                                                input.set_value(
                                                                                    "",
                                                                                    window,
                                                                                    cx,
                                                                                );
                                                                            },
                                                                        );
                                                                        this.focus_handle
                                                                            .focus(window, cx);
                                                                        cx.notify();
                                                                    },
                                                                )),
                                                        )
                                                        .child(
                                                            Button::new("post-comment-btn")
                                                                .small()
                                                                .rounded_full()
                                                                .when(has_comment_text, |b| {
                                                                    b.primary()
                                                                })
                                                                .disabled(
                                                                    posting || !has_comment_text,
                                                                )
                                                                .label(if posting {
                                                                    "Posting…"
                                                                } else {
                                                                    "Comment"
                                                                })
                                                                .on_click(cx.listener(
                                                                    |this, _, window, cx| {
                                                                        this.submit_comment(
                                                                            window, cx,
                                                                        );
                                                                    },
                                                                )),
                                                        ),
                                                )
                                            }),
                                    ),
                            )
                        })
                        .when(self.account.is_none(), |col| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .pb_1()
                                    .child("Sign in to add comments, like, and reply."),
                            )
                        })
                        .children(watch.comments.iter().map(|comment| {
                            let c_avatar = comment
                                .avatar_url
                                .as_ref()
                                .and_then(|u| self.thumbnails.get(u));
                            let c_init = comment
                                .author
                                .chars()
                                .next()
                                .map(|c| c.to_uppercase().to_string())
                                .unwrap_or_else(|| "U".to_string());
                            let c_id = comment.id.clone();
                            let c_id_like = c_id.clone();
                            let c_id_reply = c_id.clone();
                            let c_id_submit = c_id.clone();
                            let c_id_replies = c_id.clone();
                            let vid_like = video_id.clone();
                            let vid_reply = video_id.clone();
                            let vid_replies = video_id.clone();
                            let c_liked = self.liked_comments.contains(&c_id);
                            let c_like_pop = pop_icon_scale(
                                SharedString::from(format!("comment-like-pop-{}", c_id)),
                                c_liked,
                                window,
                                cx,
                            );
                            let is_replying =
                                self.replying_to_comment_id.as_deref() == Some(c_id.as_str());
                            let replies_expanded = self.expanded_comment_replies.contains(&c_id);
                            let replies_loading = self.loading_comment_replies.contains(&c_id);
                            let reply_tok = comment.reply_continuation_token.clone();
                            let has_replies = comment.reply_count > 0
                                || !comment.replies.is_empty()
                                || reply_tok.is_some();
                            let reply_count_label = if comment.reply_count > 0 {
                                format!("{} replies", comment.reply_count)
                            } else if !comment.replies.is_empty() {
                                format!("{} replies", comment.replies.len())
                            } else {
                                "Replies".to_string()
                            };

                            div()
                                .id(SharedString::from(format!("comment-{}", comment.id)))
                                .flex()
                                .flex_row()
                                .gap_3()
                                .items_start()
                                .child(render_avatar(c_avatar, &c_init, 32.0, cx))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(comment.author.clone()),
                                                )
                                                .when_some(
                                                    comment.published_time.clone(),
                                                    |this, t| {
                                                        this.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .child(t),
                                                        )
                                                    },
                                                ),
                                        )
                                        .child(render_player_rich_text(
                                            SharedString::from(format!("comment-text-{c_id}")),
                                            &comment.text,
                                            self.selectable_player_text,
                                            false,
                                            self.player.clone(),
                                            cx,
                                        ))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_3()
                                                .pt_0p5()
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "comment-like-{}",
                                                            c_id
                                                        )))
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1()
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .text_xs()
                                                        .text_color(if c_liked {
                                                            cx.theme().primary
                                                        } else {
                                                            cx.theme().muted_foreground
                                                        })
                                                        .hover(|s| {
                                                            s.bg(cx.theme().secondary.opacity(0.6))
                                                        })
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.toggle_comment_like(
                                                                    vid_like.clone(),
                                                                    c_id_like.clone(),
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(render_thumb_icon(
                                                            false,
                                                            c_liked,
                                                            13.0 * c_like_pop,
                                                            if c_liked {
                                                                cx.theme().primary
                                                            } else {
                                                                cx.theme().muted_foreground
                                                            },
                                                        ))
                                                        .when_some(
                                                            comment.like_count.clone(),
                                                            |d, likes| d.child(likes),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "comment-reply-btn-{}",
                                                            c_id
                                                        )))
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .text_xs()
                                                        .font_medium()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .hover(|s| {
                                                            s.bg(cx.theme().secondary.opacity(0.6))
                                                                .text_color(cx.theme().foreground)
                                                        })
                                                        .on_click(cx.listener(
                                                            move |this, _, window, cx| {
                                                                if this.account.is_none() {
                                                                    this.show_toast(
                                                                        "Sign in to reply to comments",
                                                                        cx,
                                                                    );
                                                                    return;
                                                                }
                                                                if this
                                                                    .replying_to_comment_id
                                                                    .as_deref()
                                                                    == Some(c_id_reply.as_str())
                                                                {
                                                                    this.replying_to_comment_id =
                                                                        None;
                                                                } else {
                                                                    this.replying_to_comment_id =
                                                                        Some(c_id_reply.clone());
                                                                    this.reply_input.update(
                                                                        cx,
                                                                        |inp, cx| {
                                                                            inp.set_value(
                                                                                "",
                                                                                window,
                                                                                cx,
                                                                            );
                                                                            inp.focus(window, cx);
                                                                        },
                                                                    );
                                                                }
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Reply"),
                                                ),
                                        )
                                        .when(is_replying, |col| {
                                            let posting_rep = self.posting_reply;
                                            let reply_focused = self
                                                .reply_input
                                                .read(cx)
                                                .focus_handle(cx)
                                                .is_focused(window);
                                            let has_reply_text =
                                                !self.reply_input.read(cx).value().trim().is_empty();
                                            col.child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_2()
                                                    .pt_1p5()
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .pb_0p5()
                                                            .map(|d| {
                                                                if reply_focused {
                                                                    d.border_b_2().border_color(
                                                                        cx.theme().foreground,
                                                                    )
                                                                } else {
                                                                    d.border_b_1().border_color(
                                                                        cx.theme()
                                                                            .border
                                                                            .opacity(0.65),
                                                                    )
                                                                }
                                                            })
                                                            .child(
                                                                Input::new(&self.reply_input)
                                                                    .appearance(false),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_end()
                                                            .gap_2()
                                                            .child(
                                                                Button::new("cancel-reply-btn")
                                                                    .ghost()
                                                                    .xsmall()
                                                                    .rounded_full()
                                                                    .label("Cancel")
                                                                    .on_click(cx.listener(
                                                                        |this, _, _, cx| {
                                                                            this.replying_to_comment_id =
                                                                                None;
                                                                            cx.notify();
                                                                        },
                                                                    )),
                                                            )
                                                            .child(
                                                                Button::new("submit-reply-btn")
                                                                    .xsmall()
                                                                    .rounded_full()
                                                                    .when(has_reply_text, |b| {
                                                                        b.primary()
                                                                    })
                                                                    .disabled(
                                                                        posting_rep
                                                                            || !has_reply_text,
                                                                    )
                                                                    .label(if posting_rep {
                                                                        "Replying…"
                                                                    } else {
                                                                        "Reply"
                                                                    })
                                                                    .on_click(cx.listener(
                                                                        move |this, _, window, cx| {
                                                                            this.submit_comment_reply(
                                                                                vid_reply.clone(),
                                                                                c_id_submit.clone(),
                                                                                window,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    )),
                                                            ),
                                                    ),
                                            )
                                        })
                                        .when(has_replies, |col| {
                                            col.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "comment-replies-toggle-{}",
                                                        c_id
                                                    )))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().primary)
                                                    .hover(|s| {
                                                        s.bg(cx.theme().primary.opacity(0.12))
                                                    })
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.toggle_comment_replies(
                                                                vid_replies.clone(),
                                                                c_id_replies.clone(),
                                                                reply_tok.clone(),
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                    .child(Icon::new(if replies_expanded {
                                                        LucideIcon::ChevronUp
                                                    } else {
                                                        LucideIcon::ChevronDown
                                                    }).size(px(13.)))
                                                    .child(if replies_expanded {
                                                        format!("Hide {reply_count_label}")
                                                    } else {
                                                        reply_count_label
                                                    }),
                                            )
                                        })
                                        .when(replies_expanded, |col| {
                                            col.when(replies_loading && comment.replies.is_empty(), |c| {
                                                c.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .pl_4()
                                                        .child("Loading replies…"),
                                                )
                                            })
                                            .children(comment.replies.iter().map(|rep| {
                                                let r_avatar = rep
                                                    .avatar_url
                                                    .as_ref()
                                                    .and_then(|u| self.thumbnails.get(u));
                                                let r_init = rep
                                                    .author
                                                    .chars()
                                                    .next()
                                                    .map(|c| c.to_uppercase().to_string())
                                                    .unwrap_or_else(|| "U".to_string());
                                                let r_id = rep.id.clone();
                                                let r_id_like = r_id.clone();
                                                let vid_rep_like = video_id.clone();
                                                let r_liked = self.liked_comments.contains(&r_id);
                                                let r_pop = pop_icon_scale(
                                                    SharedString::from(format!(
                                                        "reply-like-pop-{}",
                                                        r_id
                                                    )),
                                                    r_liked,
                                                    window,
                                                    cx,
                                                );
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "reply-{}",
                                                        rep.id
                                                    )))
                                                    .flex()
                                                    .flex_row()
                                                    .gap_2p5()
                                                    .items_start()
                                                    .pl_4()
                                                    .pt_1p5()
                                                    .child(render_avatar(r_avatar, &r_init, 24.0, cx))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .gap_0p5()
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap_2()
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .font_semibold()
                                                                            .text_color(cx.theme().foreground)
                                                                            .child(rep.author.clone()),
                                                                    )
                                                                    .when_some(
                                                                        rep.published_time.clone(),
                                                                        |d, t| {
                                                                            d.child(
                                                                                div()
                                                                                    .text_xs()
                                                                                    .text_color(cx.theme().muted_foreground)
                                                                                    .child(t),
                                                                            )
                                                                        },
                                                                    ),
                                                            )
                                                            .child(render_player_rich_text(
                                                                SharedString::from(format!(
                                                                    "reply-text-{r_id}"
                                                                )),
                                                                &rep.text,
                                                                self.selectable_player_text,
                                                                true,
                                                                self.player.clone(),
                                                                cx,
                                                            ))
                                                            .child(
                                                                div()
                                                                    .id(SharedString::from(format!(
                                                                        "reply-like-{}",
                                                                        r_id
                                                                    )))
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap_1()
                                                                    .pt_0p5()
                                                                    .cursor_pointer()
                                                                    .text_xs()
                                                                    .text_color(if r_liked {
                                                                        cx.theme().primary
                                                                    } else {
                                                                        cx.theme().muted_foreground
                                                                    })
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.toggle_comment_like(
                                                                                vid_rep_like.clone(),
                                                                                r_id_like.clone(),
                                                                                cx,
                                                                            );
                                                                        },
                                                                    ))
                                                                    .child(render_thumb_icon(
                                                                        false,
                                                                        r_liked,
                                                                        12.0 * r_pop,
                                                                        if r_liked {
                                                                            cx.theme().primary
                                                                        } else {
                                                                            cx.theme().muted_foreground
                                                                        },
                                                                    ))
                                                                    .when_some(
                                                                        rep.like_count.clone(),
                                                                        |d, likes| d.child(likes),
                                                                    ),
                                                            ),
                                                    )
                                            }))
                                        }),
                                )
                        }))
                        .into_any_element()
                }
            })
            })
            .into_any_element()
    }

    fn render_chapters_panel(
        &self,
        watch: &crate::youtube::WatchData,
        full_height: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fallback_thumb = self.watch_thumbnail_url.clone().or_else(|| {
            (!watch.detail.video_id.is_empty())
                .then(|| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", watch.detail.video_id))
        });
        let chapter_items: Vec<(f64, String, Option<String>)> = if !watch.chapters.is_empty() {
            watch
                .chapters
                .iter()
                .map(|c| {
                    (
                        c.start_secs,
                        c.title.clone(),
                        c.thumbnail_url.clone().or_else(|| fallback_thumb.clone()),
                    )
                })
                .collect()
        } else {
            parse_video_chapters(&watch.detail.description)
                .into_iter()
                .map(|(s, t)| (s, t, fallback_thumb.clone()))
                .collect()
        };
        let cur_pos = self.player.snapshot().position_secs;
        let active_idx = chapter_items
            .iter()
            .rposition(|(s, _, _)| cur_pos >= *s)
            .unwrap_or(0);
        let card_bg = if full_height {
            cx.theme().sidebar
        } else {
            cx.theme().secondary.opacity(0.5)
        };
        let border_col = cx.theme().border.opacity(0.5);
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let hover_bg = cx.theme().secondary;
        let thumb_placeholder_bg = cx.theme().muted.opacity(0.5);

        div()
            .flex()
            .flex_col()
            .when(full_height, |d| d.size_full().bg(card_bg))
            .when(!full_height, |d| {
                d.gap_2()
                    .p_3()
                    .rounded(px(12.))
                    .bg(card_bg)
                    .border_1()
                    .border_color(border_col)
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .when(full_height, |h| h.px_4().h(px(48.)))
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(fg)
                            .child(format!("Chapters ({})", chapter_items.len())),
                    )
                    .child(
                        div()
                            .id("chapters-panel-close")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded_full()
                            .cursor_pointer()
                            .text_xs()
                            .font_semibold()
                            .text_color(muted)
                            .hover(move |s| s.bg(hover_bg).text_color(fg))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.chapters_sidebar_open = false;
                                cx.notify();
                            }))
                            .child(
                                Icon::new(LucideIcon::X)
                                    .size(px(15.))
                                    .text_color(muted),
                            ),
                    ),
            )
            .child(
                div()
                    .id("chapters-panel-list")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(full_height, |l| l.flex_1().px_2().pb_3())
                    .when(!full_height, |l| l.max_h(px(340.)))
                    .overflow_y_scroll()
                    .track_scroll(&self.chapters_scroll_handle)
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .children(
                        chapter_items
                            .into_iter()
                            .enumerate()
                            .map(|(ci, (start_s, title, thumb_url))| {
                                let is_active = ci == active_idx;
                                let ts = format_duration(start_s);
                                let thumb_img = thumb_url
                                    .as_deref()
                                    .and_then(|u| self.thumbnails.get(u).cloned());
                                div()
                                    .id(SharedString::from(format!("sidebar-chapter-{ci}")))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2p5()
                                    .px_2()
                                    .py_1p5()
                                    .rounded(px(8.))
                                    .cursor_pointer()
                                    .when(is_active, |s| s.bg(rgb(0xff0033).opacity(0.14)))
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.player.seek(start_s);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .w(px(64.))
                                            .h(px(36.))
                                            .rounded(px(6.))
                                            .overflow_hidden()
                                            .bg(thumb_placeholder_bg)
                                            .when_some(thumb_img, |box_el, render_img| {
                                                box_el.child(
                                                    img(render_img)
                                                        .size_full()
                                                        .object_fit(gpui_kit::ObjectFit::Cover),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_medium()
                                                    .text_color(fg)
                                                    .truncate()
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .self_start()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded(px(4.))
                                                    .bg(if is_active {
                                                        rgb(0xff0033).opacity(0.22)
                                                    } else {
                                                        rgb(0x3ea6ff).opacity(0.14)
                                                    })
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(if is_active {
                                                        rgb(0xff4e6d)
                                                    } else {
                                                        rgb(0x3ea6ff)
                                                    })
                                                    .child(ts),
                                            ),
                                    )
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_live_chat_panel(
        &self,
        watch: &crate::youtube::WatchData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.live_chat_enabled || !watch.detail.is_live {
            return None;
        }
        if self.live_chat_messages.is_empty()
            && !self.live_chat_loading
            && self.live_chat_continuation.is_none()
            && self.live_chat_error.is_none()
        {
            return None;
        }

        let card_bg = cx.theme().popover;
        let border = cx.theme().border;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let can_send = self.account.is_some() && self.live_chat_send_params.is_some();
        let chat_p = gpui_kit::base::spring(
            "live-chat-panel-pop",
            if self.live_chat_open { 1.0 } else { 0.0 },
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );

        Some(
            div()
                .flex()
                .flex_col()
                .rounded(px(12.))
                .border_1()
                .border_color(border)
                .bg(card_bg)
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .border_b_1()
                        .border_color(border)
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(7.))
                                        .h(px(7.))
                                        .rounded_full()
                                        .bg(rgb(0xff0033)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(fg)
                                        .child("Live Chat"),
                                ),
                        )
                        .child(
                            Button::new("live-chat-toggle")
                                .ghost()
                                .xsmall()
                                .icon(if self.live_chat_open {
                                    LucideIcon::ChevronUp
                                } else {
                                    LucideIcon::ChevronDown
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live_chat_open = !this.live_chat_open;
                                    cx.notify();
                                })),
                        ),
                )
                .when(chat_p > 0.02, |panel| {
                    panel.child(
                        div()
                            .overflow_hidden()
                            .max_h(px(400.0 * chat_p))
                            .opacity(chat_p.clamp(0.0, 1.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id("live-chat-scroll")
                                            .h(px(340.))
                                            .overflow_y_scroll()
                                            .track_scroll(&self.live_chat_scroll_handle)
                                            .on_scroll(|_, _, cx| cx.stop_propagation())
                                            .p_2p5()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                .when(self.live_chat_loading && self.live_chat_messages.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(muted)
                                            .py_4()
                                            .text_center()
                                            .child("Loading live chat…"),
                                    )
                                })
                                .when_some(self.live_chat_error.clone(), |d, err| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().danger)
                                            .child(err),
                                    )
                                })
                                .children(self.live_chat_messages.iter().enumerate().map(|(i, item)| {
                                    let avatar = item
                                        .author_avatar_url
                                        .as_ref()
                                        .and_then(|u| self.thumbnails.get(u));
                                    let author_color = if item.is_owner {
                                        rgb(0xffb300).into()
                                    } else if item.is_moderator {
                                        rgb(0x5e84f1).into()
                                    } else {
                                        muted
                                    };
                                    match &item.kind {
                                        crate::youtube::LiveChatKind::SuperChat { amount, .. } => div()
                                            .id(SharedString::from(format!("lc-sc-{i}")))
                                            .p_2()
                                            .rounded(px(8.))
                                            .bg(rgb(0x1e88e5).opacity(0.18))
                                            .border_1()
                                            .border_color(rgb(0x1e88e5).opacity(0.4))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_semibold()
                                                            .text_color(fg)
                                                            .child(item.author.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_bold()
                                                            .text_color(rgb(0x64b5f6))
                                                            .child(amount.clone()),
                                                    ),
                                            )
                                            .when(!item.message.is_empty(), |d| {
                                                d.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(fg)
                                                        .child(item.message.clone()),
                                                )
                                            })
                                            .into_any_element(),
                                        crate::youtube::LiveChatKind::Membership { subtext } => div()
                                            .id(SharedString::from(format!("lc-mem-{i}")))
                                            .p_2()
                                            .rounded(px(8.))
                                            .bg(rgb(0x0f9d58).opacity(0.16))
                                            .border_1()
                                            .border_color(rgb(0x0f9d58).opacity(0.35))
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(rgb(0x57bb8a))
                                                    .child(format!(
                                                        "{} · {}",
                                                        item.author,
                                                        subtext.as_deref().unwrap_or("Member")
                                                    )),
                                            )
                                            .when(!item.message.is_empty(), |d| {
                                                d.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(fg)
                                                        .child(item.message.clone()),
                                                )
                                            })
                                            .into_any_element(),
                                        crate::youtube::LiveChatKind::System => div()
                                            .id(SharedString::from(format!("lc-sys-{i}")))
                                            .text_xs()
                                            .text_color(muted)
                                            .px_1()
                                            .child(item.message.clone())
                                            .into_any_element(),
                                        crate::youtube::LiveChatKind::Text => div()
                                            .id(SharedString::from(format!("lc-msg-{i}")))
                                            .flex()
                                            .flex_row()
                                            .items_start()
                                            .gap_2()
                                            .child(render_avatar(avatar, &item.author, 20.0, cx))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .flex_wrap()
                                                            .gap_1()
                                                            .child(
                                                                div()
                                                                    .font_semibold()
                                                                    .text_color(author_color)
                                                                    .child(item.author.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_color(fg)
                                                                    .child(item.message.clone()),
                                                            ),
                                                    ),
                                            )
                                            .into_any_element(),
                                    }
                                })),
                        )
                        .child(
                            div()
                                .p_2()
                                .border_t_1()
                                .border_color(border)
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .when(can_send, |d| {
                                    d.child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(Input::new(&self.live_chat_input).small()),
                                    )
                                    .child(
                                        Button::new("live-chat-send-btn")
                                            .primary()
                                            .small()
                                            .icon(LucideIcon::SendHorizontal)
                                            .disabled(self.live_chat_sending)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.submit_live_chat_message(window, cx);
                                            })),
                                    )
                                })
                                .when(!can_send, |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(muted)
                                            .px_1()
                                            .child(if self.account.is_none() {
                                                "Sign in to chat in live streams"
                                            } else {
                                                "Live chat is read-only for this stream"
                                            }),
                                    )
                                }),
                                    ),
                            ),
                    )
                })
                .into_any_element(),
        )
    }

    fn render_up_next(
        &self,
        watch: &crate::youtube::WatchData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let has_chapters = !watch.chapters.is_empty()
            || !parse_video_chapters(&watch.detail.description).is_empty();
        let chapters_p = gpui_kit::base::spring(
            "watch-chapters-card-pop",
            if self.chapters_sidebar_open && has_chapters {
                1.0
            } else {
                0.0
            },
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );
        let chapters_panel = (chapters_p > 0.04 && has_chapters).then(|| {
            div()
                .overflow_hidden()
                .max_h(px(420.0 * chapters_p))
                .opacity(chapters_p)
                .child(self.render_chapters_panel(watch, false, cx))
                .into_any_element()
        });
        let cur_author = watch.detail.author.trim().to_string();
        let cur_channel_id = watch.detail.channel_id.clone();
        let from_label = if cur_author.is_empty() {
            "From channel".to_string()
        } else {
            format!("From {cur_author}")
        };
        let title_words: Vec<String> = watch
            .detail
            .title
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 4)
            .map(|w| w.to_ascii_lowercase())
            .collect();

        let is_from_channel = |v: &crate::youtube::VideoSummary| -> bool {
            (!cur_channel_id.is_empty() && v.channel_id.as_deref() == Some(cur_channel_id.as_str()))
                || (!cur_author.is_empty() && v.author.eq_ignore_ascii_case(&cur_author))
        };

        let is_similar_topic = |v: &crate::youtube::VideoSummary| -> bool {
            let lower = v.title.to_ascii_lowercase();
            title_words.iter().any(|w| lower.contains(w))
        };

        let is_recent = |v: &crate::youtube::VideoSummary| -> bool {
            if v.is_live {
                return true;
            }
            v.published_time.as_deref().is_some_and(|raw| {
                let l = raw.to_ascii_lowercase();
                l.contains("just now")
                    || l.contains("second")
                    || l.contains("minute")
                    || l.contains("hour")
                    || l.contains("1 day")
                    || l.contains("today")
            })
        };

        let chips: Vec<(&'static str, String)> = vec![
            ("all", "All".to_string()),
            ("channel", from_label),
            ("related", "Related".to_string()),
            ("similar", "Similar videos".to_string()),
            ("recent", "Recently uploaded".to_string()),
        ];

        let mut filtered: Vec<&crate::youtube::VideoSummary> = match self.up_next_filter_key {
            "channel" => watch
                .related_videos
                .iter()
                .filter(|v| is_from_channel(v))
                .collect(),
            "related" => watch
                .related_videos
                .iter()
                .filter(|v| !is_from_channel(v))
                .collect(),
            "similar" => {
                let matched: Vec<&crate::youtube::VideoSummary> = watch
                    .related_videos
                    .iter()
                    .filter(|v| is_similar_topic(v))
                    .collect();
                if matched.is_empty() {
                    watch.related_videos.iter().collect()
                } else {
                    matched
                }
            }
            "recent" => watch
                .related_videos
                .iter()
                .filter(|v| is_recent(v))
                .collect(),
            _ => watch.related_videos.iter().collect(),
        };
        filtered.retain(|v| !self.hidden_video_ids.contains(&v.video_id));

        let live_chat_panel = self.render_live_chat_panel(watch, window, cx);

        div()
            .flex()
            .flex_col()
            .gap_2()
            .when_some(live_chat_panel, |d, panel| d.child(panel))
            .when_some(chapters_panel, |d, panel| d.child(panel))
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .px_1p5()
                    .child("Up next"),
            )
            .child(
                div()
                    .id("up-next-chips")
                    .track_scroll(&self.up_next_chips_scroll_handle)
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_1p5()
                    .pb_1()
                    .overflow_x_scroll()
                    .children(chips.into_iter().map(|(key, label)| {
                        let selected = self.up_next_filter_key == key;
                        let ch_id = cur_channel_id.clone();
                        div()
                            .id(SharedString::from(format!("up-next-chip-{key}")))
                            .flex_shrink_0()
                            .px_3()
                            .py_1()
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
                                this.up_next_filter_key = key;
                                if key == "channel" {
                                    this.fetch_up_next_channel_videos(ch_id.clone(), cx);
                                }
                                cx.notify();
                            }))
                            .child(label)
                    })),
            )
            .when(filtered.is_empty() && !self.up_next_loading_more, |d| {
                d.child(
                    div()
                        .px_2()
                        .py_6()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("No videos match this filter yet."),
                )
            })
            .children(filtered.into_iter().map(|video| {
                let thumb = video
                    .thumbnail_url
                    .as_ref()
                    .and_then(|u| self.thumbnails.get(u));
                let hover_c = self.video_hover_color(video);
                let v = video.clone();
                let v_rc = video.clone();
                render_compact_video_row(
                    "up-next",
                    video,
                    thumb,
                    false,
                    hover_c,
                    cx.listener(move |this, _, window, cx| {
                        this.open_video(v.clone(), window, cx);
                    }),
                    Some(Box::new(cx.listener(
                        move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                            this.open_video_context_menu(v_rc.clone(), ev.position, cx);
                        },
                    ))),
                    cx,
                )
            }))
            .when(self.up_next_loading_more, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .py_3()
                        .child(Spinner::new().with_size(px(20.))),
                )
            })
            .into_any_element()
    }
}

fn youtube_loading_ring(id: &'static str, ring_size: f32) -> AnyElement {
    use std::f32::consts::{FRAC_PI_2, TAU};
    use std::time::Duration;

    div()
        .id(id)
        .w(px(ring_size))
        .h(px(ring_size))
        .with_animation(
            id,
            Animation::new(Duration::from_millis(1100)).repeat(),
            move |el, delta| {
                let sweep_start = ease_in_out(((delta - 0.45) / 0.55).clamp(0.0, 1.0));
                let sweep_end = ease_in_out((delta / 0.75).clamp(0.0, 1.0));
                let base_rot = delta * TAU;
                let start_angle = base_rot + sweep_start * TAU - FRAC_PI_2;
                let span = ((sweep_end - sweep_start).max(0.18)) * TAU * 0.78;
                let end_angle = start_angle + span;

                el.child(
                    canvas(
                        move |bounds: Bounds<Pixels>, _, _| bounds,
                        move |_, bounds, window, _| {
                            let w: f32 = bounds.size.width.into();
                            let h: f32 = bounds.size.height.into();
                            let cx_pt: f32 = bounds.origin.x.into();
                            let cy_pt: f32 = bounds.origin.y.into();
                            let center_x = cx_pt + w * 0.5;
                            let center_y = cy_pt + h * 0.5;
                            let stroke_w = (w.min(h) * 0.11).clamp(3.0, 5.0);
                            let radius = (w.min(h) - stroke_w) * 0.5;
                            if radius <= 1.0 {
                                return;
                            }

                            let track_color: Hsla = rgb(0xffffff).opacity(0.18).into();
                            let mut track = PathBuilder::stroke(px(stroke_w));
                            let track_steps = 64;
                            for i in 0..=track_steps {
                                let a = (i as f32 / track_steps as f32) * TAU;
                                let p = point(
                                    px(center_x + radius * a.cos()),
                                    px(center_y + radius * a.sin()),
                                );
                                if i == 0 {
                                    track.move_to(p);
                                } else {
                                    track.line_to(p);
                                }
                            }
                            if let Ok(path) = track.build() {
                                window.paint_path(path, track_color);
                            }

                            let arc_color: Hsla = rgb(0xffffff).opacity(0.95).into();
                            let mut arc = PathBuilder::stroke(px(stroke_w));
                            let arc_steps = 48;
                            let mut start_pt = point(px(center_x), px(center_y));
                            let mut end_pt = start_pt;
                            for i in 0..=arc_steps {
                                let t = i as f32 / arc_steps as f32;
                                let a = start_angle + t * (end_angle - start_angle);
                                let p = point(
                                    px(center_x + radius * a.cos()),
                                    px(center_y + radius * a.sin()),
                                );
                                if i == 0 {
                                    start_pt = p;
                                    arc.move_to(p);
                                } else {
                                    arc.line_to(p);
                                }
                                if i == arc_steps {
                                    end_pt = p;
                                }
                            }
                            if let Ok(path) = arc.build() {
                                window.paint_path(path, arc_color);
                            }

                            let cap_r = stroke_w * 0.5;
                            let cap_size = size(px(stroke_w), px(stroke_w));
                            let cap_radii = Corners::all(px(cap_r));
                            for pt in [start_pt, end_pt] {
                                let cap_bounds = Bounds {
                                    origin: point(pt.x - px(cap_r), pt.y - px(cap_r)),
                                    size: cap_size,
                                };
                                window.paint_quad(PaintQuad {
                                    bounds: cap_bounds,
                                    corner_radii: cap_radii,
                                    background: arc_color.into(),
                                    border_widths: gpui_kit::Edges::default(),
                                    border_color: gpui_kit::transparent_black(),
                                    border_style: gpui_kit::BorderStyle::default(),
                                });
                            }
                        },
                    )
                    .size_full(),
                )
            },
        )
        .into_any_element()
}

fn settings_row<F>(
    id: &'static str,
    label: &'static str,
    value: &str,
    fg: Hsla,
    muted: Hsla,
    hover_bg: Hsla,
    on_click: F,
) -> AnyElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px_2p5()
        .py_2()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(fg)
                .child(label),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(muted)
                .child(value.to_string())
                .child(
                    Icon::new(LucideIcon::ChevronRight)
                        .size(px(14.))
                        .text_color(muted),
                ),
        )
        .into_any_element()
}

fn settings_toggle_row<F>(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    fg: Hsla,
    hover_bg: Hsla,
    surface_bg: Hsla,
    on_click: F,
) -> AnyElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px_2p5()
        .py_2()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(fg)
                .child(label),
        )
        .child(
            div()
                .w(px(30.))
                .h(px(16.))
                .p(px(2.))
                .rounded_full()
                .bg(if enabled { fg } else { fg.opacity(0.24) })
                .flex()
                .items_center()
                .justify_end()
                .when(!enabled, |s| s.justify_start())
                .child(
                    div()
                        .w(px(12.))
                        .h(px(12.))
                        .rounded_full()
                        .bg(if enabled { surface_bg.opacity(1.0) } else { fg }),
                ),
        )
        .into_any_element()
}

fn settings_back<F>(title: &'static str, fg: Hsla, hover_bg: Hsla, on_click: F) -> AnyElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id("ps-back")
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_2()
        .py_1p5()
        .mb_1()
        .rounded(px(8.))
        .border_b_1()
        .border_color(fg.opacity(0.12))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(
            Icon::new(LucideIcon::ChevronLeft)
                .size(px(15.))
                .text_color(fg),
        )
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(fg)
                .child(title),
        )
        .into_any_element()
}

fn settings_opt<F>(
    id: impl Into<SharedString>,
    label: String,
    active: bool,
    fg: Hsla,
    hover_bg: Hsla,
    active_bg: Hsla,
    on_click: F,
) -> AnyElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    let id_str: SharedString = id.into();
    div()
        .id(id_str)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px_2p5()
        .py_1p5()
        .rounded(px(6.))
        .cursor_pointer()
        .when(active, |s| s.bg(active_bg))
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(fg)
                .child(label),
        )
        .when(active, |s| {
            s.child(div().text_xs().text_color(rgb(0xff0033)).child("●"))
        })
        .into_any_element()
}

pub(crate) fn parse_video_chapters(description: &str) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    for line in description.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut found: Option<(f64, String)> = None;
        for (idx, _) in trimmed.match_indices(':') {
            if idx == 0 {
                continue;
            }
            let prefix = &trimmed[..idx];
            let start = prefix
                .char_indices()
                .rfind(|(_, c)| !c.is_ascii_digit())
                .map(|(p, c)| p + c.len_utf8())
                .unwrap_or(0);
            let candidate_prefix = &trimmed[start..];
            let end = candidate_prefix
                .find(|c: char| !c.is_ascii_digit() && c != ':')
                .unwrap_or(candidate_prefix.len());
            let ts_str = &candidate_prefix[..end];
            let parts: Vec<&str> = ts_str.split(':').collect();
            if !(parts.len() == 2 || parts.len() == 3) {
                continue;
            }
            let nums: Option<Vec<u64>> = parts.iter().map(|p| p.parse::<u64>().ok()).collect();
            let Some(nums) = nums else {
                continue;
            };
            let secs = if nums.len() == 2 {
                if nums[1] >= 60 {
                    continue;
                }
                (nums[0] * 60 + nums[1]) as f64
            } else {
                if nums[1] >= 60 || nums[2] >= 60 {
                    continue;
                }
                (nums[0] * 3600 + nums[1] * 60 + nums[2]) as f64
            };
            let before = trimmed[..start].trim_matches(|c: char| {
                c.is_whitespace() || matches!(c, '[' | '(' | '-' | '•' | '–' | '—' | '\u{200b}')
            });
            let after = trimmed[start + end..].trim_matches(|c: char| {
                c.is_whitespace()
                    || matches!(c, ']' | ')' | '-' | ':' | '•' | '–' | '—' | '\u{200b}')
            });
            let title = if !after.is_empty() {
                after.to_string()
            } else if !before.is_empty() {
                before.to_string()
            } else {
                format!("Chapter {}", out.len() + 1)
            };
            found = Some((secs, title));
            break;
        }
        if let Some(c) = found {
            out.push(c);
        }
    }
    if out.len() < 2 {
        return Vec::new();
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| (a.0 - b.0).abs() < 0.5);
    out
}

pub(crate) fn sponsor_category_meta(category: &str) -> (&'static str, u32) {
    match category {
        "sponsor" => ("Sponsor", 0x00d400),
        "selfpromo" => ("Self-Promo", 0xffff00),
        "interaction" => ("Interaction", 0xcc00ff),
        "intro" => ("Intro", 0x00ffff),
        "outro" => ("Outro", 0x0202ed),
        "preview" => ("Preview", 0x008fd6),
        "music_offtopic" => ("Non-Music", 0xff9900),
        "filler" => ("Filler", 0x7300ff),
        _ => ("Segment", 0x00d400),
    }
}

/// Renders either an outline or solid filled thumb-up/down icon matching Lucide proportions.
fn render_thumb_icon(is_down: bool, filled: bool, size: f32, color: gpui_kit::Hsla) -> AnyElement {
    if filled {
        gpui_kit::svg()
            .path(if is_down {
                "thumbs-down-filled.svg"
            } else {
                "thumbs-up-filled.svg"
            })
            .size(px(size))
            .text_color(color)
            .into_any_element()
    } else {
        Icon::new(if is_down {
            LucideIcon::ThumbsDown
        } else {
            LucideIcon::ThumbsUp
        })
        .size(px(size))
        .text_color(color)
        .into_any_element()
    }
}

/// Formats an unsigned integer count into YouTube-style compact form (e.g. `1.3K`, `28K`, `2.4M`).
pub(crate) fn format_compact_count(count: u64) -> String {
    let format_unit = |val: f64, suffix: &str| -> String {
        if val >= 10.0 {
            format!("{}{suffix}", val.round() as u64)
        } else {
            let rounded = (val * 10.0).round() / 10.0;
            if (rounded.fract()).abs() < f64::EPSILON {
                format!("{}{suffix}", rounded as u64)
            } else {
                format!("{rounded:.1}{suffix}")
            }
        }
    };

    if count >= 1_000_000_000 {
        format_unit(count as f64 / 1_000_000_000.0, "B")
    } else if count >= 1_000_000 {
        format_unit(count as f64 / 1_000_000.0, "M")
    } else if count >= 1_000 {
        format_unit(count as f64 / 1_000.0, "K")
    } else {
        count.to_string()
    }
}

/// Adjusts a like count display string by `delta` (`+1` / `-1`) using exact integers when known.
pub(crate) fn adjust_compact_like_count(
    raw: Option<&str>,
    exact: Option<u64>,
    delta: i64,
    hide_zero: bool,
) -> Option<String> {
    if let Some(n) = exact {
        let adjusted = (n as i64 + delta).max(0) as u64;
        return if adjusted == 0 && hide_zero {
            None
        } else {
            Some(format_compact_count(adjusted))
        };
    }

    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        let adjusted = delta.max(0) as u64;
        return if adjusted == 0 && hide_zero {
            None
        } else {
            Some(format_compact_count(adjusted))
        };
    }

    let cleaned = trimmed.replace([',', ' '], "");
    if cleaned.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(n) = cleaned.parse::<u64>() {
            let adjusted = (n as i64 + delta).max(0) as u64;
            return if adjusted == 0 && hide_zero {
                None
            } else {
                Some(format_compact_count(adjusted))
            };
        }
    }

    let upper = cleaned.to_ascii_uppercase();
    if let Some((num_s, mult)) = upper
        .strip_suffix('B')
        .map(|n| (n, 1_000_000_000.0_f64))
        .or_else(|| upper.strip_suffix('M').map(|n| (n, 1_000_000.0_f64)))
        .or_else(|| upper.strip_suffix('K').map(|n| (n, 1_000.0_f64)))
    {
        if let Ok(val) = num_s.parse::<f64>() {
            let approx = (val * mult).round() as i64;
            let adjusted = (approx + delta).max(0) as u64;
            return if adjusted == 0 && hide_zero {
                None
            } else {
                Some(format_compact_count(adjusted))
            };
        }
    }

    Some(trimmed.to_string())
}

pub(crate) fn format_compact_views(raw: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let num_part = lower
        .strip_suffix("views")
        .or_else(|| lower.strip_suffix("view"))
        .unwrap_or(&lower)
        .trim()
        .replace([',', ' '], "");

    let Ok(count) = num_part.parse::<u64>() else {
        return trimmed.to_string();
    };

    format_compact_count(count)
}

fn trim_url_trailing_punct(raw: &str) -> (&str, &str) {
    let mut end = raw.len();
    while end > 0 {
        let ch = raw[..end].chars().next_back().unwrap();
        let should_trim = match ch {
            '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' => true,
            ')' => {
                let slice = &raw[..end];
                slice.matches('(').count() < slice.matches(')').count()
            }
            ']' => {
                let slice = &raw[..end];
                slice.matches('[').count() < slice.matches(']').count()
            }
            _ => false,
        };
        if should_trim {
            end -= ch.len_utf8();
        } else {
            break;
        }
    }
    (&raw[..end], &raw[end..])
}

fn parse_standalone_timestamp(token: &str) -> Option<(u64, &str, &str)> {
    let trimmed_end = token.trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | '!' | '?' | ')' | ']'));
    let trailing = &token[trimmed_end.len()..];
    let core = trimmed_end.trim_start_matches('(').trim_start_matches('[');
    let leading = &trimmed_end[..trimmed_end.len() - core.len()];
    let parts: Vec<&str> = core.split(':').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    if parts.iter().any(|p| p.is_empty() || p.len() > 2 || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let nums: Vec<u64> = parts.iter().filter_map(|p| p.parse::<u64>().ok()).collect();
    if nums.len() != parts.len() {
        return None;
    }
    let secs = match nums.as_slice() {
        [m, s] if *s < 60 => m * 60 + s,
        [h, m, s] if *m < 60 && *s < 60 => h * 3600 + m * 60 + s,
        _ => return None,
    };
    Some((secs, leading, trailing))
}

fn linkify_plain_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    let mut idx = 0usize;
    let bytes = segment.as_bytes();
    while idx < bytes.len() {
        if bytes[idx].is_ascii_whitespace() {
            let start = idx;
            while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            out.push_str(&segment[start..idx]);
        } else {
            let start = idx;
            while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            let token = &segment[start..idx];
            if let Some((secs, leading, trailing)) = parse_standalone_timestamp(token) {
                let ts = &token[leading.len()..token.len() - trailing.len()];
                out.push_str(leading);
                out.push('[');
                out.push_str(ts);
                out.push_str("](rustytube://seek/");
                out.push_str(&secs.to_string());
                out.push(')');
                out.push_str(trailing);
            } else {
                out.push_str(token);
            }
        }
    }
    out
}

/// Converts plain YouTube description/comment text to Markdown with preserved line breaks,
/// clickable `http://` / `https://` links, and clickable timestamps (`1:23`).
pub fn format_player_text_markdown(raw: &str) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let trimmed_start = line.trim_start();
        let mut processed = String::with_capacity(line.len() + 16);
        let line_src = if trimmed_start.starts_with('#') {
            let lead_len = line.len() - trimmed_start.len();
            format!("{}\\{}", &line[..lead_len], trimmed_start)
        } else {
            line.to_string()
        };

        let mut rest = line_src.as_str();
        while let Some(pos) = rest.find("https://").or_else(|| rest.find("http://")) {
            let pos = match (rest.find("https://"), rest.find("http://")) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => pos,
            };
            processed.push_str(&linkify_plain_segment(&rest[..pos]));
            let after = &rest[pos..];
            let token_end = after
                .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>'))
                .unwrap_or(after.len());
            let token = &after[..token_end];
            let (url, trailing) = trim_url_trailing_punct(token);
            if url.len() > "https://".len() || (url.starts_with("http://") && url.len() > "http://".len()) {
                processed.push('[');
                processed.push_str(url);
                processed.push_str("](");
                processed.push_str(url);
                processed.push(')');
                processed.push_str(trailing);
            } else {
                processed.push_str(token);
            }
            rest = &after[token_end..];
        }
        processed.push_str(&linkify_plain_segment(rest));
        out_lines.push(processed);
    }
    out_lines.join("  \n")
}

fn render_player_rich_text(
    id: SharedString,
    raw: &str,
    selectable: bool,
    is_small: bool,
    player: std::sync::Arc<crate::player::MpvPlayer>,
    cx: &gpui_kit::App,
) -> AnyElement {
    let md = format_player_text_markdown(raw);
    div()
        .w_full()
        .min_w_0()
        .when(is_small, |d| d.text_xs())
        .when(!is_small, |d| d.text_sm())
        .text_color(cx.theme().foreground)
        .child(
            TextView::markdown(id, md)
                .selectable(selectable)
                .on_link_click(move |url, _, _, cx| {
                    if let Some(secs_str) = url.strip_prefix("rustytube://seek/") {
                        if let Ok(secs) = secs_str.parse::<f64>() {
                            player.seek(secs);
                        }
                    } else {
                        cx.open_url(url);
                    }
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{
        adjust_compact_like_count, format_compact_views, format_player_text_markdown,
        parse_video_chapters,
    };

    #[test]
    fn formats_compact_view_counts() {
        assert_eq!(format_compact_views("420"), "420");
        assert_eq!(format_compact_views("1250"), "1.3K");
        assert_eq!(format_compact_views("327698"), "328K");
        assert_eq!(format_compact_views("1,234,567"), "1.2M");
        assert_eq!(format_compact_views("15400000"), "15M");
        assert_eq!(format_compact_views("2500000000"), "2.5B");
        assert_eq!(format_compact_views("1.4M"), "1.4M");
    }

    #[test]
    fn adjusts_like_counts_in_real_time() {
        assert_eq!(adjust_compact_like_count(None, None, 1, true).as_deref(), Some("1"));
        assert_eq!(adjust_compact_like_count(Some("1"), None, -1, true), None);
        assert_eq!(adjust_compact_like_count(Some("14"), None, 1, true).as_deref(), Some("15"));
        assert_eq!(adjust_compact_like_count(Some("999"), None, 1, true).as_deref(), Some("1K"));
        assert_eq!(adjust_compact_like_count(Some("28K"), Some(28400), 1, true).as_deref(), Some("28K"));
        assert_eq!(adjust_compact_like_count(Some("3.6K"), Some(3602), -1, true).as_deref(), Some("3.6K"));
        assert_eq!(adjust_compact_like_count(Some("1K"), None, -1, true).as_deref(), Some("999"));
    }

    #[test]
    fn parses_chapters_with_multibyte_prefixes() {
        let desc = "\u{200b}0:00 Intro\n• [02:10] Middle\n1:23:45 — Finale\n";
        let chapters = parse_video_chapters(desc);
        assert_eq!(
            chapters,
            vec![
                (0.0, "Intro".to_string()),
                (130.0, "Middle".to_string()),
                (5025.0, "Finale".to_string()),
            ]
        );
    }

    #[test]
    fn formats_player_text_with_clickable_links_and_breaks() {
        let raw = "Check https://example.com/docs?a=1.\n#rust (see https://en.wikipedia.org/wiki/Rust_(programming_language))!\nJump to 1:23 or (1:02:45) and not https://example.com/1:23.";
        let md = format_player_text_markdown(raw);
        assert_eq!(
            md,
            "Check [https://example.com/docs?a=1](https://example.com/docs?a=1).  \n\\#rust (see [https://en.wikipedia.org/wiki/Rust_(programming_language)](https://en.wikipedia.org/wiki/Rust_(programming_language)))!  \nJump to [1:23](rustytube://seek/83) or ([1:02:45](rustytube://seek/3765)) and not [https://example.com/1:23](https://example.com/1:23)."
        );
    }
}
