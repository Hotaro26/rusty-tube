export type Token = {
	kind: 'key' | 'string' | 'number' | 'literal' | 'punct' | 'plain';
	text: string;
};

const JSON_TOKEN =
	/("(?:[^"\\]|\\.)*")(\s*:)?|(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)|\b(true|false|null)\b|([{}[\],:])/g;

const TOML_TOKEN =
	/(#.*)|(^[ \t]*\[[^\]\n]*\])|([\w-]+(?:\.[\w-]+)*)(?=\s*=)|("(?:[^"\\\n]|\\.)*")|(-?\d+(?:\.\d+)?)|\b(true|false)\b|([{}[\],=])/gm;

/** Splits TOML into colored tokens, as leniently as `highlightJson` does. A comment stays plain. */
export function highlightToml(source: string): Token[] {
	const tokens: Token[] = [];
	let last = 0;

	for (const match of source.matchAll(TOML_TOKEN)) {
		const [whole, comment, header, key, string, number, literal] = match;
		if (match.index > last) tokens.push({ kind: 'plain', text: source.slice(last, match.index) });

		let kind: Token['kind'] = 'punct';
		if (comment) kind = 'plain';
		else if (header || key) kind = 'key';
		else if (string) kind = 'string';
		else if (number) kind = 'number';
		else if (literal) kind = 'literal';
		tokens.push({ kind, text: whole });

		last = match.index + whole.length;
	}

	if (last < source.length) tokens.push({ kind: 'plain', text: source.slice(last) });
	return tokens;
}

/** Splits JSON into colored tokens. It is lenient, so snippets with `...` or other gaps still come out, with the unknown parts left plain. */
export function highlightJson(source: string): Token[] {
	const tokens: Token[] = [];
	let last = 0;

	for (const match of source.matchAll(JSON_TOKEN)) {
		const [whole, string, colon, number, literal] = match;
		if (match.index > last) tokens.push({ kind: 'plain', text: source.slice(last, match.index) });

		if (string && colon) {
			tokens.push({ kind: 'key', text: string });
			tokens.push({ kind: 'punct', text: colon });
		} else if (string) tokens.push({ kind: 'string', text: string });
		else if (number) tokens.push({ kind: 'number', text: number });
		else if (literal) tokens.push({ kind: 'literal', text: literal });
		else tokens.push({ kind: 'punct', text: whole });

		last = match.index + whole.length;
	}

	if (last < source.length) tokens.push({ kind: 'plain', text: source.slice(last) });
	return tokens;
}
