---
name: app-design
description: Pinned Urushi desktop styling based on the user-provided ArtCraft Studio reference.
---

# Urushi desktop design

Use the ArtCraft Studio home screen supplied by the user as the reference for borders, buttons, icon treatment and typography. Keep the Urushi workspace, comparison tools and fixed navigation. The reference colors were sampled from the screenshot. The measurements below are logical pixels for the native Slint window.

## Palette

| Role | Value |
| --- | --- |
| Workspace | #121316 |
| Header and recessed areas | #101014 |
| Panels | #1E1F22 |
| Hover | #2C2D30 |
| Dividers | #353639 |
| Control outlines | #404043 |
| Headings and active tab | #F2F1EE |
| Body and metadata | #B3B2B1 |
| Secondary labels | #AFAFAE |
| Primary button | #FFFFFF |
| Button text and viewer | #070707 |
| Overlay | #101014F2 |
| Selected value, time and focus | #74AAFF |
| Selected fill and border | #24324C, #3B6191 |
| Batch and layers | #D8B4FE on #3A294C |
| Diagnostics and success | #59D9D2 on #1C3D3C |
| Warnings and failures | #FFA5CF on #47263A |

## App icon

Use `assets/urushi.svg` for the header, window, Linux launcher and README. The blue U wraps around an off-white play triangle. A teal cut separates the tip of the right stroke. Keep the header icon at 32 logical pixels and use the matching multi-size `assets/urushi.icns` in the macOS bundle. Embed the matching multi-size `assets/urushi.ico` in the Windows executable.

## Components

- Use 1 px borders and 3 px corners on controls. Panels have 4 px corners. Square accent tiles carry 16 to 24 px outline icons. Keep playback knobs circular. Avoid shadows and gradients.
- Keep the header darker than the workspace. Anchor Compare, Batch and Preflight in the center with equal slots. Mark the current tab in off-white with dark text. Elide long filenames before they reach the tabs.
- Use the system sans-serif family for content, 12 to 14 px for controls and body text, 16 to 18 px for panel titles and 28 to 32 px for empty states. Use a system monospace face at 11 to 12 px with 1 to 2 px tracking for short section labels. Use bold tracked text on primary buttons.
- Keep the canvas clear of large banners. Group comparison buttons in a single outlined toolbar. Use white primary actions, transparent outlined secondary controls and blue selected options. Pair state color with labels or icons. Use visible keyboard focus.
- Use 4, 6 or 8 px gaps inside a control group. Use 10 to 16 px gaps between panels and 12 to 24 px padding. Keep tap targets at least 24 px high. Keep the inspector footer visible as its body scrolls. Below 1000 px, show the inspector on demand and keep Open available.
- At 200% and 400%, show a hand cursor and a short “Drag to pan” hint until the image moves. Both layers share the same position. Reserve the white divider for changing the split. Double-click the image to recenter or use Fit to reset the view.
- Keep sample progress above the workspace. When the timeline is hidden, put Cancel beside the progress bar. Flag conflicting output paths in pink and explain how to resolve them in the queue footer.
- Keep native window controls. All displayed controls must perform an Urushi action.
