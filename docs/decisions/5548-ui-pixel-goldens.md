# 5548: UI pixel-golden snapshot lane cadence

## Decision
Run the UI pixel-golden snapshot lane (`crates/ui/tests/gpu_render.rs`) on each
post-merge run that touches `crates/ui/`, and regenerate
`crates/ui/tests/snapshots/` (`egui_app.png`, `egui_app_light.png`,
`egui_tool_editor.png`) after the revD UI stack lands.

## Rationale
- Running on every PR would slow down non-UI or minor UI PRs with GPU rendering
  overhead, while running only at release cut lets visual regressions accumulate
  across hundreds of commits.
- Post-merge UI runs catch drift promptly without blocking quick PR gates.
