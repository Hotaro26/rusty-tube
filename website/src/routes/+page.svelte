<script lang="ts">
	import About from '$lib/components/About.svelte';
	import Backdrop from '$lib/components/Backdrop.svelte';
	import Community from '$lib/components/Community.svelte';
	import Hero from '$lib/components/Hero.svelte';
	import Install from '$lib/components/Install.svelte';
	import Preview from '$lib/components/Preview.svelte';
	import Providers from '$lib/components/Providers.svelte';

	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>RustyTube</title>
	<meta
		name="description"
		content="A native, GPU-accelerated YouTube desktop client built in Rust with GPUI and libmpv. Fast playback, SponsorBlock, Live Chat, Zen Mode, True Mini Player and offline downloads for Linux, macOS and Windows."
	/>
</svelte:head>

<Backdrop />
<Hero version={data.version} />
<Preview />
<Providers />
<Install version={data.version} />
<About />
<Community />
