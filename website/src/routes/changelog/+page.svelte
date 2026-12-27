<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { github, seedGitHub, syncGitHub } from '$lib/github.svelte';
	import { reveal } from '$lib/reveal';
	import { releases as releasesUrl } from '$lib/data/links';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	untrack(() => seedGitHub({ releases: data.releases }));

	const items = $derived(github.releases.length > 0 ? github.releases : data.releases);

	onMount(() => {
		void syncGitHub();
	});
</script>

<svelte:head>
	<title>Changelog — RustyTube</title>
	<meta name="description" content="Release history and updates for RustyTube." />
</svelte:head>

<section class="section changelog-page">
	<div class="page">
		<div class="head" data-enter>
			<h1>Changelog</h1>
			<p class="sub">
				Recent releases from <a href={releasesUrl}>GitHub Releases</a>.
			</p>
		</div>

		{#if items.length === 0}
			<p class="empty">
				Could not load release notes right now. View all releases on
				<a href={releasesUrl}>GitHub</a>.
			</p>
		{:else}
			<div class="releases" use:reveal={{ stagger: true }}>
				{#each items as rel (rel.tag)}
					<article class="release" id={rel.tag}>
						<div class="meta">
							<a class="tag mono" href={rel.url}>{rel.tag}</a>
							{#if rel.date}
								<time datetime={rel.date}>{rel.date}</time>
							{/if}
						</div>
						<div class="notes">
							<h2>{rel.name}</h2>
							{#if rel.body}
								<pre>{rel.body}</pre>
							{/if}
						</div>
					</article>
				{/each}
			</div>
		{/if}
	</div>
</section>

<style>
	.changelog-page {
		padding-top: 56px;
		padding-bottom: 88px;
	}

	.head {
		margin-bottom: 48px;
	}

	h1 {
		font-size: clamp(36px, 6vw, 56px);
		font-weight: 600;
		letter-spacing: -0.04em;
	}

	.sub,
	.empty {
		margin-top: 14px;
		font-size: 16px;
		color: var(--muted-fg);
	}

	.sub a,
	.empty a {
		color: var(--fg);
		text-decoration: underline;
		text-underline-offset: 3px;
	}

	.releases {
		display: flex;
		flex-direction: column;
		gap: 36px;
	}

	.release {
		display: grid;
		grid-template-columns: 180px 1fr;
		gap: 24px;
		padding-top: 28px;
		border-top: 1px solid var(--line);
	}

	.meta {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.tag {
		font-size: 14px;
		font-weight: 600;
		color: var(--fg);
	}

	time {
		font-size: 12px;
		color: var(--dim);
	}

	.notes h2 {
		font-size: 18px;
		font-weight: 600;
		letter-spacing: -0.02em;
	}

	.notes pre {
		margin-top: 12px;
		white-space: pre-wrap;
		font-family: inherit;
		font-size: 14px;
		line-height: 1.65;
		color: var(--muted-fg);
	}

	@media (max-width: 720px) {
		.release {
			grid-template-columns: 1fr;
			gap: 12px;
		}
	}
</style>
