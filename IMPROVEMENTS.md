# Improvements

Ideas for later. Any agent may add one. Format: idea, track, effort (S small: under a day, M medium: a few days, L large: a week or more), value (low, medium, high), note. Claude Code promotes items that fit the targets and UI rules into `docs/PLAN.md`. A new dependency or a scope change needs Francis's OK.

| Idea | Track | Effort | Value | Note |
|---|---|---|---|---|
| GPU compute path (wgpu compute shaders) for larger grids | b | L | high | Backlog; new dependency |
| Recording and export (PNG sequence, GIF) | a | M | medium | Backlog |
| Python scripting console | b | L | medium | Backlog |
| Coupled fluid-EM (for example magnetohydrodynamics toy) | b | L | medium | Backlog; scope change |
| 3D modes | b | L | low | Backlog; scope change |
| Multigrid pressure projection for smooth residuals at fixed frame budget | b | L | high | Compare with 100 red-black sweeps on PT-F04. Reusing previous pressure increased mean divergence in the evolving cylinder test. |
| Animated 120 ms edge-peek slide and restore (UX.md section 1); MVP jumps instantly | a | S | low | Codex a0002 review Low; design adjustment for MVP |
