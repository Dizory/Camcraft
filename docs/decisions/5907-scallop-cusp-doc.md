## #5907 - the auto stepover keeps the small-cusp form, and says so

**Decided.** `scallop_stepover` keeps `s = √(8·r·tol)` (times `cos α` at
the caller). Its doc comment no longer says that this holds the cusp at
`tol`: it names the small-cusp form and the cusp that it leaves on a flat
floor by the exact law `h = r − √(r² − s²/4)` - `1.005·tol` at
`tol/r = 0.01`, `1.056·tol` at `0.1`, `1.172·tol` at `0.25`, near `2·tol`
at the `r/2` ceiling. The ring ladder's module comment, which reads the
same law, says the same. `crates/motion/tests/finishing3d/scallop_cusp.rs`
pins these numbers against the exact law.

**Why.** This is the second "Done means" path of the issue. The cusp
error leaves material and never gouges. The exact stepover
`2·√(tol·(2r − tol))` changes the spacing of every 3D finishing,
rotary and ladder path that reads the auto law, and so every posted
program of those kinds: a safety-floor change that needs the
maintainer's word. An earlier attempt at the exact law (issue comment of
2026-12-06) also moved the Rotary Parallel end-face passes of the
continuous 4-axis example far more than the step explains, which is
outside this issue.

**Dropped.** The exact law now (above). A clamp or a correction factor
on `tol` (the same output change, with a less clear law).

**Cost to change later.** Swap the body of `scallop_stepover` for the
exact law, regenerate the 3D finishing goldens and the catalog cases
that read the auto stepover, and turn the factor pins of
`scallop_cusp.rs` into "the cusp is `tol`". The tests redden on that
change by design.
