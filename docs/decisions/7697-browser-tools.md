## #7697 - The Browser keeps its "Project tools" rows until the tools window deletes a tool

**Decided:** no UI change in this branch. The Browser keeps its "Project tools" node and its one row
per tool (`crates/ui/src/egui_app/browser_tree.rs:189-207`: the node at `:192`, the row per tool at
`:205`), and each setup keeps its one-line "Tools in this setup" row (`browser_tree.rs:253`), which
the tester did not ask to remove. The release notes' gate was settled first, in the code, and the
tools window does not give all three accesses the Browser row gives: **delete is missing**.

**The gate, read in the code.** A click on a Browser tool row points the context panes at the tool
(`egui_app/browser_pane.rs:315-316` -> `actions::target`, `crates/ui/src/actions.rs:337-346` and
`:351`), so Properties shows that tool's page. The page is a read-only summary with the door "Edit
in tool library" (`tool_summary.rs:41-49`), "Edit tool shape" and `Delete`
(`tool_settings.rs:58-76`). Three accesses reach the user through that row:

1. **Open the tool's settings - yes, in the window.** A Document row's name opens the tool in the
   window's own editor (`tool_library_dialog/list.rs:291-296` sets `picked.edit`,
   `list.rs:266-267` calls `state.open_tool_in_library`), which builds the tool's draft
   (`state_tool_library_dialog.rs:247-260`). The window lists every document tool
   (`list_rows.rs:40-53` over `State::tool_names`, `state.rs:3498-3504`).
2. **Open the tool's settings in Properties - no.** No user action in the window module writes
   `UiTarget::Tool`. The one write there is `open_shape`'s guard
   (`tool_library_dialog/mod.rs:374-378`), which runs while the tool shape window opens and only when
   Properties already shows a *different* tool: Properties follows the window, it is not a way to ask
   for the tool's page. The doors run the other way (Properties -> window, `tool_summary.rs:41-49`).
3. **Edit - yes.** The editor's Tool, Recipes and Details tabs (`mod.rs:268-362`, the tabs at
   `:323-362`) hold the rows; one Apply queues the same commands as Properties' Apply
   (`mod.rs:181-203`, `apply_tool` at `:209-227`).
4. **Delete - no.** Every delete in the window is a component delete: "Delete from My library"
   (`tool_library_dialog/components.rs:37`, wired at `:222-231`) and "Delete from document"
   (`components.rs:42`, wired at `:311-319`), which queue `ComponentAction::DeleteFromLibrary` /
   `DeleteFromDocument` (confirmed in `delete_prompt.rs:27-39`). The module names no
   `CommandKind::DeleteTool`; a document tool's delete is queued only from Properties
   (`tool_settings.rs:71-74`) and from the Browser's right-click menu on a tool row
   (`fixture_menu.rs:134-141`, labelled at `:174`) - and that menu is part of the rows the issue
   would remove.

**Why it is a real loss, not only a formality.** After the section goes, a document tool's
Properties page is reachable only from the setup page's "Tools in this setup" table
(`tool_list_page.rs:225-227`), whose rows are the tools that setup's *operations* use
(`tool_list_page.rs:231-236`; with none it says "No operation in this setup uses a tool yet"). A
tool that no operation uses yet - the one just added, or the one an operation stopped using - would
have no door to `Delete` at all. The window still reaches it for open and edit; only delete does not.

**What was considered and dropped:** the issue's smaller step, one "Project tools" row with the count
that opens the tools window instead of one row per tool. Same gap: that row is a door to the window,
and the window cannot delete the tool or show it in Properties, so a tool no operation uses loses its
delete either way. It becomes the right step once a delete stands in the window.

**What unblocks the removal:** one delete in the tool editor - a button in the footer's
`Face::Tool` row (`tool_library_dialog/frame.rs:203-224`) that asks first in the `kit_prompt` way
`delete_prompt.rs:27-39` asks, then queues `CommandKind::DeleteTool`, the command Properties queues
today. Then the removal is `browser_tree.rs:189-207`, with a 15-tool test that the Browser builds no
row per tool and three expectations added by hand: `tests/setup_tree.rs:260`,
`tests/page_layout.rs:108`, `tests/structural.rs:118` (each names "Project tools"). No door to the
window itself is lost meanwhile: the View menu's "Tool library…" stands in the Browser
(`browser_pane.rs:185-188`).

**Cost to change:** none now - no code moved. After the delete lands, the Browser loses a shortcut to
a tool's Properties page (one click becomes: open the window, pick the tool), which is what the
tester asked for.
