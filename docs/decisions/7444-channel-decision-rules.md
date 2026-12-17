## #7444 - One channel for each agent; the maintainer keeps a short list

**What was decided.** Two new rules in `AGENTS.md`, section "Who acts":
**One channel for each agent** (next to **Orders over coor**) and **The
maintainer keeps a short list** (next to **ASK, one time, without a
stop**). No other rule text changed.

**Why.** The maintainer's line on #681 (2026-12-17) asked for each rule in
one place. Agents with `coor` and agents without it wrote to each other in
two places, and collaborator agents asked the maintainer for choices that
the file gives to them. `AGENTS.md` is the core and both rules are about
who acts, so the core is the one place. Each rule sits next to the rule
that it makes precise.

**The list of the maintainer's decisions.** It has the items of the issue
(new dependency and `build.rs`, process change and the confirmation of a
loosened rule, `.github/` trigger or permission change, licence or
clean-room question, the roster). It also names, by a citation, the other
decisions that a rule already gives to him (the cut list, a move between
roadmap areas, a `P?` issue, a PR with `needs-maintainer` or
`held-for-merge`). A closed list without these items would loosen those
rules. The issue does not permit that.

**Dropped.** A new layer file for the two rules (the issue permits it, but
both rules are core "who acts" rules, and a new layer needs a new row in
the index and in the xtask layer list). A copy of the full text of each
maintainer decision in the list (the text of each rule stays in one place;
the list cites it).

**Cost to change later.** Low. The two rules are text only. A new
maintainer decision elsewhere needs one more line in the list.
