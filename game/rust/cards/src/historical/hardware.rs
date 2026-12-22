use crate::behavior::Damage;
use crate::bonuses::{Bonuses, Changes, Spend};
use crate::shared::prelude::*;
use trace7_catalog::Kind;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "brain_cage",
        &Definition {
            modifiers: &[Modifier::MaxHand(3)],
            triggers: &[on(Event::Installed, Effect::Damage(Damage::Core, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "cyberdelia",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::fixed(Event::FirstFullBreakObserved)],
            triggers: &[on(Event::FirstFullBreakObserved, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "cyberfeeder",
        &Definition {
            bonuses: Bonuses::recurring(1, |purpose| match purpose {
                Spend::Ability(id) => id.card().has_subtype("icebreaker"),
                Spend::Install(id) => {
                    id.card().kind == Kind::Program && id.card().has_subtype("virus")
                }
                _ => false,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "cybsoft_macrodrive",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Install(id) if id.card().kind == Kind::Program),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "dyson_fractal_generator",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("fracter")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "ekomind",
        &Definition {
            bonuses: Bonuses::continuous(|s| Changes {
                memory: s.grip - 4,
                ..Changes::default()
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "grimoire",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            triggers: &[crate::on_subject(Event::VirusInstalled, |target| {
                Effect::AddVirusToTarget { target, count: 1 }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "lockpick",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("decoder")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "prepaid_voicepad",
        &Definition {
            bonuses: Bonuses::recurring(1, |purpose| matches!(purpose, Spend::PlayEvent)),
            ..Definition::EMPTY
        },
    ),
    (
        "silencer",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("killer")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "skulljack",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                trash_cost: -1,
                ..Changes::default()
            }),
            triggers: &[on(Event::Installed, Effect::Damage(Damage::Core, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "spinal_modem",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            triggers: &[on(
                Event::SuccessfulTraceDuringRun,
                Effect::Damage(Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sports_hopper",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            abilities: &[action(Cost::TrashAndPay(0), &[Effect::Draw(3)], |_| {
                Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Draw {0} cards", 3))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_toolbox",
        &Definition {
            modifiers: &[Modifier::Memory(2), Modifier::Link(2)],
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "ubax",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::TurnStarted, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "vigil",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.hq_at_limit())],
            triggers: &[on(Event::TurnStarted, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "akamatsu_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "box_e",
        &Definition {
            modifiers: &[Modifier::Memory(2), Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "brain_chip",
        &Definition {
            modifiers: &[Modifier::MemoryPerPoint, Modifier::HandPerPoint],
            ..Definition::EMPTY
        },
    ),
    (
        "cybersolutions_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "desperado",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "dyson_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "hq_interface",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Hq, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "llds_memory_diamond",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1), Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "r_d_interface",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Rd, 1)],
            ..Definition::EMPTY
        },
    ),
];
