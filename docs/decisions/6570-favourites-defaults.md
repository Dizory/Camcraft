# #6570: favourites and the default of the machine library

Decided by: worker, from the owner decisions of 16 Dec 2026 (4: no MCP tool in this slice) and the plan, slice 6.

- **Chosen:** the marks are four keys of the per-user `prefs.json` (`favoriteMachines`, `defaultMachine`, `favoritePosts`, `defaultPost`), each written only when it holds something. An id is the machine's mount path. A blank or repeated id is dropped when the file is read; an id that names nothing stays, so a file that comes back brings its star back. The Post library takes the two post keys in the next slice.
- **Chosen:** the star is a cell in the row (pointer only: the row stays the one Tab stop) and a button in the detail card ("Add to favourites" / "Remove from favourites"), which is the keyboard's way. The Favourites segment is the second source segment; the other segments move one place.
- **Chosen:** "Set as default" is a footer button next to the file actions. It marks the machine and changes no setup. The rule "a new setup takes the default" is not in this slice (it changes which machine writes a program: plan section 5).
- **State word:** "refused", then "in use", then "default", then "this session". One word for each row. A default that names no machine of the catalogue shows as "default missing" in the count line.
- **Star artwork:** no star glyph is in the kit's icon set, so `star` and `star_filled` are our own masters under kit icon names (`layout/kit_icons.rs`), painted by the kit's icon painter (kit gap G2 of the plan).
- **Dropped:** a star sort that is a column of its own in the table menu; the star column sorts like the others (favourites first).
- **MCP:** none. A follow-up issue "MCP: library favourites and defaults" is still to be filed.
