## #4444 - the peak-scratch measurement and the budget numbers (slice S8)

Date: 2026-12-22. Taken unattended by the issue worker for slice S8 of
the reviewed #4444 plan ("Path kernel: multi-threaded background path
generation with live progress in the UI"). The claim record names the
pick: P4 (maintainer-asked), m1 of pathkernel-2d. The issue was released
free on 2026-12-18 (#4444 comment 7848176164). S8 measures the peak
scratch on large fixtures and sets the two numbers of the S7a budget:
`BYTES_PER_VERTEX` and `SCRATCH_BUDGET`
(`docs/decisions/4444-s7a-budget.md` items 1-2,
`crates/motion/src/machining2d/kernel_budget.rs`;
`docs/decisions/4444-motion-parts.md`: "S8 measures the peak scratch on
large fixtures and sets the budget from the measurement"). S7 (the first
production caller) stays gated on #4878, #4879, #4648 and the kernel
2D Pocket recipe (#4444 comment 7717497141); S8 touches none of them.

**Runnability check (before the work)**

S8 runs without S7. The threaded runner and the work its items run are
both on main, so a test can drive them and measure the scratch:

- `ring_guide` and `ThreadedParts` are public motion API
  (`crates/motion/src/machining2d/kernel_parts.rs:164-179`, re-exported
  at `crates/motion/src/machining2d/mod.rs:291-292`).
- The ring planner gives the full-width marks of each ring index as one
  work item (`crates/pathkernel/src/guide/rings.rs:62`, `:156`), and the
  item body is kernel code on main: one item sweeps the next deeper
  rings, unions the air and clips its own rings
  (`crates/pathkernel/src/guide/parts.rs:111-155`). This is the work the
  budget reserves for.
- Existing tests already drive the runner on kernel regions
  (`crates/motion/src/machining2d/kernel_parts_tests.rs:46-72`,
  `:135-149`).
- The measurement drives the runner from a test binary
  (`crates/motion/tests/scratch_peak.rs`); it needs no production caller
  and no recipe. The production wall time (in the app) needs S7; the
  budget governs only the runner windows, so the runner-level timing on
  the large fixtures is the timing S8 records.
- Caveat: the item body measured is the full-width mark work, the only
  per-item work on main. If the S7 recipe adds work to an item, S8
  measures again; the estimate keeps its shape (vertices x
  `BYTES_PER_VERTEX`).

**What was decided**

1. The measurement harness: `crates/motion/tests/scratch_peak.rs`, one
   ignored test, run alone in release:
   `cargo test -p camcraft-motion --test scratch_peak --release -- --ignored --test-threads=1 --nocapture`.
   A counting global allocator tracks the heap of the binary; the
   dedicated binary and the one serial run keep the readings clean.
2. The fixtures: a disc of radius 40 mm with 8000 vertices in a
   120 x 120 stock, tool radius 3 mm, boundary rings, step 1.0 mm
   (about 40 work items), in two material sides: `Inside` (the
   production pocket shape; the item has no air) and `Outside` (the item
   unions the air: the heavier item, the conservative bound). The
   existing fixtures are too small for a peak reading, so the harness
   builds the large region in code; it adds no data fixture.
3. Phase A (per-item scratch): a serial item runner measures the peak
   heap bytes of each work item (its transient scratch plus its marks,
   an upper bound of the extra scratch one thread holds). Phase B
   (timing): `kernel_ring_guide` at the thread limits 1, 2, 4 and 8
   gives the whole-call peak and the wall time; the serial guide gives
   the baseline.
4. The rule for the numbers (the readings fill the table below):
   - `BYTES_PER_VERTEX`: the measured max bytes per vertex over both
     fixtures, rounded up to the next 1024. The estimate is an upper
     bound: the budget only ever falls back to fewer threads, it never
     refuses a guide.
   - `SCRATCH_BUDGET`: keep the owner's 128 MiB (O6) unless the measured
     item scratch shows that a realistic region cannot run its
     configured threads inside it. The table below shows the arithmetic
     (threads that fit = 1 + budget / item estimate).
5. The pins: when the numbers are set, the quick-tier test
   `machining2d/kernel_budget_tests.rs` pins them (the literal values
   and the fit arithmetic), and the S7a literal pin of the budget
   (`kernel_budget_tests.rs:125`) takes the chosen value.

**Measurements**

PENDING. The first run of the harness (2026-12-22) did not produce
readings: the test binary failed to compile (`f64::from` is not
implemented for `usize`); the fix is on this branch (`disc_loop` and
`DISC_POINTS` take `u32`, as the S6 pins use). The library and the
kernel compiled clean; the failure was in the harness only. The
readings below come from the next run of the harness on the host of the
run. The re-run, the quick gate, clippy and the pinning tests wait for
the GO of the fleet (build hold 137945 at the time of writing). The
chosen numbers follow the rule of item 4.

| Fixture | Vertices | Items | Min peak (B) | Median peak (B) | Max peak (B) | Bytes/vertex (ceil) |
|---|---|---|---|---|---|---|
| inside | | | | | | |
| outside | | | | | | |

| Thread limit | Wall time (ms) | Whole-call peak (B) |
|---|---|---|
| serial | | - |
| 1 | | |
| 2 | | |
| 4 | | |
| 8 | | |

Item estimate at the compiled placeholder (4096 B/vertex): pending.
Threads that fit in 128 MiB: pending.
Chosen numbers: `BYTES_PER_VERTEX` = pending, `SCRATCH_BUDGET` = pending.

**Why**

The budget reserves `item * (k - 1)` bytes for `k` threads with
`item = vertices * BYTES_PER_VERTEX` (S7a items 1-2). The placeholder
4096 B/vertex is an initial, high estimate. A wrong number in either
direction costs: too high, and a realistic region falls back to serial
(the guide never refuses, it only loses the parallelism); too low, and
the parallel windows can pass the process memory the budget guards. The
measurement gives the numbers from the work the runner actually runs.

**Considered and dropped**

- The production wall time in the app: it needs the S7 caller, which
  stays gated. The budget governs only the runner windows, so the
  runner-level timing on the large fixtures is the S8 measurement.
- A bench (criterion): the workspace has no criterion dependency, and a
  new dependency needs a decision entry. The ignored measurement test
  follows the existing convention of the motion tests (the verdict and
  heavy lanes).
- One fixture (Inside only): the Outside item unions the air and is the
  heavier body; measuring both keeps the constant an upper bound for the
  shapes the kernel can plan today.
- Reserving the measured bytes with no margin: one run on one host is
  not the peak of every run. The round-up to 1024 keeps a margin, and
  the budget only ever loses parallelism, never correctness.

**Cost to change later**

Small. The two numbers are constants of one motion module
(`crates/motion/src/machining2d/kernel_budget.rs`); the pins name them;
a later slice re-measures with the same harness.