mod agenda;
mod event;
mod hardware;
mod identity;
mod program;
mod resource;

pub(super) const SETS: &[&str] = &[
    "a_study_in_static",
    "core_set",
    "creation_and_control",
    "cyber_exodus",
    "data_and_destiny",
    "double_time",
    "fear_and_loathing",
    "first_contact",
    "future_proof",
    "humanitys_shadow",
    "mala_tempora",
    "order_and_chaos",
    "second_thoughts",
    "terminal_directive_cards",
    "trace_amount",
    "true_colors",
    "what_lies_ahead",
];

pub(super) const TYPES: &[(trace7_catalog::Kind, crate::Definitions)] = &[
    (trace7_catalog::Kind::Agenda, agenda::CARDS),
    (trace7_catalog::Kind::Event, event::CARDS),
    (trace7_catalog::Kind::Hardware, hardware::CARDS),
    (trace7_catalog::Kind::Identity, identity::CARDS),
    (trace7_catalog::Kind::Program, program::CARDS),
    (trace7_catalog::Kind::Resource, resource::CARDS),
];
