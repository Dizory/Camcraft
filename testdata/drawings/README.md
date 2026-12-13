# Drawing Test Corpus

Clean-room DXF and SVG fixtures authored from public Autodesk ASCII DXF group
code specifications and W3C SVG 1.1 / Inkscape XML conventions (#5149). No
vendor or HSMWorks/Fusion material is included.

| File | Format / Dialect | Coverage |
|---|---|---|
| `acad_r12.dxf` | AutoCAD R12 (`AC1009`) | Header + `LINE`, `ARC`, `CIRCLE` |
| `acad_r2000.dxf` | AutoCAD R2000 (`AC1015`) | Header `$INSUNITS` + `LWPOLYLINE` |
| `acad_r2013.dxf` | AutoCAD R2013 (`AC1027`) | Header `$INSUNITS` + `LWPOLYLINE` + `CIRCLE` |
| `inventor_blocks.dxf` | `BLOCKS` / `INSERT` | Block definition + `INSERT` placement |
| `librecad_plate.dxf` | LibreCAD-style DXF | Layers, `$INSUNITS`, `LINE`, `ARC`, `CIRCLE`, `LWPOLYLINE` |
| `inkscape_plate.svg` | Inkscape SVG | `inkscape:label`, `viewBox`, `mm`, `transform`, `path` (arc + cubic bezier), `<use>` |
