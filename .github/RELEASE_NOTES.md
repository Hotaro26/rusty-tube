### What's New & Fixed in v0.1.44

- **HD Stream Resolution Fix**: Prevented SD-only (`<= 360p`) InnerTube clients (such as `MWEB`) from aborting HD-capable clients / `yt-dlp` or getting cached as the preferred client, restoring 480p–2160p playback options.
- **Progress Bar Blur & Hover Toast**: Added visible backdrop blur by default to the player progress bar and reduced the background tint on the progress hover timestamp toast.
- **Live Update Progress & Restart Prompt**: Added real-time download/install progress in the update modal and Settings, followed by a restart confirmation popup that relaunches RustyTube on confirmation.
- **Up Next Infinite Scroll Fix**: Fixed `/next` continuation parsing (`appendContinuationItemsAction`) and prevented infinite spinner loops when no continuation token remains.
- **Windows Build Fix**: Enabled `resolve_restart_executable` on Windows builds.
