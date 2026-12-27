<script lang="ts">
	import { reveal } from '$lib/reveal';
	import { repo } from '$lib/data/links';

	const items = [
		{
			q: 'What is RustyTube?',
			a: 'RustyTube is a native, GPU-accelerated YouTube desktop client written in Rust using GPUI, gpui-kit, libmpv, and innertube-rs. It avoids Electron and Chromium overhead while giving you fast video playback, SponsorBlock, Live Chat, Zen Mode, True Mini Player, and offline downloads.'
		},
		{
			q: 'Which platforms are supported?',
			a: 'Linux (x86_64 .deb and portable .tar.gz), macOS (both Apple Silicon arm64 and Intel x86_64 via .dmg, .zip, or the one-line installer), and 64-bit Windows 10/11 (GUI setup.exe, portable .zip, or PowerShell installer).'
		},
		{
			q: 'Why does macOS ask about "unidentified developer" on manual .dmg / .zip downloads?',
			a: 'RustyTube is ad-hoc signed rather than notarized with a paid Apple Developer ID. Running our one-line installer (rustytube.sh) or ./install.sh clears the browser quarantine flag automatically. If you drag RustyTube.app manually from a .dmg, open System Settings → Privacy & Security → Open Anyway once.'
		},
		{
			q: 'How does sign-in and multi-account work?',
			a: 'You can sign in securely using the in-app WebView or import cookies locally. Sessions are stored on your own machine, and you can switch between multiple saved accounts from Settings.'
		},
		{
			q: 'Does RustyTube require yt-dlp?',
			a: 'No — RustyTube resolves streams directly via InnerTube. yt-dlp is optional and acts as a fallback engine for downloads or streams when needed, and can be installed in one click from Settings → Diagnostics.'
		},
		{
			q: 'How does Zen Mode work?',
			a: 'Zen Mode lets you hide distracting feeds, Up Next recommendations, comments, view counts, and sidebar items. When a section is hidden in Zen Mode, RustyTube also skips fetching it to save bandwidth and CPU.'
		}
	];
</script>

<svelte:head>
	<title>FAQ — RustyTube</title>
	<meta name="description" content="Frequently asked questions about RustyTube." />
</svelte:head>

<section class="section faq-page">
	<div class="page">
		<div class="head" data-enter>
			<h1>FAQ</h1>
			<p class="sub">
				Common questions about installing, signing in, and using RustyTube. More help on <a
					href="{repo}/issues">GitHub Issues</a
				>.
			</p>
		</div>

		<div class="list" use:reveal={{ stagger: true }}>
			{#each items as item (item.q)}
				<article class="qa">
					<h2>{item.q}</h2>
					<p>{item.a}</p>
				</article>
			{/each}
		</div>
	</div>
</section>

<style>
	.faq-page {
		padding-top: 56px;
		padding-bottom: 88px;
	}

	.head {
		max-width: 640px;
		margin-bottom: 48px;
	}

	h1 {
		font-size: clamp(36px, 6vw, 56px);
		font-weight: 600;
		letter-spacing: -0.04em;
	}

	.sub {
		margin-top: 14px;
		font-size: 16px;
		line-height: 1.6;
		color: var(--muted-fg);
	}

	.sub a {
		color: var(--fg);
		text-decoration: underline;
		text-underline-offset: 3px;
	}

	.list {
		display: grid;
		grid-template-columns: repeat(2, 1fr);
		gap: 32px 40px;
	}

	.qa {
		padding-top: 20px;
		border-top: 1px solid var(--line);
	}

	.qa h2 {
		font-size: 16px;
		font-weight: 600;
		line-height: 1.4;
		letter-spacing: -0.015em;
	}

	.qa p {
		margin-top: 10px;
		font-size: 14px;
		line-height: 1.65;
		color: var(--muted-fg);
	}

	@media (max-width: 720px) {
		.list {
			grid-template-columns: 1fr;
			gap: 24px;
		}
	}
</style>
