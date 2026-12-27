import type { Tint } from '$lib/mock/theme';

export const DEFAULT_TINT: Tint = {
	hue: 352,
	saturation: 0.72
};

export const site = {
	get tint() {
		return DEFAULT_TINT;
	}
};
