mod event;
mod operation;
mod program;
mod resource;

pub(super) const SETS: &[&str] = &["vantage_point"];

pub(super) const TYPES: &[(trace7_catalog::Kind, crate::Definitions)] = &[
    (trace7_catalog::Kind::Event, event::CARDS),
    (trace7_catalog::Kind::Operation, operation::CARDS),
    (trace7_catalog::Kind::Program, program::CARDS),
    (trace7_catalog::Kind::Resource, resource::CARDS),
];
