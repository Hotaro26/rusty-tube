use crate::app::{Route, YouTubeApp};
use crate::player::format_duration;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{ActiveTheme, Icon, StyledExt as _};
use gpui_kit::{
    Context, CursorStyle, Entity, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ObjectFit, ParentElement as _, Render, ResizeEdge, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Task, Window, div, img,
    prelude::FluentBuilder as _, px, relative, rgb,
};
use std::time::Duration;

/// Floating, always-on-top OS-level Mini Player window.
pub struct TrueMiniplayerView {
    app: Entity<YouTubeApp>,
    focus_handle: FocusHandle,
    last_frame_seq: u64,
    last_pos_tenths: u64,
    last_is_playing: bool,
    last_is_buffering: bool,
    last_is_loading: bool,
    _poll_task: Task<()>,
}

impl Focusable for TrueMiniplayerView {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TrueMiniplayerView {
    pub fn new(app: Entity<YouTubeApp>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let app_for_close = app.clone();
        window.on_window_should_close(cx, move |mini_win, cx| {
            let should_reopen = app_for_close.update(cx, |app, cx| {
                let was_open = app.true_miniplayer_window.take().is_some();
                if was_open {
                    cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
                    app.record_current_playback_progress(true);
                    app.player.set_paused(true);
                    app.miniplayer_active = false;
                    if let Some(v) = &app.miniplayer_video {
                        let vid = v.video_id.clone();
                        if !matches!(app.route, Route::Watch(ref cur) if cur == &vid) {
                            app.set_route(Route::Watch(vid));
                        }
                    }
                    cx.notify();
                }
                was_open
            });
            if should_reopen {
                let mini_handle = mini_win.window_handle();
                crate::open_or_activate_main_window_then(cx, move |cx| {
                    let _ = mini_handle.update(cx, |_, w, _| {
                        w.remove_window();
                    });
                });
                return false;
            }
            true
        });

        let app_for_poll = app.clone();
        let poll_task = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let keep_going = this
                    .update_in(cx, |view, _window, cx| {
                        let snap = app_for_poll.read(cx).player.snapshot();
                        let pos_tenths = (snap.position_secs * 10.0) as u64;
                        let changed = snap.frame_seq != view.last_frame_seq
                            || pos_tenths != view.last_pos_tenths
                            || snap.is_playing != view.last_is_playing
                            || snap.is_buffering != view.last_is_buffering
                            || snap.is_loading != view.last_is_loading;
                        if changed {
                            view.last_frame_seq = snap.frame_seq;
                            view.last_pos_tenths = pos_tenths;
                            view.last_is_playing = snap.is_playing;
                            view.last_is_buffering = snap.is_buffering;
                            view.last_is_loading = snap.is_loading;
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
            }
        });

        Self {
            app,
            focus_handle,
            last_frame_seq: 0,
            last_pos_tenths: 0,
            last_is_playing: false,
            last_is_buffering: false,
            last_is_loading: false,
            _poll_task: poll_task,
        }
    }
}

impl Render for TrueMiniplayerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (snap, title, has_next) = {
            let app_ref = self.app.read(cx);
            let snap = app_ref.player.snapshot();
            let title = app_ref
                .watch_data
                .as_ref()
                .map(|w| w.detail.title.clone())
                .or_else(|| app_ref.miniplayer_video.as_ref().map(|v| v.title.clone()))
                .unwrap_or_else(|| "RustyTube Mini Player".to_string());
            let has_next = !app_ref.play_next_queue.is_empty()
                || app_ref
                    .watch_data
                    .as_ref()
                    .is_some_and(|d| !d.related_videos.is_empty());
            (snap, title, has_next)
        };

