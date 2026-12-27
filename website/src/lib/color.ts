/** A colour as red, green and blue from 0 to 255 and alpha from 0 to 1. */
export type Rgba = { r: number; g: number; b: number; a: number };

/** A colour as hue in degrees and saturation, lightness and alpha from 0 to 1. */
export type Hsla = { h: number; s: number; l: number; a: number };

/** How far each of the theme creator's sliders moves every colour, from -100 to 100, hue in degrees. */
export type Shift = { hue: number; saturation: number; lightness: number };

const HEX = /^#?([0-9a-f]{3}|[0-9a-f]{4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;

const clamp = (value: number, low = 0, high = 1) => Math.min(Math.max(value, low), high);

/**
 * Reads a hex colour of 3, 4, 6 or 8 digits, with or without `#`, or CSS `rgb(r g b / a)`.
 * Returns null for anything else.
 */
export function parse(value: string): Rgba | null {
	const text = value.trim();
	const hex = text.match(HEX)?.[1];
	if (hex) {
		const digits = hex.length <= 4 ? [...hex].map((digit) => digit + digit).join('') : hex;
		const [r, g, b, a = 255] = (digits.match(/../g) ?? []).map((pair) => parseInt(pair, 16));
		return { r, g, b, a: a / 255 };
	}
	const rgb = text.match(/^rgba?\(([^)]+)\)$/i)?.[1];
	if (!rgb) return null;
	const [r, g, b, a = 1] = rgb
		.split(/[\s,/]+/)
		.filter(Boolean)
		.map(Number);
	if ([r, g, b, a].some(Number.isNaN)) return null;
	return { r, g, b, a };
}

/** Whether `value` is a colour a theme file accepts: hex of 6 or 8 digits. */
export function valid(value: string): boolean {
	return /^#?(?:[0-9a-f]{6}|[0-9a-f]{8})$/i.test(value.trim());
}

/** A colour as lowercase `#rrggbb`, or `#rrggbbaa` when it is not opaque. */
export function hex({ r, g, b, a }: Rgba): string {
	const byte = (value: number) =>
		Math.round(clamp(value, 0, 255))
			.toString(16)
			.padStart(2, '0');
	const alpha = Math.round(clamp(a) * 255);
	return `#${byte(r)}${byte(g)}${byte(b)}${alpha < 255 ? byte(alpha) : ''}`;
}

/** Any colour `parse` reads, written the way a theme file stores it. */
export function normal(value: string): string {
	const color = parse(value);
	return color ? hex(color) : value;
}

/** Whether two colours differ by no more than one step of 8-bit rounding in any channel. */
export function near(a: string, b: string): boolean {
	const [x, y] = [parse(a), parse(b)];
	if (!x || !y) return false;
	return (
		Math.abs(x.r - y.r) <= 1 &&
		Math.abs(x.g - y.g) <= 1 &&
		Math.abs(x.b - y.b) <= 1 &&
		Math.abs(x.a - y.a) <= 1 / 255
	);
}

export function toHsl({ r, g, b, a }: Rgba): Hsla {
	const red = r / 255;
	const green = g / 255;
	const blue = b / 255;
	const top = Math.max(red, green, blue);
	const low = Math.min(red, green, blue);
	const l = (top + low) / 2;
	const span = top - low;
	if (span === 0) return { h: 0, s: 0, l, a };
	const s = span / (1 - Math.abs(2 * l - 1));
	const h =
		top === red
			? ((green - blue) / span + (green < blue ? 6 : 0)) * 60
			: top === green
				? ((blue - red) / span + 2) * 60
				: ((red - green) / span + 4) * 60;
	return { h, s, l, a };
}

export function fromHsl({ h, s, l, a }: Hsla): Rgba {
	const chroma = (1 - Math.abs(2 * l - 1)) * s;
	const turn = (((h % 360) + 360) % 360) / 60;
	const second = chroma * (1 - Math.abs((turn % 2) - 1));
	const [red, green, blue] =
		turn < 1
			? [chroma, second, 0]
			: turn < 2
				? [second, chroma, 0]
				: turn < 3
					? [0, chroma, second]
					: turn < 4
						? [0, second, chroma]
						: turn < 5
							? [second, 0, chroma]
							: [chroma, 0, second];
	const lift = l - chroma / 2;
	return { r: (red + lift) * 255, g: (green + lift) * 255, b: (blue + lift) * 255, a };
}

/**
 * Moves `value` by `shift`. Hue turns the colour wheel, saturation scales towards grey or full
 * colour, and lightness moves towards black or white, so a grey stays grey and alpha stays put.
 */
export function adjust(value: string, shift: Shift): string {
	const color = parse(value);
	if (!color || (!shift.hue && !shift.saturation && !shift.lightness)) return value;
	const { h, s, l, a } = toHsl(color);
	return hex(
		fromHsl({
			h: h + shift.hue,
			s: scale(s, shift.saturation / 100),
			l: towards(l, shift.lightness / 100),
			a
		})
	);
}

/**
 * The colour that `adjust` turns into `value` under `shift`, so an edit made while the sliders
 * are moved survives moving them again. It is exact except where a slider at its end has pinned
 * every colour to the same saturation or lightness.
 */
export function unadjust(value: string, shift: Shift): string {
	const color = parse(value);
	if (!color || (!shift.hue && !shift.saturation && !shift.lightness)) return value;
	const { h, s, l, a } = toHsl(color);
	return hex(
		fromHsl({
			h: h - shift.hue,
			s: unscale(s, shift.saturation / 100),
			l: untowards(l, shift.lightness / 100),
			a
		})
	);
}

/** Relative luminance as WCAG defines it. */
export function luminance({ r, g, b }: Rgba): number {
	const linear = (channel: number) => {
		const value = channel / 255;
		return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
	};
	return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

/** `top` painted over the opaque `bottom`. The result is opaque. */
export function over(top: Rgba, bottom: Rgba): Rgba {
	const mix = (upper: number, lower: number) => upper * top.a + lower * (1 - top.a);
	return { r: mix(top.r, bottom.r), g: mix(top.g, bottom.g), b: mix(top.b, bottom.b), a: 1 };
}

/** The WCAG contrast ratio between two opaque colours, from 1 to 21. */
export function contrast(first: Rgba, second: Rgba): number {
	const [light, dark] = [luminance(first), luminance(second)].sort((a, b) => b - a);
	return (light + 0.05) / (dark + 0.05);
}

/** Whether text on `value` should be light rather than dark. */
export function dark(value: string): boolean {
	const color = parse(value);
	return !!color && luminance(color) < 0.18;
}

function scale(value: number, amount: number): number {
	return clamp(amount >= 0 ? value + (1 - value) * amount * value : value * (1 + amount));
}

function unscale(value: number, amount: number): number {
	if (amount < 0) return amount === -1 ? value : clamp(value / (1 + amount));
	if (!amount) return value;
	// solves value = x + (1 - x) * amount * x for x in 0..1
	const root =
		(1 + amount - Math.sqrt(Math.max(0, (1 + amount) ** 2 - 4 * amount * value))) / (2 * amount);
	return clamp(root);
}

function towards(value: number, amount: number): number {
	return clamp(amount >= 0 ? value + (1 - value) * amount : value * (1 + amount));
}

function untowards(value: number, amount: number): number {
	if (amount >= 1 || amount <= -1) return value;
	return clamp(amount >= 0 ? (value - amount) / (1 - amount) : value / (1 + amount));
}
