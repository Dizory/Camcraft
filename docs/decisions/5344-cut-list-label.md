## #5344 - The `cut-list` label names the next cut

**Decided.** The maintainer sets the label `cut-list` on each issue and pull
request of the next cut. The cut reads that label first. When at least one
item has the label, the cut list is exactly those items, and the release
session does not ask a dialog for each candidate. When no item has the label,
the old path stays: the agent proposes the candidates one time, in the
question dialog.

The rule is in `docs/process/release.md` **The cut list** and in the
`release-cut` skill, step 1. The cut line still applies: after the line, only
the maintainer adds an item.

**Why.** At the v0.29.0 cut, dialogs for the cut list and for a fork PR
(#5110) waited for the maintainer for up to 59 minutes (#5153, part 6). The
agent already reads labels; one label answers the question before the cut
starts, and the maintainer can set it at any time.

**Considered and dropped.**

- A new command `cargo xtask cut-list`: a label is visible in the GitHub
  list, and a command would still need the maintainer's input.
- A milestone: the repository uses milestones for nothing else, and a
  milestone cannot hold both issues and pull requests in the one list that
  the cut reads.
- No label, dialog only: this is today's path, and it stalls a cut on the
  maintainer's attention.

**Cost to change later.** Low. The label is a process fact, not data. To
drop it, remove the two paragraphs and retire the label `cut-list` (no item
carries it again; a collaborator deletes the label).

**Setup.** A collaborator creates the label `cut-list` once, with colour
`#5319E7` and description "In the next cut list (maintainer)", because
`paulsvc` has read-only access.
