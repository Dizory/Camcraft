## #7292 - Doosan DNM coolant words: M07 is through-spindle coolant, M88 is spindle low clamp

**Decided:** The two Doosan DNM machine files state the DN Solutions Operation
Manual MV0009OPE241 Part 5 M-code table (printed pp. 174-175): M07 = THROUGH
THE SPINDLE COOLANT ON, M08 = flood on, M09 = coolant off, M12 = shower on,
M88 = SPINDLE LOW CLAMP. Both files
(`assets/machines/doosan-dnm.mch`, `assets/machines/doosan-dnm-3axis.mch`) now
carry:

    { "name": "Flood",       "mCode": "M8"  }
    { "name": "Through-tool","mCode": "M07" }
    { "name": "Mist" }

`Mist` rides codeless on purpose, because the table lists no mist code: a mist
ask on these machines is refused by name instead of posting a wrong word.

`assets/posts/doosan-dnm.cps` stops pairing the pump-off word with a literal.
`coolantThroughWord()` resolves the machine's own through-tool word the way
`coolantFor` already resolves it, and the section end writes M89 only when that
word really is M88 *and* the section started it. For the shipped Doosan files
it is M07, so a through-tool section is M07 on and M09 off. The post's header
and coolant comment block now cite the Part 5 table (printed pp. 174-175) and
state why M88 is never a coolant word here.

Tests: `doosan_dnm_through_spindle_coolant_modes` now asserts M07 on, no M88,
no M89, M9 off; a new pin
`machine::shipped_inventory::every_doosan_dnm_file_states_the_manuals_coolant_words`
asserts both `.mch` files' coolant list is exactly
`[("Flood","M8"),("Through-tool","M07"),("Mist","")]`, so setting M88 back
fails.

**Why:** a safety defect, not a wording one. The files said M88 meant
through-spindle coolant, so a through-tool ask posted M88, and on a real DNM
M88 clamps the spindle low while the program believes coolant is flowing. The
manual is the authority (`assets/AGENTS.md`: the machine is truth, from its own
manual) and the two earlier readings of it - "M07 is mist" and "M88 is TSC" -
are what the disputed header cited. Nothing in this change moves a golden: the
shipped Doosan goldens ask for flood (M8/M9) only, and they still post
byte-identical. Only these two `.mch` files use this post; `millturn.mch` and
`tormach-1500mx.mch` keep their own M88 / M207 through-spindle words, which are
correct for those controls, and the Carvera files keep M7 meaning air.

**Considered and dropped:**

- **Map Mist to M12 (shower).** Dropped. M12 turns the shower on, a different
  function from mist, and the table gives no mist word at all. Posting a shower
  word for a mist ask would repeat the same class of error in a smaller place.
  Codeless `Mist` is legal in this grammar (`assets/machines/AGENTS.md`: "a
  named option with no code rides CODELESS, and a post that cannot find the code
  stays silent rather than invent M8"), so the ask is refused by name - visible
  to the operator - instead of guessed.
- **A per-machine `mCodeOff` schema key.** Dropped. It would let a file state
  its own stop pair, which is the honest general fix for controls that pair
  auxiliary pumps, but it is a schema change (`Coolant`, the machine editor, the
  script mirror, the validator) for one post's one word, and the stop pair is
  the fixed M9 everywhere else. This change keeps the post's off-word derived
  from data the schema already carries. If a second machine needs its own
  pump-off pair, that key is the change to make, and the post hook is already
  this one function.
- **Leave M88 in the files and only reword the docs.** Dropped: the program
  text is what a DNM executes, so a corrected comment would leave the defect
  in the output.

**Known mismatch, left as it is:** the shared g-code readback still reads M7 as
mist-on and M88/M89 as through-spindle coolant on/off
(`crates/gcode/src/block_codes.rs:196-233`, and the explain table's
`M7: "MIST COOLANT ON"` in `crates/post/src/post/explain.rs:70`). That reading
is generic-control, not Doosan, and reading a posted Doosan program back would
describe its M07 as mist. It is out of scope here: the readback is shared with
every dialect and nothing in this issue posts a Doosan program back through it.
A Doosan-specific reading belongs in `explainWords`, as a separate change.

**Cost to change later:** low. Two `.mch` lines per file, one helper and one
condition in `doosan-dnm.cps`, and two tests. A future per-machine `mCodeOff`
key replaces the helper's body and re-points the one condition.
