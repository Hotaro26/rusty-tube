export const prerender = true;

const API = 'https://api.github.com/repos/Hotaro26/rusty-tube';

export async function load({ fetch }: { fetch: typeof globalThis.fetch }) {
	const result: { stars: number | null; version: string | null } = {
		stars: null,
		version: 'v0.1.27'
	};

	try {
		const res = await fetch(API);
		if (res.ok) result.stars = (await res.json()).stargazers_count;
	} catch {}

	try {
		const res = await fetch(`${API}/releases/latest`);
		if (res.ok) result.version = (await res.json()).tag_name ?? result.version;
	} catch {}

	return result;
}
