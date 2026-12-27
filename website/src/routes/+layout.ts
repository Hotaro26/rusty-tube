import { REPO_API } from '$lib/github.svelte';

export const prerender = true;

export async function load({ fetch }: { fetch: typeof globalThis.fetch }) {
	const result: {
		stars: number | null;
		version: string | null;
		assets: Record<string, string>;
	} = {
		stars: null,
		version: null,
		assets: {}
	};

	try {
		const res = await fetch(REPO_API);
		if (res.ok) result.stars = (await res.json()).stargazers_count;
	} catch {}

	try {
		const res = await fetch(`${REPO_API}/releases/latest`);
		if (res.ok) {
			const rel = await res.json();
			result.version = rel.tag_name ?? null;
			if (Array.isArray(rel.assets)) {
				for (const a of rel.assets) {
					if (a?.name && a?.browser_download_url) {
						result.assets[a.name] = a.browser_download_url;
					}
				}
			}
		}
	} catch {}

	return result;
}
