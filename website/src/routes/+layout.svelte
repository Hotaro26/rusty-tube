<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import '../app.css';
	import SiteFooter from '$lib/components/SiteFooter.svelte';
	import SiteHeader from '$lib/components/SiteHeader.svelte';
	import { anchors } from '$lib/anchors';
	import { github, seedGitHub, syncGitHub } from '$lib/github.svelte';
	import { ADAPTIVE, scheme, stylesheet, tokens } from '$lib/scheme.svelte';
	import { DEFAULT_TINT, site } from '$lib/tint.svelte';

	import type { LayoutProps } from './$types';

	let { children, data }: LayoutProps = $props();

	untrack(() => seedGitHub(data));

	const schemes = `<style>${stylesheet()}</style>`;

	$effect(() => {
		const style = document.documentElement.style;
		const follow = !scheme.pinned && scheme.current === ADAPTIVE && site.tint !== DEFAULT_TINT;
		for (const [name, value] of Object.entries(tokens(ADAPTIVE, site.tint))) {
			if (follow) style.setProperty(name, value);
			else style.removeProperty(name);
		}
	});

	onMount(() => {
		scheme.sync();
		void syncGitHub();
		if (!location.hash) requestAnimationFrame(() => scrollTo(0, 0));
		return anchors();
	});
</script>

<svelte:head>
	{@html schemes}
</svelte:head>

<SiteHeader stars={github.stars ?? data.stars} />

<div class="page-column">
	{@render children()}
	<SiteFooter />
</div>
