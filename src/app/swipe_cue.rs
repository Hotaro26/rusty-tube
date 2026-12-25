use std::time::{Duration, Instant};

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, ElementId, EventEmitter, Hsla, IntoElement, NavigationDirection, ParentElement, Pixels,
    Point, Render, Rgba, ScrollDelta, ScrollEvent, Styled, TouchPhase, Window, div, point, px,
};

#[derive(Clone, Copy, Debug)]
pub struct SwipeTurned(pub NavigationDirection);

const REACH: Pixels = px(110.);
const DRIFT: Pixels = px(48.);
const PAUSE: Duration = Duration::from_millis(160);

const STRETCH: f32 = 0.3;
const PEEK: f32 = 0.6;
const ARMED: f32 = 0.12;
const LAUNCH_GROWTH: f32 = 0.35;
const LAUNCH: Duration = Duration::from_millis(260);
const STALL: Duration = Duration::from_millis(50);
const REST: f32 = 0.002;

#[derive(Clone, Copy, Default)]
struct SpringState {
    position: f32,
    velocity: f32,
}

#[derive(Clone, Copy)]
struct SpringConfig {
    stiffness: f32,
    damping: f32,
}

impl SpringConfig {
    const RESPONSIVE: Self = Self {
        stiffness: 360.0,
        damping: 38.0,
    };
    const SETTLE: Self = Self {
        stiffness: 160.0,
        damping: 17.0,
    };
    const RELEASE: Self = Self::from_duration_bounce(0.25, 0.28);

    const fn from_duration_bounce(duration: f32, bounce: f32) -> Self {
        let omega = std::f32::consts::TAU / duration;
        Self {
            stiffness: omega * omega,
            damping: 2.0 * (1.0 - bounce) * omega,
        }
    }

    fn step(self, state: SpringState, target: f32, dt: f32) -> SpringState {
        let dt = dt.min(0.05);
        if dt <= 0.0 {
            return state;
        }
        // Semi-implicit Euler sub-stepping for stability
        let substeps = 4;
        let h = dt / substeps as f32;
        let mut pos = state.position;
        let mut vel = state.velocity;
        for _ in 0..substeps {
            let accel = -self.stiffness * (pos - target) - self.damping * vel;
            vel += accel * h;
            pos += vel * h;
        }
        SpringState {
            position: pos,
            velocity: vel,
        }
    }

    fn is_settled(self, state: SpringState, target: f32, tol: f32) -> bool {
        (state.position - target).abs() <= tol && state.velocity.abs() <= tol * 4.0
    }
}

/// Tracks a two-finger horizontal touchpad swipe across the page.
#[derive(Default)]
pub struct SwipeTracker {
    travel: Point<Pixels>,
    last: Option<Instant>,
    phased: bool,
    spent: bool,
}

impl SwipeTracker {
    pub fn turned(&mut self, event: &ScrollEvent) -> Option<NavigationDirection> {
        let delta = match event.delta {
            ScrollDelta::Pixels(p) => p,
            ScrollDelta::Lines(l) if l.y.abs() < 0.1 && l.x != 0.0 => {
                point(px(l.x * 36.0), Pixels::ZERO)
            }
            _ => return None,
        };

        let now = Instant::now();
        let started = event.touch_phase == TouchPhase::Started;
        if started || (!self.phased && self.last.is_none_or(|last| now - last > PAUSE)) {
            self.travel = Point::default();
            self.phased = started;
            self.spent = false;
        }
        self.last = Some(now);
        if self.spent {
            return None;
        }

        let lifted = match event.touch_phase {
            TouchPhase::Started | TouchPhase::Moved => false,
            TouchPhase::Ended => {
                self.phased = false;
                true
            }
            TouchPhase::Cancelled => {
                self.phased = false;
                self.spent = true;
                self.travel = Point::default();
                return None;
            }
        };

        self.travel += delta;
        let Point { x, y } = self.travel;
        if y.abs() > DRIFT && y.abs() > x.abs() {
            self.spent = true;
            return None;
        }
        if lifted {
            self.spent = true;
            if x.abs() >= REACH {
                self.travel = Point::default();
                return Some(direction(x));
            }
        }
        None
    }

    pub fn pull(&self) -> Option<(NavigationDirection, f32)> {
        if !self.phased {
            if let Some(last) = self.last {
                if last.elapsed() > PAUSE {
                    return None;
                }
            }
        }
        let x = self.travel.x;
        if self.spent || x == Pixels::ZERO {
            return None;
        }
        Some((direction(x), x.abs() / REACH))
    }
}

fn direction(x: Pixels) -> NavigationDirection {
    if x > Pixels::ZERO {
        NavigationDirection::Back
    } else {
        NavigationDirection::Forward
    }
}

