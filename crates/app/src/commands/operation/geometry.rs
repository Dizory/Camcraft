//! Operation geometry pick command: set the feature selection an operation machines.
//!
//! Provenance: our own domain model, following the same command pattern
//! as the import/stock siblings.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use crate::commands::{Command, CommandError};
use crate::geometry::feature::{self, FaceId, Features};
use crate::geometry::sketch_data::SketchData;
use crate::model;
use crate::operation::{ChainOverride, FeatureSel, GeoSel, SrcRef};
use crate::schema::Operation;

thread_local! {
    /// Accept tests [`PickFilter::accepts`] ran on this thread - the #7693
    /// pin (Select all runs at most one per candidate, never one command
    /// build per pick).
    static ACCEPTS: Cell<u64> = const { Cell::new(0) };
}

/// Set which features an operation machines - the pick list behind
/// [`SrcRef::Selection`]. Unlike a links edit the stamp survives:
/// staleness is derived from the digest, so re-picking the same
/// geometry stays fresh, and a different pick flips the operation
/// Stale on its own. Empty picks are refused - clearing reverts the
/// source with [`EditOperationLinks`] instead.
pub struct SetOperationGeometry {
    name: String,
    prev: Operation,
    next: Operation,
}

impl SetOperationGeometry {
    pub fn new(world: &World, name: &str, items: Vec<GeoSel>) -> Result<Self, CommandError> {
        Self::build(world, name, items, None)
    }

    /// #1864: atomically replace geometry picks and Contour per-chain overrides
    /// as a single undoable command (used by MCP `set_operation_geometry`).
    pub fn with_chain_overrides(
        world: &World,
        name: &str,
        items: Vec<GeoSel>,
        overrides: Vec<ChainOverride>,
    ) -> Result<Self, CommandError> {
        Self::build(world, name, items, Some(overrides))
    }

    fn build(
        world: &World,
        name: &str,
        items: Vec<GeoSel>,
        overrides: Option<Vec<ChainOverride>>,
    ) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        let prev = model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))?;
        if let Some(why) = prev.params.face_floor_stock_refusal() {
            return Err(CommandError::Invalid(why.into()));
        }
        if items.is_empty() {
            return Err(CommandError::Invalid(
                "a selection needs at least one feature - revert the source to clear it".into(),
            ));
        }
        // The pick list is the user's: order kept, exact repeats (same
        // entity and feature) collapsed - a doubled ring would be a
        // zero-wide sliver where it bounds.
        // One set, not a scan of what was kept so far: a pick list is
        // routinely the whole part (#7693).
        let mut seen: HashSet<(String, FeatureSel)> = HashSet::with_capacity(items.len());
        let mut deduped: Vec<GeoSel> = Vec::with_capacity(items.len());
        for g in items {
            if seen.insert((g.entity.clone(), g.feature.clone())) {
                deduped.push(g);
            }
        }
        // One name lookup per body, not per pick (#7693): a pick list is
        // routinely the whole part, and every pick of one body names that
        // same body. The verdict per pick is untouched - it is the same
        // `valid_pick` against the same entity, resolved once.
        {
            let mut resolved: HashMap<&str, Option<Entity>> = HashMap::new();
            for g in &deduped {
                let entity = *resolved
                    .entry(g.entity.as_str())
                    .or_insert_with(|| model::find_by_name(world, &g.entity));
                valid_pick_on(world, entity, g)?;
            }
        }
        let src = SrcRef::Selection(deduped);
        super::gates::sketch_gate(world, prev.setup.as_deref(), &src, &prev.params)?;
        // A re-pick moves every From: Selection height (M11.3 A): the
        // new picks must answer them, in order, before the swap lands.
        // Params that never read the selection pass exactly as before.
        let mut reads_sel = false;
        prev.params.for_each_height(|h| reads_sel |= h.reference.is_selection());
        if reads_sel {
            super::gates::heights_gate(world, prev.setup.as_deref(), &src, &prev.params)?;
        }
        // A pocket-family pick that bounds no area from above is refused
        // here, at the pick, with the fix - Generate stays the backstop.
        super::gates::area_gate(world, prev.setup.as_deref(), &src, &prev.params)?;
        // A probe's pick seeds its touch (#171) in this same command, so
        // one undo takes back the pick and the seed together; a pick the
        // probe cannot touch is refused here, by name.
        let mut params = match crate::operation::probe_from_picks(world, prev.setup.as_deref(), &prev.params, src_items(&src)) {
            Some(seeded) => seeded.map_err(CommandError::Invalid)?,
            None => prev.params.clone(),
        };
        // #1504: a Slot's picks seed the slot that fills them, in this
        // same command - one undo takes back the pick and the seed.
        params = crate::operation::slot_from_picks(world, prev.setup.as_deref(), &params, src_items(&src)).unwrap_or(params);
        super::gates::slot_gate(world, prev.setup.as_deref(), &src, &params, &prev.tool)?;
        let explicit_rows = overrides.is_some();
        if let Some(ovs) = overrides {
            if let Some(chain_overrides) = params.chain_overrides_mut() {
                *chain_overrides = ovs;
                if !params.is_sane() {
                    return Err(CommandError::Invalid(
                        "duplicate or invalid per-chain override in selection".into(),
                    ));
                }
            } else if !ovs.is_empty() {
                return Err(CommandError::Invalid(format!(
                    "per-chain side and direction overrides apply to 2D Contour and Plasma Profile only, not {}",
                    params.kind()
                )));
            }
        }
        if !explicit_rows { crate::operation::reconcile_chain_rows(world, &src, &mut params); }
        let side_issue = if explicit_rows {
            crate::operation::side_pick_sane(world, &params, &src)
        } else { crate::operation::side_sane(world, &params, &src) };
        if let Some(why) = side_issue {
            return Err(CommandError::Invalid(why));
        }
        if !prev.area.do_not_touch.is_empty()
            && let Some(why) = crate::operation::avoid_overlap_issue(
                world,
                &prev.area.do_not_touch.picks,
                Some(&src),
                &prev.area,
            )
        {
            return Err(CommandError::Invalid(why));
        }
        let next = Operation { src, params, ..prev.clone() };
        Ok(SetOperationGeometry { name: name.to_string(), prev, next })
    }
}

