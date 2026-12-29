<div align="center">

<img src="assets/urushi.svg" width="88" height="88" alt="Urushi logo" />

# Urushi

**Bake Anime4K HQ shaders permanently into anime files so playback stays smooth and cool on battery.**

[![Latest Release](https://img.shields.io/github/v/release/Praveensenpai/urushi?style=for-the-badge&color=74AAFF)](https://github.com/Praveensenpai/urushi/releases/latest)
[![Platform Windows](https://img.shields.io/badge/Windows-x64-74AAFF?style=for-the-badge)](#windows-x64)
[![Platform Linux](https://img.shields.io/badge/Linux-x86__64-FCC624?style=for-the-badge&logo=linux&logoColor=black)](#requirements)
[![Platform macOS](https://img.shields.io/badge/macOS-arm64_%7C_x86__64-ffffff?style=for-the-badge&logo=apple&logoColor=black)](#requirements)
[![Built with Rust](https://img.shields.io/badge/Rust-Slint_GUI-DEA584?style=for-the-badge&logo=rust&logoColor=1e1e2e)](#quick-start)

</div>

## Workspace

The centered tabs stay in place as you change views. Blue outlines mark selected options. The Inspector button toggles the side panel and opens a full-width panel on smaller windows. Verify progress and Cancel stay visible when you open Inspector or switch tabs.

### Empty state

![Empty state before opening a video](assets/empty.png)

### Split comparison (Live Preset)

![Split comparison with Live Preset Mode A HQ](assets/compare.png)

### Side-by-side comparison

![Side-by-side comparison of Original and Mode A HQ](assets/compare_side_by_side.png)

### Zoomed detail (200%)

At **200%** or **400%**, drag the picture to see any corner. Both views move together. In Split, grab the white line to move the divider. Double-click the picture to recenter it, or choose **Fit** to see the whole frame.

![200% zoomed split comparison showing linework detail](assets/compare_zoom.png)

### Verify 5s result (Original & Estimated size)

![Completed Verify 5s sample showing Original size, Estimated size, and 24-minute estimate](assets/verify.png)

### Full-width viewport (Inspector hidden)

![Full-width split comparison with Inspector collapsed](assets/compare_hidden_inspector.png)

### Narrow window (Responsive Inspector)

![Narrow window layout with full-width Inspector and pinned footer](assets/inspector_narrow.png)

### Batch queue

![Batch Queue](assets/batch.png)

### Preflight diagnostics

![Preflight Diagnostics](assets/preflight.png)

## Features

| | Feature | What it does |
| :---: | :--- | :--- |
| <img src="https://api.iconify.design/lucide/columns-2.svg?color=%23e8eaed" width="16" height="16" /> | **Split Comparison** | Drag the split, switch to side-by-side or isolate either image. Pan across both images at 200% or 400%. |
| <img src="https://api.iconify.design/lucide/sparkles.svg?color=%23e8eaed" width="16" height="16" /> | **HQ Presets Only** | Switch between official Modes 1 to 6 (A, B, C, A+A, B+B, C+A) with shader verification. |
| <img src="https://api.iconify.design/lucide/gauge.svg?color=%23e8eaed" width="16" height="16" /> | **Live Sample Verify** | Watch encoding progress, speed, original size, and duration-scaled estimated size. Cancel with the button or Esc, including during the final file check. |
| <img src="https://api.iconify.design/lucide/layers.svg?color=%23e8eaed" width="16" height="16" /> | **Safe Batch Queue** | Keeps audio, subtitles, and fonts intact, uses a private `.part.mkv` per job, and checks the output before it appears in the destination. |
| <img src="https://api.iconify.design/lucide/shield-check.svg?color=%23e8eaed" width="16" height="16" /> | **Preflight Probe** | Checks `ffmpeg`, `ffprobe`, `libplacebo` GPU execution, encoders, and shader files at startup. Each external check has an eight-second timeout. |

## Requirements

**Windows x64** includes FFmpeg and ffprobe. Extract the ZIP and keep both tools beside Urushi.exe. You need a Vulkan-capable GPU and an up-to-date graphics driver. The app is unsigned. [Windows setup and notices](WINDOWS.md) cover the bundled tools.

**Linux and macOS** need the following tools.

- `ffmpeg` with `libplacebo` and `libx265`
- `ffprobe`
- Optional: `mpv` for live motion playback
- Anime4K HQ shaders are bundled (custom shaders in `~/.config/mpv/shaders` or `~/Library/Application Support/mpv/shaders` are still used if all 10 are present)

Arch Linux:

```bash
sudo pacman -S ffmpeg libplacebo vulkan-icd-loader mpv
```

macOS:

```bash
brew install ffmpeg-full mpv
```

## Quick start

[![Download Windows x64 ZIP](https://img.shields.io/badge/Download-Windows_x64_ZIP-74AAFF?style=for-the-badge)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip)
[![Download Linux x86_64](https://img.shields.io/badge/Download-Linux_x86__64-303030?style=for-the-badge&logo=linux)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-x86_64-linux.tar.gz)
[![Download macOS arm64](https://img.shields.io/badge/Download-macOS_arm64-303030?style=for-the-badge&logo=apple)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-macos-arm64.tar.gz)
[![Download macOS x86_64](https://img.shields.io/badge/Download-macOS_x86__64-303030?style=for-the-badge&logo=apple)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-macos-x86_64.tar.gz)

### Windows x64

1. Download the Windows ZIP and [its SHA-256 checksum](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip.sha256). Compare the hash using `Get-FileHash .\urushi-windows-x86_64.zip` in PowerShell.
2. Choose **Extract All** and open **Urushi.exe** in the extracted folder. You can move the folder as a unit.
3. Open **Preflight** to check the GPU. The ZIP includes FFmpeg, ffprobe and the Anime4K HQ shaders. Only the optional mpv playback button needs a separate player.

### Linux and macOS

Install the matching prebuilt binary for Linux x86_64, macOS arm64, or macOS x86_64.

```bash
curl -fsSL -H 'Accept: application/vnd.github.raw+json' https://api.github.com/repos/Praveensenpai/urushi/contents/install.sh | bash
```

It detects your OS and CPU, verifies the SHA-256 checksum using `sha256sum` or `shasum`, installs to `~/.local/bin/urushi` (no `sudo` needed), and registers the launcher and icon (`~/Applications/Urushi.app` on macOS for Spotlight, `~/.local/share/applications/urushi.desktop` on Linux). Pass `--dir PATH`, `--version vX.Y.Z`, or `--no-app` to customize.

<details>
<summary>Manual install commands</summary>

```bash
# Linux x86_64
mkdir -p ~/.local/bin && curl -fsSL https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-x86_64-linux.tar.gz | tar -xz -C ~/.local/bin urushi

# macOS arm64 (Apple Silicon)
mkdir -p ~/.local/bin && curl -fsSL https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-macos-arm64.tar.gz | tar -xz -C ~/.local/bin urushi

# macOS x86_64 (Intel)
mkdir -p ~/.local/bin && curl -fsSL https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-macos-x86_64.tar.gz | tar -xz -C ~/.local/bin urushi
```

For `/usr/local/bin` on macOS, use `sudo tar -xz -C /usr/local/bin`. If macOS blocks the unsigned binary, run `xattr -d com.apple.quarantine ~/.local/bin/urushi` (or `/usr/local/bin/urushi`).

</details>

### Compare and encode

Launch it directly or open a file from the terminal.

```bash
urushi --file episode.mkv
```

1. Pick a preset, output height (Source, 1080p, 1440p or 2160p) and CRF in Inspector.
2. Drag the timeline or step by frame. In Split, hold Space for the original or use the arrow keys to move the divider.
3. Click **Verify 5s**. Five seconds is the length of the clip. Encoding can take longer. You can keep comparing frames while it runs.
4. Switch between **Live Preset** and **Baked Sample**. Seeking outside the sample returns to the live preset. Changing the file, preset, resolution or CRF clears the sample and cancels a running check.
5. Click **Add to Batch**, choose the output folder and start the queue. Once a video is queued, **View Batch** opens its queue. Changing the output folder updates pending jobs. **Retry** uses the current folder. Remove duplicate destinations or change the folder before starting.

**Skip if done** checks the existing file’s video format, dimensions, duration, and counts of audio, subtitle and attachment streams. If a check fails, the file stays untouched. Move it or pick a different output folder and use **Retry**. Turning on **Overwrite** allows a verified encode to replace an existing output. Metadata checks cannot identify a shader preset or detect every damaged frame.

To verify a sample automatically when a video opens, run `urushi --file episode.mkv --timestamp 60 --mode 1 --verify-sample 5`.

Run startup diagnostics as JSON:

```bash
urushi --probe-json
```

<details>
<summary>Build from source (developers)</summary>

```bash
git clone https://github.com/Praveensenpai/urushi.git
cd urushi
cargo build --release
```

</details>

## Encoding Standard

All outputs use `libx265 -preset slow -pix_fmt yuv420p10le` with lossless stream copy for audio, subtitles, and attachments. Choose **CRF 14** or **CRF 16** per batch.

## License

Urushi uses the MIT License. The bundled Anime4K shaders have [their own notice](shaders/LICENSE-Anime4K.txt). The Windows ZIP includes unmodified GPLv3 FFmpeg tools from [Gyan’s 9.1 full build](https://github.com/GyanD/codexffmpeg/releases/tag/9.1). The [matching FFmpeg source](https://github.com/Praveensenpai/urushi/releases/latest/download/ffmpeg-9.1-source.tar.gz) and checksum are provided separately.
