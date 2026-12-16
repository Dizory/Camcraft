## #6302 slice G5 - radio buttons become kit segments or a kit dropdown

**Decided.** One seam helper, `kit_segments` (`layout/segments.rs`), draws
every choice that was a raw radio. It takes values, not indexes, and maps a
value to its option and back. Two to four short options draw as the kit
`segmented`. Long words, or a row where the segments do not fit, draw as
the kit dropdown. The owner decided the rule on 16 Dec 2026.

- Same values, order, defaults, commands and undo steps. The draft and
  commit behaviour of each page is unchanged: the helper writes the value
  only on a pick of a different, enabled option.
- A value that matches no option shows none as chosen and is never written
  by a draw. A click on the option already chosen changes nothing.
- A disabled option stays visible and shows its reason on hover (the
  helper has this; no page of this slice has a disabled option today).
- `radio_value` and `radio_pair` are removed. The dowel pair choice is
  shown only where the plate has dowel holes, as before.
- The screen order of the old `radio_pair` rows is kept (second option
  first): Right hand, Left hand; Equal, Decreasing; Cut-off piece, Chuck
  piece; Body judge: Spindle, Lathe.
- M3 and M4 (long words) are a dropdown, M3 first.

**Hover text.** The kit segment shows its own words on hover and takes a
reason only for a disabled option, so the per-option hover texts of the
old radios move: to the row label (Face direction), the label of the row
(Place by, Move, Primary), or the panel title (Measure). The text of the
Stock axis hint stays on its label.

**Group name.** Each segmented group has an accessible group node named
"`<row words>`, choose one", so the row's own label text stays unique.

**Dropped.** A per-option hover through a wrapper response: two tooltips
would show on one segment. A segmented control with the kit's own
fallback: it gives a dropdown without a name, so the helper decides the
fit itself and names the dropdown.

**Cost to change.** The look of each choice is one `Look` argument at its
call site.
