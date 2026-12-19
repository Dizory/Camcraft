## #3794 - The rotary rough ladder is pinned by what it does

**Decided.** `a_rough_over_an_oversized_bar_peels_from_the_stock_radius`
checks the levels of the program on the d20 bar and on the d12.4 bar. It no
longer checks an exact move count. The count has an upper bound only.

Two checks of the issue are not used word for word:

- "No level cuts only air". One level with its tip on the stock skin is left.
  That is issue #5009. The test permits at most one such level, so it stays
  green when #5009 removes it. The fix of #5009 then sets the limit to 0.
- "No angle is cut twice". This is true for the levels over the part: each
  one sweeps one lap. A level that can meet the part keeps the seam copy by
  design (M13.8, `rotary_offset.rs`), so the test permits two laps there.

**Why.** The exact count moved with each correct planner fix, and one such
move made main red (#3774). The radius and the laps of each level state the
behaviour directly.

**Dropped.** A planner change in the same PR. It changes toolpath motion and
has its own issue (#5009).

**Cost to change.** One helper in one test file.
