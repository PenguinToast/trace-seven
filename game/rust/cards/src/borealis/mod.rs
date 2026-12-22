mod agenda;
mod asset;
mod event;
mod hardware;
mod ice;
mod identity;
mod operation;
mod program;
mod resource;

pub(super) const SETS: &[&str] = &["midnight_sun", "parhelion"];

pub(super) const TYPES: &[(trace7_catalog::Kind, crate::Definitions)] = &[
    (trace7_catalog::Kind::Agenda, agenda::CARDS),
    (trace7_catalog::Kind::Asset, asset::CARDS),
    (trace7_catalog::Kind::Event, event::CARDS),
    (trace7_catalog::Kind::Hardware, hardware::CARDS),
    (trace7_catalog::Kind::Ice, ice::CARDS),
    (trace7_catalog::Kind::Identity, identity::CARDS),
    (trace7_catalog::Kind::Operation, operation::CARDS),
    (trace7_catalog::Kind::Program, program::CARDS),
    (trace7_catalog::Kind::Resource, resource::CARDS),
];
