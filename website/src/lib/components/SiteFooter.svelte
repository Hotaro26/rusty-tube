<script lang="ts">
	import { page } from '$app/state';
	import { base } from '$app/paths';
	import { donate, releases, repo } from '$lib/data/links';
	import Logo from './Logo.svelte';

	const home = $derived(page.url.pathname === `${base}/` || page.url.pathname === (base || '/') ? '' : `${base}/`);
</script>

<footer class="section">
	<div class="page">
		<div class="cols">
			<div class="about">
				<a href="{home}#top" class="brand">
					<Logo size={18} />
					<span>RustyTube</span>
				</a>
				<p>A native, GPU-accelerated desktop YouTube client built in Rust.</p>
			</div>

			<div class="links">
				<div>
					<h3>Site</h3>
					<a href="{home}#steps">Install</a>
					<a href="{home}#about">Features</a>
					<a href="{home}#community">Community</a>
					<a href="{base}/faq">FAQ</a>
				</div>
				<div>
					<h3>Project</h3>
					<a href={repo}>GitHub</a>
					<a href={releases}>Releases</a>
					<a href="{base}/changelog">Changelog</a>
					<a href="{repo}/issues">Issues</a>
				</div>
				<div>
					<h3>Support</h3>
					<a href={donate}>Buy Me a Coffee</a>
					<a href="{repo}/blob/main/README.md">README</a>
				</div>
			</div>
		</div>

		<div class="legal">
			<p>
				RustyTube is an open-source YouTube desktop client built with GPUI, gpui-kit, libmpv, and
				innertube-rs. Not affiliated with or endorsed by Google LLC or YouTube.
			</p>
		</div>
	</div>
</footer>

<style>
	.page {
		padding-top: 48px;
		padding-bottom: 40px;
	}

	.cols {
		display: flex;
		justify-content: space-between;
		gap: 48px;
		flex-wrap: wrap;
	}

	.about {
		max-width: 280px;
	}

	.brand {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		font-weight: 600;
		font-size: 14px;
		color: var(--fg);
	}

	.about p {
		margin-top: 12px;
		font-size: 13px;
		line-height: 1.55;
		color: var(--dim);
	}

	.links {
		display: flex;
		gap: 48px;
		flex-wrap: wrap;
	}

	.links > div {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}

	.links h3 {
		font-size: 12px;
		font-weight: 500;
		color: var(--dim);
		margin-bottom: 2px;
	}

	.links a {
		font-size: 13px;
		color: var(--muted-fg);
		transition: color 0.15s;
	}

	.links a:hover {
		color: var(--fg);
	}

	.legal {
		margin-top: 40px;
		padding-top: 24px;
		border-top: 1px solid var(--line);
	}

	.legal p {
		font-size: 12px;
		line-height: 1.6;
		color: var(--dim);
	}
</style>
