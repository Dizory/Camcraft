# 7918 - stale fig8 baselines

## #7918 - re-record the fig8 goldens after the arc-fit change of #7288

**What was decided.** The stale golden files of issue #7918 are re-recorded
from the current `main`, in one PR:

- the five x86_64 files of `offset_pass_start`
  (`crates/app/tests/golden/offset2d_dogbone_*.cl`),
- the five x86_64 files of `pocket_pass_start`
  (`crates/app/tests/golden/kernel_pocket2d_fig8_*.cl`),
- the macOS arm64 pair files (`*.macos-arm64.cl`), recorded on the arm64
  host of the fleet,
- the x86_64 files are recorded on the remote host that holds the v0.33.0
  tag, because the local host was too busy (order comment on #7918).

The zigzag macOS arm64 pair file and its `ARM64_CASES` entry are deleted:
the re-recorded x86_64 and arm64 outputs are byte-equal (git blob
`786aadeb03ff3453e02ba36c870c3162897112a4`), and the pin test
`fig8_pocket_arm64_goldens_hold_the_x86_64_toolpath` requires the deletion
when the two are equal.

**Why.** The release gate of v0.33.0 is red because the baselines predate
PR #7288 (fit 2D Pocket ring arcs on the cutter-centre side only; read the
ring arc side on each arc's run). #7288 changed the arc fit that both the
Pocket Waterline and the Offset2D routes share (`ring_fit` in
`crates/motion/src/machining2d/pocket_emit.rs`), so the recorded goldens no
longer match the output of `main`. The new output is proved correct and
safe before it is recorded: every arc of the new output has a radius inside
the cutter range (0 unproved of 2124 checked), the files' own notes report
0 arcs that could not be proved inside the cutter-centre area, and the
verifier diagnostics grew (ShankHit warnings 27 to 51 inside, 26 to 48
auto). The full proof is the finding comment on #7918.

**What was considered and dropped.**

- Re-recording the goldens without the proof: dropped. A golden is only
  re-recorded after the cause (PR #7288) and the safety of the new output
  are proved; otherwise the result is a finding, not a re-record.
- A local re-record on the busy host: dropped. The host load stayed above
  the core count for hours; the dispatcher ordered the x86_64 recording on
  the remote host that holds the release tag (order comment on #7918).
- Keeping the zigzag arm64 pair file: dropped. The two platforms produce
  byte-equal output for it; the pin test's own rule deletes the pair and
  its entry.

**What it would cost to change later.** The re-record is data, not code. If
a later change moves the toolpath again, the same procedure repeats: prove
the cause, re-record on both platforms, keep `golden_arch` green. The three
remaining arm64 pair files keep the cross-platform pin in place.