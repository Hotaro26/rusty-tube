<script lang="ts">
	import { onMount } from 'svelte';
	import Glyph from './Glyph.svelte';

	const items = [
		{ glyph: 'play', text: 'GPU Player' },
		{ glyph: 'shield-check', text: 'SponsorBlock' },
		{ glyph: 'message-square', text: 'Live Chat' },
		{ glyph: 'eye-off', text: 'Zen Mode' },
		{ glyph: 'picture-in-picture-2', text: 'Mini Player' },
		{ glyph: 'download', text: 'Downloads' },
		{ glyph: 'mic', text: 'Voice Search' },
		{ glyph: 'sparkles', text: 'Themes' }
	];

	let row = $state<HTMLElement | null>(null);
	let shown = $state(false);

	onMount(() => {
		if (!row) return;
		const watch = new IntersectionObserver(([entry]) => {
			if (!entry.isIntersecting) return;
			shown = true;
			watch.disconnect();
		});
		watch.observe(row);
		return () => watch.disconnect();
	});
</script>

<section class="providers page">
	<ul class="row" class:shown bind:this={row}>
		{#each items as item, index (item.text)}
			<li style:--at={index} title={item.text}>
				<span class="mark"><Glyph name={item.glyph} size={44} /></span>
				<span class="label">{item.text}</span>
			</li>
		{/each}
	</ul>
	<h2>Pure native speed.</h2>
</section>

<style>
	.providers {
		display: flex;
		flex-direction: column;
		align-items: center;
		padding-top: 120px;
		padding-bottom: 48px;
		text-align: center;
	}

	.row {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: clamp(20px, 4vw, 44px);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 10px;
		color: var(--fg);
	}

	:global(html.js) li {
		opacity: 0;
		transform: translateY(18px) scale(0.6);
	}

	:global(html.js) .shown li {
		animation: pop 0.7s cubic-bezier(0.34, 1.56, 0.64, 1) forwards;
		animation-delay: calc(var(--at) * 0.14s);
	}

	@keyframes pop {
		to {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}

	.mark {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		color: var(--muted-fg);
		transition: color 0.15s;
	}

	li:hover .mark {
		color: var(--fg);
	}

	.label {
		font-size: 13px;
		color: var(--muted-fg);
	}

	h2 {
		margin-top: 64px;
		font-size: clamp(32px, 5vw, 52px);
		font-weight: 600;
		letter-spacing: -0.04em;
	}

	@media (prefers-reduced-motion: reduce) {
		:global(html.js) li {
			opacity: 1;
			transform: none;
		}
		:global(html.js) .shown li {
			animation: none;
		}
	}
</style>
