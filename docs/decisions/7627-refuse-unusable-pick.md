## #7627 - Refuse at the pick a feature that the operation kind cannot use

**Decided.** One shared check, `operation::feature_kind_refusal`
(`crates/app/src/operation/picks/kind_door.rs`), now runs in
`SetOperationGeometry::build`. The viewport pick, the MCP
`set_operation_geometry` and `pick_in_box` all go through that command,
so all of them refuse a feature the kind cannot use at the pick. The MCP
door (`mcp::pick::kind_door`) only calls the same function, so the tool
error keeps its text without the command's "invalid parameters:" prefix.

- Drill, Bore and Thread refuse a flat face (`FeatureSel::Face`) and a
  point (`FeatureSel::Vertex`). The refusal names the pick and says what
  to pick instead ("pick a round wall or a round edge, or use Detect
  holes"). Their hole list comes from Detect holes or a hole pick. The
  picks of the selection never feed it (`material_of` reads only the
  entity), so a flat face or a point could never be machined.
- The rules that were MCP-only before (Multi-axis Contour, Rotary Flow and
  Rotary Guided take edge chains only; a region kind refuses a point) are
  now in the same function and reach the viewport too.

**Scope.** The issue asks for each operation kind. A table of the usable
feature types for each of the about 50 kinds is a design task of its own,
and many kinds have no clear answer from the code today. This PR fixes
Drill and Bore (the pin that "Done means" names) and Thread, in the shared
path, so a new kind is one more arm. The other kinds, the check for a
curved face that is not a cylinder or an edge chain that is not a circle,
and the viewport pick filter are in #7644.

**Dropped.**
- A check in the UI only (`state_geometry_pick.rs`): MCP would differ
  from the viewport again.
- Refusing a `Patch` that is not a cylinder for the hole kinds: this needs
  the patch triangles and `classify_patch` in `valid_pick`, more than this
  issue needs. It is in #7644.

**Cost to change.** Low: one function with one arm for each family of
kinds, and its unit tests next to it.
