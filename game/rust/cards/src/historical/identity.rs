use crate::behavior::{Decision, when};
use crate::bonuses::{Bonuses, Spend};
use crate::shared::prelude::*;

pub(crate) const fn grndl(credits: i16) -> Definition {
    Definition {
        bonuses: Bonuses {
            starting_credits: credits,
            starting_bad_pub: 1,
            ..Bonuses::NONE
        },
        ..Definition::EMPTY
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "exile_streethawk",
        &Definition {
            ai: &[Hint::ExtraDraw],
            reactions: &[Reaction::new(Event::HeapProgramInstalled, |g| {
                OrderHint::draw(g, Side::Runner, 1)
            })],
            triggers: &[on(Event::HeapProgramInstalled, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "reina_roja_freedom_fighter",
        &Definition {
            modifiers: &[Modifier::FirstIceRezTax(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "los_data_hijacker",
        &Definition {
            reactions: &[Reaction::fixed(Event::FirstIceRezzed)],
            triggers: &[on(Event::FirstIceRezzed, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "maxx_maximum_punk_rock",
        &Definition {
            ai: &[Hint::ExtraDraw],
            triggers: &[
                on(Event::TurnStarted, Effect::TrashStack(2)),
                on(Event::TurnStarted, Effect::Draw(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    ("grndl_power_unleashed", &grndl(5)),
    (
        "andromeda_dispossessed_ristie",
        &Definition {
            bonuses: Bonuses {
                opening_hand: 4,
                ..Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "ele_smoke_scovak_cynosure_of_the_net",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "nathaniel_gnat_hall_one_of_a_kind",
        &Definition {
            triggers: &[when(Event::TurnStarted, |ctx| {
                if ctx.stats.grip <= 2 {
                    Decision::Apply(|g| g.gain(Side::Runner, 1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    // Sunny's two link are printed. The Professor changes influence at deck registration.
    ("sunny_lebeau_security_specialist", &Definition::EMPTY),
    ("the_professor_keeper_of_knowledge", &Definition::EMPTY),
    (
        "valencia_estevez_the_angel_of_cayambe",
        &Definition {
            bonuses: Bonuses {
                starting_bad_pub: 1,
                ..Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "whizzard_master_gamer",
        &Definition {
            modifiers: &[Modifier::TrashCredits(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "chaos_theory_wunderkind",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "gabriel_santiago_consummate_professional",
        &Definition {
            reactions: &[Reaction::fixed(Event::FirstHqSuccess)],
            triggers: &[on(Event::FirstHqSuccess, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "kate_mac_mccaffrey_digital_tinker",
        &Definition {
            modifiers: &[Modifier::FirstHardwareOrProgramDiscount(1)],
            ..Definition::EMPTY
        },
    ),
];
