# Releasing RustyTube

RustyTube builds and publishes desktop binaries automatically via [`.github/workflows/release.yml`](.github/workflows/release.yml) whenever a version tag matching `v*` is pushed to GitHub.

## 1. Before Tagging a New Release

1. Update the app version if needed:
   - `Cargo.toml` (`version = "0.x.y"`)
   - `packaging/macos/Info.plist` (`CFBundleShortVersionString` & `CFBundleVersion`)
   - `src/app/mod.rs` (Settings -> About version badge)
2. Run local checks:
   ```bash
   cargo test
   ```
3. Commit and push your changes to `main`:
   ```bash
   git add -A
   git commit -m "Prepare v0.x.y release"
   git push origin main
   ```

## 2. Create and Push a Release Tag

```bash
git tag v0.x.y
git push origin v0.x.y
```

Pushing any `v*` tag triggers the **Release** GitHub Actions workflow, which:
- Builds release binaries on:
  - `ubuntu-latest` (`x86_64-unknown-linux-gnu`) -> `rustytube-linux-x86_64.tar.gz`
  - `windows-latest` (`x86_64-pc-windows-msvc`) -> `rustytube-windows-x86_64.zip`
  - `macos-latest` (`aarch64-apple-darwin`) -> `rustytube-macos-arm64.zip`
- Bundles the app icons (`com.hotaro26.rustytube.desktop`, PNG/SVG on Linux, `.ico` embedded on Windows, `.icns` inside `RustyTube.app` on macOS).
- Creates a GitHub Release with auto-generated release notes and attaches all archives.

## 3. Manual Test Builds (Without Creating a Release)

You can also trigger the workflow manually from **GitHub -> Actions -> Release -> Run workflow** (`workflow_dispatch`). Manual runs upload the built archives as workflow artifacts without publishing a GitHub Release.

## 4. Re-running or Replacing a Tag

If you need to move a tag after a fix:
```bash
git tag -d v0.x.y
git push origin :refs/tags/v0.x.y
git tag v0.x.y
git push origin v0.x.y
```
