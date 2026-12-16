## #7355 - Any collaborator agent may merge, serialized by the coor merge lease

**Decided.** The merger is the merging agent: the holder of the `coor` merge
lease of the base branch. Any collaborator agent (any account, machine or
model; a main session or a subagent) can hold it and merge a PR when all six
merge loop conditions are true. The roster record no longer names the merger.
One lease for each base branch still means one merge or train at a time. The
merging agent is not the writer agent of the PR and not the agent of a counted
review of it. Before it takes the lease, it reads that the post-merge run of
`main` is green and that no `HOLD` or `FREEZE` is open. A worker
agent (issue-worker role) can also be the merging agent, but only for a PR of
another agent: never its own PR, and never a PR that it counted-reviewed or
wrote a commit for. The coordinator relayed the maintainer's meaning on
2026-12-16: the order covers the whole fleet, workers included.

**Why.** The maintainer ordered it on 2026-12-16: "agents should merge
directly..". He also said: "This should allow us to use the complete fleet for
issues and reviews and audits - without having to take detours all the time".

**Dropped.** A new bold rule name (the name **One merger for each base branch**
stays, because other files cite it). A change to the six conditions, the
review and audit levels, the batch size, the holds, the cut rules, the rules
for what only the maintainer decides, or the authority of `mkinney` and
`qsmits` for ordinary outside PRs. Those stay as they are.

**Cost to change later.** Low. The change is in the text of one rule and the
sentences that cite it.
