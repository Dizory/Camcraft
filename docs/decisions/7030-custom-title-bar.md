## #7030 - A custom title bar and multi-document application bar

CamCraft will implement the enhancement in one draft PR with six logical
commits. The final row will contain Home, File, Save, Undo, Redo, document
tabs, `+`, Update, Donate, Discord, Assistant, Settings, Help, Report, the
version, and the Windows caption controls. Home and `+` will both open the
Start page. Help will contain the CamCraft website link.

The first commit adds a platform-independent title-bar contract to
`camcraft-ui-kit`. Later commits add the Windows native frame, document
slots, tab strip, application bar, and the remaining links and records.
The active document stays directly in `State`. Inactive documents move into
slots, and switching moves a slot into the active fields instead of cloning
a Flecs world or history.

The title-bar primitives adapt the generic parts of SolidCraft
`window_chrome.rs` and `window_chrome/caption.rs` at
`f6c96216790db2919f160f531981975550bf5c6c`. The maintainer recorded permission
to use the SolidCraft UI, and SolidCraft licenses these files under MIT OR
Apache-2.0. CamCraft selects Apache-2.0 for the copied primitives. No
SolidCraft branding, artwork, theme, icon, native frame, or complete app-bar
UI is copied by this first commit.

One PR was chosen instead of six stacked PRs because all six stages form one
feature and need end-to-end validation. Six logical commits preserve review
checkpoints without repeated PR refreshes. Focused tests run after each
commit. The final head gets one quick gate and one light gate.

Alternative considered and dropped:

- Six stacked PRs. This adds repeated retargeting, refreshes, reviews, and
  conflict risk while every later PR depends on the same foundation.
- A direct port of the full SolidCraft UI kit. That would bring unrelated
  state, themes, branding assumptions, and a large dependency graph.
- Opening a blank project directly from `+`. The agreed behavior follows
  SolidCraft: `+` and Home open the Start page.

If the single-PR diff becomes unsafe to review, split the document lifecycle
from the visual application-bar work only after the active-document ownership
contract is stable. A later platform choice can replace the rendering layer,
but the document ownership and unsaved-work tests must remain.
