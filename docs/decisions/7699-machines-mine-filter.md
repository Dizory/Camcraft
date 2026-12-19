# 7699 - the Machines library opens on the user's own machines

## #7699 - the Library page of the Machines window starts on "Mine"

**What was decided.** The Library page of the Machines window opens on the
source "Mine" when the user has at least one machine file of their own, and
on "All" when they have none (so the page is never empty). The choice is
made from the catalogue that the page has just read, in the machines page
itself (`rows::start_source`, called from `library::show` when the page
comes to the front); the shared `Browse` of `library_view` keeps "All" for
the library windows that do not ask, so its default is unchanged.

A source filter no longer hides the machine that the setup uses
(`rows::build`): that machine keeps its row under every source, with its
"in use" state word, and it stays the selection. So a setup on a shipped
machine opens its Library on "Mine" with the shipped machine in view beside
the user's own files, instead of an empty-looking page.

**Why.** A shop adds a machine file rarely and uses its own machines daily,
so "All" filled the page with shipped machines the shop never touches
(issue #7699). The filter is per page and needs no preference: the catalogue
already answers whether the user has a machine file of their own, so the
start value is read, not stored. Keeping the machine in use visible is the
least surprising answer to the case that the issue asks to check: "Mine"
must not silently hide the machine that the setups are cutting with, and
`drop_hidden` would otherwise drop the selection and leave the primary
action with no target, which reads as "the operation lost its machine".

**What was considered and dropped.**

- Making "All" the second segment, or changing `Browse`'s default source:
  dropped. `Browse` is shared with the later Post-process library page, and
  the issue asks for the machines page only.
- Storing the last filter choice across sessions (a preference, so a user
  who picks "Shipped" keeps it): dropped. The issue states that the app does
  not store the last choice today, and a preference file is more than this
  default needs. The filter is set each time the Library page comes to the
  front, so a pick the user makes lasts while the page stays in front.
- Making a search keep the machine in use visible too: dropped. A search is
  an explicit act on words the user typed, the shipped behaviour hides by
  it (`a_hidden_selection_is_dropped_and_its_actions_shut`), and only the
  source segment is a default that the app chooses for the user.
- Starting on "Mine" even with no machine file of the user's own (an empty
  page that teaches the filter): dropped as the issue asks - an empty first
  page is a bad first impression of the catalogue.
- Counting only the user folder and not the session files: dropped. "Mine"
  shows both (`MachineSource::File`), so the start value uses the same
  predicate as the filter and is never an empty page while a session file
  exists.

**What it would cost to change later.** Small. `rows::start_source` is one
function and the exception in `rows::build` is one condition; both are
covered by the three tests of `tests/machines_window/library_start.rs`. A
stored preference for the source would replace the call in `library::show`
with a read of that preference.
