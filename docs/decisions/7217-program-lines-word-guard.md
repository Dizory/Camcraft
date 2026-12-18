## #7217 - the start/end-line guard is an allow-list of G-code words

**Decided:** the guard of the `programStartLines` / `programEndLines` post
options splits each line into RS-274 words (a letter and its number, after
the `( ... )` comments are removed) and passes a line only when each of its
words is on the allow-list:

- `N` with a number: a line number, it changes nothing;
- `G4`: dwell, it waits and does not move or change a modal state;
- an `M` word with a plain number that is not a program-flow, spindle or
  tool code. Refused: `M0`-`M6`, `M19` (spindle orient, it stops the
  spindle), `M61` (sets the current tool number without a change: the
  tool length and the tool the post tracks no longer agree), `M72`, `M73`
  (restore the saved modal state: units, distance mode, plane and feed
  mode can change under the post), `M30`, `M60` (stop or end), `M47`,
  `M96`-`M99`,
  `M198`, `M199` (jumps, repeats, sub-program and macro calls: they run code
  that the post does not see). The other M codes are the reason for the
  option: coolant, air, a camera, a builder's own output;
- `P`, `Q`, `L` with a number, only on a line that has `G4` or an allowed
  `M` word: the dwell time or the argument of the M code.

Each other letter, a letter without a number, a stray number, `#`, `[`,
`=`, `/`, `%` and an open comment is refused. `;` is not read as a
comment: a line with text after `;` is refused, a trailing `;` alone passes.

**Why:** review 6410635503 found that `N10G1X5` and `G1.` passed a regex
guard; the word reader closed that. Review 6414333564 then found that a
deny-list of words always misses the next word (`G51` scaling, `G16` polar,
`G65`/`G66` macro calls, `M97`/`M198` sub-program calls): each was posted
verbatim, and scaling or polar mode makes each later move cut in the wrong
place (Prime Directive). An allow-list closes the class: a word that no one
thought of is refused, not posted. Change request 6418765391 found that the
M side still let `M61 Q1` (set the current tool) pass; `M61` and the
modal-state restores `M72` / `M73` are now on the refused list, each pinned.
Refusing too much is safe; a refused line
names the word. Text after `;` is tested because a control or a DNC tool
that reads `;` as the end of a block would run it.

**Dropped:** a longer deny-list of G words (the class stays open: `G15`,
`G50.1`, `G68.2`, `G12.1` ...); allowing other G words such as `G9` or
`G61` (they are path-control state that the post tracks or writes); `F` as
an argument (it changes the modal feed); reading `;` as a comment
(controls read it in two ways); allowing `M30` / `M2` in the end lines (the
post writes its own program end after them).

**Cost to change later:** one list and one function in
`crates/post/src/post/program_lines.rs` and the cases of
`program_start_end_lines.rs`. A G word or an M code that a machine needs
can be added with a test that pins why it is safe.
