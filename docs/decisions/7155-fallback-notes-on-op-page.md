## #7155 - show the Adaptive ring-fallback notes the warning points to

**Decided:** the op page's status details list each toolpath note that
`machining2d::rings_fallbacks` counts (2D notes and the 3D `Z <level>:`
notes), one `warning:` line each, under the "Adaptive fell back to Offset
rings ... the notes name each one and why" warning. The selection reuses
the counter of the warning (`entry_status_lines` asks
`rings_fallbacks` per note), so the lines shown are exactly the notes
that the warning counts. The warning text, the toolpaths and the posts do
not change. The 3D guide now says where the notes are.

**Why:** the warning sends the user to notes that only MCP and the script
API showed. The status details already carry the pass-start and top-stock
notes in the same form, so this is the smallest change that meets the
issue's "Done means" and keeps one counting rule for the warning and its
notes.

**Dropped:** a separate notes list in the Issues card or the bottom panel
(a new surface for one kind of note; the op page is where the warning is
read); rewording the warning to quote the notes inline (the warning is
shared with MCP and the script API, and one fallback per area would make
it long).

**Cost to change later:** low. One arm in `entry_status_lines`; a later
general "path notes" panel can take these lines over and drop the arm.
