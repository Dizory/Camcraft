# 5868: Native solid importer build cost in `camcraft-geometry`

Date: 2026-12-13
Issue: #5868

## Measurements (Windows x86_64, `-j 4`, `CAMCRAFT_NO_SCCACHE=1`)

| Target | Mode | Wall time | Result |
|---|---|---:|---|
| `cargo test -j 4 -p camcraft-geometry --lib geo2d` | Cold (builds `solidcore-*`, `camcraft-kernel`, `camcraft-geometry`) | ~372 s | 40 passed, 0 failed |
| `cargo test -j 4 -p camcraft-geometry --lib geo2d` | Warm | 0.89 s | 40 passed, 0 failed |
| `cargo test -j 4 -p camcraft-gcode --lib` | Warm `geometry`, cold `cl` + `gcode` | 8.63 s | 4 passed, 0 failed |

## Decision

**Keep the current `camcraft-geometry` -> `camcraft-kernel` dependency as-is for now.**

- Warm incremental iterations (`0.89 s` for `geo2d`, `8.63 s` for `gcode`) are already fast because `solidcore-*` and `camcraft-kernel` are only compiled once per target directory.
- Extracting an optional-reader or importer-adapter crate would add workspace/feature-matrix complexity (affecting `camcraft-geometry`, `camcraft-kernel`, `camcraft-app`, and wasm/native feature gates) without improving warm incremental test times.
