//! The stage catalogue of the path kernel (#7710, part of #7691): every
//! [`Stage`] value with its typed input ports, output ports and parameter
//! ports, grounded in the stage traits and the k0 specification tables
//! (`docs/design/custom-ops.md`, `docs/design/path-kernel-k0-rev3.md`).
//!
//! Provenance: our own design notes (`docs/design/custom-ops.md` section 1;
//! `docs/design/path-kernel-k0-rev3.md` sections 2 and 4). No HSMWorks
//! material consulted.

use crate::verdict::Stage;

/// The typed value carried by a stage input port, output port or parameter
/// port. Each variant names a real type of `camcraft-pathkernel` or a
/// dimensioned scalar parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PortType {
    /// Validated stage choices ([`crate::Recipe`]).
    Recipe,
    /// Picked chains in the work plane ([`crate::Selection`]).
    Selection,
    /// Stock footprint, keep-out and Z limits ([`crate::Bounds`]).
    Bounds,
    /// Cutter-centre region or trace chains ([`crate::KernelRegion`]).
    KernelRegion,
    /// Planar 2D area such as stock or cleared area ([`crate::Region`]).
    Region,
    /// Checked entry point S and helix radius ([`crate::entry::Seed`]).
    Seed,
    /// Ray distance field R(phi) and corner places ([`crate::boundary::BoundaryField`]).
    BoundaryField,
    /// Canonical guide curves and marks ([`crate::guide::GuideSet`]).
    GuideSet,
    /// Ordered guide curves and start side ([`crate::order::OrderedSet`]).
    OrderedSet,
    /// Read-only in-process stock query ([`crate::load::StockRead`]).
    StockRead,
    /// Load-checked ordered curves and readings ([`crate::load::Controlled`]).
    Controlled,
    /// One cut along a curve ([`crate::plan::Cut`]).
    Cut,
    /// Context of cuts and stay-down links on a level ([`crate::link::Level`]).
    Level,
    /// One stay-down or lift hop between cuts ([`crate::link::Hop`]).
    Hop,
    /// Count of lifts by reason ([`crate::link::LinkTally`]).
    LinkTally,
    /// Proved entry into a cut ([`crate::entry::Entry`]).
    Entry,
    /// Lead-out and retract from a cut ([`crate::entry::Exit`]).
    Exit,
    /// Work plane of the operation ([`crate::WorkPlane`]).
    WorkPlane,
    /// Tool axis control mode ([`crate::AxisControl`]).
    AxisControl,
    /// Tool geometry shape ([`crate::ToolShape`]).
    ToolShape,
    /// Inside or outside material side ([`crate::MaterialSide`]).
    MaterialSide,
    /// Cap, corner round, ray count, step and tolerance ([`crate::boundary::FieldInput`]).
    FieldInput,
    /// Guide strategy choice ([`crate::guide::GuideChoice`]).
    GuideChoice,
    /// Order and start-side choice ([`crate::order::OrderChoice`]).
    OrderChoice,
    /// Load control law choice ([`crate::load::LoadControl`]).
    LoadControl,
    /// Stay-down or retract link policy ([`crate::link::LinkPolicy`]).
    LinkPolicy,
    /// Entry kind, approach, holes and material limits ([`crate::entry::EntryChoice`]).
    EntryChoice,
    /// Scalar length in mm (stock to leave, tolerance, or tool radius).
    Length,
}

impl PortType {
    /// The canonical type name shown in diagnostics and graph editors.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Recipe => "Recipe",
            Self::Selection => "Selection",
            Self::Bounds => "Bounds",
            Self::KernelRegion => "KernelRegion",
            Self::Region => "Region",
            Self::Seed => "Seed",
            Self::BoundaryField => "BoundaryField",
            Self::GuideSet => "GuideSet",
            Self::OrderedSet => "OrderedSet",
            Self::StockRead => "StockRead",
            Self::Controlled => "Controlled",
            Self::Cut => "Cut",
            Self::Level => "Level",
            Self::Hop => "Hop",
            Self::LinkTally => "LinkTally",
            Self::Entry => "Entry",
            Self::Exit => "Exit",
            Self::WorkPlane => "WorkPlane",
            Self::AxisControl => "AxisControl",
            Self::ToolShape => "ToolShape",
            Self::MaterialSide => "MaterialSide",
            Self::FieldInput => "FieldInput",
            Self::GuideChoice => "GuideChoice",
            Self::OrderChoice => "OrderChoice",
            Self::LoadControl => "LoadControl",
            Self::LinkPolicy => "LinkPolicy",
            Self::EntryChoice => "EntryChoice",
            Self::Length => "Length",
        }
    }
}

