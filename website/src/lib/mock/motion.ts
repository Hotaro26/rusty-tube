/**
 * The desktop's motion, ported from `crates/ui/src/motion.rs`, so the mock window moves the way
 * Sonora does. Durations follow the listener's pace setting and every helper stands still under
 * reduced motion.
 */
import type { Action } from 'svelte/action';
import type { TransitionConfig } from 'svelte/transition';
const settings = { pace: 'normal' as string, motion: 'System' as string };

/** A toggle or a checkbox flipping, in milliseconds. It ignores the pace. */
export const CONTROL = 110;
export const QUICK = 120;
export const BASE = 200;
export const SLOW = 320;
/** How much longer than `BASE` a page, panel or menu takes to come in. */
const ENTRANCE_EXTRA = 50;
/** How blurred and how far zoomed back an entering surface starts. */
export const ENTRANCE_BLUR = 1.5;
export const ENTRANCE_ZOOM = 0.01;
/** How long a hover highlight takes to fade out once the pointer leaves. */
export const DIM = 100;
export const PRESS_SCALE = 0.96;
export const PRESS_SCALE_CARD = 0.975;
/** A control longer than this shrinks by as many pixels as one this long would. */
const PRESS_REACH = 120;
/** How much of the way down a press goes before it may spring back. */
const PRESS_LANDED = 0.85;

/** The desktop's easing curves, as CSS timing functions. */
export const ease = {
	/** gpui's `ease_in_out`, a quadratic in and out, for `Control` and `Base` motion. */
	inOut: 'cubic-bezier(0.45, 0, 0.55, 1)',
	/** gpui's `ease_out_quint`, for `Quick` and `Slow` motion. */
	outQuint: 'cubic-bezier(0.22, 1, 0.36, 1)',
	outExpo: 'cubic-bezier(0.16, 1, 0.3, 1)',
	outQuad: 'cubic-bezier(0.5, 1, 0.89, 1)',
	outCubic: 'cubic-bezier(0.33, 1, 0.68, 1)',
	inOutCubic: 'cubic-bezier(0.65, 0, 0.35, 1)',
	inOutExpo: 'cubic-bezier(0.87, 0, 0.13, 1)',
	css: 'cubic-bezier(0.25, 0.1, 0.25, 1)'
} as const;

const paces: Record<string, number> = { Slow: 1.6, Standard: 1, Quick: 0.6 };

/** How much the listener's pace stretches motion that follows it. */
export const pace = (): number => paces[settings.pace] ?? 1;

/** `span` milliseconds at the listener's pace. */
export const paced = (span: number): number => span * pace();

export const entranceSpan = (): number => paced(BASE) + ENTRANCE_EXTRA;

/**
 * Whether the window stands still: always under "Reduce motion: Always", never under "Never",
 * and as the system asks otherwise.
 */
