## #7115 - A bull-nose Face runs its corner radius past each free edge

**Decided:** The first and the last row of a bull-nose Face run the cutter edge one corner radius past the Y edge of the area. The flat of the cutter then reaches the edge and no ridge stays. Each edge is decided on its own. An edge with something beside it keeps the tangent row of before. "Something" is: the far side of an open boundary or an exclude boundary, a part or a fixture that the cutter, the shank or the holder would meet, or a "Do not touch" item. The app reads the edges (`face_beside::edge_over`) and gives the planner the overrun of each edge (`FaceParams::edge_over`). A square cutter and a ball nose do not change.

**Why:** The overrun moves the cutter sideways. Beside a wall it would cut the wall. The gouge check, or the fixture check, then refuses a program that was legal. At an open boundary with no material beyond it, no check names the crossing. If the outline of the standing material cannot be read, no edge gets the overrun.

**Dropped:** One more row at the stock edge: it costs a pass for a ridge as wide as the corner radius. An inset from the corner radius alone, on the two edges: it cuts a wall that stands on one edge. A refusal at a wall: the tangent row is correct there, because the corner radius leaves its fillet at the foot of the wall.

**Change later:** An area that one centred pass covers with the full diameter keeps the one pass. A ridge as wide as the corner radius can stay there when the area is wider than the flat and only one edge is free.
