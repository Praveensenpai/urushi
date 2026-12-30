<div align="center">

<img src="assets/urushi.svg" width="76" height="76" alt="Urushi logo" />

# Urushi

**Preview Anime4K upscaling on your videos and save an enhanced copy.**<br>
Compare before and after on any frame, then process one episode or a whole season.

[![Windows](https://img.shields.io/badge/Windows-Install-3b6191?style=for-the-badge&logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2YyZjFlZSI%2BPHBhdGggZD0iTTAgMy40NDlMOS43NSAyLjF2OS40NTFIMG0xMC45NDktOS42MDJMMjQgMHYxMS40SDEwLjk0OU0wIDEyLjZoOS43NXY5LjQ1MUwwIDIwLjY5OU0xMC45NDkgMTIuNkgyNFYyNGwtMTIuOS0xLjgwMSIvPjwvc3ZnPg%3D%3D&labelColor=1e1f22)](#windows)
[![macOS](https://img.shields.io/badge/macOS-Install-d8b4fe?style=for-the-badge&logo=apple&logoColor=F2F1EE&labelColor=1e1f22)](#macos)
[![Linux](https://img.shields.io/badge/Linux-Install-59d9d2?style=for-the-badge&logo=linux&logoColor=F2F1EE&labelColor=1e1f22)](#linux)
[![All Releases](https://img.shields.io/badge/Releases-All_Downloads-2c2d30?style=for-the-badge&logo=github&logoColor=F2F1EE&labelColor=1e1f22)](https://github.com/Praveensenpai/urushi/releases/latest)

</div>

![Urushi showing the original frame on the left and an Anime4K preview on the right](assets/compare.png)

## Install

All six Anime4K HQ presets are built in. You need a graphics card that supports Vulkan with up-to-date drivers. **mpv** is optional and only needed if you want smooth motion playback with the same preset.

### Windows

[![Download Windows x64 Installer](https://img.shields.io/badge/Download-Windows_x64_Installer-3b6191?style=for-the-badge&logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2YyZjFlZSI%2BPHBhdGggZD0iTTAgMy40NDlMOS43NSAyLjF2OS40NTFIMG0xMC45NDktOS42MDJMMjQgMHYxMS40SDEwLjk0OU0wIDEyLjZoOS43NXY5LjQ1MUwwIDIwLjY5OU0xMC45NDkgMTIuNkgyNFYyNGwtMTIuOS0xLjgwMSIvPjwvc3ZnPg%3D%3D&labelColor=1e1f22)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64-setup.exe)

1. Download and run `urushi-windows-x86_64-setup.exe`.
2. Choose **Install for me only** (no admin required) or **Install for all users**.
3. Keep **Add Urushi, ffmpeg, and ffprobe to PATH** checked if you want `ffmpeg` and `ffprobe` available in terminals.
4. Open **Urushi** from the Start Menu. Both `ffmpeg.exe` and `ffprobe.exe` are installed with it.

<details>
<summary>Portable ZIP and checksum verification (Windows SmartScreen / SHA-256)</summary>

[![Download Windows x64 Portable ZIP](https://img.shields.io/badge/Download-Windows_x64_ZIP-2c2d30?style=for-the-badge&logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2YyZjFlZSI%2BPHBhdGggZD0iTTAgMy40NDlMOS43NSAyLjF2OS40NTFIMG0xMC45NDktOS42MDJMMjQgMHYxMS40SDEwLjk0OU0wIDEyLjZoOS43NXY5LjQ1MUwwIDIwLjY5OU0xMC45NDkgMTIuNkgyNFYyNGwtMTIuOS0xLjgwMSIvPjwvc3ZnPg%3D%3D&labelColor=1e1f22)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip)

For a portable setup with no installer, extract the entire ZIP and keep `ffmpeg.exe` and `ffprobe.exe` beside `Urushi.exe`.

Because Urushi is not code-signed yet, Windows SmartScreen may show a warning on first launch. To confirm the file matches the official release, download the [installer SHA-256 checksum](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64-setup.exe.sha256) (or [ZIP checksum](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip.sha256)) and open it in a text editor. Then open PowerShell inside your Downloads folder and run:

```powershell
Get-FileHash .\urushi-windows-x86_64-setup.exe
```

Compare the value under **Hash** with the checksum file (letter case does not matter). If they do not match, delete the download and try again.

</details>

### macOS

1. Install the required video tool in Terminal using [Homebrew](https://brew.sh/):

```bash
brew install ffmpeg-full
```

2. Install Urushi. The installer automatically picks Apple Silicon or Intel, verifies the download checksum, and adds an app entry:

```bash
curl -fsSL https://raw.githubusercontent.com/Praveensenpai/urushi/main/install.sh | bash
```

3. Open **Spotlight**, search for **Urushi**, and launch it.

<details>
<summary>Manual downloads and installer options</summary>

[![Download macOS Apple Silicon](https://img.shields.io/badge/Download-macOS_Apple_Silicon-d8b4fe?style=for-the-badge&logo=apple&logoColor=F2F1EE&labelColor=1e1f22)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-macos-arm64.tar.gz)
[![Download macOS Intel](https://img.shields.io/badge/Download-macOS_Intel-d8b4fe?style=for-the-badge&logo=apple&logoColor=F2F1EE&labelColor=1e1f22)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-macos-x86_64.tar.gz)

Extract the archive and run `./urushi` from the extracted folder. The installer places the executable in `~/.local/bin` and accepts `--dir PATH`, `--version TAG`, `--no-app`, and `--dry-run`.

</details>

### Linux

1. Install the required video tools and Vulkan driver:

- On **Arch Linux**:

```bash
sudo pacman -S ffmpeg libplacebo vulkan-icd-loader
```

- On **other distributions**, install `ffprobe`, `ffmpeg` (with `libplacebo` and `libx265`), and the Vulkan driver for your graphics card.

2. Install Urushi (64-bit `x86_64`). The installer verifies the download checksum and adds an applications menu entry:

```bash
curl -fsSL https://raw.githubusercontent.com/Praveensenpai/urushi/main/install.sh | bash
```

3. Open **Urushi** from your applications menu.

<details>
<summary>Manual download and installer options</summary>

[![Download Linux x64](https://img.shields.io/badge/Download-Linux_x64-59d9d2?style=for-the-badge&logo=linux&logoColor=F2F1EE&labelColor=1e1f22)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-x86_64-linux.tar.gz)

Extract the archive and run `./urushi` from the extracted folder. The installer places the executable in `~/.local/bin` and accepts `--dir PATH`, `--version TAG`, `--no-app`, and `--dry-run`.

</details>

## Quick start

1. Click **Open** and pick a video. Leave the default settings for your first try.
2. Drag the white divider line across a face or detailed background to compare the original (left) with the preview (right).
3. Click **Verify 5s** to create a short test clip and estimate the final file size. **Five seconds is the length of the clip**, so processing it can take longer. Click **Cancel** or press **Esc** to stop.
4. Click **Add to Batch**, then open **Batch**. Use **Add Files** to queue more episodes.
5. Check **Output Folder** and click **Start Batch**.

By default, Urushi saves `Episode 01.urushi.mkv` next to `Episode 01.mkv`. Your original file stays untouched, and all audio tracks, subtitles, and attached fonts are kept as they are.

## Adjust the picture

| What you want to do | What to click |
| --- | --- |
| Try a different look | Open **Inspector** and switch between the six Anime4K HQ presets on the same frame. |
| See both pictures side by side | Click **Side-by-Side**. In **Split** view, hold **Space** to peek at the original. |
| Check small details | Click **200%** or **400%**, then drag the picture to pan. Double-click to recenter, or click **Fit** for the whole frame. |
| Pick the output size | Choose **Source** to keep the original dimensions, or pick **1080p**, **1440p**, or **2160p**. |
| Balance quality and file size | **CRF 14** keeps more detail with a larger file. **CRF 16** makes a smaller file. Run **Verify 5s** again to compare estimates. |
| Smooth out frame rate | Set **Output FPS** to **60 fps** (or leave **Off** for the original frame rate). Uses optional `rife-ncnn-vulkan` (`rife-v4*` models) with scene-cut protection to avoid ghosting across hard cuts. |

<details>
<summary>See more screenshots</summary>

| Side-by-side comparison | Zoomed detail |
| :---: | :---: |
| ![Both versions of the same frame](assets/compare_side_by_side.png) | ![Split view at 200%](assets/compare_zoom.png) |
| **Finished sample** | **Batch queue** |
| ![Original and estimated file sizes](assets/verify.png) | ![Episodes waiting to be processed](assets/batch.png) |
| **Preflight** | **Inspector on a smaller screen** |
| ![Checks for video tools and graphics support](assets/preflight.png) | ![Full-width settings panel](assets/inspector_narrow.png) |

</details>

## Common questions

<details>
<summary>Why is Baked Sample unavailable?</summary>

**Live Preset** shows a quick preview of the current frame. **Baked Sample** shows the actual encoded clip from **Verify 5s**. Move the timeline back inside that 5-second clip to view it again. Changing the video, preset, resolution, or quality clears the previous sample.

</details>

<details>
<summary>What happens if the output file already exists?</summary>

Leave **Skip if done: ON** in **Batch** to protect existing files. Urushi checks the format, dimensions, duration, and track counts (it cannot tell which preset created an existing file).

If that check fails, choose another **Output Folder** and click **Retry**. Only switch to **Overwrite: ON** if you want to replace existing files.

</details>

<details>
<summary>What if Preflight reports a missing tool or warning?</summary>

**Preflight** is Urushi's built-in readiness check. Open it and inspect any failed row:

- On **Windows**, reinstall Urushi using `urushi-windows-x86_64-setup.exe`, or if using the portable ZIP, make sure `ffmpeg.exe` and `ffprobe.exe` stay beside `Urushi.exe`.
- On **macOS**, if Urushi cannot find [Homebrew's full FFmpeg](https://formulae.brew.sh/formula/ffmpeg-full), quit Urushi and launch it from Terminal:

```bash
PATH="$(brew --prefix ffmpeg-full)/bin:$PATH" "$HOME/.local/bin/urushi"
```

After installing a missing tool or updating your graphics driver, click **Re-run Probe**. Warnings for **mpv**, **rife** (only needed for 60 fps), or optional hardware encoders (`hevc_vaapi`, `hevc_videotoolbox`, `hevc_nvenc`) are safe to ignore when **Output FPS** is **Off**.

To update Urushi from inside the app, open **Preflight** and use the **Updates** card at the top. Leave **Beta: Off** for stable releases, or switch to **Beta: On** to include beta pre-releases, then click **Check Updates**. Downloads are SHA-256 verified before replacing the app.

To enable **60 fps**, install `rife-ncnn-vulkan` with a `rife-v4*` model folder (containing `flownet.param` and `flownet.bin`):

- On **Arch Linux**: install `rife-ncnn-vulkan-bin` (AUR) or extract a release bundle with `rife-v4*` models into `~/.local/share/rife-ncnn-vulkan` and link the binary into `~/.local/bin/rife-ncnn-vulkan`.
- On **Windows**: place `rife-ncnn-vulkan.exe` and its `rife-v4*` model folder beside `Urushi.exe` (or on `PATH`).
- On **macOS**: place `rife-ncnn-vulkan` and its `rife-v4*` model folder in `/opt/homebrew/bin` or `~/.local/share/rife-ncnn-vulkan`.

</details>

## Advanced & Developers

<details>
<summary>Output format, terminal commands, and building from source</summary>

Urushi encodes 10-bit HEVC video in an MKV file using `libx265` with the `slow` preset. Audio tracks, subtitles, and attachments are copied without re-encoding.

Open a video, test five seconds at the one-minute mark (optionally with `--fps 60`), or print startup checks as JSON:

```bash
urushi --file episode.mkv
urushi --file episode.mkv --timestamp 60 --mode 1 --fps off --verify-sample 5
urushi --probe-json
```

To build from source with Rust:

```bash
git clone https://github.com/Praveensenpai/urushi.git
cd urushi
cargo build --release
```

</details>

## License

Urushi uses the [MIT License](LICENSE). The [Anime4K shaders](shaders/LICENSE-Anime4K.txt) have their own license. The Windows installer and ZIP include unmodified GPLv3 FFmpeg tools from [Gyan's 9.1 full build](https://github.com/GyanD/codexffmpeg/releases/tag/9.1). See the [Windows notices](WINDOWS.md) and [matching FFmpeg source](https://github.com/Praveensenpai/urushi/releases/latest/download/ffmpeg-9.1-source.tar.gz).
