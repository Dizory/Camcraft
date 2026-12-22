## #8127 - A Face refuses a stepover that its tool does not clear in one row

**Decided:** A Face with more than one row refuses a stepover that is wider than the width its tool cuts at the face. The text gives the stepover and the largest permitted value. An end mill clears its diameter. A bull-nose clears its flat: the diameter less two corner radii. A bull-nose with no flat (the corner radius is half the diameter) cannot face more than one row, and the text says which tool to use. The 2D Pocket and the Face use one refusal function (`face_rows::within_reach`). `face_to_size` uses the same limit. A saved Face with such a stepover reads Stale one time, so its old path does not post.

**Why:** Past the diameter a rib of full height stays. Between the flat and the diameter of a bull-nose a ridge up to the corner radius high stays above Cut Z, on a surface that the operation promises flat. #7115 already treats that ridge as a defect at the stock edge.

**One centred row:** a face that one row covers reads no stepover, so it still generates.

**Dropped:** The 2D Pocket limit (the diameter) for a bull-nose Face: it accepts ridges as high as the corner radius. A warning in place of a refusal: the Prime Directive refuses a wrong output. A new default stepover from the tool: the maintainer decides that. Until then a new Face with a 2 mm end mill refuses its default 3 mm and names 2.000 mm.

**Change later:** `face_stepover_limit` is the one place for the limit. The 2D Pocket still accepts a bull-nose stepover up to the diameter.
