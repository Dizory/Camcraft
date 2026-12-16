//! The lean's poses at a pass's ends (#7342). With a lead or lag, the
//! tool takes the pass's first cut pose in the air: the plunge (or the
//! index above it) turns the axis on the hop or clearance cylinder and
//! the plunge runs under that pose, so the first cut chord turns only by
//! the station step - never the whole lean inside one feed move that
//! starts a few microns off the part. The retract leaves under the last
//! cut pose and turns in the air on the next index. With no lean every
//! pose is the radial, as before, bit for bit.
//!
//! A machine with one rotary (`about`) leans only about the part axis:
//! the lead turns the tool about it ([`command_axis_about`]), and a lag,
//! which no turn about the axis reaches, cannot be framed.
//!
//! Provenance: our own code (#7342); the in-air turn is #6762's rule
//! for its lead arcs ("the tool holds the pass's start pose").

use crate::cl::MoveKind;
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::super::retip::tip_of;
use super::super::tilt::{command_axis, command_axis_about};
use super::Emitter;

impl Emitter<'_> {
    /// The same emitter, leaning only about the part axis when `about`
    /// (a machine with one rotary).
    pub(in crate::multiaxis) fn leaning_about(mut self, about: bool) -> Self {
        self.about = about;
        self
    }

    /// The pass `centres` is entered next: its first chord's travel is
    /// the pose the plunge arrives under.
    pub(in crate::multiaxis) fn aim(&mut self, centres: &[Point3]) {
        self.aim = match centres {
            [a, b, ..] => Some(*b - *a),
            _ => None,
        };
    }

    /// Whether a lead or lag leans the tool off the radial.
    pub(super) fn tilted(&self) -> bool {
        self.c.lead_deg != 0.0 || self.c.lag_deg != 0.0
    }

    /// The lean law at radial `n`, unit travel `t`: with no lean, the
    /// free law's radial on every machine, bit for bit.
    pub(super) fn lean(&self, n: Point3, t: Point3) -> Option<Point3> {
        if self.about && self.tilted() {
            command_axis_about(n, t, self.ax.dir, self.c)
        } else {
            command_axis(n, t, self.c)
        }
    }

    /// The plunge's pose from `above` (on the cylinder) into `into`.
    /// Leaning: the first cut chord's pose, and the tool turns to it at
    /// `above` first, in the air. Else the radial along the plunge.
    pub(super) fn entry_pose(&mut self, above: Point3, into: Point3) -> Result<[f64; 3], GenError> {
        let aim = self.aim.take();
        let Some(t) = aim.filter(|_| self.tilted()) else {
            return self.cut_pose(into, into - above);
        };
        let pose = self.cut_pose(into, t)?;
        if self.held != Some(pose) {
            let tip = tip_of(above, Some(pose), self.r);
            let b = self.b()?;
            b.set_axis(Some(pose));
            b.push(MoveKind::Rapid, tip, None);
        }
        Ok(pose)
    }

    /// The retract's pose from `last` up to `top`: leaning, the last
    /// cut pose held; else the radial along the retract.
    pub(super) fn exit_pose(&self, top: Point3, last: Point3) -> Result<[f64; 3], GenError> {
        match self.held.filter(|_| self.tilted()) {
            Some(pose) => Ok(pose),
            None => self.cut_pose(top, top - last),
        }
    }
}
