<script lang="ts">
	import { base } from '$app/paths';
	import { repo } from '$lib/data/links';
	import { github } from '$lib/github.svelte';
	import Logo from './Logo.svelte';
	import Mark from './Mark.svelte';

	let { version = null }: { version?: string | null } = $props();

	const activeVersion = $derived(github.version ?? version);
</script>

<section id="top" class="hero">
	<div class="inner page">
		<span class="mark" data-enter><Logo size={56} /></span>

		<h1 data-enter style="--enter: 0.05s">RustyTube</h1>

		<p class="sub" data-enter style="--enter: 0.1s">
			A native, GPU-accelerated YouTube client for Linux, macOS and Windows. Built in Rust with
			GPUI and libmpv.
		</p>

		<div class="cta" data-enter style="--enter: 0.15s">
			<a class="btn btn-primary" href="#steps">Install</a>
			<a class="btn btn-secondary" href={repo}>
				<Mark name="github" size={16} />
				Source
			</a>
		</div>

		<p class="fine" data-enter style="--enter: 0.2s">
			{#if activeVersion}
				<a class="mono" href="{base}/changelog">{activeVersion}</a>
				<span class="dot">·</span>
			{/if}
			macOS, Linux, Windows
			<span class="dot">·</span>
			Open Source
		</p>
	</div>
</section>

<style>
	.hero {
		position: relative;
		display: flex;
		align-items: center;
		min-height: 100svh;
		margin-top: calc(var(--header) * -1);
		padding-top: var(--header);
	}

	.inner {
		position: relative;
		display: flex;
		flex-direction: column;
		align-items: center;
		width: 100%;
		padding-bottom: 14vh;
		text-align: center;
	}

	.mark {
		display: flex;
		border-radius: 14px;
		overflow: hidden;
		box-shadow: 0 10px 40px rgb(0 0 0 / 0.4);
	}

	h1 {
		margin-top: 32px;
		font-size: clamp(64px, 10vw, 132px);
		font-weight: 600;
		line-height: 1;
		letter-spacing: -0.05em;
	}

	.sub {
		max-width: 520px;
		margin-top: 24px;
		font-size: 17px;
		line-height: 1.55;
		color: var(--muted-fg);
	}

	.cta {
		display: flex;
		gap: 12px;
		margin-top: 32px;
	}

	.fine {
		margin-top: 20px;
		font-size: 13px;
		color: var(--dim);
	}

	.fine a {
		color: var(--muted-fg);
		transition: color 0.15s;
	}

	.fine a:hover {
		color: var(--fg);
	}

	.dot {
		margin: 0 6px;
		color: var(--faint);
	}

	@media (max-width: 600px) {
		.hero {
			min-height: 0;
			padding-top: calc(var(--header) + 48px);
			padding-bottom: 48px;
		}

		.inner {
			padding-bottom: 0;
		}

		.sub {
			font-size: 15px;
		}
	}
</style>
