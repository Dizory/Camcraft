## #6669 - Probe Bore and Boss: the other probing posts write the X and Y diameter error

**What was decided**

- The LinuxCNC, Fanuc, Haas, Mazak, Doosan DNM, Mach4 and Siemens 840D
  posts write the diameter error of each `Sizes` entry (#6143) in the next
  parameter after the centre deviations, as the Tormach post does:
  `#192` (X) and `#193` (Y) on a bore or a boss, `R92` / `R93` on the 840D,
  and on Haas the two variables after the `probeResultVar` option's
  deviations. The value is the trip of `High` minus the trip of `Low` minus
  the nominal span, in the program's unit.
- LinuxCNC reports each value in a `DEBUG` line inside a `#<_task>` test,
  in the same places as Tormach (inside the offset-write guard, and one
  guarded line for each size in a measure-only result).
- Fanuc, Haas, Doosan DNM and Mach4 write the parameters only. Their
  measure-only stop names them in 26 characters:
  `#3006=1(CHECK #190.. DIA #192 #193)`. Without sizes (face, edge, corner)
  the stop text is unchanged.
- Mazak writes `(CHECK PROBE RESULT #190.. DIA ERROR #192 #193)` before its
  `M00`; the 840D writes `MSG("CHECK PROBE RESULT R90.. DIA ERROR R92 R93")`
  before its `M0`.
- Haas refuses by name a size variable outside the common variables
  (`#100`-`#199`, `#500`-`#999`) or on a trip variable that a size reads.
  The touch guard of `onProbeMove` covers three result variables only.
- A new user-guide page, `docs/user-guide/probe.md`, names the parameters
  for each post. No Probe page existed before.

**Why**

- The same numbers on each post (deviations, then sizes) keep one rule
  for the operator and for the docs, and do not collide: the trips are
  `#100`.. (`R50`..) and no post used `#192`.. or `R92`.. before.
- A Fanuc macro B `#3006` message holds at most 26 characters; the old text
  `CHECK PROBE RESULT #190..` was 25, so the new text drops `PROBE RESULT`
  for the variable names.
- The 840D's `MSG` does not stop, but each `MSG` replaces the one before it
  on the screen, so an X and a Y report would show only the last one. The
  840D therefore follows the Fanuc-style form: parameters, and the
  measure-only stop names them.

**Considered and dropped**

- An 840D `MSG` with the value (`MSG("..."<<R92)`): dropped for the reason
  above.
- A longer `#3006` text that names X and Y: it does not fit 26 characters.
- A tolerance test on the diameter: the issue asks for a report only, and
  the Probe operation has no diameter tolerance.

**Cost to change later**

- The numbers are in each post's `onProbeResult` and in the pins of
  `crates/post/tests/script_probe/probe_diameter_posts.rs` and
  `probe_diameter.rs`; the goldens are regenerated with `WRITE_GOLDEN=1`.