/// The per-pick accept test Select-all narrows with when an operation
/// refuses the whole set (#7693). It answers [`valid_pick`]'s question -
/// does this entity still hold that feature - from one resolve per named
/// entity, plus the pick door's own rule about a face
/// ([`crate::operation::face_door`], so a vertical wall on a pocket is
/// dropped as a per-pick build dropped it). A part of thousands of faces
/// costs one pass instead of a command build per pick: no `Operation`
/// clone, no name lookup and no gate walk per pick. The one command the
/// narrowed list is queued as still judges the whole selection.
pub struct PickFilter {
    /// How the operation's pick door judges a face, when it judges one.
    door: Option<crate::operation::FaceDoor>,
    /// One entry per named entity, resolved on first use.
    entities: RefCell<HashMap<String, Arc<Pickable>>>,
}

/// What one named entity offers a pick.
enum Pickable {
    /// Gone, a work offset, or carrying nothing to pick from: a command
    /// build refuses every pick of it, and so does the filter.
    Nothing,
    Sketch(Arc<SketchData>),
    Solid {
        features: Arc<Features>,
        /// Every face id the model holds.
        faces: Arc<HashSet<FaceId>>,
        /// The faces the operation's pick door also takes: the same set
        /// again for a kind whose door judges no area.
        door: Arc<HashSet<FaceId>>,
    },
}

impl SetOperationGeometry {
    /// The accept test for the next pick list of `name`, or `None` when no
    /// command built for that operation could succeed - the name does not
    /// resolve, is not an operation, or its parameters refuse feature
    /// picks at all. `None` means "narrow to nothing", exactly as a
    /// per-pick command build would answer.
    #[must_use]
    pub fn pick_filter(world: &World, name: &str) -> Option<PickFilter> {
        let entity = model::find_by_name(world, name)?;
        let prev = model::operation_of(world, &entity)?;
        if prev.params.face_floor_stock_refusal().is_some() {
            return None;
        }
        let door = crate::operation::face_door(&prev.params);
        Some(PickFilter { door, entities: RefCell::new(HashMap::new()) })
    }

    /// How many accept tests ran on this thread (#7693 pin: Select all is
    /// one per candidate at most).
    #[must_use]
    pub fn accepts_calls() -> u64 {
        ACCEPTS.with(Cell::get)
    }
}

impl PickFilter {
    /// [`valid_pick`]'s answer for `g`, read from the entity resolves this
    /// filter keeps.
    #[must_use]
    pub fn accepts(&self, world: &World, g: &GeoSel) -> bool {
        ACCEPTS.with(|n| n.set(n.get().saturating_add(1)));
        if g.entity.is_empty() {
            return false;
        }
        match &*self.entity(world, &g.entity) {
            Pickable::Nothing => false,
            Pickable::Sketch(data) => match &g.feature {
                FeatureSel::SketchChain(id) => data.chains().find(*id).is_some(),
                FeatureSel::SketchLayer(layer) => data.layers().iter().any(|l| l == layer),
                _ => false,
            },
            Pickable::Solid { features, faces, door } => match &g.feature {
                FeatureSel::Face(id) => faces.contains(id) && door.contains(id),
                FeatureSel::Chain(id) => crate::model::resolve_chain(features, *id).is_some(),
                FeatureSel::Patch(id) => feature::patches(features).iter().any(|p| p.id == *id),
                FeatureSel::Vertex(id) => feature::resolve_vertex(features, *id).is_some(),
                FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => false,
            },
        }
    }

