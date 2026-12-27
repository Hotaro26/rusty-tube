<script lang="ts">
	import { base } from '$app/paths';
	import { reveal } from '$lib/reveal';
	import { donate, releases, repo } from '$lib/data/links';
	import Mark from './Mark.svelte';
</script>

<section id="community" class="section">
	<div class="page">
		<div class="section-head" use:reveal>
			<h2>Community</h2>
		</div>

		<div class="wire cols" use:reveal>
			<div class="block">
				<span class="kicker">Open Source</span>
				<p class="desc">
					RustyTube is built in the open in Rust. Star the repo, report bugs, or request features on
					GitHub.
				</p>
				<div class="links">
					<a class="btn btn-primary" href={repo}>
						<Mark name="github" size={16} />
						GitHub
					</a>
					<a class="btn btn-secondary" href="{repo}/issues">Report an Issue</a>
				</div>
			</div>

			<div class="block">
				<span class="kicker">Explore & Support</span>
				<div class="plain">
					<a href={releases}>All Releases</a>
					<a href="{base}/changelog">Changelog</a>
					<a href="{base}/faq">FAQ</a>
					<a href={donate}>Buy Me a Coffee</a>
				</div>
			</div>
		</div>
	</div>
</section>

<style>
	.page {
		padding-bottom: 72px;
	}

	.cols {
		grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
	}

	.block {
		display: flex;
		flex-direction: column;
		gap: 16px;
		padding: 28px;
		background: var(--bg);
	}

	.kicker {
		font-size: 13px;
		font-weight: 500;
		color: var(--dim);
	}

	.desc {
		max-width: 440px;
		font-size: 15px;
		line-height: 1.6;
		color: var(--muted-fg);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: 10px;
		margin-top: 4px;
	}

	.plain {
		display: flex;
		flex-direction: column;
		gap: 12px;
		font-size: 15px;
	}

	.plain a {
		color: var(--fg);
		text-decoration: underline;
		text-decoration-color: var(--faint);
		text-underline-offset: 3px;
		transition: color 0.15s, text-decoration-color 0.15s;
	}

	.plain a:hover {
		text-decoration-color: var(--fg);
	}

	@media (max-width: 720px) {
		.cols {
			grid-template-columns: 1fr;
		}
	}
</style>
