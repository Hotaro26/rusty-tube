export const prerender = true;

export type ReleaseSummary = {
	tag: string;
	name: string;
	date: string | null;
	url: string;
	body: string;
};

export async function load({ fetch }: { fetch: typeof globalThis.fetch }) {
	try {
		const res = await fetch(
			'https://api.github.com/repos/Hotaro26/rusty-tube/releases?per_page=20'
		);
		if (!res.ok) return { releases: [] as ReleaseSummary[] };
		const raw = (await res.json()) as Array<{
			tag_name: string;
			name?: string;
			published_at?: string;
			html_url: string;
			body?: string;
		}>;
		return {
			releases: raw.map((r) => ({
				tag: r.tag_name,
				name: r.name || r.tag_name,
				date: r.published_at ? r.published_at.slice(0, 10) : null,
				url: r.html_url,
				body: r.body || ''
			}))
		};
	} catch {
		return { releases: [] as ReleaseSummary[] };
	}
}
