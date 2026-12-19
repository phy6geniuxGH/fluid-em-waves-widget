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
| Animated 150 ms top-bar fade and 600 ms cursor pill (`f=` / `r=`) on scroll | c | S | medium | UX polish (`docs/UX.md` sections 1 & 2); MVP shows instant pop |
| Touch long-press 350 ms circular progress ring around finger | c | S | high | UX polish (`docs/UX.md` conflict #6); makes touch right-drag discoverable without text |
| EM point-source vector markers (5 px solid/dashed ring for sine/pulse + hover halo) | c | S | high | UX polish (`docs/UX.md` section 4); makes 14 px source drag/scroll targets visible |
| Visual brush-radius preview ring on canvas hover and scroll | c | S | medium | UX polish (`docs/UX.md` section 3); immediate spatial feedback for brush size |
