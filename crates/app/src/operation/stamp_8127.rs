//! The scoped salt of #8127: a Face with a stepover wider than its tool
//! clears in one row is refused by name now, where it was cut with ribs
//! left standing. A cache made before is that program, so it reads Stale
//! once and the regenerate refuses it. Every other Face keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7442 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::machining2d::face_stepover_limit;
use crate::model;

/// Whether this op is a Face whose stepover its tool does not clear.
fn applies(world: &World, tool_name: &str, params: &OpParams) -> bool {
    let OpParams::Face { stepover, .. } = params else { return false };
    model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| *stepover > face_stepover_limit(t.diameter, t.tip_corner_r()))
}

/// Write the #8127 salt into `h` where [`applies`] holds.
pub(super) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, tool_name, params) {
        h.write(b"face-stepover-reach-8127");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_FACE_STEPOVER_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_FACE_STEPOVER_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    #[test]
    fn a_ribbed_face_cache_saved_before_8127_reads_stale_and_no_other() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        for name in ["EM-0200-2FL", "EM-0300-2FL"] {
            let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("end mill");
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        let part = SrcRef::Entity("part".into());
        let stamp = |tool: &str, p: &OpParams, before: bool| {
            SKIP_FACE_STEPOVER_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, tool, &part, p, "Op", None).expect("digest");
            SKIP_FACE_STEPOVER_SALT.with(|c| c.set(false));
            s
        };
        // The seeded 3 mm stepover, on a 2 mm and a 3 mm tool.
        let face = seed_params(OpType::Face.ordinal());
        assert_ne!(stamp("EM-0200-2FL", &face, true), stamp("EM-0200-2FL", &face, false), "ribs: stale");
        assert_eq!(stamp("EM-0300-2FL", &face, true), stamp("EM-0300-2FL", &face, false), "at the limit: kept");
        let pocket = seed_params(OpType::Pocket.ordinal());
        assert_eq!(stamp("EM-0200-2FL", &pocket, true), stamp("EM-0200-2FL", &pocket, false), "another kind: kept");
    }
}