/// True when an output port of type `from` can wire to an input port of type `to`.
#[must_use]
pub const fn can_wire(from: PortType, to: PortType) -> bool {
    from as usize == to as usize
}

/// One typed port of a stage block (input, output or parameter).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Port {
    name: &'static str,
    port_type: PortType,
    required: bool,
}

impl Port {
    const fn required(name: &'static str, port_type: PortType) -> Self {
        Self {
            name,
            port_type,
            required: true,
        }
    }

    const fn optional(name: &'static str, port_type: PortType) -> Self {
        Self {
            name,
            port_type,
            required: false,
        }
    }

    /// The stable port name within its stage.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The typed value carried by this port.
    #[must_use]
    pub const fn port_type(&self) -> PortType {
        self.port_type
    }

    /// True when the stage requires this port to be connected or supplied.
    #[must_use]
    pub const fn is_required(&self) -> bool {
        self.required
    }
}

/// The catalogue row for one kernel [`Stage`]: its stable display name and
/// its typed input, output and parameter ports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StageSpec {
    stage: Stage,
    name: &'static str,
    inputs: &'static [Port],
    outputs: &'static [Port],
    parameters: &'static [Port],
}

impl StageSpec {
    /// The kernel stage that this row describes.
    #[must_use]
    pub const fn stage(&self) -> Stage {
        self.stage
    }

    /// The stable display name of this stage block.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The data input ports wired from upstream stages or external inputs.
    #[must_use]
    pub const fn inputs(&self) -> &'static [Port] {
        self.inputs
    }

    /// The data output ports produced by this stage.
    #[must_use]
    pub const fn outputs(&self) -> &'static [Port] {
        self.outputs
    }

    /// The parameter ports configured on this stage block.
    #[must_use]
    pub const fn parameters(&self) -> &'static [Port] {
        self.parameters
    }

    /// Looks up an input port by name.
    #[must_use]
    pub fn input(&self, name: &str) -> Option<&'static Port> {
        self.inputs.iter().find(|p| p.name == name)
    }

    /// Looks up an output port by name.
    #[must_use]
    pub fn output(&self, name: &str) -> Option<&'static Port> {
        self.outputs.iter().find(|p| p.name == name)
    }

    /// Looks up a parameter port by name.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&'static Port> {
        self.parameters.iter().find(|p| p.name == name)
    }
}

const fn req(name: &'static str, port_type: PortType) -> Port {
    Port::required(name, port_type)
}

const fn opt(name: &'static str, port_type: PortType) -> Port {
    Port::optional(name, port_type)
}

