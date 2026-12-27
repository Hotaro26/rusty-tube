const releases = 'https://github.com/Hotaro26/rusty-tube/releases';

export type Download = { label: string; href: string; detail?: string };

export type Option = {
	title: string;
	command?: string;
	href?: string;
	links?: { label: string; href: string }[];
};

export type Platform = {
	id: 'windows' | 'macos' | 'linux';
	label: string;
	mark: string;
	main: Download;
	alternate?: Download;
	options: Option[];
};

export function platforms(
	version: string | null,
	assets: Record<string, string> = {}
): Platform[] {
	const asset = (name: string) =>
		assets[name] ??
		(version ? `${releases}/download/${version}/${name}` : `${releases}/latest/download/${name}`);

	const debEntry = Object.entries(assets).find(([name]) =>
		/^rustytube_.*_amd64\.deb$/i.test(name)
	);
	const debHref =
		debEntry?.[1] ??
		(version
			? `${releases}/download/${version}/rustytube_${version.replace(/^v/, '')}_amd64.deb`
			: `${releases}/latest`);

	return [
		{
			id: 'windows',
			label: 'Windows',
			mark: 'windows',
			main: {
				label: 'Download for Windows',
				href: asset('rustytube-windows-x86_64-setup.exe'),
				detail: '64-bit Windows 10 / 11'
			},
			alternate: {
				label: 'Portable .zip',
				href: asset('rustytube-windows-x86_64.zip')
			},
			options: [
				{
					title: 'PowerShell',
					command:
						'irm https://raw.githubusercontent.com/Hotaro26/rusty-tube/main/packaging/rustytube.ps1 | iex'
				},
				{ title: 'Portable', href: asset('rustytube-windows-x86_64.zip') }
			]
		},
		{
			id: 'macos',
			label: 'macOS',
			mark: 'apple',
			main: {
				label: 'Download for Apple Silicon',
				href: asset('rustytube-macos-arm64.dmg'),
				detail: 'M1 / M2 / M3 / M4, macOS 11 or later'
			},
			alternate: {
				label: 'Intel Mac (.dmg)',
				href: asset('rustytube-macos-x86_64.dmg')
			},
			options: [
				{
					title: 'Installer',
					command:
						'bash -c "$(curl -sSL https://raw.githubusercontent.com/Hotaro26/rusty-tube/main/packaging/rustytube.sh)"'
				},
				{
					title: 'Archive',
					links: [
						{ label: 'Apple Silicon (.zip)', href: asset('rustytube-macos-arm64.zip') },
						{ label: 'Intel (.zip)', href: asset('rustytube-macos-x86_64.zip') }
					]
				}
			]
		},
		{
			id: 'linux',
			label: 'Linux',
			mark: 'linux',
			main: {
				label: 'Download .deb package',
				href: debHref,
				detail: 'Ubuntu / Debian x86_64'
			},
			alternate: {
				label: 'Portable .tar.gz',
				href: asset('rustytube-linux-x86_64.tar.gz')
			},
			options: [
				{
					title: 'Installer',
					command:
						'bash -c "$(curl -sSL https://raw.githubusercontent.com/Hotaro26/rusty-tube/main/packaging/rustytube.sh)"'
				},
				{ title: 'Portable', href: asset('rustytube-linux-x86_64.tar.gz') }
			]
		}
	];
}

export function detectPlatform(): Platform['id'] {
	const hint =
		(navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData?.platform ??
		'';
	const ua = navigator.userAgent;
	if (/Windows/i.test(hint) || /Windows/i.test(ua)) return 'windows';
	if (/macOS/i.test(hint) || (/Macintosh|Mac OS/i.test(ua) && !/iPhone|iPad|iPod/i.test(ua)))
		return 'macos';
	if (/Linux|Chrome OS|X11/i.test(hint) || /Linux|X11/i.test(ua)) return 'linux';
	return 'linux';
}
