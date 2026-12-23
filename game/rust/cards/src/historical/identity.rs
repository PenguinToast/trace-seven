use crate::behavior::{Branch, Choice, Decision, Label, Prompt, when};
use crate::bonuses::{Bonuses, Spend};
use crate::shared::prelude::*;
use crate::trace::{Bid, Trace};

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
        "nbn_controlling_the_message",
        &Definition {
            triggers: &[when(Event::FirstInstalledCorpTrash, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Number("Trace {0}", 4)),
                    yes: Branch::new(Label::Purpose("optional"), |g| {
                        g.queue(&[Effect::Trace(Bid::ABILITY)])
                    }),
                    no: Branch::new(Label::Purpose("optional"), |_| Ok(())),
                })
            })],
            trace: Some(&Trace::new(
                4,
                Number("Give {0} tag", 1),
                &[Effect::UnpreventableTag(1)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "jesminder_sareen_girl_behind_the_curtain",
        &Definition {
            modifiers: &[Modifier::PreventFirstTagEachRun],
            ..Definition::EMPTY
        },
    ),
    (
        "ken_express_tenma_disappeared_clone",
        &Definition {
            triggers: &[on(Event::FirstRunEventPlayed, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "liza_talking_thunder_prominent_legislator",
        &Definition {
            ai: &[Hint::ExtraDraw],
            triggers: &[
                on(Event::FirstCentralSuccess, Effect::Draw(2)),
                on(Event::FirstCentralSuccess, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "quetzal_free_spirit",
        &Definition {
            abilities: &[encounter(
                Cost::Pay(0),
                Encounter::ManualBreak(|ice, _| ice.has_subtype("barrier")),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break 1"))
                },
            )
            .once()],
            ..Definition::EMPTY
        },
    ),
    (
        "armand_geist_walker_tech_lord",
        &Definition {
            ai: &[Hint::ExtraDraw],
            reactions: &[Reaction::new(Event::PaidTrash, |g| {
                OrderHint::draw(g, Side::Runner, 1)
            })],
            triggers: &[on(Event::PaidTrash, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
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
        "alice_merchant_clan_agitator",
        &Definition {
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: false,
                prompt: "Trash",
                effects: &[],
            }),
            triggers: &[on(
                Event::FirstArchivesSuccess,
                selection(Selection::TrashFromHq),
            )],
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
