## #6570 - Machines window: the Library page on the kit

**Decided.** The Machines window has two pages, "This setup" and "Library",
in the kit's `PageSwitch`. The Library page is built from kit controls:
search box, source segments, a grouped and sorted table, a detail card with
sections, and a footer with the actions. The parts that the Post process
window can also use are in a new module, `library_view` (header, split, table
with fixed heads, column sort, open groups). The "This setup" page keeps its
content; a later slice converts it. The window opens on "This setup", because
each door to it asks for the machine of a setup. When no machine is selected,
the Library page selects and shows the machine in use.

**Commands.** None is new and none changed. "Use for <setup>" and a double
click queue `UseCatalogueMachine`, the setup list queues `ActivateSetup`, and
"Load other..." queues `LoadMachineDialog`. New, Duplicate and Edit open a
file draft, as before.

**Selection.** A row has the index of its machine in the catalogue, so a
sort or a search cannot move an action to a different machine. A selection
that the search, the source or a closed group hides is dropped. When the
catalogue is read again, the selection follows its machine by its source, not
by its place in the list. Before, it kept the place.

**Kind filter.** The kind drop-down is gone: the table has one group for each
kind, and "New..." lists the kinds. The group of the machine in use is open at
the start. A search or a source filter opens each group that has a hit.

**Order.** The list uses the kit's `natural_cmp`, as the tool library does,
and the pane's own copy is removed. The one difference: of two names with an
equal number, the one with fewer zeros stands first ("T7" before "T007"). No
shipped machine name has such a pair.

**Post column.** `MachineEntry` has a new field, `named_post`: the post that
the machine file names. It is for display. A mount judges the name as before.

**Frame cost.** The rows are built when an input changes: the catalogue (a new
`Arc`), the machine in use, the machines of the project, the search, the
source or the order. A still frame builds nothing.

**Dropped for this slice.** The star column, the Favourites segment and "Set
as default" have no data behind them yet, so the window does not show them.
The sort of `tool_library_dialog/list_sort.rs` stays where it is: a move now
would conflict with open work on that dialog.

**Dock tab.** The dock's Machines tab draws the same page in a stacked form
until a later slice removes it. A narrow tab shows the Name and State columns
only; the detail card states the rest.

**Cost to change.** Low. The page is one function over the catalogue, and the
words, sizes and columns are constants.
