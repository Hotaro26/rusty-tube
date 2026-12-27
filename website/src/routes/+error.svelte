<script lang="ts">
	import { page } from '$app/state';
	import { base } from '$app/paths';
</script>

<svelte:head>
	<title>{page.status} — RustyTube</title>
</svelte:head>

<section class="section err">
	<div class="page">
		<span class="code mono">{page.status}</span>
		<h1>{page.error?.message ?? 'Page not found'}</h1>
		<a class="btn btn-primary" href="{base}/">Back to home</a>
	</div>
</section>

<style>
	.err {
		padding: 120px 0;
		text-align: center;
	}

	.err .page {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 16px;
	}

	.code {
		font-size: 14px;
		color: var(--dim);
	}

	h1 {
		font-size: clamp(28px, 5vw, 44px);
		font-weight: 600;
		letter-spacing: -0.03em;
	}
</style>