    /// The entity's entry, resolved once.
    fn entity(&self, world: &World, name: &str) -> Arc<Pickable> {
        if let Some(hit) = self.entities.borrow().get(name) {
            return Arc::clone(hit);
        }
        let pickable = Arc::new(pickable_of(world, name, self.door));
        self.entities.borrow_mut().insert(name.to_owned(), Arc::clone(&pickable));
        pickable
    }
}

/// What `name` offers a pick, read once: the same doors [`valid_pick`]
/// walks, without the per-pick world lookups. `door` narrows the faces in
/// the same pass, so a vertical wall on a pocket is dropped here rather
/// than by a command build of its own.
fn pickable_of(world: &World, name: &str, door: Option<crate::operation::FaceDoor>) -> Pickable {
    let Some(entity) = model::find_by_name(world, name) else {
        return Pickable::Nothing;
    };
    if model::is_wcs(world, &entity) {
        return Pickable::Nothing;
    }
    if let Some(sketch) = crate::sketch::sketch_of(world, &entity) {
        return Pickable::Sketch(sketch.data);
    }
    let Some(features) = model::features_of(world, &entity) else {
        return Pickable::Nothing;
    };
    let faces = model::face_ids(&features);
    let door = match door {
        Some(door) => Arc::new(
            features
                .faces
                .iter()
                .filter(|f| door.accepts(f.normal))
                .map(|f| f.id)
                .collect::<HashSet<FaceId>>(),
        ),
        None => Arc::clone(&faces),
    };
    Pickable::Solid { features, faces, door }
}

/// The pick list of a selection source.
fn src_items(src: &SrcRef) -> &[GeoSel] {
    match src {
        SrcRef::Selection(items) => items,
        _ => &[],
    }
}

/// One pick, checked against the model as it stands: the entity exists,
/// is solid, has geometry to select from, and the feature id resolves
/// right now (interactive adds never queue a stale pick; ids that
/// vanish later go Stale at read time, not Invalid at load).
pub(crate) fn valid_pick(world: &World, g: &GeoSel) -> Result<(), CommandError> {
    if g.entity.is_empty() {
        return valid_pick_on(world, None, g);
    }
    valid_pick_on(world, model::find_by_name(world, &g.entity), g)
}

/// [`valid_pick`] against an entity the caller already resolved (#7693):
/// a whole-set pick pays one lookup per body instead of one per pick.
pub(crate) fn valid_pick_on(
    world: &World,
    entity: Option<Entity>,
    g: &GeoSel,
) -> Result<(), CommandError> {
    if g.entity.is_empty() {
        return Err(CommandError::Invalid(
            "a selected feature names no entity".into(),
        ));
    }
    let Some(e) = entity else {
        return Err(CommandError::NotFound(g.entity.clone()));
    };
    if model::is_wcs(world, &e) {
        return Err(CommandError::Invalid(format!(
            "'{}' is a work offset, not a solid",
            g.entity
        )));
    }
    if let Some(sketch) = crate::sketch::sketch_of(world, &e) {
        let found = match &g.feature {
            FeatureSel::SketchChain(id) => sketch.data.chains().find(*id).is_some(),
            FeatureSel::SketchLayer(layer) => sketch.data.layers().iter().any(|l| l == layer),
            _ => {
                return Err(CommandError::Invalid(format!(
                    "'{}' is a DXF profile - pick a sketch chain or layer, not a {}",
                    g.entity, g.feature
                )));
            }
        };
        if !found {
            return Err(CommandError::Invalid(format!(
                "{} is not in DXF profile '{}'",
                crate::pick::geo_label(world, g),
                g.entity
            )));
        }
        return Ok(());
    }
    let Some(features) = model::features_of(world, &e) else {
        return Err(CommandError::Invalid(format!(
            "'{}' has no geometry to select from",
            g.entity
        )));
    };
    let found = match &g.feature {
        FeatureSel::Face(id) => model::face_ids(&features).contains(id),
        FeatureSel::Chain(id) => crate::model::resolve_chain(&features, *id).is_some(),
        FeatureSel::Patch(id) => feature::patches(&features).iter().any(|p| p.id == *id),
        FeatureSel::Vertex(id) => feature::resolve_vertex(&features, *id).is_some(),
        FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {
            return Err(CommandError::Invalid(format!(
                "'{}' is a model, not a DXF profile",
                g.entity
            )));
        }
    };
    if !found {
        return Err(CommandError::Invalid(format!(
            "{} is not in the model",
            crate::pick::geo_label(world, g)
        )));
    }
    Ok(())
}

impl Command for SetOperationGeometry {
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.next.clone());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.prev.clone());
        }
    }
}
