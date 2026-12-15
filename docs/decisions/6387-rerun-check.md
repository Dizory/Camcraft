## #6387 - "check to rerun" is proven by a recomputed stamp, not by a second stored stamp

**Decided.** A new edit state `RerunCheck` reads when an operation is stale
and ONLY its program-ahead term moved. The proof is a recomputation: this
thread remembers, for each stamp it computed, the program-ahead term that
went into it (`operation/rest_term.rs`). The edit state computes the stamp
again with the OLD term in place of the live one. If that equals the stored
stamp, no other input moved. The stamp, the post gate and the project file
are not changed.

**Why.** A second stored stamp needs a new field on `Operation`, a project
format step and a new post clause: three safety-floor changes. The
recomputation reads the same stamp that the post reads. A missing or wrong
memory cannot give a false word: the check is an equality, so every doubt
reads `Regenerate`, the stricter word. `RerunCheck` blocks the post exactly
as `Regenerate` does, and the row action is the same regenerate.

**Words.** "Check to rerun" says only what is proven: the earlier
operations changed, and the stock check is out of date. It does not say
that the path is valid, because a rest-machining operation reads the
program ahead for its path too.

**Dropped.**
- A stored verification stamp (new field, format step, new post clause).
- A "path still valid" claim. No fact proves it for every operation kind.
- A process-wide memory: the world is not shared across threads, and a
  thread-local needs no lock.

**Cost to change.** A project that is reopened on a new thread reads
`Regenerate` until its stamps are computed once again (a stamp that reads
current notes its term at the first read). The memory restarts after 4096
stamps and then reads `Regenerate` for older ones.
