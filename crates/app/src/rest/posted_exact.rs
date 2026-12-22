//! #7511: whether the program asks the control to smooth or blend the
//! posted path. Rotary Flow's stepdown reads an earlier operation's cached
//! path as cut only within 0.03 mm (`SURE`); a control that smooths or
//! blends may leave the path by its own tolerance, often with no bound in
//! the program, so then nothing is read.
//!
//! Read for two setups: the active one (the program posts with its post,
//! its options and its script options, `setup_post_options::in_force`)
//! and the reader's own (one file per setup posts with that setup's).
//!
//! What each built-in post writes, read from its script (2026-12-22):
//! - every post: the #616 flag (`smoothing`) arms the dialect's mode; the
//!   Doosan DNM arms `G5.1 Q1 R5` for every section, whatever the kind;
//! - Fanuc: `aiContourControl` writes `G05.1 Q1 R<level>` at every
//!   operation (no tolerance word);
//! - Doosan DNM: a script option `smoothing` arms the same AICC;
//! - LinuxCNC: the header writes `G64 P<blendTolerance>` (default
//!   0.025 mm, up to 5 mm) unless `pathControl` is `exact` (`G61`);
//! - Tormach PathPilot: `G64 P0.001` (inch, 0.0254 mm) in every header;
//! - Mach3, Mach4: a bare `G64` (no tolerance) in every header;
//! - TinyG: `G64` in every header (its firmware is said to run it as an
//!   exact path; not proved from the script, so not trusted);
//! - Haas, Siemens 840D and 810M, Heidenhain (ISO and Klartext), Mazak,
//!   grblHAL, Grbl 1.1, FluidNC, Makera Carvera, RichAuto, Centroid CNC12
//!   Mill: no smoothing or blending word unless the #616 flag is on.
//!
//! Every other post (a script file, the lathe, plasma and EDM posts, a
//! renamed post) is not judged here, so nothing is read under it. The
//! LinuxCNC and Tormach tolerances are not taken off the tool either: the
//! carve's margin is spent on the chord, the arc fit and the rounding.
//! What the control does on its own (a Haas default `G187`, a Fanuc
//! parameter, a Heidenhain cycle 32 left from an earlier program) is the
//! operator's setting, as the tool length and wear registers are.
//!
//! Provenance: our own reading of our post scripts; no vendor material.

use std::hash::Hasher;

use camcraft_post::post::options::OptionValue;
use flecs_ecs::prelude::World;

/// The built-in posts that write no smoothing or blending word unless the
/// #616 flag or the option named in [`why_in`] asks for one.
const EXACT: &[&str] = &[
    "Fanuc",
    "Doosan DNM",
    "LinuxCNC",
    "Haas",
    "Siemens 840D",
    "Siemens 810M",
    "Heidenhain",
    "Heidenhain Klartext",
    "Mazak",
    "grblHAL",
    "Grbl 1.1",
    "FluidNC",
    "Makera Carvera",
    "RichAuto DSP A11",
    "Centroid CNC12 Mill",
];

/// The setups whose post and options shape the posted path: the active
/// one, and the reader's own.
fn contexts(world: &World, setup: Option<&str>) -> [Option<String>; 2] {
    [crate::setup::active(world), setup.map(str::to_owned)]
}

/// Why the program may let the control leave a cached path of `setup` by
/// more than the carve's margin; `None` when it posts the path as cached.
#[must_use]
pub(super) fn why(world: &World, setup: Option<&str>) -> Option<String> {
    contexts(world, setup).iter().find_map(|s| why_in(world, s.as_deref()))
}

fn why_in(world: &World, setup: Option<&str>) -> Option<String> {
    if crate::setup_post_options::of(world, setup).smoothing {
        return Some("contour smoothing is on in the post options".to_owned());
    }
    let post = crate::setup_mount::post_of(world, setup);
    let Some(name) = crate::posting::post_name(&post).filter(|n| EXACT.contains(n)) else {
        return Some("the post blends the path or states its own path control".to_owned());
    };
    let opts = crate::setup_post_options::script_for_post(world, setup, &post);
    let on = |k: &str| matches!(opts.get(k), Some(OptionValue::Bool(true)));
    let exact = matches!(opts.get("pathControl"), Some(OptionValue::Str(s)) if s == "exact");
    match name {
        "Fanuc" if on("aiContourControl") => Some("AI contour control (G05.1) is on".to_owned()),
        "Doosan DNM" if on("smoothing") || on("Smoothing") => Some("AI contour control (G5.1) is on".to_owned()),
        "LinuxCNC" if !exact => Some("the header blends the path (G64 P)".to_owned()),
        _ => None,
    }
}

/// The inputs of [`why`], for the reader's stamp: each setup's smoothing
/// flag, post and script options.
#[must_use]
pub(super) fn term(world: &World, setup: Option<&str>) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"rotary-flow-posted-exact-7511");
    for s in contexts(world, setup) {
        let s = s.as_deref();
        let post = crate::setup_mount::post_of(world, s);
        h.write_u8(u8::from(crate::setup_post_options::of(world, s).smoothing));
        h.write(crate::setup_post_options::post_key(&post).as_bytes());
        // Only a judged post's options are read: a script file's would be
        // looked up on disk, every frame, for nothing (it is never read).
        if crate::posting::post_name(&post).is_some_and(|n| EXACT.contains(&n)) {
            h.write(format!("{:?}", crate::setup_post_options::script_for_post(world, s, &post)).as_bytes());
        }
    }
    h.finish()
}
