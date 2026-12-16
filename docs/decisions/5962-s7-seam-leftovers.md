# 5962 slice 7: form seam leftovers

Issue #5962, slice 7.

## Chosen

- `button_enabled_fill` (a plain egui button with a hand-set fill) is now
  `button_next_step`. It takes the kit primary button while the step is the
  next one, and the plain kit button otherwise. The kit sets the ink on the
  fill, so the #5546 contrast pin (`the_new_blank_label_reads_at_the_body_tier_on_its_fill`)
  holds with no local on-accent colour.
- The eight `op_tab_*` / `font_op_tab` theme tokens are removed. No code reads
  them since slice 5. Their keys go to `RETIRED_GEOM_NAMES`: an old theme file
  that has them still loads, and the keys are ignored.
- The `Icon::Sec*` glyphs stay. The owner has an open question whether the
  section tabs get small icons back. Removing the masters would make that
  harder, and they cost no runtime.

## Dropped

- `list_row` stays a plain label. It carries rich text (colour, weak, strong)
  from many callers, and the kit has no read-only row part.
- `choice_button_enabled`, `radio_value`, `text_field` and `button_sized`
  stay plain egui for now. The first sits inside an egui combo popup, the
  others have no kit part of the same shape (no kit radio, the kit button
  has no fixed-size form). Named as kit gaps for #6159.
- The fields seam files (`fields*.rs`) and `op_page/header.rs`: not touched.
  The commit policy (#5038) and the number rounding rules stay as they are.
