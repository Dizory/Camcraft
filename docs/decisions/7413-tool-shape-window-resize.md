## #7413 - The tool shape window can be resized, and opens wide enough for the points table

**Decided.** The tool shape window ("Edit tool shape") is a resizable
window on the kit's card frame and title row (`kit_window::resizable_editor`).
It opens at 760 × 700 points at most (smaller when the screen or the room above the Issues card is smaller), and the
user can drag it down to 360 × 320 and up to the screen less a margin. The
Profile tab (Draw holder and Draw cutter) puts the controls (240 points)
beside the points table and side view when the body has at least 380
points left for them; in a narrower window the points and the view go
under the controls. The table fills its column; the side view fills the
column's width up to twice its old width and keeps its height. The holder
line (or the live refusal) moved from under the side view to under the
table, so that it stays in view on a 720-point screen. The notes wrap to
the window (as in the kit's other dialogs) instead of being cut with "...".
The size stays for the session in egui's memory under the window's id, as
egui keeps the size of every resizable window; nothing is written to disk,
because no other window of the app keeps its size across launches.

The SolidCraft kit has no resizable window: it is kit gap 2 of #6159
(https://github.com/NeoTech/Camcraft/issues/6159#issuecomment-7514722625).
This is the local workaround that `docs/ui/structure.md` section 5 asks
for ("A kit gap is on #6159 with a decision file"). The window is built in
`window_chrome::kit_resizable` (#4797: every window is built in
`window_chrome.rs`), on the kit's card frame in the kit's own window host;
`kit_window::resizable_editor` draws the kit title row and the body in it.
The window law test gains a needle for a kit window container
(`Surface::Window).window(`) made outside `window_chrome.rs`.

The window opens at the top of the screen and no lower than the bottom of
the view's room, which ends where the Issues card begins: the refusal word
in the window ("Refused - see Issues") points to that card, so the card
and its reason row stay in sight (#6300). On a 1280 × 720 screen with the
card open the window opens about 760 × 510; the user can drag it larger.

**Why.** At the fixed 560 points the right column had about 270 points, so
the kit grid cut most values ("1...", "8...") and the "Radius" heading,
and the kit scope cut each note with "...". The issue asks for a window the
user can resize, a default size where nothing is cut, one column when
narrow, and wrapped notes.

**Considered and dropped.**
- A wider fixed window (the kit `Window` with more cards): fixes the
  default size, but the issue asks for a resizable window, and the kit's
  `Window` is fixed-width (`resizable(false)`, min = max width). A kit
  change is an upstream SolidCraft change and a dependency bump.
- A plain `egui::Window` through `window_chrome`: resizable, but it drops
  the kit's title row and close button that #5958 moved the editors to.
- Growing the side view's height with its width: on a 720-point screen the
  view then pushed the holder line below the fold at the default size.
- Keeping the size on disk: no other window does; it can come with a
  general window-size setting if one is ever wanted.

**Cost to change later.** Low: the sizes are the `WINDOW` constant in
`tool_profile_page.rs`, and the one-column width is `POINTS_MIN_W`. The
machine editor still uses the fixed kit `editor`; it can move to
`resizable_editor` with its own sizes.
