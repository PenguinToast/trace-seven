use crate::{Definition, Modifier, eligibility::Timing};

const AT_ICE: Timing = Timing {
    smart_rez: Some(|w| w.at_server && w.name == "approach-ice"),
    ..Timing::DEFAULT
};

pub(crate) const EXPERIENTIAL_DATA: Definition = Definition {
    timing: AT_ICE,
    modifiers: &[Modifier::IceStrengthHere(1)],
    ..Definition::EMPTY
};

pub(crate) const RUTHERFORD_GRID: Definition = Definition {
    timing: Timing {
        smart_rez: Some(|w| w.at_server && matches!(w.name, "approach-ice" | "approach-server")),
        ..Timing::DEFAULT
    },
    modifiers: &[Modifier::TraceStrengthHere(2)],
    ..Definition::EMPTY
};

pub(crate) const CARDS: crate::Definitions = &[
    ("experiential_data", &EXPERIENTIAL_DATA),
    ("rutherford_grid", &RUTHERFORD_GRID),
];