/// The complete stage catalogue in pipeline flow order. Every [`Stage`]
/// variant has exactly one row here.
pub const CATALOGUE: &[StageSpec] = &[
    StageSpec {
        stage: Stage::Recipe,
        name: "Recipe",
        inputs: &[],
        outputs: &[req("recipe", PortType::Recipe)],
        parameters: &[
            req("plane", PortType::WorkPlane),
            req("axis", PortType::AxisControl),
            req("guide", PortType::GuideChoice),
            req("load", PortType::LoadControl),
            req("order", PortType::OrderChoice),
            req("link", PortType::LinkPolicy),
            req("entry", PortType::EntryChoice),
        ],
    },
    StageSpec {
        stage: Stage::Region,
        name: "Region",
        inputs: &[req("selection", PortType::Selection), req("bounds", PortType::Bounds)],
        outputs: &[req("region", PortType::KernelRegion)],
        parameters: &[
            req("material", PortType::MaterialSide),
            req("plane", PortType::WorkPlane),
            req("tool", PortType::ToolShape),
            req("leave", PortType::Length),
        ],
    },
    StageSpec {
        stage: Stage::Boundary,
        name: "Boundary",
        inputs: &[req("region", PortType::KernelRegion), req("seed", PortType::Seed)],
        outputs: &[req("boundary_field", PortType::BoundaryField)],
        parameters: &[req("field_input", PortType::FieldInput)],
    },
    StageSpec {
        stage: Stage::Guide,
        name: "Guide",
        inputs: &[req("region", PortType::KernelRegion), opt("boundary_field", PortType::BoundaryField)],
        outputs: &[req("guides", PortType::GuideSet)],
        parameters: &[req("choice", PortType::GuideChoice), req("tolerance", PortType::Length)],
    },
    StageSpec {
        stage: Stage::Order,
        name: "Order",
        inputs: &[
            req("guides", PortType::GuideSet),
            req("region", PortType::KernelRegion),
            opt("stock", PortType::Region),
        ],
        outputs: &[req("ordered", PortType::OrderedSet)],
        parameters: &[req("choice", PortType::OrderChoice)],
    },
    StageSpec {
        stage: Stage::Load,
        name: "Load",
        inputs: &[
            req("ordered", PortType::OrderedSet),
            req("region", PortType::KernelRegion),
            req("stock", PortType::StockRead),
        ],
        outputs: &[req("controlled", PortType::Controlled)],
        parameters: &[req("control", PortType::LoadControl), req("tool_radius", PortType::Length)],
    },
    StageSpec {
        stage: Stage::Link,
        name: "Link",
        inputs: &[
            req("from", PortType::Cut),
            req("to", PortType::Cut),
            req("region", PortType::KernelRegion),
            req("level", PortType::Level),
        ],
        outputs: &[req("hop", PortType::Hop), req("tally", PortType::LinkTally)],
        parameters: &[req("policy", PortType::LinkPolicy)],
    },
    StageSpec {
        stage: Stage::Entry,
        name: "Entry",
        // `first_cut` and `cleared` are optional so `entry::seed` can run
        // before `Boundary` using only `region` and `choice` without a cycle.
        inputs: &[
            opt("first_cut", PortType::Cut),
            req("region", PortType::KernelRegion),
            opt("cleared", PortType::Region),
        ],
        outputs: &[req("entry", PortType::Entry), opt("seed", PortType::Seed)],
        parameters: &[req("choice", PortType::EntryChoice)],
    },
    StageSpec {
        stage: Stage::Exit,
        name: "Exit",
        inputs: &[
            req("last_cut", PortType::Cut),
            req("region", PortType::KernelRegion),
            req("cleared", PortType::Region),
        ],
        outputs: &[req("exit", PortType::Exit)],
        parameters: &[],
    },
];

/// Returns the catalogue specification for `stage`.
///
/// The exhaustive match guarantees that adding a new [`Stage`] variant
/// fails to compile until its catalogue row is added to [`CATALOGUE`].
#[must_use]
pub const fn for_stage(stage: Stage) -> &'static StageSpec {
    let idx = match stage {
        Stage::Recipe => 0,
        Stage::Region => 1,
        Stage::Boundary => 2,
        Stage::Guide => 3,
        Stage::Order => 4,
        Stage::Load => 5,
        Stage::Link => 6,
        Stage::Entry => 7,
        Stage::Exit => 8,
    };
    &CATALOGUE[idx]
}

/// Looks up a stage specification by its stable display name.
#[must_use]
pub fn by_name(name: &str) -> Option<&'static StageSpec> {
    CATALOGUE.iter().find(|spec| spec.name == name)
}

/// A gap found when checking a catalogue slice against [`Stage::ALL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CatalogueGap {
    /// This stage has no row in the catalogue.
    Missing(Stage),
    /// This stage appears more than once in the catalogue.
    Duplicate(Stage),
}

/// Checks `entries` against [`Stage::ALL`]. Empty when every kernel stage
/// appears exactly once.
#[must_use]
pub fn catalogue_gaps(entries: &[StageSpec]) -> Vec<CatalogueGap> {
    let mut gaps = Vec::new();
    for &stage in Stage::ALL {
        let count = entries.iter().filter(|e| e.stage == stage).count();
        if count == 0 {
            gaps.push(CatalogueGap::Missing(stage));
        } else if count > 1 {
            gaps.push(CatalogueGap::Duplicate(stage));
        }
    }
    gaps
}
