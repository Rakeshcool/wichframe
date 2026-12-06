# Wichframe

<p align="center">
  <img src="docs/wichframe-logo.webp" alt="Wichframe logo: a witch flying on a broom above the Wichframe wordmark" width="300">
</p>

Wichframe is a frame-accurate video review desktop app for Windows. Import a clip, decode every presentation frame, annotate points and ranges against exact timestamps, and export structured feedback without sending media off the machine.

Built with Tauri 2, Rust, React, TypeScript, and SQLite.

## Quick start

![Wichframe review workspace showing a video preview, indexed filmstrip, and feedback form](docs/wichframe.png)

Download the prebuilt Windows binary from the [latest GitHub release](https://github.com/Rakeshcool/wichframe/releases/latest). No Node.js or Rust installation is required.

- **Installer:** run `Wichframe_0.3.0_x64_en-US.msi`. This is the simplest option.
- **Portable:** extract `Wichframe_0.3.0_portable_x64.zip`, keep the included files together, and run `wichframe.exe`.

## Features

- Frame-by-frame indexing from decoded presentation timestamps, with one thumbnail per source frame.
- Virtualized, zoomable filmstrip with exact frame and timecode readouts.
- Filmstrip preview quality cycling through full, half, third, and quarter heights. Each level keeps its own cached thumbnails, so switching back to a generated level is instant, and a Purge cache action in Settings clears every stored level.
- Point and range feedback with categories, comments, status, and optional frame screenshots.
- Local project storage with automatic SQLite backups.
- Configurable project and frame-cache locations with one-click returns to the defaults.
- JSON, CSV, Markdown, and PDF exports for handing review notes to another tool or person.
- Bundled FFmpeg and FFprobe sidecars, so a separate FFmpeg installation is not required.

## Requirements for building from source

- Windows 10 or 11, x64.
- Node.js 20.19+ and npm.
- Rust 1.77.2+ with the MSVC toolchain.
- The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), including WebView2 and WiX for MSI packaging.

## Setup and prerequisites

From an elevated PowerShell in the repository root, run:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/install.ps1
```

The installer installs the Windows prerequisites, npm packages, Rust crates, and the pinned FFmpeg sidecars.

Or set up manually:

```bash
git clone https://github.com/Rakeshcool/wichframe.git
cd wichframe
npm install
npm run fetch:ffmpeg
```

Start the desktop app:

```bash
npm run tauri:dev
```

For frontend-only work, `npm run dev` serves the React app at `http://127.0.0.1:1420`; native project and media commands require the Tauri shell.

## Development

```bash
npm run typecheck
npm run build
```

Projects are stored under `%APPDATA%\app.wichframe.desktop\projects` by default, and frame indexes and thumbnails under `%APPDATA%\app.wichframe.desktop\cache`. Both folders can be changed from Settings; if a custom folder is missing or disconnected, Settings marks it as unavailable and still allows returning to the default. Source videos are referenced in place and are not copied into the project.

FFmpeg and FFprobe live in `src-tauri/binaries`. The executables are not stored in Git; `npm run fetch:ffmpeg` downloads the pinned LGPL build and verifies the archive and both binaries before installing them. Their license and build provenance are recorded in `src-tauri/licenses`.

## Testing

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

The installed-build smoke check launches the packaged app through CDP and verifies import, indexing, forced re-indexing, annotation saving, and JSON/CSV/PDF exports:

```bash
npm run verify:installed -- --video C:\path\to\clip.mp4
```

Requires an installed build and a test video; `--video` is required. Use `--help` for the other options.

## Packaging

```bash
npm run tauri:build -- --bundles msi
```

The MSI is written to `src-tauri/target/release/bundle/msi/`. The static FFmpeg sidecars add roughly 256 MB to the installed footprint.

## License

Wichframe is licensed under the Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). Bundled FFmpeg and FFprobe are licensed separately under the GNU Lesser General Public License v3; see `src-tauri/licenses/FFMPEG-LICENSE.txt`.
