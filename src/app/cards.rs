use crate::youtube::VideoSummary;
use gpui_kit::component::avatar::Avatar;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{ActiveTheme, StyledExt as _};
use gpui_kit::{
    AnyElement, Hsla, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    RenderImage, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    Window, div, img, prelude::FluentBuilder as _, px, rgb, svg,
};
use std::sync::Arc;

pub type RightClickHandler =
    Box<dyn Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static>;
pub type ChannelClickHandler =
    Box<dyn Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static>;
pub type HoverPrefetchHandler =
    Box<dyn Fn(&bool, &mut Window, &mut gpui_kit::App) + 'static>;

pub fn render_grid_video_card<F>(
    video: &VideoSummary,
    card_width: f32,
    thumbnail: Option<&Arc<RenderImage>>,
    avatar: Option<&Arc<RenderImage>>,
    hover_color: Option<Hsla>,
    on_open: F,
    on_right_click: Option<RightClickHandler>,
    on_channel_click: Option<ChannelClickHandler>,
    on_hover: Option<HoverPrefetchHandler>,
    cx: &gpui_kit::App,
) -> AnyElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    let id = SharedString::from(format!("video-card-{}", video.video_id));
    let title = video.title.clone();
    let author = video.author.clone();
    let meta = format_meta(video);
    let duration = video.duration.clone();
    let is_live = is_video_live(video);
    let thumb_h = (card_width - 8.0) * (9.0 / 16.0);
    let initial = author
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "Y".to_string());

    let hover_bg = hover_color
        .map(|c| c.opacity(0.22))
        .unwrap_or_else(|| cx.theme().secondary.opacity(0.45));

    div()
        .id(id)
        .flex()
        .flex_col()
        .gap_2()
        .w(px(card_width))
        .cursor_pointer()
        .rounded(px(12.))
        .p_1()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_open)
        .when_some(on_hover, |d, cb| {
            d.on_hover(move |hovered, w, cx| cb(hovered, w, cx))
        })
        .when_some(on_right_click, |d, cb| {
            d.on_mouse_down(gpui_kit::MouseButton::Right, move |ev, w, cx| {
                cb(ev, w, cx);
                cx.stop_propagation();
            })
        })
        .child(
            div()
                .relative()
                .w_full()
                .h(px(thumb_h))
                .rounded(px(12.))
                .overflow_hidden()
                .bg(cx.theme().muted)
                .when_some(thumbnail.cloned(), |this, frame| {
                    this.child(
                        img(frame)
                            .w_full()
                            .h_full()
                            .rounded(px(12.))
                            .object_fit(ObjectFit::Cover),
                    )
                })
                .when(thumbnail.is_none(), |this| {
                    this.child(Skeleton::new().w_full().h_full().rounded(px(12.)))
                })
                .when(is_live, |this| {
                    this.child(
                        div()
                            .absolute()
                            .bottom_2()
                            .right_2()
                            .px_1p5()
                            .py_0p5()
                            .rounded(cx.theme().radius)
                            .bg(rgb(0xff0033))
                            .text_color(rgb(0xffffff))
                            .text_xs()
                            .font_semibold()
                            .child("LIVE"),
                    )
                })
                .when(!is_live, |this| {
                    this.when_some(duration, |this, dur| {
                        this.child(
                            div()
                                .absolute()
                                .bottom_2()
                                .right_2()
                                .px_1p5()
                                .py_0p5()
                                .rounded(cx.theme().radius)
                                .bg(rgb(0x000000).opacity(0.82))
                                .text_color(rgb(0xffffff))
                                .text_xs()
                                .font_medium()
                                .child(dur),
                        )
                    })
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .items_start()
                .px_0p5()
                .child(
                    div()
                        .id(SharedString::from(format!("card-ch-{}", video.video_id)))
                        .flex_shrink_0()
                        .when(on_channel_click.is_some(), |d| d.cursor_pointer())
                        .when_some(on_channel_click, |d, handler| {
                            d.on_click(move |ev, window, cx| {
                                cx.stop_propagation();
                                handler(ev, window, cx);
                            })
                        })
                        .child(render_avatar(avatar, &initial, 36.0, cx)),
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
                                .max_h(px(44.))
                                .overflow_hidden()
                                .text_sm()
                                .line_height(px(20.))
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .line_clamp(2)
                                .child(title),
                        )
                        .child(
                            div()
                                .h(px(18.))
                                .line_height(px(18.))
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .when(!meta.is_empty(), |this| this.child(meta)),
                        ),
                ),
        )
        .into_any_element()
}

