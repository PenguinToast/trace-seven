use crate::bonuses::{Bonuses, Changes};
use crate::selection::trade::{Area, Trade};
use crate::shared::prelude::*;

const CARTOGRAPHER: crate::ability::PerPower = crate::ability::PerPower {
    before: &[Effect::Gain(6)],
    each: &[Effect::Gain(-1), Effect::Draw(1)],
    after: &[Effect::Countdown],
};

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_neutralizing_agent",
        &Definition {
            modifiers: &[Modifier::TrashNamedOnAccess(1)],
            triggers: &[
                crate::behavior::when(Event::Installed, |_| crate::behavior::Decision::Name {
                    hint: crate::behavior::Naming::Archives,
                    historical: true,
                    then: |g, id| {
                        g.name_print(id);
                        Ok(())
                    },
                }),
                crate::behavior::when(Event::Activated, |_| {
                    crate::behavior::Decision::Apply(|g| g.add_to_score(Side::Runner, 1))
                }),
            ],
            abilities: &[action(
                Cost::ClickPower(3),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer {
                    quick: Some(Quick::Spend),
                    cost: Some(Number("{0} power", 3)),
                    ..Offer::new(crate::ability::Text::Count("{n} agenda point", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_calling_card",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::DesignateServer(
                        crate::selection::Designation::Target,
                    )),
                ),
                on(Event::TurnStarted, Effect::Countdown),
                on(Event::Emptied, Effect::TrashSelf),
                crate::on_designated(Event::Emptied, |target| {
                    Effect::Runner(RunnerEffect::RunAt {
                        target,
                        spec: Run {
                            gain_after_success: 6,
                            ..Run::ANY
                        },
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_vipaka",
        &Definition {
            modifiers: &[Modifier::BreakerStrengthOf("klesha", 1)],
            triggers: &[on(
                Event::ScoreFromHeap,
                Effect::Runner(RunnerEffect::OfferReinstall),
            )],
            abilities: &[click(&[Effect::TrashSelf], |_| Offer {
                badge: Badge::Verb(Key("Trash")),
                ..Offer::new(Key("Trash this card"))
            })
            .usable_by(crate::ability::Activator::Corp)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_cartographer",
        &Definition {
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(4))),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[CARTOGRAPHER.action(3, |p| {
                let quote = CARTOGRAPHER.economy(p.power);
                Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(crate::ability::Text::GainAndDraw {
                        credits: quote.credits as i16,
                        cards: quote.draw as i16,
                    })
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_karim_hamdan",
        &Definition {
            trade: Some(&Trade {
                accepts: |id| {
                    matches!(
                        id.card().kind,
                        trace7_catalog::Kind::Hardware | trace7_catalog::Kind::Program
                    )
                },
                hint: Some(crate::ability::Text::Join(
                    &Number("Draw {0} cards", 1),
                    &Number("Gain {0} credits", 1),
                )),
                ..Trade::trash(
                    Area::Grip,
                    "Trash a card from the grip",
                    &[Effect::Draw(1), Effect::Gain(1)],
                )
            }),
            triggers: &[on(
                Event::TurnStarted,
                Effect::RunnerPile(crate::selection::RunnerPile::Trade),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_zdnet_access",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Load(15)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<3>()
                .once()
                .requires(Requirement::SuccessfulCentral)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_human_rights_riot",
        &Definition {
            ai: &[crate::ai::Hint::TrashPayoff],
            triggers: &[
                on(Event::FirstCentralAccessTrash, Effect::Gain(1)),
                on(
                    Event::FirstCentralAccessTrash,
                    Effect::Corp(CorpEffect::TrashFromHand),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_lab_rat",
        &Definition {
            ai: &[crate::ai::Hint::IncomeWithHandPenalty],
            bonuses: Bonuses::continuous(|facts| Changes {
                hand: -facts.power,
                ..Changes::default()
            }),
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(5))),
                crate::behavior::when(Event::TurnStarted, |_| {
                    crate::behavior::Decision::Apply(|g| {
                        let last = g.context().power <= 1;
                        let effects = [
                            Effect::Runner(RunnerEffect::SpendPowerIfAny),
                            Effect::Gain(2),
                            Effect::TrashSelf,
                        ];
                        g.queue(&effects[..if last { 3 } else { 2 }])
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_snikr",
        &Definition {
            triggers: &[on(Event::TurnEndedAfterTrash, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_angel_arena",
        &crate::historical::resource::power_arena::<2>(),
    ),
    (
        "reboot_muertos_gang_member",
        &crate::historical::resource::gang_member::<2>(),
    ),
    (
        "reboot_tallie_perrault",
        &crate::historical::resource::report::<2>(),
    ),
    (
        "reboot_armitage_codebusting",
        &Definition {
            triggers: &[
                crate::shared::fixed_install(Effect::Load(16)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<2>()],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_borrowed_satellite",
        &Definition {
            modifiers: &[Modifier::Link(1), Modifier::MaxHand(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_synthetic_blood",
        &Definition {
            triggers: &[on(Event::GeneticsDamage, Effect::Draw(2))],
            ..Definition::EMPTY
        },
    ),
];
