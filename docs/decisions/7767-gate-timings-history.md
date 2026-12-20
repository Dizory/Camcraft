## #7767 - The post-merge gate keeps its step timings on each runner

**Decided.** `post-merge.yml` keeps `timings.tsv` in
`$HOME/camcraft-gate-history/runner-<runner name>/`. It copies the file to
`gate-logs/batch-00000000-000000/` before the gate. After the gate it merges
the new rows into the file. A step that ran replaces its earlier row and its
earlier shard rows. The file has 5000 rows at most.

**Why.** The checkout removes `gate-logs/`. Thus the gate always used the plan
order and made no shards. The seed directory needs no change of `xtask`: the
gate reads the newest `batch-*` timings, and the stamp of the seed is the
oldest. A runner runs one job at a time, so one file for each runner has one
writer.

**Dropped.** `clean: false` on the checkout keeps other files of an earlier
run. An Actions cache or artifact needs more steps and network time. A change
of `xtask` to read a path from the environment is a process change. One file
for each host needs a lock.

**Cost to change.** Remove the two steps. The files on the runners have no
other reader.
