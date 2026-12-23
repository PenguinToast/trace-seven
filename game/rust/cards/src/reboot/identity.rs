use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_jinteki_biotech_life_imagined",
        &crate::historical::identity::biotech(true),
    ),
    (
        "reboot_leela_patel_trained_pragmatist",
        &Definition {
            triggers: &[
                on(
                    Event::Scored,
                    Effect::RunnerPile(crate::selection::RunnerPile::ReturnUnrezzed(
                        trace7_catalog::Side::Corp,
                    )),
                ),
                on(
                    Event::Stolen,
                    Effect::RunnerPile(crate::selection::RunnerPile::ReturnUnrezzed(
                        trace7_catalog::Side::Corp,
                    )),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_mako_shuusei_black_sheep",
        &Definition {
            event_supply: Some(&crate::selection::EventSupply {
                subtype: "sabotage",
                prompt: "Choose different sabotage events to host facedown.",
                count: 5,
                viruses: 4,
            }),
            triggers: &[
                on(
                    Event::OpeningStack,
                    Effect::RunnerPile(crate::selection::RunnerPile::CreateEvents),
                ),
                on(
                    Event::SuccessfulCentralEnded,
                    Effect::RunnerPile(crate::selection::RunnerPile::PlayHeld),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_the_horde_defiant_disenfrancistos",
        &Definition {
            triggers: &[on(
                Event::FirstHqOrRdSuccess,
                Effect::Runner(crate::RunnerEffect::ChooseModes),
            )],
            modes: Some(&HORDE),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_iris_capital_trading_tomorrow",
        &Definition {
            starting_upgrade: Some("reboot_consolidation"),
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                price: crate::orders::InstallPrice::Free,
                after: Some(|_| Some(crate::orders::Benefit::RezFree)),
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_echo_memvaults_reality_reimagined",
        &Definition {
            bonuses: crate::bonuses::Bonuses {
                reverse_identity: Some((0, &["division", "digital"])),
                ..crate::bonuses::Bonuses::NONE
            },
            modifiers: &[Modifier::PreventFlatlineOnReverse],
            triggers: &[crate::behavior::when(Event::RunnerTurnEnded, |ctx| {
                use crate::behavior::{Damage, Decision};
                if ctx.face == 0 {
                    Decision::Apply(|g| {
                        g.queue(&[
                            Effect::UnpreventableDamage(Damage::Core, 2),
                            Effect::SetFace(1),
                        ])
                    })
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_sonia_nahar_steadfast_salvager",
        &Definition {
            modifiers: &[
                Modifier::HeapProgramFaction("shaper"),
                Modifier::HeapInstallTaxPerPower,
            ],
            triggers: &[on(
                Event::HeapProgramInstalled,
                Effect::Runner(crate::RunnerEffect::Power(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_dionysus_bagbiter_luxe_larcenist",
        &Definition {
            modifiers: &[
                Modifier::BlockInstallSubtype("job"),
                Modifier::BlockInstallSubtype("connection"),
                Modifier::ExtraBreach(crate::Target::HqOrRd, 1),
            ],
            triggers: &[crate::behavior::when(Event::Stolen, |_| {
                crate::behavior::Decision::Apply(|g| {
                    let credits = g.context().stats.runner_credits;
                    g.lose_credits(Side::Runner, credits);
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_gandiva_therapeutics_tailored_security",
        &Definition {
            agenda_requirement: Some(|card| {
                -i16::from(card.points == Some(2) && !card.has_subtype("initiative"))
            }),
            block_fast_score: Some(|card| card.points == Some(2)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_sizzler_igniting_the_discourse",
        &Definition {
            triggers: &[crate::behavior::when(Event::FirstScoredTitle, |_| {
                crate::behavior::Decision::Apply(|g| {
                    g.gain(Side::Corp, 1)?;
                    if g.context().stats.bad_pub > 0 {
                        g.queue(&[Effect::RemoveBadPublicity(1)])?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_nisei_division_the_next_generation",
        &Definition {
            modifiers: &[Modifier::PsiIncome(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_haarpsichord_studios_entertainment_unleashed",
        &Definition {
            modifiers: &[Modifier::OneNonArchivesStealPerTurn],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_exile_streethawk",
        &Definition {
            ai: &[Hint::ExtraDraw],
            reactions: &[Reaction::new(Event::HeapProgramInstalled, |g| {
                OrderHint::draw(g, Side::Runner, 2)
            })],
            triggers: &[on(Event::HeapProgramInstalled, Effect::Draw(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_grndl_power_unleashed",
        &crate::historical::identity::grndl(7),
    ),
    (
        "reboot_chaos_theory_wunderkind",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_nbn_the_world_is_yours",
        &Definition {
            modifiers: &[Modifier::MaxHand(3)],
            ..Definition::EMPTY
        },
    ),
];

const HORDE: crate::modes::Menu = {
    use crate::modes::{Count, Label, Menu, OptionText, Reward};
    Menu {
        count: Count::PowerCycle("Choose one effect, then remove all power counters."),
        choices: &[
            OptionText::new(
                "gain",
                Reward::Gain(2),
                Label::Number("Gain {0} credits", 2),
            ),
            OptionText::new("draw", Reward::Draw(1), Label::Text("Draw 1 card")),
            OptionText::new(
                "click",
                Reward::Instructions(
                    crate::modes::Key::GainClick,
                    &[
                        Effect::Damage(crate::behavior::Damage::Net, 1),
                        Effect::GainClicks(1),
                    ],
                ),
                Label::Combined("Suffer 1 net damage", "Gain 1 click"),
            ),
            OptionText::new(
                "loss",
                Reward::Instructions(
                    crate::modes::Key::CorpLoss,
                    &[Effect::GainFor(trace7_catalog::Side::Corp, -1)],
                ),
                Label::CorpLoss(1),
            ),
            OptionText::new(
                "trash",
                Reward::Instructions(
                    crate::modes::Key::TrashNextAccess,
                    &[Effect::Runner(crate::RunnerEffect::TrashNextAccess)],
                ),
                Label::Text("Trash the next card accessed this run"),
            ),
        ],
    }
};
