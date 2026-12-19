# Media Shot List: fluid_em_waves_widget

Capture plan for `c0007-media` (two Portable Network Graphics (PNG) files per preset) and `c0008-readme` (animated Graphics Interchange Format (GIF) clips for both modes). Under `--frames` the app advances exactly one step per frame, so the step counts below are machine-independent; they were chosen by eye on the release build (fluid) or kept from the Medium-tier arrival estimates in `docs/PRESETS.md` (EM).

## 1. Static Preset Screenshots (`docs/media/*.png`)

Command: `uv run python scripts/capture.py` (all presets, both variants). Variants: `<id>.png` is the compact window in the dark theme; `<id>_light.png` is the expanded window in the light theme (`--theme light --expanded`). `--smoke` adds a step-1 capture and fails if the image did not change (used by CI).

| File | Preset ID | Mode | Tier (Grid) | Steps | Colormap | Expected Visual Feature |
|---|---|---|---|---|---|---|
| `von_karman.png` | `von_karman` | Fluid | Med (256 x 256) | 2600 | Viridis | Dye splits around dark slate cylinder, shedding alternating Karman vortices |
| `jet.png` | `jet` | Fluid | Med (256 x 256) | 1700 | Viridis | Mushroom-head vortex dipole crossing mid-canvas with shear-layer roll-up |
| `two_vortices.png` | `two_vortices` | Fluid | Med (256 x 256) | 600 | Viridis | Two bright co-rotating cores stretching spiral filaments into merger |
| `lid_cavity.png` | `lid_cavity` | Fluid | Med (256 x 256) | 3600 | Viridis | Primary clockwise circulation and lower corner eddies in closed box |
| `double_slit.png` | `double_slit` | Electromagnetic (EM) | Med (512 x 512) | 830 | Berlin | Crisp hyperbolic interference fringes radiating above hatched PEC barrier |
| `convex_lens.png` | `convex_lens` | EM | Med (512 x 512) | 600 | Berlin | Curved wavefronts converging through tinted dielectric lens to focal spot |
| `waveguide_bend.png` | `waveguide_bend` | EM | Med (512 x 512) | 860 | Berlin | Guided wave turning cleanly around 45-degree mitered metallic corner |
| `corner_reflector.png` | `corner_reflector` | EM | Med (512 x 512) | 440 | Berlin | Modulated circular pulse striking orthogonal PEC mirrors for retro-reflection |
| `phased_array.png` | `phased_array` | EM | Med (512 x 512) | 900 | Berlin | Directional beam steered ~20 degrees upward from 4 separated coherent sources |

*PEC: Perfect Electric Conductor.*

## 2. Animated README Clips (`docs/media/*.gif`)

Target: 360 x 360 pixels (Compact window), 20 Frames Per Second (FPS) playback, 3 to 4 s loop (60 to 80 frames captured at 4x speed), < 2 MB each.

Reproduce both clips with `uv run python scripts/capture_gifs.py`. The script captures the listed deterministic step strides, then uses the FFmpeg executable on `PATH` to encode the GIFs. No Python package is added.

| File | Preset ID | Mode | Tier (Grid) | Capture Window | Colormap | Action Demonstrated |
|---|---|---|---|---|---|---|
| `fluid_demo.gif` | `von_karman` | Fluid | Med (256 x 256) | Steps 350 to 666 (step stride 4) | Viridis | Steady vortex shedding behind the cylinder |
| `em_demo.gif` | `double_slit` | EM | Med (512 x 512) | Steps 550 to 865 (step stride 5) | Berlin | Travelling plane wave diffracting into moving interference fringes |
