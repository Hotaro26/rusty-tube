use crate::youtube::VideoSummary;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::avatar::Avatar;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{ActiveTheme, Icon, StyledExt as _};
use gpui_kit::{
    AnyElement, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    RenderImage, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    Window, div, img, prelude::FluentBuilder as _, px, rgb,
};
use std::sync::Arc;

pub fn render_grid_video_card<F>(
    video: &VideoSummary,
    thumbnail: Option<&Arc<RenderImage>>,
    avatar: Option<&Arc<RenderImage>>,
    on_open: F,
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
    let is_live = video.is_live;
    let initial = author
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "Y".to_string());

    div()
        .id(id)
        .flex()
        .flex_col()
        .gap_2()
        .w(px(310.))
        .cursor_pointer()
        .rounded(cx.theme().radius_lg)
        .p_1p5()
        .hover(|s| s.bg(cx.theme().secondary.opacity(0.45)))
        .on_click(on_open)
        .child(
            div()
                .relative()
                .w_full()
                .h(px(174.))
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
                .child(render_avatar(avatar, &initial, 36.0, cx))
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
                                .line_clamp(2)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(author),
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
                ),
        )
        .into_any_element()
}

pub fn render_compact_video_row<F>(
    id_prefix: &str,
    video: &VideoSummary,
    thumbnail: Option<&Arc<RenderImage>>,
    large: bool,
    on_open: F,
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

    div()
        .id(id)
        .flex()
        .flex_row()
        .gap_3()
        .w_full()
        .p_1p5()
        .rounded(cx.theme().radius_lg)
        .cursor_pointer()
        .hover(|s| s.bg(cx.theme().secondary.opacity(0.45)))
        .on_click(on_open)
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
                .when_some(duration, |this, dur| {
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
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element()
    } else {
        Avatar::new()
            .name(initial.to_string())
            .into_any_element()
    }
}

pub fn render_youtube_logo(cx: &gpui_kit::App) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(30.))
                .h(px(22.))
                .rounded(cx.theme().radius)
                .bg(rgb(0xff0033))
                .child(
                    Icon::new(LucideIcon::Play)
                        .size(px(12.))
                        .text_color(rgb(0xffffff)),
                ),
        )
        .child(
            div()
                .text_base()
                .font_bold()
                .text_color(cx.theme().foreground)
                .child("YouTube"),
        )
}

fn format_meta(video: &VideoSummary) -> String {
    match (&video.view_count, &video.published_time) {
        (Some(views), Some(time)) => format!("{views} · {time}"),
        (Some(views), None) => views.clone(),
        (None, Some(time)) => time.clone(),
        (None, None) => String::new(),
    }
}