/// Sonora's circular edge arrow that peeks in during a two-finger swipe to go back or forward.
pub struct SwipeCue {
    tracker: SwipeTracker,
    direction: NavigationDirection,
    pull: Option<f32>,
    shown: SpringState,
    armed: SpringState,
    launched: Option<Instant>,
    beat: Option<Instant>,
}

impl EventEmitter<SwipeTurned> for SwipeCue {}

impl SwipeCue {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            tracker: SwipeTracker::default(),
            direction: NavigationDirection::Back,
            pull: None,
            shown: SpringState::default(),
            armed: SpringState::default(),
            launched: None,
            beat: None,
        }
    }

    pub fn trigger_launch(&mut self, direction: NavigationDirection, cx: &mut Context<Self>) {
        self.direction = direction;
        self.pull = None;
        self.shown = SpringState {
            position: 1.0,
            velocity: 0.0,
        };
        self.armed = SpringState {
            position: 1.0,
            velocity: 0.0,
        };
        self.launched = Some(Instant::now());
        cx.notify();
    }

    pub fn follow(
        &mut self,
        event: &ScrollEvent,
        can_back: bool,
        can_forward: bool,
        cx: &mut Context<Self>,
    ) -> Option<NavigationDirection> {
        if let Some(direction) = self.tracker.turned(event) {
            let allowed = match direction {
                NavigationDirection::Back => can_back,
                NavigationDirection::Forward => can_forward,
            };
            if allowed {
                self.direction = direction;
                self.pull = None;
                self.launched = Some(Instant::now());
                cx.notify();
                return Some(direction);
            }
        }

        let pull = self.tracker.pull().filter(|(direction, _)| match direction {
            NavigationDirection::Back => can_back,
            NavigationDirection::Forward => can_forward,
        });
        let Some((direction, pull)) = pull else {
            if self.pull.take().is_some() {
                cx.notify();
            }
            return None;
        };
        if direction != self.direction {
            self.shown = SpringState::default();
            self.armed = SpringState::default();
        }
        self.direction = direction;
        self.pull = Some(pull);
        self.launched = None;
        cx.notify();
        None
    }

    fn step(&mut self, cx: &mut Context<Self>) -> bool {
        if self.pull.is_some() && self.tracker.pull().is_none() {
            if let Some(prev_pull) = self.pull.take() {
                if prev_pull >= 1.0 {
                    self.launched = Some(Instant::now());
                    cx.emit(SwipeTurned(self.direction));
                }
            }
        }

        let now = Instant::now();
        let elapsed = self
            .beat
            .replace(now)
            .map_or(Duration::ZERO, |beat| now.duration_since(beat).min(STALL))
            .as_secs_f32();
        let armed = match (self.pull, self.launched) {
            (_, Some(_)) => 1.0,
            (Some(pull), None) if pull >= 1.0 => 1.0,
            _ => 0.0,
        };

        let shown = match self.pull {
            Some(pull) => {
                self.shown = SpringState {
                    position: stretched(pull),
                    velocity: 0.0,
                };
                None
            }
            None if self.launched.is_none() => Some(0.0),
            None => None,
        };

        let mut moving = false;
        if let Some(shown) = shown {
            self.shown = SpringConfig::RESPONSIVE.step(self.shown, shown, elapsed);
            moving |= !SpringConfig::RESPONSIVE.is_settled(self.shown, shown, REST);
        }
        self.armed = SpringConfig::SETTLE.step(self.armed, armed, elapsed);
        moving |= !SpringConfig::SETTLE.is_settled(self.armed, armed, REST);

        if let Some(launched) = self.launched {
            if launched.elapsed() >= LAUNCH {
                self.launched = None;
                self.shown = SpringState::default();
                self.armed = SpringState::default();
            }
        }
        moving || self.launched.is_some() || self.pull.is_some()
    }
}

impl Render for SwipeCue {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let moving = self.step(cx);
        if moving {
            window.request_animation_frame();
        } else {
            self.beat = None;
        }

        let reach = self.shown.position.max(0.0);
        let launch = self.launched.map(|launched| {
            ease_out_cubic((launched.elapsed().as_secs_f32() / LAUNCH.as_secs_f32()).min(1.0))
        });
        let visible = reach > REST || launch.is_some();
        if !visible {
            return div();
        }

        let theme = cx.theme();
        let base_size = 38.0_f32;
        let pad = 16.0_f32;
        let direction = self.direction;
        let armed = self.armed.position;
        let launch = launch.unwrap_or(0.0);

