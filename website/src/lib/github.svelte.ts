import { browser } from '$app/environment';

export const REPO_API = 'https://api.github.com/repos/Hotaro26/rusty-tube';

export type ReleaseSummary = {
	tag: string;
	name: string;
	date: string | null;
	url: string;
	body: string;
	assets?: Record<string, string>;
};

type CachedPayload = {
	ts: number;
	stars: number | null;
	version: string | null;
	assets: Record<string, string>;
	releases: ReleaseSummary[];
};

const CACHE_KEY = 'rustytube_gh_cache_v1';
const CACHE_TTL_MS = 3 * 60 * 1000;

export const github = $state<{
	stars: number | null;
	version: string | null;
	assets: Record<string, string>;
	releases: ReleaseSummary[];
	synced: boolean;
}>({
	stars: null,
	version: null,
	assets: {},
	releases: [],
	synced: false
});

let inflight: Promise<void> | null = null;

function mapAssets(
	rawAssets?: Array<{ name?: string; browser_download_url?: string }>
): Record<string, string> {
	const out: Record<string, string> = {};
	if (!Array.isArray(rawAssets)) return out;
	for (const a of rawAssets) {
		if (a?.name && a?.browser_download_url) {
			out[a.name] = a.browser_download_url;
		}
	}
	return out;
}

export function mapRelease(r: {
	tag_name: string;
	name?: string;
	published_at?: string;
	html_url: string;
	body?: string;
	assets?: Array<{ name?: string; browser_download_url?: string }>;
}): ReleaseSummary {
	return {
		tag: r.tag_name,
		name: r.name || r.tag_name,
		date: r.published_at ? r.published_at.slice(0, 10) : null,
		url: r.html_url,
		body: r.body || '',
		assets: mapAssets(r.assets)
	};
}

export function seedGitHub(initial: {
	stars?: number | null;
	version?: string | null;
	assets?: Record<string, string>;
	releases?: ReleaseSummary[];
}) {
	if (github.stars === null && initial.stars != null) github.stars = initial.stars;
	if (!github.version && initial.version) github.version = initial.version;
	if (Object.keys(github.assets).length === 0 && initial.assets) {
		github.assets = initial.assets;
	}
	if (github.releases.length === 0 && initial.releases?.length) {
		github.releases = initial.releases;
	}
}

export async function syncGitHub(force = false): Promise<void> {
	if (!browser) return;
	if (!force && github.synced) return;
	if (inflight) return inflight;

	if (!force) {
		try {
			const raw = sessionStorage.getItem(CACHE_KEY);
			if (raw) {
				const parsed = JSON.parse(raw) as CachedPayload;
				if (Date.now() - parsed.ts < CACHE_TTL_MS && (parsed.version || parsed.releases?.length)) {
					if (parsed.stars !== null) github.stars = parsed.stars;
					if (parsed.version) github.version = parsed.version;
					if (parsed.assets) github.assets = parsed.assets;
					if (parsed.releases?.length) github.releases = parsed.releases;
					github.synced = true;
					return;
				}
			}
		} catch {}
	}

	inflight = (async () => {
		try {
			const [repoRes, latestRes, listRes] = await Promise.allSettled([
				fetch(REPO_API, { headers: { Accept: 'application/vnd.github+json' } }),
				fetch(`${REPO_API}/releases/latest`, { headers: { Accept: 'application/vnd.github+json' } }),
				fetch(`${REPO_API}/releases?per_page=25`, {
					headers: { Accept: 'application/vnd.github+json' }
				})
			]);

			if (repoRes.status === 'fulfilled' && repoRes.value.ok) {
				const repoJson = await repoRes.value.json();
				if (typeof repoJson.stargazers_count === 'number') {
					github.stars = repoJson.stargazers_count;
				}
			}

			if (listRes.status === 'fulfilled' && listRes.value.ok) {
				const rawList = await listRes.value.json();
				if (Array.isArray(rawList) && rawList.length > 0) {
					github.releases = rawList.filter((r) => !r.draft).map(mapRelease);
				}
			}

			if (latestRes.status === 'fulfilled' && latestRes.value.ok) {
				const latestJson = await latestRes.value.json();
				if (latestJson?.tag_name) github.version = latestJson.tag_name;
				const mapped = mapAssets(latestJson?.assets);
				if (Object.keys(mapped).length > 0) github.assets = mapped;
			} else if (github.releases.length > 0) {
				const top = github.releases[0];
				github.version = top.tag;
				if (top.assets && Object.keys(top.assets).length > 0) {
					github.assets = top.assets;
				}
			}

			github.synced = true;
			try {
				const payload: CachedPayload = {
					ts: Date.now(),
					stars: github.stars,
					version: github.version,
					assets: github.assets,
					releases: github.releases
				};
				sessionStorage.setItem(CACHE_KEY, JSON.stringify(payload));
			} catch {}
		} catch {} finally {
			inflight = null;
		}
	})();

	return inflight;
}
