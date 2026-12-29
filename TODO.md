# Urushi TODO

Pending feature tasks for future sessions.

## Completed

- [x] **Optional 60 fps interpolation (RIFE)** (released in `v0.3.0-beta.1`)
  - Optional **Output FPS** selector in the Inspector (`Source` default, `48 fps`, `60 fps`) and `--fps source|48|60`.
  - Uses `rife-ncnn-vulkan` (`rife-v4*` models) with scene-cut gating — no `ffmpeg minterpolate`.
  - Pipeline: continuous decode -> chunked RIFE -> Anime4K HQ shaders -> `libx265 -preset slow -pix_fmt yuv420p10le`, preserving audio, subtitles, and attachments.
  - Optional `rife` check in Preflight (warns only when missing; blocks only 48/60 fps actions).
  - Verified live on `60 fps` 2s anime sample spanning hard cut and mouth/bubble motion; `CODEBASE.md` and `README.md` synced.
