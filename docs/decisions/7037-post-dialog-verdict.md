## #7037 - the Post dialog says Ready only after verification passed

**Decided.** Both tabs of the Post dialog show one verification line:
"Verification: passed", "not run" or "failed", with each cause. The line
reads the post's own functions (`posting::program_ops`,
`posting::verification_report`) and the per-operation state
(`OperationState`). A row says Ready only when the line says passed. Until
then a current path says Generated. A program finding is shown as a
program line. It is not copied onto an operation without evidence: an
operation row says Post refused, Failed or Blocked only when its own state
says so.

**Why.** The old Status cell read the generation status only. A current
path with a warning that stops the post still read Ready. The hold is
unchanged: this change reads it and never lifts it.

**Dropped.** A new cached gate result in `State`: the Checks rows' key
(`checks_cache::Key`) already says when inputs move, so the dialog keeps
its reading under that key. Showing the Issues rows: they mix operation and
program rows, and the hold's own reads are the one source.

**Cost to change.** Small: one module (`post_verdict.rs`) and the word map
`status_word`.
