## #7741 - Read carried stock before any local stock block when `FromPrevious`

**Decided.**
- Add `setup_stock::uses_carried_stock` (`setup::effective` + `effective == Some(StockSource::FromPrevious)`) and check it before any local stock entity in `setup_stock::effective_stock_aabb`, `operation::material::material_of`, `operation::stamp_stock::write_stock_or_carried_source`, `operation::stamp_stale::source_stale_reason`, `commands::operation::gates::src_exists`, and `operation::area::stock_top`, failing closed on carry refusals rather than falling back to a copied or unused local block.
- In `operation::carried_stock::judged` and `operation::job::collect_job`, keep returning `declared` as `carried.stock` when a boxed declared block covers the carried body and update `GenJob::material` from `carried.stock` for `SrcRef::Stock`, so `#319` verification (`carried_verify`) still judges against what Setup1 actually left rather than Setup1's uncut raw blank.
- Update `klartext_builtin::flipped_setup::two_setups` to pick `StockSource::Own` when Setup2 intentionally declares its own origin-centered block, and `first_traverse::carried_stock_still_blocks_first_traverse_when_a_clamp_is_lowered_without_regeneration` to machine `SrcRef::Entity("part")` beside Setup1's carried Z40 tower.

**Why.** When `CreateSetup` clones `Setup1/Stock` into `Setup2/Stock` and Setup2 aligns via `FlipX`, `Setup2` implicitly uses `StockSource::FromPrevious`. Checking the local block before `carried_origin_stock` left `TopOfStock`, `BottomOfStock`, `SrcRef::Stock` generation, and stamps pinned to the stale copy after Setup1's stock changed.

**Considered and dropped.** Tracking whether `Setup2/Stock` was cloned by `CreateSetup` vs set by `SetStock` and overriding only for clones or explicit `FromPrevious` picks. That would create a third rule where `effective` reports `FromPrevious` while `TopOfStock` and `SrcRef::Stock` still read an unpicked local block.

**Cost to change later.** Localized to `uses_carried_stock` and the six `SrcRef::Stock` / `effective_stock_aabb` entry points.
