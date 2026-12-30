<div align="center">

<img src="assets/urushi.svg" width="76" height="76" alt="Urushi logo" />

# Urushi

**Preview Anime4K upscaling on your videos, compare before and after on any frame, and save an enhanced copy.**

[![Windows](https://img.shields.io/badge/Windows-Installer-89b4fa?style=for-the-badge&logo=windows&logoColor=1e1e2e)](#install)
[![macOS](https://img.shields.io/badge/macOS-Install-cba6f7?style=for-the-badge&logo=apple&logoColor=1e1e2e)](#install)
[![Linux](https://img.shields.io/badge/Linux-Install-a6e3a1?style=for-the-badge&logo=linux&logoColor=1e1e2e)](#install)
[![All Releases](https://img.shields.io/badge/Download-All_Releases-f9e2af?style=for-the-badge&logo=github&logoColor=1e1e2e)](https://github.com/Praveensenpai/urushi/releases/latest)

![Release](https://img.shields.io/github/v/release/Praveensenpai/urushi?style=flat-square&color=cba6f7)
![License](https://img.shields.io/badge/License-MIT-89b4fa?style=flat-square)

</div>

---

<div align="center">
  <img src="assets/compare.png" alt="Urushi comparing original and Anime4K preview" width="100%" />
</div>

---

## <img src="https://api.iconify.design/lucide/sparkles.svg?color=%23cba6f7" width="18" height="18" align="absmiddle" /> Features

| | Feature | What it does |
| :---: | :--- | :--- |
| <img src="https://api.iconify.design/lucide/columns.svg?color=%2389b4fa" width="16" height="16" /> | **Live Split Compare** | Drag the divider across any frame or switch to side-by-side and zoom views. |
| <img src="https://api.iconify.design/lucide/layers.svg?color=%23cba6f7" width="16" height="16" /> | **6 Built-In Presets** | Test Anime4K HQ presets, verify a 5s sample, or compare a 10s 4-way motion test (Off vs 60 fps, with/without shaders). |
| <img src="https://api.iconify.design/lucide/list-video.svg?color=%23a6e3a1" width="16" height="16" /> | **Batch Processing** | Queue one episode or an entire season while keeping originals untouched. |
| <img src="https://api.iconify.design/lucide/shield-check.svg?color=%23f9e2af" width="16" height="16" /> | **Keeps Every Track** | Preserves all audio, subtitles, and attached fonts in the saved `.urushi.mkv`. |

<details>
<summary>More screenshots</summary>

| Side-by-side | Zoomed detail |
| :---: | :---: |
| <img src="assets/compare_side_by_side.png" alt="Side-by-side view" width="420" /> | <img src="assets/compare_zoom.png" alt="Zoomed view" width="420" /> |
| **Sample check** | **Batch queue** |
| <img src="assets/verify.png" alt="Sample verification" width="420" /> | <img src="assets/batch.png" alt="Batch queue" width="420" /> |

</details>

---

## <img src="https://api.iconify.design/lucide/download.svg?color=%2389b4fa" width="18" height="18" align="absmiddle" /> Install

Requires a Vulkan-capable GPU with current drivers.

- **Windows**: Download and run [urushi-windows-x86_64-setup.exe](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64-setup.exe) (`ffmpeg`, `ffprobe`, and `mpv` are included and added to `PATH`).
- **macOS**: Run `brew install ffmpeg-full mpv`, then run the installer below.
- **Linux**: Install `ffmpeg` (with `libplacebo` + `libx265`), `mpv`, and Vulkan drivers (Arch: `sudo pacman -S ffmpeg libplacebo mpv vulkan-icd-loader`), then run the installer below.

```bash
curl -fsSL https://raw.githubusercontent.com/Praveensenpai/urushi/main/install.sh | bash
```

<details>
<summary>Manual downloads, 60 fps setup, and build from source</summary>

- **Windows ZIP**: [urushi-windows-x86_64.zip](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip) (keep `ffmpeg.exe`, `ffprobe.exe`, `mpv.exe`, `mpv.com`, `d3dcompiler_43.dll`, and the `mpv/` folder beside `Urushi.exe`).
- **Installer flags (`install.sh`)**: Pass `--with-mpv` to auto-install `mpv` when missing; interactive runs also offer to install `mpv` and add `~/.local/bin` to your shell `PATH`.
- **macOS / Linux**: Manual archives are attached on [Latest Releases](https://github.com/Praveensenpai/urushi/releases/latest).
- **Optional 60 fps**: Install `rife-ncnn-vulkan` with a `rife-v4*` model folder and switch **Output FPS** to `60 fps` (or click **Test 10s (4-Way)** in the Inspector to compare Off/60 fps and shaders in motion).
- **Updates**: Open **Preflight** inside the app to check for signed SHA-256 updates.
- **Build from source**: `git clone https://github.com/Praveensenpai/urushi.git && cd urushi && cargo build --release`.

</details>

---

## <img src="https://api.iconify.design/lucide/play.svg?color=%23a6e3a1" width="18" height="18" align="absmiddle" /> Quick Start

1. Click **Open** and choose a video file.
2. Drag the divider to compare presets (hold `Space` to peek at the original).
3. Click **Verify 5s** to preview a short clip and check estimated file size.
4. Click **Add to Batch**, pick your output folder, and click **Start Batch**.

---

## License

MIT License · [Anime4K shader license](shaders/LICENSE-Anime4K.txt) · [Windows notices](WINDOWS.md)
