## #7820 - A swallowed onCommand record must not move the program

**Decided.** When `onCommand` returns false, the engine counts the record, writes nothing for it, pushes a named warning, and leaves the position at the last written point. The app (`post_script_body_with`, per-mount and per-operation posts, and a document preview) returns `post blocked - onCommand swallowed N record(s): the program is incomplete and was not written` and writes no file. The `post` CLI does the same and exits non-zero, unless `--allow-swallowed` is set. That flag writes the partial program and still does not advance the position. Other warnings stay non-fatal on the CLI.

**Why.** A custom post that drops a retract was posting the next move from the dropped point, so a control can rapid through the cut. The old chain test locked that start. The app and the CLI both treated `swallowed > 0` as success.

**Dropped.** Keeping the partial program and only warning. The hole is still in the file. Making every warning fatal on the CLI. Coolant-only filtering stays available through the named flag. Refusing inside `engine::run` itself. The trace test still needs `Ok` with a `(no output)` block.

**Cost to change.** Local to the post engine's move and cycle arms, the three app write paths, the document preview, and the `post` binary. A post that returns false from `onCommand` and relied on the next move starting at the swallowed end has to change.
