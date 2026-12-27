<script lang="ts">
	import { reveal } from '$lib/reveal';
	import Glyph from './Glyph.svelte';

	const cells = [
		{
			label: 'Playback',
			items: [
				{ glyph: 'play', text: 'libmpv hardware-accelerated video' },
				{ glyph: 'fast-forward', text: '512 KB stream prefetch proxy' },
				{ glyph: 'shield-check', text: 'SponsorBlock auto-skip' },
				{ glyph: 'list-video', text: 'Chapters & timed captions' }
			]
		},
		{
			label: 'Live & Social',
			items: [
				{ glyph: 'message-square', text: 'Live Chat with SuperChats' },
				{ glyph: 'send', text: 'Send live chat & comment replies' },
				{ glyph: 'thumbs-up', text: 'Like, subscribe & Watch Later' },
				{ glyph: 'eye-off', text: 'Not interested feedback sync' }
			]
		},
		{
			label: 'Focus & Zen',
			items: [
				{ glyph: 'sparkles', text: 'Zen Mode distraction blocker' },
				{ glyph: 'picture-in-picture-2', text: 'True floating Mini Player' },
				{ glyph: 'keyboard', text: 'Ctrl+K Quick Search' },
				{ glyph: 'mic', text: 'Offline Whisper voice search' }
			]
		},
		{
			label: 'Offline & Tools',
			items: [
				{ glyph: 'download', text: 'Video, audio & subtitle downloads' },
				{ glyph: 'terminal', text: 'Optional yt-dlp fallback engine' },
				{ glyph: 'database', text: 'Smart home & stream caching' },
				{ glyph: 'monitor', text: 'MPRIS2, macOS Now Playing & SMTC' }
			]
		},
		{
			label: 'Accounts',
			items: [
				{ glyph: 'user', text: 'Multi-account switching' },
				{ glyph: 'cookie', text: 'In-app WebView sign-in' },
				{ glyph: 'history', text: 'Watch history & progress sync' },
				{ glyph: 'bell', text: 'Notifications & subscriptions' }
			]
		},
		{
			label: 'Appearance',
			items: [
				{ glyph: 'palette', text: 'Dark, Light & Glass player UI' },
				{ glyph: 'droplet', text: 'Dynamic thumbnail hover accents' },
				{ glyph: 'sliders-horizontal', text: 'Custom UI scale & blur' },
				{ glyph: 'layout-grid', text: 'Reorderable sidebar' }
			]
		}
	];
</script>

<section id="about" class="section">
	<div class="page">
		<div class="section-head" use:reveal>
			<h2>And more</h2>
		</div>

		<div class="grid" use:reveal={{ stagger: true }}>
			{#each cells as cell (cell.label)}
				<div class="cell">
					<h3>{cell.label}</h3>
					<ul>
						{#each cell.items as item (item.text)}
							<li>
								<Glyph name={item.glyph} size={15} />
								<span>{item.text}</span>
							</li>
						{/each}
					</ul>
				</div>
			{/each}
		</div>
	</div>
</section>

<style>
	.grid {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: 48px 40px;
	}

	.cell h3 {
		font-size: 13px;
		font-weight: 500;
		color: var(--dim);
		margin-bottom: 16px;
	}

	.cell ul {
		display: flex;
		flex-direction: column;
		gap: 12px;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.cell li {
		display: flex;
		align-items: center;
		gap: 10px;
		font-size: 14px;
		color: var(--fg);
	}

	.cell li :global(svg) {
		flex-shrink: 0;
		color: var(--muted-fg);
	}

	@media (max-width: 900px) {
		.grid {
			grid-template-columns: repeat(2, 1fr);
		}
	}

	@media (max-width: 560px) {
		.grid {
			grid-template-columns: 1fr;
			gap: 36px;
		}
	}
</style>
