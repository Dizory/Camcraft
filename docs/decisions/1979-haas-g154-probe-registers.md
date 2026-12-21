## #1979 - Haas G154 P1-P99: a probe measured in a G154 offset reads its own registers

**What was already on main.** The issue body (filed before #931) names a
six-entry `WCS_SLOTS` list. That list is gone: #931 made a setup's work
offset a 1-based index (`setup_offsets`, stored pick 0..=254, project file
`"work_offset": "7"` and up), bounded and named by the setup's own post
(`workOffsetMax`, `workOffsetName`). The Setups page lists `1..=max` of the
post, and an index the post cannot express is refused by setup name by the
command (`SetSetupWorkOffset`) and by the post gate, never read as G54. PR
#5376 then raised `haas.cps` to `workOffsetMax = 105` (G54-G59, then
`G154 P1`-`P99`, the word on a line of its own) and refused a probe result
measured in a G154 offset. So "a setup can select G154 P1-P99" and
"unsupported posts refuse it by name" were met; the probe registers were
not.

**Decided.** `haas.cps` reads a probe result measured in offset `n` from
that offset's own registers: G54-G59 `#5221 + 20 x (n - 1)` as before,
G154 `P` = `n - 6` at `#14001 + 20 x (P - 1)` (+1 Y, +2 Z). The refusal of
#5376 is removed. The write stays `G10 L2 P1`-`P6`: the probe operation's
target (`set_wcs`) is G54-G59 only, in the app (`probe_op.rs`, `sane.rs`,
the params patch) and in the stream (`FOUND SET` 0..5). G154 P1-P20 are
written as `G154 Pn`, not as their `G110`-`G129` twins: the manual says both
select the same offsets, and one spelling keeps one word per offset.

**Source.** Haas Mill Operator's Manual 96-8000 rev Y (December 2009,
public): macro variable table p. 94-95 (`#14001-#14006 G154 P1` ...
`#15961-#15966 G154 P99`), G154 p. 188 ("G110 to G129 refer to the same work
offsets as G154 P1 through P20"), G10 p. 137-138 (`L20` with `P1-P99` for
G154). The issue's own comment cites the same table from rev V.

**Dropped / not built here.** A probe that *writes* a G154 offset
(`G10 L20 Pn`, manual p. 138). It needs the probe operation's target to
reach past G59: the `set_wcs` domain (app validation, MCP schema, project
file, the stream's `FOUND SET`), a per-post bound on the target with a
refusal by name in every other post with a probe result (seven today, each
built for a G54-G59 target only), and its own decision on the project-file change
(#7132 fixed the domain at 0..5). That is a separate slice of #1979.
Also noted from the issue: a shop's Renishaw-style probe macros accepted
only W54-W59 and W110-W129; our post writes its own `G31` blocks and no
such macro, so that limit does not apply to this output.

**Cost to change later.** One function (`offsetVar`) in `haas.cps`; the
pins are `crates/post/tests/script_wcs/haas_g154_probe.rs` and the app pin
`a_haas_setup_picks_g154_p1_to_p99_and_refuses_past_p99_by_name`.