pub fn render_grid_skeleton_card(
    idx: usize,
    card_width: f32,
    cx: &gpui_kit::App,
) -> AnyElement {
    let thumb_h = (card_width - 8.0) * (9.0 / 16.0);
    div()
        .id(SharedString::from(format!("feed-skeleton-{idx}")))
        .flex()
        .flex_col()
        .gap_2p5()
        .w(px(card_width))
        .p_1()
        .child(
            Skeleton::new()
                .w_full()
                .h(px(thumb_h))
                .rounded(px(12.)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .items_start()
                .child(
                    Skeleton::new()
                        .w(px(36.))
                        .h(px(36.))
                        .rounded_full(),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap_2()
                        .child(Skeleton::new().w_full().h(px(14.)).rounded(cx.theme().radius))
                        .child(Skeleton::new().w(px(170.)).h(px(12.)).rounded(cx.theme().radius)),
                ),
        )
        .into_any_element()
}

pub fn render_compact_skeleton_row(idx: usize, large: bool, cx: &gpui_kit::App) -> AnyElement {
    let thumb_w = if large { px(320.) } else { px(168.) };
    let thumb_h = if large { px(180.) } else { px(94.) };

    div()
        .id(SharedString::from(format!("row-skeleton-{idx}")))
        .flex()
        .flex_row()
        .gap_3()
        .w_full()
        .p_1p5()
        .child(
            Skeleton::new()
                .w(thumb_w)
                .h(thumb_h)
                .rounded(px(10.)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap_2()
                .pt_1()
                .child(Skeleton::new().w_full().h(px(16.)).rounded(cx.theme().radius))
                .child(Skeleton::new().w(px(180.)).h(px(12.)).rounded(cx.theme().radius))
                .child(Skeleton::new().w(px(120.)).h(px(12.)).rounded(cx.theme().radius)),
        )
        .into_any_element()
}

pub fn render_compact_video_row<F>(
    id_prefix: &str,
    video: &VideoSummary,
    thumbnail: Option<&Arc<RenderImage>>,
    large: bool,
    hover_color: Option<Hsla>,
    on_open: F,
    on_right_click: Option<RightClickHandler>,
    cx: &gpui_kit::App,
) -> AnyElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    let id = SharedString::from(format!("{id_prefix}-{}", video.video_id));
    let thumb_w = if large { px(320.) } else { px(168.) };
    let thumb_h = if large { px(180.) } else { px(94.) };
    let meta = format_meta(video);
    let duration = video.duration.clone();
    let is_live = is_video_live(video);

    let hover_bg = hover_color
        .map(|c| c.opacity(0.22))
        .unwrap_or_else(|| cx.theme().secondary.opacity(0.45));

    div()
        .id(id)
        .flex()
        .flex_row()
        .gap_3()
        .w_full()
        .p_1p5()
        .rounded(cx.theme().radius_lg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_open)
        .when_some(on_right_click, |d, cb| {
            d.on_mouse_down(gpui_kit::MouseButton::Right, move |ev, w, cx| {
                cb(ev, w, cx);
                cx.stop_propagation();
            })
        })
        .child(
            div()
                .relative()
                .flex_shrink_0()
                .w(thumb_w)
                .h(thumb_h)
                .rounded(px(10.))
                .overflow_hidden()
                .bg(cx.theme().muted)
                .when_some(thumbnail.cloned(), |this, frame| {
                    this.child(
                        img(frame)
                            .w_full()
                            .h_full()
                            .rounded(px(10.))
                            .object_fit(ObjectFit::Cover),
                    )
                })
                .when(thumbnail.is_none(), |this| {
                    this.child(Skeleton::new().w_full().h_full().rounded(px(10.)))
                })
                .when(is_live, |this| {
                    this.child(
                        div()
                            .absolute()
                            .bottom_1p5()
                            .right_1p5()
                            .px_1()
                            .py_0p5()
                            .rounded(cx.theme().radius)
                            .bg(rgb(0xff0033))
                            .text_color(rgb(0xffffff))
                            .text_xs()
                            .font_semibold()
                            .child("LIVE"),
                    )
                })
                .when(!is_live, |this| {
                    this.when_some(duration, |this, dur| {
                        this.child(
                            div()
                                .absolute()
                                .bottom_1p5()
                                .right_1p5()
                                .px_1()
                                .py_0p5()
                                .rounded(cx.theme().radius)
                                .bg(rgb(0x000000).opacity(0.82))
                                .text_color(rgb(0xffffff))
                                .text_xs()
                                .child(dur),
                        )
                    })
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
                        .when(large, |s| s.text_base())
                        .when(!large, |s| s.text_sm())
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .line_clamp(2)
                        .child(video.title.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child(video.author.clone()),
                )
                .when(!meta.is_empty(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(meta),
                    )
                }),
        )
        .into_any_element()
}

pub fn render_avatar(
    avatar: Option<&Arc<RenderImage>>,
    initial: &str,
    size_px: f32,
    cx: &gpui_kit::App,
) -> AnyElement {
    if let Some(frame) = avatar {
        div()
            .flex_shrink_0()
            .w(px(size_px))
            .h(px(size_px))
            .rounded_full()
            .overflow_hidden()
            .bg(cx.theme().muted)
            .child(
                img(frame.clone())
                    .w_full()
                    .h_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element()
    } else {
        let initial_char = initial
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".to_string());
        if size_px < 28.0 {
            div()
                .flex_shrink_0()
                .w(px(size_px))
                .h(px(size_px))
                .rounded_full()
                .bg(cx.theme().muted)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_semibold()
                .text_color(cx.theme().muted_foreground)
                .child(initial_char)
                .into_any_element()
        } else {
            Avatar::new()
                .name(initial.to_string())
                .into_any_element()
        }
    }
}

pub fn render_youtube_logo(cx: &gpui_kit::App) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            svg()
                .path("rustytube-logo.svg")
                .w(px(38.))
                .h(px(26.))
                .text_color(cx.theme().foreground),
        )
        .child(
            div()
                .text_base()
                .font_bold()
                .text_color(cx.theme().foreground)
                .child("RustyTube"),
        )
}

fn is_video_live(video: &VideoSummary) -> bool {
    video.is_live
        || video
            .duration
            .as_deref()
            .is_some_and(|d| d.trim().eq_ignore_ascii_case("LIVE"))
        || video
            .view_count
            .as_deref()
            .is_some_and(|v| v.to_ascii_lowercase().contains("watching"))
}

fn format_meta(video: &VideoSummary) -> String {
    match (&video.view_count, &video.published_time) {
        (Some(views), Some(time)) => format!("{views} · {time}"),
        (Some(views), None) => views.clone(),
        (None, Some(time)) => time.clone(),
        (None, None) => String::new(),
    }
}
