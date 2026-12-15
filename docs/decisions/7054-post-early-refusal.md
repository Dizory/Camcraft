## #7054 - Post names the option refusals before the long checks

**Decided.** Two refusals that read only the setups' post options are now
judged before the post builds a stream, simulates the stock or runs the
engine:

- setups that disagree on a program-wide post option, Between setups
  included (`setup_post_options::program_problems`). The check runs at the
  start of `post_mounts` (after the one-file-per-operation refusal) and in
  the one-file gate (`posting_preview::gate`, after the one-mount check).
- a setup change in a one-file program whose post script does not declare
  `afterModes` (#1532). The gate folds the setup changes the same way the
  stream does (`setup_change::fold`), loads the script and reads its
  manifest flag.

The words are the late refusals' own. The setup-change text now lives in
one function (`post::setup_change_refusal`) that the engine and the early
check both call. The late checks stay in place, unchanged.

**Why.** The issue measured about 25 s of blocked UI before these
refusals. Both depend only on the options, so the user has to fix them in
any case. The Prime Directive says to validate early.

**What changes for the user.** A post that is refused for these reasons is
still refused. The message now names only the option refusal. Before, it
could come after a different first refusal (a stale operation) or list it
together with other verification findings. The user sees the other
findings on the next post, after the options are fixed.

**Dropped.**

- Running the post checks on the background generate worker, with progress
  and cancel (part 2 of the issue). The worker takes a staged world
  snapshot for generation only; the post reads the live world in many
  places. It also needs the lines that #7031 (gen worker) and #7037 (Post
  dialog state) change now. It stays open on #7054.
- An early setup-change check for the per-mount files (`post_each`): each
  mount has its own script there, and the per-setup split writes no setup
  change. Those refusals keep the engine path.
- A failed script load in the early check refuses nothing; the engine
  names that error as before.

**Cost to change.** Small: two calls and two functions in
`crates/app/src/posting_preview.rs`, one call in `posting_mounts.rs`.
