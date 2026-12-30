use crate::historical::upgrade::{EXPERIENTIAL_DATA, RUTHERFORD_GRID};
use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_self_destruct",
        &crate::historical::upgrade::self_destruct::<4>(),
    ),
    (
        "reboot_consolidation",
        &Definition {
            modifiers: &[
                Modifier::ImmuneToTrash,
                Modifier::FixedInstallation,
                Modifier::HostAssets {
                    limit: 2,
                    allow_agendas: false,
                    allow_restricted: false,
                    discount: 1,
                },
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_kampala_city_grid",
        &Definition {
            modifiers: &[Modifier::CreditRunToll(4)],
            archives_event: Some(Event::TurnStarted),
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.tagged())],
            triggers: &[
                on(Event::RunStarted, Effect::TrashSelf),
                on(Event::TurnStarted, selection(Selection::ReturnFromArchives)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_the_sisters",
        &Definition {
            reactions: &[Reaction::optional(Event::SuccessfulRun, |facts| {
                facts.has_target()
            })],
            triggers: &[on(
                Event::SuccessfulRun,
                selection(Selection::Installed { margin: 0 }),
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Top of R&D",
                purpose: crate::selection::PickPurpose::Unspecified,
                optional: true,
                owner: Some(Side::Corp),
                destination: crate::selection::Destination::ReturnToRd,
                ..crate::selection::Target::trash(|p| {
                    p.attacked && !p.rezzed && p.card.kind != trace7_catalog::Kind::Ice
                })
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_rasmin_bridger",
        &Definition {
            triggers: &[on(
                Event::PassedIceHere,
                Effect::PayOr {
                    credits: 1,
                    penalty: crate::ice::Penalty::EndRun,
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_phlegethon",
        &Definition {
            modifiers: &[Modifier::FrontPrint("reboot_project_genesis")],
            order_rule: Some(&super::ice::FREE_REVERSE),
            triggers: &[on(
                Event::RunStarted,
                Effect::Damage(crate::behavior::Damage::Net, 2),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_oaktown_grid",
        &Definition {
            timing: crate::historical::upgrade::THREATENED,
            modifiers: &[Modifier::RootTrashCostHere(4)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_experiential_data",
        &Definition {
            modifiers: &[Modifier::IceStrengthHere(2)],
            ..EXPERIENTIAL_DATA
        },
    ),
    (
        "reboot_rutherford_grid",
        &Definition {
            modifiers: &[Modifier::TraceStrengthHere(3)],
            ..RUTHERFORD_GRID
        },
    ),
];
