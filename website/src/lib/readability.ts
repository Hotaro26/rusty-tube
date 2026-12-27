import { contrast, over, parse, type Rgba } from './color';
import { darkColors } from './mock/theme';
import { pairings, type Pairing } from './theme-tokens';

/**
 * How well theme colours read where Sonora draws them, shared by the theme creator, the submit
 * form and the worker that files submissions. It imports nothing through `$lib`, since the
 * worker bundles it on its own.
 */

/** A pairing as it reads with one theme's colours. */
export type Reading = Pairing & { ratio: number; level: 'good' | 'low' | 'bad' };

/** Below this text does not read. A theme with such text is refused, while shapes only warn. */
export const UNREADABLE = 3;
/** What text needs to read comfortably. */
const TEXT = 4.5;

const BLACK: Rgba = { r: 0, g: 0, b: 0, a: 1 };

/**
 * Every pairing of `colors` with its contrast, worst first. Tokens the theme leaves out come
 * from the Dark theme, as they do in Sonora, and translucent colours are laid over what they
 * cover before they are measured.
 */
export function readings(colors: Record<string, string>): Reading[] {
	const color = (token: string): Rgba => parse(colors[token] ?? darkColors[token]) ?? BLACK;
	const flat = (token: string): Rgba =>
		token === 'background' ? over(color(token), BLACK) : over(color(token), flat('background'));
	return pairings
		.map((pairing): Reading => {
			const ground = pairing.over ? over(color(pairing.on), flat(pairing.over)) : flat(pairing.on);
			const ratio = contrast(over(color(pairing.front), ground), ground);
			const need = pairing.kind === 'text' ? TEXT : UNREADABLE;
			const level =
				ratio >= need ? 'good' : ratio >= UNREADABLE || pairing.kind === 'graphic' ? 'low' : 'bad';
			return { ...pairing, ratio, level };
		})
		.toSorted((a, b) => a.ratio - b.ratio);
}

/** The text pairings of `colors` that do not read at all. */
export function unreadable(colors: Record<string, string>): Reading[] {
	return readings(colors).filter((reading) => reading.level === 'bad');
}

/** A contrast ratio as people write it, such as `2.25:1`. */
export function ratio(value: number): string {
	return `${value < 10 ? value.toFixed(2).replace(/\.?0+$/, '') : Math.round(value)}:1`;
}

/** Why a theme is refused, naming its worst pair, or null when every pair reads. */
export function refusal(name: string, colors: Record<string, string>): string | null {
	const bad = unreadable(colors);
	if (!bad.length) return null;
	const [worst] = bad;
	const surface = worst.over && worst.over !== 'background' ? ` over ${worst.over}` : '';
	const more = bad.length > 1 ? ` and ${bad.length - 1} more` : '';
	return `${name} is unreadable: ${worst.front} on ${worst.on}${surface} is ${ratio(worst.ratio)}${more}. Text needs at least ${UNREADABLE}:1`;
}
