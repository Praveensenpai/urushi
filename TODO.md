# Urushi TODO

Pending feature tasks for future sessions.

## Pending

- [ ] **Optional 60 fps interpolation (RIFE)**
  - Add an optional **Output FPS** selector in the Inspector (`Source` default, `48 fps`, `60 fps`).
  - Use `rife-ncnn-vulkan` (Vulkan / MoltenVK) with scene-cut detection — do **not** use `ffmpeg minterpolate`.
  - Pipeline: decode frames -> RIFE -> Anime4K HQ shaders -> `libx265 -preset slow -pix_fmt yuv420p10le`, preserving audio, subtitles, and attachments in sync.
  - Detect `rife-ncnn-vulkan` in Preflight (optional check; warn only if missing and user selects 48/60 fps).
  - Verify visually on real anime (checking linework, blinks, mouths, and fast cuts) and update `CODEBASE.md` + `README.md`.