export function still(): boolean {
	if (settings.motion === 'Always') return true;
	if (settings.motion === 'Never') return false;
	return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** A spring tuned the way the desktop tunes one, by how long it takes and how far it overshoots. */
export type Spring = { duration: number; bounce: number };

export const springs = {
	/** A press going down, barely a spring so the shrink follows the hand. */
	press: { duration: 0.1, bounce: 0 },
	/** A pressed control springing back, and a swapped icon popping in. */
	release: { duration: 0.25, bounce: 0.15 },
	/** A control growing or shrinking to fit what it now says. */
	resize: { duration: 0.18, bounce: 0 },
	swapIn: { duration: 0.3, bounce: 0 },
	swapOut: { duration: 0.24, bounce: 0 },
	/** Items in a row stepping aside for one dragged among them. */
	reorder: { duration: 0.26, bounce: 0 },
	/** Something large travelling, such as the cover flying into the fullscreen player. */
	flight: { duration: 0.42, bounce: 0 },
	artworkFlight: { duration: 0.32, bounce: 0 },
	/** A field opening out of the button beside it, springing a little past its place. */
	unfold: { duration: 0.33, bounce: 0.2 },
	/** An icon settling after it spun. */
	settle: { duration: 0.6, bounce: 0.35 },
	/** The fullscreen player zooming in. */
	shell: { duration: 0.3, bounce: 0 }
} satisfies Record<string, Spring>;

type Curve = { easing: string; duration: number; landed: number };
const curves = new Map<string, Curve>();

/**
 * A spring as a CSS `linear()` easing and the time it takes to come to rest, in milliseconds.
 * `landed` is when it first covers `PRESS_LANDED` of the way.
 */
export function curve(spring: Spring): Curve {
	const key = `${spring.duration}:${spring.bounce}`;
	const known = curves.get(key);
	if (known) return known;
	const omega = (2 * Math.PI) / spring.duration;
	const stiffness = omega * omega;
	const damping = 2 * (1 - spring.bounce) * omega;
	const step = 1 / 600;
	let x = 0;
	let v = 0;
	let t = 0;
	let landed = 0;
	const samples: [number, number][] = [[0, 0]];
	while (t < 4) {
		const a = -stiffness * (x - 1) - damping * v;
		v += a * step;
		x += v * step;
		t += step;
		if (!landed && x >= PRESS_LANDED) landed = t;
		if (Math.round(t * 600) % 10 === 0) samples.push([t, x]);
		if (Math.abs(1 - x) < 1e-3 && Math.abs(v) < 1e-2) break;
	}
	const points = samples
		.map(([at, value]) => `${(value === 0 ? 0 : value).toFixed(4)} ${((at / t) * 100).toFixed(2)}%`)
		.slice(0, -1);
	points.push('1 100%');
	const made = {
		easing: `linear(${points.join(', ')})`,
		duration: t * 1000,
		landed: landed * 1000
	};
	curves.set(key, made);
	return made;
}

/**
 * The entrance a page, panel, menu or dialog makes: it fades in from a little zoomed back and
 * blurred, on an ease-out-expo curve. Played backwards it is how a menu or dialog recedes.
 */
export function rise(_node: Element, { fade = true }: { fade?: boolean } = {}): TransitionConfig {
	if (still()) return { duration: 0 };
	return {
		duration: entranceSpan(),
		easing: expoOut,
		css: (t) => {
			const hidden = 1 - t;
			const veil = `scale: ${1 - ENTRANCE_ZOOM * hidden}; filter: ${hidden > 0.001 ? `blur(${ENTRANCE_BLUR * hidden}px)` : 'none'};`;
			return fade ? `${veil} opacity: ${t};` : veil;
		}
	};
}

/** The entrance's fade alone, for a scrim or a frosted surface that cannot take a filter. */
export function fading(_node: Element): TransitionConfig {
	if (still()) return { duration: 0 };
	return { duration: entranceSpan(), easing: expoOut, css: (t) => `opacity: ${t}` };
}

/** A plain fade at one of the desktop's spans. */
export function fade(
	_node: Element,
	{ span = BASE, easing = 'inOut' }: { span?: number; easing?: 'inOut' | 'outQuint' } = {}
): TransitionConfig {
	if (still()) return { duration: 0 };
	return {
		duration: span === CONTROL ? CONTROL : paced(span),
		easing: easing === 'inOut' ? quadInOut : quintOut,
		css: (t) => `opacity: ${t}`
	};
}

/** Height opening out on the `unfold` spring, for a row or a section that unfolds. */
export function unfold(
	node: Element,
	{ spring = springs.unfold }: { spring?: Spring } = {}
): TransitionConfig {
	if (still()) return { duration: 0 };
	const height = (node as HTMLElement).offsetHeight;
	const sampled = sampler(spring);
	return {
		duration: sampled.duration,
		easing: sampled.at,
		css: (t) =>
			`height: ${Math.max(0, t * height)}px; overflow: clip; opacity: ${Math.min(1, t * 1.6)}`
	};
}

/** Pressing shrinks the element a little and lets it spring back, as the desktop's buttons and cards do. */
export const press: Action<HTMLElement, { depth?: number } | undefined> = (node, options) => {
	let depth = options?.depth ?? PRESS_SCALE;
	let down = 0;
	let held = false;
	let animation: Animation | null = null;
	let release = 0;

	const current = () => {
		const value = parseFloat(getComputedStyle(node).scale);
		return Number.isFinite(value) ? value : 1;
	};

	const to = (target: number, spring: Spring) => {
		const from = current();
		animation?.cancel();
		const made = curve(spring);
		animation = node.animate([{ scale: `${from}` }, { scale: `${target}` }], {
			duration: made.duration,
			easing: made.easing,
			fill: 'forwards'
		});
		if (target === 1) {
			const done = animation;
			done.onfinish = () => {
				if (animation === done) {
					done.cancel();
					animation = null;
				}
			};
		}
	};

	const onDown = (event: PointerEvent) => {
		if (event.button !== 0 || still()) return;
		clearTimeout(release);
		const length = Math.max(node.offsetWidth, node.offsetHeight);
		const shrink = length > PRESS_REACH ? (PRESS_REACH * (1 - depth)) / length : 1 - depth;
		held = true;
		down = performance.now();
		to(1 - shrink, springs.press);
	};

	const onUp = () => {
		if (!held) return;
		held = false;
		const wait = Math.max(0, curve(springs.press).landed - (performance.now() - down));
		clearTimeout(release);
		release = window.setTimeout(() => to(1, springs.release), wait);
	};

	node.addEventListener('pointerdown', onDown);
	node.addEventListener('pointerup', onUp);
	node.addEventListener('pointerleave', onUp);
	node.addEventListener('pointercancel', onUp);
	node.addEventListener('dragstart', onUp);

	return {
		update(next) {
			depth = next?.depth ?? PRESS_SCALE;
		},
		destroy() {
			clearTimeout(release);
			animation?.cancel();
			node.removeEventListener('pointerdown', onDown);
			node.removeEventListener('pointerup', onUp);
			node.removeEventListener('pointerleave', onUp);
			node.removeEventListener('pointercancel', onUp);
			node.removeEventListener('dragstart', onUp);
		}
	};
};

/** A spring as a JavaScript easing for Svelte transitions, read off the sampled curve. */
export function sampler(spring: Spring): { duration: number; at: (t: number) => number } {
	const omega = (2 * Math.PI) / spring.duration;
	const stiffness = omega * omega;
	const damping = 2 * (1 - spring.bounce) * omega;
	const { duration } = curve(spring);
	const total = duration / 1000;
	const step = 1 / 600;
	const values: number[] = [0];
	let x = 0;
	let v = 0;
	for (let t = 0; t < total; t += step) {
		const a = -stiffness * (x - 1) - damping * v;
		v += a * step;
		x += v * step;
		values.push(x);
	}
	values[values.length - 1] = 1;
	return {
		duration,
		at: (t) => {
			const i = t * (values.length - 1);
			const low = Math.floor(i);
			const high = Math.min(values.length - 1, low + 1);
			return values[low] + (values[high] - values[low]) * (i - low);
		}
	};
}

/**
 * The CSS custom properties the window carries, so a stylesheet can time its transitions the way
 * the desktop does: `--m-quick`, `--m-base`, `--m-slow`, `--m-dim` and `--m-entrance` at the
 * listener's pace, `--m-control`, the easings as `--m-ease-*`, and the springs as
 * `--m-spring-*` with their lengths in `--m-spring-*-span`.
 */
export function motionVars(): string {
	const scale = pace();
	const vars: Record<string, string> = {
		'--m-control': `${CONTROL}ms`,
		'--m-quick': `${QUICK * scale}ms`,
		'--m-base': `${BASE * scale}ms`,
		'--m-slow': `${SLOW * scale}ms`,
		'--m-dim': `${DIM * scale}ms`,
		'--m-entrance': `${BASE * scale + ENTRANCE_EXTRA}ms`
	};
	for (const [name, value] of Object.entries(ease)) vars[`--m-ease-${kebab(name)}`] = value;
	for (const [name, spring] of Object.entries(springs)) {
		const made = curve(spring);
		vars[`--m-spring-${kebab(name)}`] = made.easing;
		vars[`--m-spring-${kebab(name)}-span`] = `${Math.round(made.duration)}ms`;
	}
	return Object.entries(vars)
		.map(([name, value]) => `${name}:${value}`)
		.join(';');
}

const kebab = (name: string) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

function bezier(x1: number, y1: number, x2: number, y2: number) {
	const axis = (t: number, a: number, b: number) => {
		const r = 1 - t;
		return 3 * r * r * t * a + 3 * r * t * t * b + t * t * t;
	};
	const slope = (t: number) => {
		const r = 1 - t;
		return 3 * r * r * x1 + 6 * r * t * (x2 - x1) + 3 * t * t * (1 - x2);
	};
	return (progress: number) => {
		if (progress <= 0 || progress >= 1) return progress;
		let t = progress;
		for (let i = 0; i < 6; i++) {
			const gradient = slope(t);
			if (Math.abs(gradient) < 1e-6) break;
			t = Math.min(1, Math.max(0, t - (axis(t, x1, x2) - progress) / gradient));
		}
		return axis(t, y1, y2);
	};
}

export const expoOut = bezier(0.16, 1, 0.3, 1);
export const quintOut = bezier(0.22, 1, 0.36, 1);
export const quadInOut = bezier(0.45, 0, 0.55, 1);
export const quadOut = bezier(0.5, 1, 0.89, 1);
