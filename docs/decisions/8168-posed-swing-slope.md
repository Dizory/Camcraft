## #8168 - The posed sweep reads its allowance as a true depth on the cutter's core

**Decided (recommended option taken unattended).**

1. The posed sweep of a flat or bull-nose cutter on a leaning move
   (`verify::posed_gouge::leaning_hits`, #7520) keeps its intervals, its
   middle poses and its swing pad `tight = allow - swing * reach`. What
   changes is how it reads `tight`: a facet is a gouge when it enters the
   **core** of the cutter at depth `tight` - the points that stand more
   than `tight` deep inside the cutter in the true (Euclidean) sense
   (`verify::posed_erode::eroded`). Before, it asked whether the facet's
   RADIAL reading (`verify::swept::pen`, across the cutter) passed `tight`.
2. The core is exact for the two stacks that reach this law: a flat end
   (a cylinder `R`) is a cylinder `R - a` raised by `a`; a bull nose
   (corner `cr`, flute `R`) is the same corner with radius `cr - a` about
   the same centre, raised by `a`, on a flute `R - a` (a square end
   `R - a` raised by `a` when `a >= cr`). The flute top is not a cutting
   face and is not eroded. Any other stack (a pilot, a point, a body
   band) keeps the radial reading at `tight`, as before.
3. No new interval, cap or refusal. `MAX_STEPS` and its
   `EnvelopeUnjudged` stay as they were.

**Why the bound is safe (proved for every pose in the interval).**

- Each point of the cutter at a true pose of the interval stands within
  `s = swing * reach` of its place at the middle pose (a rotation about
  the tip by at most `swing`, the tip on the same line). So a ball of
  radius `d` inside the true cutter about a part point `q` is moved onto a
  ball of radius `d` about a point within `s` of `q`, which holds the
  ball of radius `d - s` about `q`: the true depth of `q` at the middle
  pose is at least `d - s`. A depth past `allow` at any pose of the
  interval is a depth past `tight` at the middle pose.
- A part point is more than `tight` deep in the cutter iff it lies in the
  cutter eroded by a ball of radius `tight`. For a solid of revolution of
  profile `rho`, the ball about a point at radius `x`, height `z` lies
  inside iff `x + sqrt(a^2 - h^2) <= rho(z + h)` for each `|h| <= a`: the
  meridian section eroded by a disc. The flat or bull section is the
  convex quadrant `Q = {x <= R - cr, z >= cr}` plus a disc `cr`; by
  support functions its erosion is `Q` plus a disc `cr - a` (`a <= cr`)
  or `Q` minus a disc `a - cr` (`a > cr`): item 2.
- Leaving the flute top uneroded only grows the core: it can read more
  gouges, never fewer. The radial fallback only over-reports too (each
  point of the core is at least `a` inside the radial profile:
  `the_core_is_never_wider_than_the_radial_reading_allows`).
- The facet test on the core is the exact swept test of `swept::pen` on
  the core's atoms with no allowance: a facet swept along the interval
  that comes inside the core's radius at any height is a gouge.

**Why the old reading failed.** The radial reading of a facet on a sloped
corner is its true depth over the sine of the corner's slope there - just
above the flat of a bull nose, many times the true depth. The swing pad is
a true length, but it was taken off a radial reading, so a pass whose pose
turns was judged against `allow - s` on a reading that was already several
times its depth. A held pose (no swing) had the full allowance and passed.
The issue's twisted hexagonal bar read about 0.0059 against `tight`
0.005005 for a true depth of 0.0002 mm.

**What changes for a held leaning pose.** It is read on the core at the
full allowance: a graze on a bull corner whose radial reading passed the
allowance but whose true depth does not is now clean. The old posed law
already proved only the true depth on every turning pass, so a held and a
turning pass now prove the same thing. A flat end reads exactly as before
(its core reading equals its radial reading). The upright law (f) is
unchanged.

**Cost.** No extra intervals: the interval count and `tight` are the
same. Each interval sweeps one or two core atoms in place of one or two
cutter atoms. The bull atom's golden-section search runs where a facet
comes within the core's reach in place of within the radial `tight`,
which is the same set of facets but for the `tight`-wide band.

**Dropped.**

- More intervals weighted by the corner's slope (the issue's first
  suggestion): the radial reading's change per unit pose turn is the
  slope of the profile, which is unbounded where the corner meets the
  flat. No interval count proves it there; the moves on that part of the
  corner would read `EnvelopeUnjudged`, which is the corner every bull
  pass cuts on.
- A numeric erosion of any stack (sampled offsets): sampling error grows
  with the slope it was meant to remove. The exact core covers the two
  stacks that reach this law today.
- Reading the upright law on the core too: not asked, and it would move
  readings of every upright bull program.

**Cost to change later.** A new stack shape that reaches the posed sweep
(a pilot, a cone) needs its own exact core in `posed_erode`, or keeps the
radial reading. Rotary Guided may now offer the bull nose again (#8120's
refusal), and Rotary Flow may drop its known limit (#8119), once those
merge.
