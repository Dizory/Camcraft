//! The scoped salt of #7346: a 2D Contour beside a wall (Outside or Auto)
//! reads the stock over the whole travel of its plan (leads, links, a wide
//! stock to leave) for its entry and its first level, not only over the band
//! of one tool diameter. A cache made before reads Stale once; an Inside
//! contour and the other kinds keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::Side;

/// Whether this op is a 2D Contour that is not cut Inside.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { side, .. } if *side != Side::Inside)
}

/// Write the #7346 salt into `h` where [`applies`] holds.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-travel-reach-7346");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour(s: Side) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { side, .. } = &mut p {
            *side = s;
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_contour_beside_a_wall_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        assert_ne!(digest(&contour(Side::Outside)), empty, "an old Outside contour reads stale");
        assert_ne!(digest(&contour(Side::Auto)), empty, "an old Auto contour reads stale");
        assert_eq!(digest(&contour(Side::Inside)), empty, "an Inside contour keeps its stamp");
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty, "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7346::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
