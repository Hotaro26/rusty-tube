<script lang="ts">
	import type { Snippet } from 'svelte';

	/** A checkbox drawn the way shadcn/ui draws one, with its label beside it. */
	let { checked = $bindable(false), children }: { checked?: boolean; children?: Snippet } =
		$props();
</script>

<label class="checkbox">
	<button
		type="button"
		role="checkbox"
		aria-checked={checked}
		class="box"
		onclick={() => (checked = !checked)}
	>
		{#if checked}
			<svg
				width="12"
				height="12"
				viewBox="0 0 24 24"
				fill="none"
				stroke="currentColor"
				stroke-width="3"
				stroke-linecap="round"
				stroke-linejoin="round"
				aria-hidden="true"><path d="M20 6 9 17l-5-5" /></svg
			>
		{/if}
	</button>
	{@render children?.()}
</label>

<style>
	.checkbox {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		font-size: 14px;
		font-weight: 500;
		line-height: 1;
		color: var(--fg);
		cursor: pointer;
		user-select: none;
	}

	.box {
		display: grid;
		place-items: center;
		flex: none;
		width: 16px;
		height: 16px;
		padding: 0;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: transparent;
		color: var(--primary-fg);
		box-shadow: 0 1px 2px rgb(0 0 0 / 0.05);
		transition:
			background-color 0.15s ease,
			border-color 0.15s ease;
	}

	.box[aria-checked='true'] {
		border-color: var(--primary);
		background: var(--primary);
	}

	.box:focus-visible {
		outline: none;
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--fg) 25%, transparent);
	}
</style>
