<script lang="ts">
	import { base } from '$app/paths';
</script>

<section id="preview" class="preview section">
	<div class="page">
		<figure class="shot" data-enter style="--enter: 0.35s">
			<div class="frame live">
				<img
					src="{base}/preview.gif"
					alt="RustyTube desktop interface preview showing Home Feed, Player, Mini Player, and Settings"
					width="1280"
					height="760"
					loading="eager"
				/>
			</div>
		</figure>
	</div>
</section>

<style>
	.preview {
		margin-top: -10vh;
		padding: 0 0 72px;
	}

	.preview .page {
		display: flex;
		flex-direction: column;
		align-items: center;
	}

	.shot {
		display: flex;
		justify-content: center;
		width: 100%;
		margin: 0;
	}

	.frame {
		position: relative;
		width: 100%;
		max-width: 1120px;
		border-radius: 18px;
		overflow: hidden;
		background: var(--bg);
		box-shadow:
			0 0 0 1px var(--border),
			0 28px 90px -20px rgb(0 0 0 / 0.65);
		transition: transform 0.35s cubic-bezier(0.22, 1, 0.36, 1);
	}

	.frame:hover {
		transform: translateY(-2px);
	}

	img {
		display: block;
		width: 100%;
		height: auto;
	}

	@media (max-width: 600px) {
		.preview {
			margin-top: 0;
			padding-bottom: 48px;
		}
	}
</style>
