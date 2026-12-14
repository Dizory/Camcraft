//! The stated machine limits that a feeds-and-speeds edit is judged
//! by (#6889): the spindle maximum and the feed ceiling of the machine
//! the document answers to. These numbers moved here from the UI so
//! both readers - the MCP suggestion and the UI's held-value edits -
//! judge one machine by the same stated limits.
//!
//! Provenance: the unstated-limit law (a machine that states no limit
//! checks nothing, and a `None` limit checks nothing) and the feed
//! ceiling reading (`Machine::feed_ceiling`) are this repo's own rules
//! over its machine data; no external source.

use crate::machine::Machine;

/// The machine limits a feeds-and-speeds edit is checked against.
/// Each limit is `None` where the machine states none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    /// The stated spindle maximum, rpm.
    pub max_rpm: Option<f64>,
    /// The stated feed ceiling of the driven axes, mm/min: the slowest
    /// of the axes a move drives.
    pub max_feed: Option<f64>,
    /// A stated maximum chip load, mm. No machine file states one yet;
    /// the field is here because a chip-load check reads it.
    pub max_chip_load: Option<f64>,
}

impl Limits {
    /// The limits the stated machine gives, or none where no machine
    /// answers. This is the whole mapping: an unstated limit stays
    /// `None` and checks nothing.
    #[must_use]
    pub fn of(machine: Option<&Machine>) -> Limits {
        match machine {
            Some(m) => Limits {
                max_rpm: m.spindle_max,
                max_feed: m.feed_ceiling([1.0, 1.0, 0.0]),
                max_chip_load: None,
            },
            None => Limits::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> Machine {
        Machine {
            spindle_max: Some(12_000.0),
            axes: vec![
                crate::machine::AxisLimits {
                    name: "X".to_owned(),
                    feed: Some(6_000.0),
                    ..Default::default()
                },
                crate::machine::AxisLimits {
                    name: "Y".to_owned(),
                    feed: Some(5_000.0),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn a_machine_gives_its_stated_limits() {
        let m = machine();
        let lim = Limits::of(Some(&m));
        assert_eq!(lim.max_rpm, Some(12_000.0));
        // The ceiling is the slowest stated axis a move drives.
        assert_eq!(lim.max_feed, Some(5_000.0));
        assert_eq!(lim.max_chip_load, None);
    }

    #[test]
    fn an_unstated_limit_checks_nothing() {
        assert_eq!(Limits::of(None), Limits::default());
        // A machine that states nothing gives no limits to check.
        let bare = Machine::default();
        assert_eq!(Limits::of(Some(&bare)), Limits::default());
    }
}