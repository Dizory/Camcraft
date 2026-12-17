//! Match a drill to its modeled cylinder using the same STEP face
//! refinement as Detect holes (#6594). The chord band still uses the
//! original mesh fit and the verdict's own facets.

use crate::drilling::Hole;
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::operation::{HoleCentreSource, refine_hole_centres};
use crate::{brep_faces, model, setup_align, stock_source};
use camcraft_sim::stock_sim::ThroughBore;
use flecs_ecs::prelude::World;

pub(super) fn for_bores(
    world: &World,
    setup: Option<&str>,
    mut facets: &[Triangle],
    bores: &[ThroughBore],
    underside: bool,
) -> Vec<Option<ThroughBore>> {
    let mut axes: Vec<_> = bores.iter().copied().map(Some).collect();
    if axes.is_empty() {
        return axes;
    }
    let holes: Vec<_> = bores.iter().map(|b| {
        let (floor_z, entry_z) = if underside { (-b.z_hi, -b.z_lo) } else { (b.z_lo, b.z_hi) };
        Hole { xy: Point2::new(b.x, b.y), radius: b.r, entry_z, floor_z, through: true, stepped: false }
    }).collect();
    let mut has_exact_axis = vec![false; bores.len()];
    let skip = stock_source::stock_only_model(world);
    for (_, entity) in model::model_entities(world).into_iter().filter(|(_, e)| stock_source::judged(world, e, skip)) {
        let len = model::facets_of(world, &entity).map_or(0, |f| f.len());
        // The verdict concatenates these same models in this order. A
        // STEP face table's ranges are local to its model's facet slice.
        let Some((part, rest)) = facets.split_at_checked(len) else { return vec![None; bores.len()] };
        facets = rest;
        let Some(table) = brep_faces::of(world, &entity) else { continue };
        let pose = setup_align::pose_in(world, &entity, setup)
            .or_else(|| setup_align::alignment(world, setup).filter(|_| setup_align::is_part(world, &entity)))
            .unwrap_or_default();
        let mut refined = holes.clone();
        let sources = refine_hole_centres(&mut refined, Some(&table), part, pose);
        for (i, (hole, source)) in refined.into_iter().zip(sources).enumerate() {
            if matches!(source, HoleCentreSource::Brep { .. }) {
                axes[i] = (!has_exact_axis[i]).then_some(ThroughBore { x: hole.xy.x, y: hole.xy.y, r: hole.radius, ..bores[i] });
                has_exact_axis[i] = true;
            }
        }
    }
    if !facets.is_empty() {
        return vec![None; bores.len()];
    }
    axes
}
