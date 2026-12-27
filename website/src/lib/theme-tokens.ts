/** A group of colour tokens that paint one part of the window. */
export type TokenGroup = { area: string; tokens: string[] };

/**
 * A pair of colours Sonora draws one on the other. `over` is the opaque colour under a
 * translucent `on`. `text` pairs need 4.5:1 to read, graphic ones 3:1 to be seen.
 */
export type Pairing = { front: string; on: string; over?: string; kind: 'text' | 'graphic' };

/**
 * Every colour token Sonora draws, grouped the way the docs and the theme creator list them.
 * `table_active_border` is left out: theme files may still set it, but Sonora no longer draws it.
 */
export const groups: TokenGroup[] = [
	{
		area: 'Page and text',
		tokens: ['background', 'foreground', 'muted_foreground', 'muted', 'border']
	},
	{
		area: 'Buttons',
		tokens: [
			'secondary',
			'secondary_hover',
			'secondary_active',
			'primary',
			'primary_foreground',
			'primary_hover',
			'danger',
			'danger_foreground',
			'danger_hover'
		]
	},
	{
		area: 'Chrome',
		tokens: ['sidebar', 'sidebar_accent', 'sidebar_border', 'title_bar_border']
	},
	{
		area: 'Menus and overlays',
		tokens: ['popover', 'popover_foreground', 'overlay', 'overlay_foreground']
	},
	{
		area: 'Lists and tables',
		tokens: [
			'table_head',
			'table_head_foreground',
			'table_row_border',
			'table_hover',
			'table_active'
		]
	},
	{
		area: 'Accents',
		tokens: [
			'progress_bar',
			'selection',
			'status_error',
			'status_success',
			'status_warning',
			'status_info'
		]
	}
];

/** The colour pairs Sonora draws one on the other, which a theme has to keep apart. */
export const pairings: Pairing[] = [
	{ front: 'foreground', on: 'background', kind: 'text' },
	{ front: 'muted_foreground', on: 'background', kind: 'text' },
	{ front: 'foreground', on: 'sidebar', kind: 'text' },
	{ front: 'muted_foreground', on: 'sidebar', kind: 'text' },
	{ front: 'foreground', on: 'sidebar_accent', over: 'sidebar', kind: 'text' },
	{ front: 'foreground', on: 'secondary', over: 'background', kind: 'text' },
	{ front: 'foreground', on: 'secondary', over: 'popover', kind: 'text' },
	{ front: 'foreground', on: 'secondary_hover', over: 'background', kind: 'text' },
	{ front: 'foreground', on: 'secondary_active', over: 'background', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary_active', over: 'background', kind: 'text' },
	{ front: 'popover_foreground', on: 'secondary_active', over: 'popover', kind: 'text' },
	{ front: 'foreground', on: 'muted', over: 'background', kind: 'text' },
	{ front: 'foreground', on: 'table_hover', over: 'background', kind: 'text' },
	{ front: 'foreground', on: 'table_active', over: 'background', kind: 'text' },
	{ front: 'table_head_foreground', on: 'table_head', over: 'background', kind: 'text' },
	{ front: 'primary_foreground', on: 'primary', over: 'background', kind: 'text' },
	{ front: 'primary_foreground', on: 'primary_hover', over: 'background', kind: 'text' },
	{ front: 'danger_foreground', on: 'danger', over: 'background', kind: 'text' },
	{ front: 'danger_foreground', on: 'danger', over: 'popover', kind: 'text' },
	{ front: 'danger_foreground', on: 'danger_hover', over: 'background', kind: 'text' },
	{ front: 'primary_foreground', on: 'primary_hover', over: 'popover', kind: 'text' },
	{ front: 'danger_foreground', on: 'danger_hover', over: 'popover', kind: 'text' },
	{ front: 'popover_foreground', on: 'popover', over: 'background', kind: 'text' },
	{ front: 'popover_foreground', on: 'secondary_hover', over: 'popover', kind: 'text' },
	{ front: 'muted_foreground', on: 'muted', over: 'background', kind: 'text' },
	{ front: 'muted_foreground', on: 'muted', over: 'sidebar', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary', over: 'background', kind: 'text' },
	{ front: 'muted_foreground', on: 'popover', over: 'background', kind: 'text' },
	{ front: 'muted_foreground', on: 'muted', over: 'popover', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary', over: 'popover', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary', over: 'sidebar', kind: 'text' },
	{ front: 'muted_foreground', on: 'table_active', over: 'background', kind: 'text' },
	{ front: 'muted_foreground', on: 'table_hover', over: 'background', kind: 'text' },
	{ front: 'muted_foreground', on: 'table_active', over: 'popover', kind: 'text' },
	{ front: 'muted_foreground', on: 'table_hover', over: 'popover', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary_active', over: 'popover', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary_hover', over: 'popover', kind: 'text' },
	{ front: 'muted_foreground', on: 'sidebar_accent', over: 'sidebar', kind: 'text' },
	{ front: 'muted_foreground', on: 'table_active', over: 'sidebar', kind: 'text' },
	{ front: 'muted_foreground', on: 'table_hover', over: 'sidebar', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary_hover', over: 'background', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary_active', over: 'sidebar', kind: 'text' },
	{ front: 'muted_foreground', on: 'secondary_hover', over: 'sidebar', kind: 'text' },
	{ front: 'primary', on: 'background', kind: 'graphic' },
	{ front: 'progress_bar', on: 'sidebar', kind: 'graphic' },
	{ front: 'status_error', on: 'popover', kind: 'graphic' },
	{ front: 'status_success', on: 'popover', kind: 'graphic' },
	{ front: 'status_warning', on: 'popover', kind: 'graphic' },
	{ front: 'status_info', on: 'popover', kind: 'graphic' }
];
