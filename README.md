<div align="center">

# Urushi

**Bake Anime4K HQ shaders permanently into anime files so playback stays smooth and cool on battery.**

[![Platform Linux](https://img.shields.io/badge/Linux-x86__64-FCC624?style=for-the-badge&logo=linux&logoColor=black)](#requirements)
[![Platform macOS](https://img.shields.io/badge/macOS-arm64-ffffff?style=for-the-badge&logo=apple&logoColor=black)](#requirements)
[![Built with Rust](https://img.shields.io/badge/Rust-Slint_GUI-DEA584?style=for-the-badge&logo=rust&logoColor=1e1e2e)](#quick-start)

</div>

## Showcase

| Compare | Inspector | Batch Queue | Preflight |
| :---: | :---: | :---: | :---: |
| <img src="assets/compare.png" width="220" alt="Compare Mode A HQ" /> | <img src="assets/inspector_narrow.png" width="220" alt="Inspector" /> | <img src="assets/batch.png" width="220" alt="Batch Queue" /> | <img src="assets/preflight.png" width="220" alt="Preflight Diagnostics" /> |

## Features

| | Feature | What it does |
| :---: | :--- | :--- |
| <img src="https://api.iconify.design/lucide/columns-2.svg?color=%23e8eaed" width="16" height="16" /> | **Split Comparison** | Drag a vertical line to compare Original against any Anime4K HQ preset or baked sample. |
| <img src="https://api.iconify.design/lucide/sparkles.svg?color=%23e8eaed" width="16" height="16" /> | **HQ Presets Only** | Switch between official Modes 1 to 6 (A, B, C, A+A, B+B, C+A) with shader verification. |
| <img src="https://api.iconify.design/lucide/gauge.svg?color=%23e8eaed" width="16" height="16" /> | **Live Sample Verify** | Encode a real 5-second clip to measure FPS, episode time, and projected output size. |
| <img src="https://api.iconify.design/lucide/layers.svg?color=%23e8eaed" width="16" height="16" /> | **Safe Batch Queue** | Keeps audio, subtitles, and fonts intact, writes `.part.mkv` first, and verifies before replacing. |
| <img src="https://api.iconify.design/lucide/shield-check.svg?color=%23e8eaed" width="16" height="16" /> | **Preflight Probe** | Checks `ffmpeg`, `ffprobe`, `libplacebo` GPU execution, encoders, and shader files at startup. |

## Requirements

- `ffmpeg` with `libplacebo` and `libx265`
- `ffprobe`
- Anime4K `.glsl` shaders in `~/.config/mpv/shaders`
- Optional: `mpv` for live motion playback

Arch Linux:

```bash
sudo pacman -S ffmpeg libplacebo vulkan-icd-loader mpv
```

macOS (Apple Silicon):

```bash
brew install ffmpeg-full mpv
```

## Quick Start

```bash
urushi --file episode.mkv
```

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

MIT License.
