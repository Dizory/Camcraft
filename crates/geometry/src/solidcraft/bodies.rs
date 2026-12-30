//! Selected SolidCraft bodies in assembly coordinates (#10105).
//! Provenance: our kernel's checked catalog and machining mesh.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use camcraft_kernel::CancelToken;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcraft::{Catalog, MAX_COORD_MM};

use super::{BodyItem, Mesh, SolidcraftError, SourceFaces, mesh_design};
use crate::geometry::Point3;
use crate::kernel_import::Watchdog;

pub struct Bodies(Catalog);

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub mesh: Mesh,
    pub notes: Vec<String>,
    pub faces: Option<Arc<SourceFaces>>,
}

impl Bodies {
    pub fn read(data: &[u8]) -> Result<Self, SolidcraftError> {
        let stop = CancelToken::new();
        let _watch = Watchdog::start(stop.clone(), "SolidCraft catalog");
        Catalog::read(data, &stop)
            .map(Self)
            .map_err(|e| SolidcraftError::Refused(e.to_string()))
    }

    pub fn items(&self) -> &[BodyItem] {
        self.0.items()
    }

    /// Mesh each definition once. Charge every placement to the same budget,
    /// and release the local mesh as soon as its last instance is placed.
    pub fn selected(
        &self,
        ids: &[usize],
        mut budget: usize,
        chord_cap: f64,
    ) -> Result<Vec<Snapshot>, SolidcraftError> {
        if ids.is_empty() {
            return Err(SolidcraftError::Refused("select at least one body".into()));
        }
        let mut seen = HashSet::new();
        let mut last = HashMap::new();
        let mut rows = Vec::new();
        for &id in ids {
            let item = self
                .items()
                .get(id)
                .ok_or_else(|| SolidcraftError::Refused(format!("unknown body id {id}")))?;
            if !seen.insert(id) {
                return Err(SolidcraftError::Refused(format!("duplicate body id {id}")));
            }
            last.insert(item.definition, id);
            rows.push(item);
        }
        let stop = CancelToken::new();
        let _watch = Watchdog::start(stop.clone(), "SolidCraft selection");
        let mut kernel = SolidcoreKernel::default();
        let mut local = HashMap::<usize, Snapshot>::new();
        let mut output = Vec::new();
        for item in rows {
            let mut snapshot = match local.remove(&item.definition) {
                Some(saved) => saved,
                None => {
                    let design = self
                        .0
                        .decode(&mut kernel, item.id, &stop)
                        .map_err(|e| SolidcraftError::Refused(format!("body {}: {e}", item.id)))?;
                    let (mesh, notes, faces) =
                        mesh_design(design, budget, chord_cap, &stop, "selected snapshot")?;
                    Snapshot {
                        mesh,
                        notes,
                        faces: faces.map(Arc::new),
                    }
                }
            };
            budget = budget
                .checked_sub(snapshot.mesh.len())
                .ok_or(SolidcraftError::TooLarge)?;
            if last.get(&item.definition) != Some(&item.id) {
                local.insert(item.definition, snapshot.clone());
            }
            if item.occurrence.is_some() {
                place(&mut snapshot.mesh, item.transform, &stop)?;
            }
            output.push(snapshot);
        }
        Ok(output)
    }
}

/// The catalog guarantees a proper rigid transform. Keep the facet order
/// and winding so each SolidCraft face name still covers the same facets.
fn place(
    mesh: &mut Mesh,
    [x, y, z, t]: [[f64; 4]; 4],
    stop: &CancelToken,
) -> Result<(), SolidcraftError> {
    for (i, triangle) in Arc::make_mut(&mut mesh.facets).iter_mut().enumerate() {
        if i % 4096 == 0 && stop.is_cancelled() {
            return Err(SolidcraftError::Refused(
                "SolidCraft placement timed out".into(),
            ));
        }
        for p in [&mut triangle.a, &mut triangle.b, &mut triangle.c] {
            let axis = |j: usize| x[j] * p.x + y[j] * p.y + z[j] * p.z + t[j];
            *p = Point3::new(axis(0), axis(1), axis(2));
            if ![p.x, p.y, p.z].iter().all(|v| v.abs() <= MAX_COORD_MM) {
                return Err(SolidcraftError::Refused(
                    "placed SolidCraft body exceeds coordinate limits".into(),
                ));
            }
        }
        if triangle.normal() == Point3::ZERO {
            return Err(SolidcraftError::Refused(
                "SolidCraft placement collapsed a triangle".into(),
            ));
        }
    }
    Ok(())
}
