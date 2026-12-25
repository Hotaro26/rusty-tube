use crate::app::{PlayerSettingsTab, YouTubeApp};
use crate::app::cards::{render_avatar, render_compact_skeleton_row, render_compact_video_row};
use crate::player::format_duration;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Icon, Sizable as _, StyledExt as _};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, MouseButton, ObjectFit,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img, prelude::FluentBuilder as _, px, rgb,
};

impl YouTubeApp {
    pub fn render_watch_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.watch_loading && self.watch_data.is_none() {
            let viewport_w: f32 = window.viewport_size().width.into();
            let sidebar_w: f32 = if self.sidebar_collapsed { 56.0 } else { 220.0 };
            let player_w = (viewport_w - sidebar_w - 408.0 - 40.0).max(480.0);
            let player_h = px((player_w * (9.0 / 16.0)).clamp(270.0, 680.0));

            return div()
                .flex()
                .flex_row()
                .items_start()
                .size_full()
                .p_5()
                .gap_6()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap_4()
                        .child(Skeleton::new().w_full().h(player_h).rounded(px(12.)))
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
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(380.))
                        .flex_shrink_0()
                        .gap_2()
                        .children((0..6).map(|i| render_compact_skeleton_row(i, false, cx))),
                )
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
        let is_fullscreen = window.is_fullscreen();

        if is_fullscreen {
            return div()
                .size_full()
                .bg(rgb(0x000000))
                .child(self.render_player_viewport(
                    &snapshot,
                    &watch,
                    None,
                    true,
                    cx,
                ))
                .into_any_element();
        }

        let theater = self.theater_mode;

        // Compute natural 16:9 video height from available viewport width.
        let viewport_w: f32 = window.viewport_size().width.into();
        let sidebar_w: f32 = if self.sidebar_collapsed { 56.0 } else { 220.0 };
        let up_next_w: f32 = if theater { 0.0 } else { 384.0 + 24.0 };
        let padding_w: f32 = 40.0;
        let player_w = (viewport_w - sidebar_w - up_next_w - padding_w).max(480.0);
        let player_height = px((player_w * (9.0 / 16.0)).clamp(270.0, 680.0));

        let player_viewport =
            self.render_player_viewport(&snapshot, &watch, Some(player_height), false, cx);
        let metadata_and_comments = self.render_watch_metadata(&watch, cx);
        let related_column = self.render_up_next(&watch, cx);

        div()
            .id("watch-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_5()
            .child(
                div()
                    .flex()
                    .when(theater, |s| s.flex_col())
                    .when(!theater, |s| s.flex_row().items_start())
                    .gap_6()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_4()
                            .child(player_viewport)
                            .child(metadata_and_comments),
                    )
                    .child(
                        div()
                            .when(theater, |s| s.w_full())
                            .when(!theater, |s| s.w(px(380.)).flex_shrink_0())
                            .child(related_column),
                    ),
            )
            // Unified Player Settings Gear Popup (Audio, Subtitles, Speed, Quality)
            .when(self.show_player_settings, |this| {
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
                        .bottom(px(60.))
                        .right_4()
                        .flex()
                        .flex_col()
                        .w(px(250.))
                        .max_h(px(320.))
                        .overflow_y_scroll()
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(12.))
                        .bg(rgb(0x141414).opacity(0.88))
                        .shadow_xl()
                        .border_1()
                        .border_color(rgb(0xffffff).opacity(0.15))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .when(tab == PlayerSettingsTab::Root, |menu| {
                            menu.child(
                                settings_row("ps-quality", "Quality", &qual_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Quality;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-speed", "Playback speed", &speed_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Speed;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-audio", "Audio track", &audio_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Audio;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-subs", "Subtitles / CC", &caption_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Subtitles;
                                    cx.notify();
                                })),
                            )
                        })
                        .when(tab == PlayerSettingsTab::Quality, |menu| {
                            menu.child(settings_back("Quality", cx.listener(|this, _, _, cx| {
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
                            menu.child(settings_back("Playback speed", cx.listener(|this, _, _, cx| {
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
                            menu.child(settings_back("Audio track", cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .when(watch.audio_tracks.is_empty(), |m| {
                                m.child(
                                    div()
                                        .px_2p5()
                                        .py_2()
                                        .text_xs()
                                        .text_color(rgb(0xaaaaaa))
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
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_audio_track(&trk_c, cx);
                                    }),
                                )
                            }))
                        })
                        .when(tab == PlayerSettingsTab::Subtitles, |menu| {
                            menu.child(settings_back("Subtitles / CC", cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .child(settings_opt(
                                "ps-sub-off",
                                "Off".to_string(),
                                !self.captions_enabled,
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
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_caption_track(Some(&trk_c), cx);
                                    }),
                                )
                            }))
                        }),
                )
            })
            .into_any_element()
    }

    fn render_player_viewport(
        &self,
        snapshot: &crate::player::PlayerSnapshot,
        watch: &crate::youtube::WatchData,
        height: Option<gpui_kit::Pixels>,
        is_fullscreen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pos_str = format_duration(snapshot.position_secs);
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
        let next_video = watch.related_videos.first().cloned();
        let pos_ms = (snapshot.position_secs * 1000.0) as u64;
        let active_caption = if self.captions_enabled {
            watch
                .captions
                .iter()
                .find(|c| pos_ms >= c.start_ms && pos_ms <= c.end_ms)
                .map(|c| c.text.clone())
        } else {
            None
        };
        let has_captions = !watch.captions.is_empty();

        div()
            .id("youtube-player-box")
            .relative()
            .w_full()
            .when_some(height, |s, h| s.h(h))
            .when(height.is_none(), |s| s.h_full())
            .when(!is_fullscreen, |s| s.rounded(px(12.)))
            .overflow_hidden()
            .bg(rgb(0x0f0f0f))
            .child(
                div()
                    .id("video-surface-click")
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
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
                                .when(is_fullscreen, |i| i.object_fit(ObjectFit::Contain))
                                .when(!is_fullscreen, |i| i.object_fit(ObjectFit::Cover)),
                        )
                    })
                    .when(snapshot.frame.is_none(), |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_2()
                                .text_color(rgb(0xffffff))
                                .child(Spinner::new())
                                .child(
                                    div()
                                        .text_sm()
                                        .child(if snapshot.is_loading {
                                            "Buffering stream…".to_string()
                                        } else if let Some(err) = &snapshot.error {
                                            err.clone()
                                        } else {
                                            "Starting player…".to_string()
                                        }),
                                ),
                        )
                    }),
            )
            // Center play badge when paused
            .when(!is_playing && !snapshot.is_loading && snapshot.frame.is_some(), |this| {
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
                                .bg(rgb(0x000000).opacity(0.42))
                                .shadow_lg()
                                .border_1()
                                .border_color(rgb(0xffffff).opacity(0.14))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0xff0033).opacity(0.9)))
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
            // Live captions overlay
            .when_some(active_caption, |this, text| {
                this.child(
                    div()
                        .absolute()
                        .bottom(px(82.))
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
                                .bg(rgb(0x000000).opacity(0.78))
                                .text_color(rgb(0xffffff))
                                .text_sm()
                                .font_medium()
                                .child(text),
                        ),
                )
            })
            // Bottom YouTube-style floating pill controls (no solid black box)
            .child(
                div()
                    .id("player-controls-bar")
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3p5()
                    .pb_3()
                    .pt_4()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Seek bar
                    .child(Slider::new(&self.seek_slider).w_full())
                    // Left & Right frosted pill clusters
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
                                    .bg(rgb(0x000000).opacity(0.42))
                                    .shadow_md()
                                    .border_1()
                                    .border_color(rgb(0xffffff).opacity(0.12))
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
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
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
                                                .size(px(17.))
                                                .text_color(rgb(0xffffff)),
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
                                                .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.open_video(next.clone(), window, cx);
                                                }))
                                                .child(
                                                    Icon::new(LucideIcon::SkipForward)
                                                        .size(px(17.))
                                                        .text_color(rgb(0xffffff)),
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
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let muted = this.player.snapshot().muted;
                                                this.player.set_mute(!muted);
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(if is_muted {
                                                    LucideIcon::VolumeX
                                                } else {
                                                    LucideIcon::Volume2
                                                })
                                                .size(px(17.))
                                                .text_color(rgb(0xffffff)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(px(76.))
                                            .px_1()
                                            .child(Slider::new(&self.volume_slider).w_full()),
                                    )
                                    .child(
                                        div()
                                            .pl_1()
                                            .pr_2()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(rgb(0xffffff))
                                            .child(format!("{pos_str} / {dur_str}")),
                                    ),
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
                                    .bg(rgb(0x000000).opacity(0.42))
                                    .shadow_md()
                                    .border_1()
                                    .border_color(rgb(0xffffff).opacity(0.12))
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
                                                s.bg(rgb(0xffffff).opacity(0.22))
                                            })
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.captions_enabled = !this.captions_enabled;
                                                if this.captions_enabled && !has_captions {
                                                    gpui_kit::component::WindowExt::push_notification(
                                                        window,
                                                        "No captions available for this video",
                                                        cx,
                                                    );
                                                }
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(LucideIcon::Captions)
                                                    .size(px(17.))
                                                    .text_color(if self.captions_enabled {
                                                        rgb(0xff4e45)
                                                    } else {
                                                        rgb(0xffffff)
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
                                            .text_color(rgb(0xffffff))
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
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
                                            .text_color(rgb(0xffffff))
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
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
                                                s.bg(rgb(0xffffff).opacity(0.22))
                                            })
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_player_settings = !this.show_player_settings;
                                                this.player_settings_tab = PlayerSettingsTab::Root;
                                                this.show_quality_menu = false;
                                                this.show_speed_menu = false;
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(LucideIcon::Settings)
                                                    .size(px(16.))
                                                    .text_color(rgb(0xffffff)),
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
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.activate_miniplayer(cx);
                                            }))
                                            .child(
                                                Icon::new(LucideIcon::PictureInPicture2)
                                                    .size(px(15.))
                                                    .text_color(rgb(0xffffff)),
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
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.theater_mode = !this.theater_mode;
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(LucideIcon::Tv)
                                                    .size(px(15.))
                                                    .text_color(rgb(0xffffff)),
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
                                            .hover(|s| s.bg(rgb(0xffffff).opacity(0.16)))
                                            .on_click(cx.listener(|_, _, window, cx| {
                                                window.toggle_fullscreen();
                                                cx.notify();
                                            }))
                                            .child(
                                                Icon::new(if is_fullscreen {
                                                    LucideIcon::Minimize
                                                } else {
                                                    LucideIcon::Maximize
                                                })
                                                .size(px(16.))
                                                .text_color(rgb(0xffffff)),
                                            ),
                                    ),
                            ),
                    ),
            )
            // Speed selector popover menu (painted above controls)
            .when(self.show_speed_menu, |this| {
                let speeds = [0.25_f64, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
                let cur_speed = self.player.snapshot().speed;
                this.child(
                    div()
                        .id("speed-menu-popup")
                        .absolute()
                        .bottom(px(60.))
                        .right(px(120.))
                        .flex()
                        .flex_col()
                        .min_w(px(110.))
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(10.))
                        .bg(rgb(0x141414).opacity(0.76))
                        .shadow_xl()
                        .border_1()
                        .border_color(rgb(0xffffff).opacity(0.15))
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
                                .when(is_active, |s| s.bg(rgb(0xffffff).opacity(0.18)))
                                .hover(|s| s.bg(rgb(0xffffff).opacity(0.12)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.player.set_speed(spd);
                                    this.show_speed_menu = false;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(rgb(0xffffff))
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
            .when(self.show_quality_menu && !watch.stream_options.is_empty(), |this| {
                this.child(
                    div()
                        .id("quality-menu-popup")
                        .absolute()
                        .bottom(px(60.))
                        .right_4()
                        .flex()
                        .flex_col()
                        .min_w(px(120.))
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(10.))
                        .bg(rgb(0x141414).opacity(0.76))
                        .shadow_xl()
                        .border_1()
                        .border_color(rgb(0xffffff).opacity(0.15))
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
                                .when(is_active, |s| s.bg(rgb(0xffffff).opacity(0.18)))
                                .hover(|s| s.bg(rgb(0xffffff).opacity(0.12)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_quality(&opt_clone, cx);
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(rgb(0xffffff))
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
            .when(self.show_player_settings, |this| {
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
                        .bottom(px(60.))
                        .right_4()
                        .flex()
                        .flex_col()
                        .w(px(250.))
                        .max_h(px(320.))
                        .overflow_y_scroll()
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(12.))
                        .bg(rgb(0x141414).opacity(0.88))
                        .shadow_xl()
                        .border_1()
                        .border_color(rgb(0xffffff).opacity(0.15))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .when(tab == PlayerSettingsTab::Root, |menu| {
                            menu.child(
                                settings_row("ps-quality", "Quality", &qual_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Quality;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-speed", "Playback speed", &speed_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Speed;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-audio", "Audio track", &audio_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Audio;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-subs", "Subtitles / CC", &caption_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Subtitles;
                                    cx.notify();
                                })),
                            )
                        })
                        .when(tab == PlayerSettingsTab::Quality, |menu| {
                            menu.child(settings_back("Quality", cx.listener(|this, _, _, cx| {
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
                            menu.child(settings_back("Playback speed", cx.listener(|this, _, _, cx| {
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
                            menu.child(settings_back("Audio track", cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .when(watch.audio_tracks.is_empty(), |m| {
                                m.child(
                                    div()
                                        .px_2p5()
                                        .py_2()
                                        .text_xs()
                                        .text_color(rgb(0xaaaaaa))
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
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_audio_track(&trk_c, cx);
                                    }),
                                )
                            }))
                        })
                        .when(tab == PlayerSettingsTab::Subtitles, |menu| {
                            menu.child(settings_back("Subtitles / CC", cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .child(settings_opt(
                                "ps-sub-off",
                                "Off".to_string(),
                                !self.captions_enabled,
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
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_caption_track(Some(&trk_c), cx);
                                    }),
                                )
                            }))
                        }),
                )
            })
            .into_any_element()
    }

    fn render_watch_metadata(
        &self,
        watch: &crate::youtube::WatchData,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let detail = &watch.detail;
        let avatar = detail
            .author_avatar
            .as_ref()
            .and_then(|u| self.thumbnails.get(u));
        let initial = detail
            .author
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "C".to_string());
        let is_subscribed = self.subscribed_channels.contains(&detail.channel_id);
        let is_liked = self.liked_videos.contains(&detail.video_id);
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
                                    .when_some(detail.view_count.clone(), |this, views| {
                                        this.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!("{views} views")),
                                        )
                                    }),
                            )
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
                                        if this.subscribed_channels.contains(&channel_id) {
                                            this.subscribed_channels.remove(&channel_id);
                                        } else {
                                            this.subscribed_channels.insert(channel_id.clone());
                                        }
                                        cx.notify();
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
                                    .id("watch-like")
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
                                    .when(is_liked, |s| {
                                        s.bg(cx.theme().foreground)
                                            .text_color(cx.theme().background)
                                    })
                                    .when(!is_liked, |s| {
                                        s.bg(cx.theme().secondary)
                                            .text_color(cx.theme().foreground)
                                            .hover(|h| h.bg(cx.theme().secondary.opacity(0.75)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.liked_videos.contains(&video_id) {
                                            this.liked_videos.remove(&video_id);
                                        } else {
                                            this.liked_videos.insert(video_id.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        Icon::new(LucideIcon::ThumbsUp)
                                            .size(px(16.))
                                            .text_color(if is_liked {
                                                cx.theme().background
                                            } else {
                                                cx.theme().foreground
                                            }),
                                    )
                                    .child(if is_liked { "Liked" } else { "Like" }),
                            )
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
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(w) = &this.watch_data {
                                            let url = format!(
                                                "https://www.youtube.com/watch?v={}",
                                                w.detail.video_id
                                            );
                                            cx.write_to_clipboard(
                                                gpui_kit::ClipboardItem::new_string(url),
                                            );
                                            gpui_kit::component::WindowExt::push_notification(
                                                window,
                                                "Video link copied to clipboard",
                                                cx,
                                            );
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
            .child(
                div()
                    .id("description-card")
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded(px(12.))
                    .bg(cx.theme().secondary.opacity(0.55))
                    .when(!self.description_expanded, |this| {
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
                                            .when_some(detail.view_count.clone(), |s, views| {
                                                s.child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(format!("{views} views")),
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
                    .when(self.description_expanded, |this| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().foreground)
                                .child(if detail.description.is_empty() {
                                    "No description available.".to_string()
                                } else {
                                    detail.description.clone()
                                }),
                        )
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
                        )
                    }),
            )
            // Comments section
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .pt_2()
                    .child(
                        div()
                            .text_base()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child(
                                watch
                                    .total_comments_text
                                    .clone()
                                    .unwrap_or_else(|| format!("{} Comments", watch.comments.len())),
                            ),
                    )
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
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().foreground)
                                            .child(comment.text.clone()),
                                    )
                                    .when_some(comment.like_count.clone(), |this, likes| {
                                        this.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(
                                                    Icon::new(LucideIcon::ThumbsUp)
                                                        .size(px(12.)),
                                                )
                                                .child(likes),
                                        )
                                    }),
                            )
                    })),
            )
            // Unified Player Settings Gear Popup (Audio, Subtitles, Speed, Quality)
            .when(self.show_player_settings, |this| {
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
                        .bottom(px(60.))
                        .right_4()
                        .flex()
                        .flex_col()
                        .w(px(250.))
                        .max_h(px(320.))
                        .overflow_y_scroll()
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(12.))
                        .bg(rgb(0x141414).opacity(0.88))
                        .shadow_xl()
                        .border_1()
                        .border_color(rgb(0xffffff).opacity(0.15))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .when(tab == PlayerSettingsTab::Root, |menu| {
                            menu.child(
                                settings_row("ps-quality", "Quality", &qual_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Quality;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-speed", "Playback speed", &speed_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Speed;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-audio", "Audio track", &audio_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Audio;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-subs", "Subtitles / CC", &caption_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Subtitles;
                                    cx.notify();
                                })),
                            )
                        })
                        .when(tab == PlayerSettingsTab::Quality, |menu| {
                            menu.child(settings_back("Quality", cx.listener(|this, _, _, cx| {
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
                            menu.child(settings_back("Playback speed", cx.listener(|this, _, _, cx| {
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
                            menu.child(settings_back("Audio track", cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .when(watch.audio_tracks.is_empty(), |m| {
                                m.child(
                                    div()
                                        .px_2p5()
                                        .py_2()
                                        .text_xs()
                                        .text_color(rgb(0xaaaaaa))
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
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_audio_track(&trk_c, cx);
                                    }),
                                )
                            }))
                        })
                        .when(tab == PlayerSettingsTab::Subtitles, |menu| {
                            menu.child(settings_back("Subtitles / CC", cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .child(settings_opt(
                                "ps-sub-off",
                                "Off".to_string(),
                                !self.captions_enabled,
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
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_caption_track(Some(&trk_c), cx);
                                    }),
                                )
                            }))
                        }),
                )
            })
            .into_any_element()
    }

    fn render_up_next(
        &self,
        watch: &crate::youtube::WatchData,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .px_1p5()
                    .child("Up next"),
            )
            .children(watch.related_videos.iter().map(|video| {
                let thumb = video
                    .thumbnail_url
                    .as_ref()
                    .and_then(|u| self.thumbnails.get(u));
                let v = video.clone();
                render_compact_video_row(
                    "up-next",
                    video,
                    thumb,
                    false,
                    cx.listener(move |this, _, window, cx| {
                        this.open_video(v.clone(), window, cx);
                    }),
                    cx,
                )
            }))
            // Unified Player Settings Gear Popup (Audio, Subtitles, Speed, Quality)
            .when(self.show_player_settings, |this| {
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
                        .bottom(px(60.))
                        .right_4()
                        .flex()
                        .flex_col()
                        .w(px(250.))
                        .max_h(px(320.))
                        .overflow_y_scroll()
                        .p_1p5()
                        .gap_0p5()
                        .rounded(px(12.))
                        .bg(rgb(0x141414).opacity(0.88))
                        .shadow_xl()
                        .border_1()
                        .border_color(rgb(0xffffff).opacity(0.15))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .when(tab == PlayerSettingsTab::Root, |menu| {
                            menu.child(
                                settings_row("ps-quality", "Quality", &qual_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Quality;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-speed", "Playback speed", &speed_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Speed;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-audio", "Audio track", &audio_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Audio;
                                    cx.notify();
                                })),
                            )
                            .child(
                                settings_row("ps-subs", "Subtitles / CC", &caption_text, cx.listener(|this, _, _, cx| {
                                    this.player_settings_tab = PlayerSettingsTab::Subtitles;
                                    cx.notify();
                                })),
                            )
                        })
                        .when(tab == PlayerSettingsTab::Quality, |menu| {
                            menu.child(settings_back("Quality", cx.listener(|this, _, _, cx| {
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
                            menu.child(settings_back("Playback speed", cx.listener(|this, _, _, cx| {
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
                            menu.child(settings_back("Audio track", cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .when(watch.audio_tracks.is_empty(), |m| {
                                m.child(
                                    div()
                                        .px_2p5()
                                        .py_2()
                                        .text_xs()
                                        .text_color(rgb(0xaaaaaa))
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
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_audio_track(&trk_c, cx);
                                    }),
                                )
                            }))
                        })
                        .when(tab == PlayerSettingsTab::Subtitles, |menu| {
                            menu.child(settings_back("Subtitles / CC", cx.listener(|this, _, _, cx| {
                                this.player_settings_tab = PlayerSettingsTab::Root;
                                cx.notify();
                            })))
                            .child(settings_opt(
                                "ps-sub-off",
                                "Off".to_string(),
                                !self.captions_enabled,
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
                                    cx.listener(move |this, _, _, cx| {
                                        this.select_caption_track(Some(&trk_c), cx);
                                    }),
                                )
                            }))
                        }),
                )
            })
            .into_any_element()
    }
}

fn settings_row<F>(
    id: &'static str,
    label: &'static str,
    value: &str,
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
        .hover(|s| s.bg(rgb(0xffffff).opacity(0.12)))
        .on_click(on_click)
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(rgb(0xffffff))
                .child(label),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(rgb(0xcccccc))
                .child(value.to_string())
                .child(
                    Icon::new(LucideIcon::ChevronRight)
                        .size(px(14.))
                        .text_color(rgb(0xcccccc)),
                ),
        )
        .into_any_element()
}

fn settings_back<F>(title: &'static str, on_click: F) -> AnyElement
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
        .border_color(rgb(0xffffff).opacity(0.12))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0xffffff).opacity(0.1)))
        .on_click(on_click)
        .child(
            Icon::new(LucideIcon::ChevronLeft)
                .size(px(15.))
                .text_color(rgb(0xffffff)),
        )
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(rgb(0xffffff))
                .child(title),
        )
        .into_any_element()
}

fn settings_opt<F>(
    id: impl Into<SharedString>,
    label: String,
    active: bool,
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
        .when(active, |s| s.bg(rgb(0xffffff).opacity(0.18)))
        .hover(|s| s.bg(rgb(0xffffff).opacity(0.12)))
        .on_click(on_click)
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(rgb(0xffffff))
                .child(label),
        )
        .when(active, |s| {
            s.child(div().text_xs().text_color(rgb(0xff0033)).child("●"))
        })
        .into_any_element()
}
