import { REPO_API, mapRelease, type ReleaseSummary } from '$lib/github.svelte';

export const prerender = true;
export type { ReleaseSummary };

export async function load({ fetch }: { fetch: typeof globalThis.fetch }) {
	try {
		const res = await fetch(`${REPO_API}/releases?per_page=25`);
		if (!res.ok) return { releases: [] as ReleaseSummary[] };
		const raw = (await res.json()) as Array<{
			draft?: boolean;
			tag_name: string;
			name?: string;
			published_at?: string;
			html_url: string;
			body?: string;
			assets?: Array<{ name?: string; browser_download_url?: string }>;
		}>;
		return {
			releases: raw.filter((r) => !r.draft).map(mapRelease)
		};
	} catch {
		return { releases: [] as ReleaseSummary[] };
	}
}