        let pos_str = format_duration(snap.position_secs);
        let dur_str = format_duration(snap.duration_secs);
        let progress = if snap.duration_secs > 0.0 {
            (snap.position_secs / snap.duration_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let duration_secs = snap.duration_secs;
        let vp_w: f32 = window.viewport_size().width.into();

        div()
            .id("true-miniplayer-root")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(14.))
            .overflow_hidden()
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                match key {
                    "space" | "k" => {
                        this.app.update(cx, |app, cx| {
                            app.player.toggle_play();
                            cx.notify();
                        });
                    }
                    "m" => {
                        this.app.update(cx, |app, cx| {
                            let m = app.player.snapshot().muted;
                            app.set_and_save_mute(!m);
                            cx.notify();
                        });
                    }
                    "left" => {
                        this.app.update(cx, |app, cx| {
                            let pos = app.player.snapshot().position_secs;
                            app.player.seek((pos - 5.0).max(0.0));
                            cx.notify();
                        });
                    }
                    "right" => {
                        this.app.update(cx, |app, cx| {
                            let snap = app.player.snapshot();
                            let target = if snap.duration_secs > 0.0 {
                                (snap.position_secs + 5.0).min(snap.duration_secs)
                            } else {
                                snap.position_secs + 5.0
                            };
                            app.player.seek(target);
                            cx.notify();
                        });
                    }
                    "escape" | "i" => {
                        this.app.update(cx, |app, cx| {
                            app.expand_true_miniplayer(window, cx);
                        });
                    }
                    _ => {}
                }
            }))
            // Video viewport
            .child(
                div()
                    .id("true-miniplayer-video")
                    .group("mini-video")
                    .relative()
                    .flex_1()
                    .w_full()
                    .min_h(px(120.))
                    .rounded_t(px(14.))
                    .overflow_hidden()
                    .bg(rgb(0x0f0f0f))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.app.update(cx, |app, cx| {
                            app.player.toggle_play();
                            cx.notify();
                        });
                    }))
                    .when_some(snap.frame.clone(), |this, frame| {
                        this.child(
                            img(frame)
                                .size_full()
                                .rounded_t(px(14.))
                                .object_fit(ObjectFit::Cover),
                        )
                    })
                    .when(snap.frame.is_none() || snap.is_buffering || snap.is_loading, |this| {
                        this.child(
                            div()
                                .absolute()
                                .inset_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .w(px(36.))
                                        .h(px(36.))
                                        .rounded_full()
                                        .bg(rgb(0x000000).opacity(0.6))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            Icon::new(if snap.is_playing {
                                                LucideIcon::Loader
                                            } else {
                                                LucideIcon::Play
                                            })
                                            .size(px(16.))
                                            .text_color(rgb(0xffffff)),
                                        ),
                                ),
                        )
                    })
                    // Top drag bar + overlay actions (visible on hover, transparent background)
                    .child(
                        div()
                            .id("true-miniplayer-top-drag")
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(40.))
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .opacity(0.0)
                            .group_hover("mini-video", |s| s.opacity(1.0))
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.start_window_move();
                            })
                            .child(
                                div()
                                    .id("true-miniplayer-expand-top")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded_full()
                                    .bg(rgb(0x000000).opacity(0.65))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(0x000000).opacity(0.9)))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.app.update(cx, |app, cx| {
                                            app.expand_true_miniplayer(window, cx);
                                        });
                                    }))
                                    .child(
                                        Icon::new(LucideIcon::Maximize2)
                                            .size(px(14.))
                                            .text_color(rgb(0xffffff)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_xs()
                                    .text_color(rgb(0xffffff).opacity(0.85))
                                    .child(
                                        Icon::new(LucideIcon::GripHorizontal)
                                            .size(px(14.))
                                            .text_color(rgb(0xffffff).opacity(0.75)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("true-miniplayer-close-top")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded_full()
                                    .bg(rgb(0x000000).opacity(0.65))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(0xff0033).opacity(0.9)))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.app.update(cx, |app, cx| {
                                            app.close_true_miniplayer(window, cx);
                                        });
                                    }))
                                    .child(
                                        Icon::new(LucideIcon::X)
                                            .size(px(14.))
                                            .text_color(rgb(0xffffff)),
                                    ),
                            ),
                    ),
            )
            // Slim clickable seek bar
            .child(
                div()
                    .id("true-miniplayer-seekbar")
                    .w_full()
                    .h(px(4.))
                    .bg(cx.theme().muted)
                    .cursor_pointer()
                    .hover(|s| s.h(px(6.)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            if duration_secs > 0.0 && vp_w > 0.0 {
                                let x: f32 = ev.position.x.into();
                                let ratio = (x / vp_w).clamp(0.0, 1.0) as f64;
                                this.app.update(cx, |app, cx| {
                                    app.player.seek(ratio * duration_secs);
                                    cx.notify();
                                });
                            }
                        }),
                    )
                    .child(
                        div()
                            .h_full()
                            .w(relative(progress))
                            .bg(rgb(0xff0033)),
                    ),
            )
            // Compact control bar (also draggable on empty space / title)
            .child(
                div()
                    .id("true-miniplayer-controls")
                    .h(px(44.))
                    .w_full()
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_1()
                    .bg(cx.theme().popover)
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.start_window_move();
                    })
                    .child(
                        div()
                            .id("true-miniplayer-play-pause")
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().accent))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, |app, cx| {
                                    app.player.toggle_play();
                                    cx.notify();
                                });
                            }))
                            .child(
                                Icon::new(if snap.is_playing {
                                    LucideIcon::Pause
                                } else {
                                    LucideIcon::Play
                                })
                                .size(px(15.))
                                .text_color(cx.theme().foreground),
                            ),
                    )
                    .when(has_next, |this| {
                        this.child(
                            div()
                                .id("true-miniplayer-next")
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(px(28.))
                                .h(px(28.))
                                .rounded_full()
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().accent))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.app.update(cx, |app, cx| {
                                        let next = if !app.play_next_queue.is_empty() {
                                            Some(app.play_next_queue.remove(0))
                                        } else {
                                            app.watch_data
                                                .as_ref()
                                                .and_then(|d| d.related_videos.first().cloned())
                                        };
                                        if let Some(v) = next {
                                            app.open_video(v, window, cx);
                                            if let Some(vid) = app
                                                .watch_data
                                                .as_ref()
                                                .map(|w| w.detail.video_id.clone())
                                            {
                                                app.set_route(Route::Watch(vid));
                                            }
                                            cx.notify();
                                        }
                                    });
                                }))
                                .child(
                                    Icon::new(LucideIcon::SkipForward)
                                        .size(px(14.))
                                        .text_color(cx.theme().foreground),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id("true-miniplayer-mute")
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().accent))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, |app, cx| {
                                    let m = app.player.snapshot().muted;
                                    app.set_and_save_mute(!m);
                                    cx.notify();
                                });
                            }))
                            .child(
                                Icon::new(if snap.muted || snap.volume <= 0.01 {
                                    LucideIcon::VolumeX
                                } else {
                                    LucideIcon::Volume2
                                })
                                .size(px(14.))
                                .text_color(cx.theme().foreground),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_1()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(cx.theme().foreground)
                                    .child(SharedString::from(title)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(SharedString::from(format!("{pos_str} / {dur_str}"))),
                            ),
                    )
                    .child(
                        div()
                            .id("true-miniplayer-expand-bar")
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().accent))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.app.update(cx, |app, cx| {
                                    app.expand_true_miniplayer(window, cx);
                                });
                            }))
                            .child(
                                Icon::new(LucideIcon::Maximize2)
                                    .size(px(14.))
                                    .text_color(cx.theme().foreground),
                            ),
                    ),
            )
            // Client-side resize handles (edges & corners)
            .child(
                div()
                    .id("mini-resize-top")
                    .absolute()
                    .top_0()
                    .left(px(8.))
                    .right(px(8.))
                    .h(px(5.))
                    .cursor(CursorStyle::ResizeUpDown)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(ResizeEdge::Top);
                    }),
            )
            .child(
                div()
                    .id("mini-resize-bottom")
                    .absolute()
                    .bottom_0()
                    .left(px(8.))
                    .right(px(8.))
                    .h(px(5.))
                    .cursor(CursorStyle::ResizeUpDown)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(ResizeEdge::Bottom);
                    }),
            )
            .child(
                div()
                    .id("mini-resize-left")
                    .absolute()
                    .top(px(8.))
                    .bottom(px(8.))
                    .left_0()
                    .w(px(5.))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(ResizeEdge::Left);
                    }),
            )
            .child(
                div()
                    .id("mini-resize-right")
                    .absolute()
                    .top(px(8.))
                    .bottom(px(8.))
                    .right_0()
                    .w(px(5.))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(ResizeEdge::Right);
                    }),
            )
            .child(
                div()
                    .id("mini-resize-tl")
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(10.))
                    .h(px(10.))
                    .cursor(CursorStyle::ResizeUpLeftDownRight)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(ResizeEdge::TopLeft);
                    }),
            )
            .child(
                div()
                    .id("mini-resize-tr")
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(px(10.))
                    .h(px(10.))
                    .cursor(CursorStyle::ResizeUpRightDownLeft)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(ResizeEdge::TopRight);
                    }),
            )
            .child(
                div()
                    .id("mini-resize-bl")
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w(px(10.))
                    .h(px(10.))
                    .cursor(CursorStyle::ResizeUpRightDownLeft)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(ResizeEdge::BottomLeft);
                    }),
            )
            .child(
                div()
                    .id("mini-resize-br")
                    .absolute()
                    .bottom_0()
                    .right_0()
                    .w(px(10.))
                    .h(px(10.))
                    .cursor(CursorStyle::ResizeUpLeftDownRight)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(ResizeEdge::BottomRight);
                    }),
            )
    }
}