        let edge = px(-base_size + (base_size + pad) * reach + base_size * launch);
        let scale = (PEEK + (1.0 - PEEK) * reach.min(1.0))
            * (1.0 + ARMED * armed)
            * (1.0 + LAUNCH_GROWTH * launch);
        let size = px((base_size * scale.max(REST)).max(18.0));
        let icon_size = px((16.0 * scale.max(REST)).max(10.0));
        let lean = 2.0 * armed.clamp(0.0, 1.0) + 4.0 * launch;

        let arrow = div()
            .flex()
            .items_center()
            .justify_center()
            .size(size)
            .rounded_full()
            .border_1()
            .border_color(mix(theme.border, theme.primary, armed))
            .bg(mix(theme.secondary, theme.primary, armed))
            .shadow_lg()
            .opacity((reach.min(1.0) * (1.0 - launch)).clamp(0.0, 1.0))
            .child(
                div()
                    .when(direction == NavigationDirection::Back, |d| d.pr(px(lean)))
                    .when(direction == NavigationDirection::Forward, |d| {
                        d.pl(px(lean))
                    })
                    .child(
                        Icon::new(match direction {
                            NavigationDirection::Back => LucideIcon::ChevronLeft,
                            NavigationDirection::Forward => LucideIcon::ChevronRight,
                        })
                        .size(icon_size)
                        .text_color(mix(theme.foreground, theme.primary_foreground, armed)),
                    ),
            );

        div()
            .absolute()
            .top_0()
            .bottom_0()
            .when(direction == NavigationDirection::Back, |d| d.left(edge))
            .when(direction == NavigationDirection::Forward, |d| d.right(edge))
            .flex()
            .items_center()
            .child(arrow)
    }
}

fn stretched(pull: f32) -> f32 {
    if pull <= 1.0 {
        pull
    } else {
        let over = pull - 1.0;
        1.0 + STRETCH * over / (1.0 + over)
    }
}

fn ease_out_cubic(p: f32) -> f32 {
    let inv = 1.0 - p.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn mix(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let (from, to) = (Rgba::from(from), Rgba::from(to));
    let step = t.clamp(0.0, 1.0);
    let blend = |a: f32, b: f32| a + (b - a) * step;

    Rgba {
        r: blend(from.r, to.r),
        g: blend(from.g, to.g),
        b: blend(from.b, to.b),
        a: blend(from.a, to.a),
    }
    .into()
}

struct IconPopState {
    last_active: bool,
    spring: SpringState,
    beat: Option<Instant>,
}

/// Sonora-style spring pop animation on icon/vector state changes.
/// When `active` changes, pops from 0.72 -> overshoots past 1.0 -> settles cleanly at 1.0.
pub fn pop_icon_scale(
    id: impl Into<ElementId>,
    active: bool,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> f32 {
    if !crate::app::animated_icons_enabled() {
        return 1.0;
    }
    let key = ElementId::NamedChild(std::sync::Arc::new(id.into()), "icon-pop".into());
    let state = window.use_keyed_state(key, cx, |_, _| IconPopState {
        last_active: active,
        spring: SpringState {
            position: 1.0,
            velocity: 0.0,
        },
        beat: None,
    });

    state.update(cx, |st, _| {
        if st.last_active != active {
            st.last_active = active;
            st.spring = SpringState {
                position: 0.72,
                velocity: 4.5,
            };
            st.beat = Some(Instant::now());
        }

        if let Some(beat) = st.beat {
            let now = Instant::now();
            let dt = now.duration_since(beat).min(STALL).as_secs_f32();
            st.beat = Some(now);
            st.spring = SpringConfig::RELEASE.step(st.spring, 1.0, dt);
            if SpringConfig::RELEASE.is_settled(st.spring, 1.0, 0.003) {
                st.spring = SpringState {
                    position: 1.0,
                    velocity: 0.0,
                };
                st.beat = None;
            } else {
                window.request_animation_frame();
            }
        }
        st.spring.position.clamp(0.65, 1.32)
    })
}

/// Smoothly animates a bar's thickness (e.g. iOS Music volume/seek bar) between `rest_h` and `hover_h`.
pub fn hover_bar_height(
    id: impl Into<ElementId>,
    rest_h: f32,
    hover_h: f32,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> (f32, gpui_kit::Entity<bool>) {
    let id: ElementId = id.into();
    let hovered_key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "bar-hovered".into());
    let hovered = window.use_keyed_state(hovered_key, cx, |_, _| false);
    let target = if *hovered.read(cx) { hover_h } else { rest_h };
    let anim_h = gpui_kit::base::spring(
        id,
        target,
        gpui_kit::component::ActiveTheme::theme(cx)
            .motion_tokens()
            .spring_control,
        window,
        cx,
    );
    (anim_h.clamp(rest_h * 0.85, hover_h * 1.15), hovered)
}
