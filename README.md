<div align="center">

<img src="assets/urushi.svg" width="76" height="76" alt="Urushi logo" />

# Urushi

**Preview Anime4K on your videos and save an enhanced copy.**<br>
Compare the picture before and after, then process one episode or a whole season.

[![Download Windows x64 ZIP](https://img.shields.io/badge/Download-Windows_x64_ZIP-74AAFF?style=for-the-badge)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip)
[![Set up macOS](https://img.shields.io/badge/macOS-Setup-ffffff?style=for-the-badge&logo=apple)](#macos-and-linux)
[![Set up Linux](https://img.shields.io/badge/Linux-Setup-FCC624?style=for-the-badge&logo=linux)](#macos-and-linux)
[![All downloads](https://img.shields.io/badge/All_downloads-303030?style=for-the-badge&logo=github)](https://github.com/Praveensenpai/urushi/releases/latest)

**Windows** · [Download the ZIP](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip), choose **Extract All**, then open **Urushi.exe**.

</div>

![Urushi showing the original frame on the left and an Anime4K preview on the right](assets/compare.png)

## Quick start

1. Click **Open** and choose a video. For your first try, leave the settings as they are.
2. Drag the white line across a face or a detailed background to compare the original on the left with the preview on the right.
3. Click **Verify 5s** to try a short clip and estimate the finished file size. **Five seconds is the length of the clip.** Processing it can take longer. Click **Cancel** or press **Esc** to stop.
4. Click **Add to Batch**, then open **Batch**. Use **Add Files** to include more episodes.
5. Check **Output Folder** and click **Start Batch** to save the full video.

By default, Urushi saves `Episode 01.urushi.mkv` beside `Episode 01.mkv`. Your original stays in place. The new file keeps the audio tracks, subtitles and attached fonts.

## Requirements

Urushi includes all six Anime4K HQ presets. Open **Preflight** to check that your computer is ready. The **mpv** player is optional and only needed for motion playback.

### Windows x64

1. **[Download Urushi for Windows x64 (.zip)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip)**.
2. Open your **Downloads** folder. Right-click `urushi-windows-x86_64.zip`, choose **Extract All**, then click **Extract**.
3. Open the extracted folder and double-click **Urushi.exe**. No installer is needed.

Keep `ffmpeg.exe` and `ffprobe.exe` in the same folder as `Urushi.exe`. Both are included. You need a graphics card that supports Vulkan and a current graphics driver.

<details>
<summary>How to check the unsigned Windows download</summary>

Download the [SHA-256 checksum](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-windows-x86_64.zip.sha256) and open it in a text editor. In the folder containing the ZIP, open PowerShell and run this command.

```powershell
Get-FileHash .\urushi-windows-x86_64.zip
```

Compare the letters and numbers under **Hash** with the checksum. Capitalization doesn't matter. If they differ, discard the ZIP and download it again.

</details>

### macOS and Linux

**1. Install the video tools** in Terminal.

- On **macOS**, install [Homebrew](https://brew.sh/) if needed, then run `brew install ffmpeg-full`.
- On **Arch Linux**, run `sudo pacman -S ffmpeg libplacebo vulkan-icd-loader`.
- **Other Linux distributions** need ffprobe, FFmpeg with libplacebo and libx265, and a Vulkan driver for the graphics card.

**2. Copy this line into Terminal and press Enter.** The installer picks the right download for Apple Silicon, Intel Macs or x86-64 Linux and checks the file before installing it.

```bash
curl -fsSL https://raw.githubusercontent.com/Praveensenpai/urushi/main/install.sh | bash
```

**3. Search for Urushi** in Spotlight on Mac or in your Linux applications menu.

<details>
<summary>Manual downloads and installer options</summary>

[![Apple Silicon](https://img.shields.io/badge/Mac-Apple_Silicon-74AAFF?style=for-the-badge&logo=apple)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-macos-arm64.tar.gz)
[![Intel Mac](https://img.shields.io/badge/Mac-Intel-74AAFF?style=for-the-badge&logo=apple)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-macos-x86_64.tar.gz)
[![Linux x86_64](https://img.shields.io/badge/Linux-x86__64-FCC624?style=for-the-badge&logo=linux)](https://github.com/Praveensenpai/urushi/releases/latest/download/urushi-x86_64-linux.tar.gz)

Extract the archive and run `./urushi` from the extracted folder. The installer also creates a launcher and places the executable in `~/.local/bin`. It accepts `--dir PATH`, `--version vX.Y.Z` and `--no-app`.

</details>

## Adjust the picture

| What you want to do | What to click |
| --- | --- |
| Try a different look | Open **Inspector** and switch between the six presets on the same frame. |
| See both pictures in full | Choose **Side-by-Side**. In **Split**, hold **Space** to see the original. |
| Inspect a corner | Choose **200%** or **400%**, then drag the picture. Double-click to center it or choose **Fit** to see the whole frame. |
| Keep the original dimensions | Choose **Source**. You can also choose **1080p**, **1440p** or **2160p**. |
| Try a smaller file | Choose **CRF 16**. **CRF 14** usually keeps more detail and takes more space. Run **Verify 5s** again to compare. |

<details>
<summary>See side-by-side comparison, zoom, sample results, Batch and Preflight</summary>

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

**Live Preset** shows a preview. **Baked Sample** shows the actual result of **Verify 5s**. Move the timeline back inside the tested clip to see it again. Changing the video, preset, resolution or quality clears the sample.

</details>

<details>
<summary>What if a file with the same name already exists?</summary>

Leave **Skip if done** on to protect existing files. Urushi checks the format, dimensions, duration and track counts. It can't tell which preset made the file.

If the check fails, choose another **Output Folder** and click **Retry**. Only select **Overwrite** if you want to replace an existing output.

</details>

<details>
<summary>What if Preflight says something is missing?</summary>

Open **Preflight** and check the failed row. On Windows, make sure you extracted the entire ZIP. On Mac, if Urushi can't find [Homebrew’s full FFmpeg](https://formulae.brew.sh/formula/ffmpeg-full), quit Urushi and launch it from Terminal with this command.

```bash
PATH="$(brew --prefix ffmpeg-full)/bin:$PATH" "$HOME/.local/bin/urushi"
```

After fixing a missing tool or updating your graphics driver, click **Re-run Probe**. An mpv warning alone won't prevent saving videos.

</details>

<details>
<summary>Video format, terminal commands and building from source</summary>

Urushi saves 10-bit HEVC video in an MKV file using libx265 with the slow preset. It copies audio, subtitles and attachments without re-encoding them.

Open a video, test five seconds at the one-minute mark, or print the startup checks as JSON.

```bash
urushi --file episode.mkv
urushi --file episode.mkv --timestamp 60 --mode 1 --verify-sample 5
urushi --probe-json
```

To build with Rust, run these commands.

```bash
git clone https://github.com/Praveensenpai/urushi.git
cd urushi
cargo build --release
```

</details>

## License

Urushi uses the [MIT License](LICENSE). The [Anime4K shaders](shaders/LICENSE-Anime4K.txt) have their own license. The Windows ZIP includes unmodified GPLv3 FFmpeg tools from [Gyan’s 9.1 full build](https://github.com/GyanD/codexffmpeg/releases/tag/9.1). See the [Windows notices](WINDOWS.md) and [matching FFmpeg source](https://github.com/Praveensenpai/urushi/releases/latest/download/ffmpeg-9.1-source.tar.gz).
