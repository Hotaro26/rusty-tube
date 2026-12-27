<script lang="ts">
	import { base } from '$app/paths';
	let { size = 22 }: { size?: number } = $props();
</script>

<img
	src="{base}/rustytube-app-icon.svg"
	alt=""
	width={size}
	height={size}
	class="logo-mark"
	aria-hidden="true"
/>

<style>
	.logo-mark {
		display: block;
		flex-shrink: 0;
		border-radius: 25%;
		box-shadow: 0 0 0 1px rgb(255 255 255 / 0.08);
	}
</style>
