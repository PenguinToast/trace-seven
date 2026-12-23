use crate::ability::Text;
use crate::behavior::Damage;
use crate::behavior::{Decision, when};
use crate::bonuses::{Bonuses, Changes, Spend};
use crate::limits::{TurnLimit, Usage};
use crate::prevention::{Cost as PreventionCost, Offer as Prevention};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "data_dealer",
        &Definition {
            abilities: &[click(&[Effect::Gain(9)], |_| Offer {
                quick: Some(Quick::Forfeit),
                ..Offer::gain(9)
            })
            .requires(Requirement::RunnerScoredCard)
            .pay_extra(&crate::ability::ExtraCost {
                effects: &[Effect::Runner(RunnerEffect::Response(
                    crate::Response::Forfeit,
                ))],
                label: Key("Forfeit an agenda"),
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ice_carver",
        &Definition {
            modify_strength: Some(|target| if target.encountered { -1 } else { 0 }),
            ..Definition::EMPTY
        },
    ),
    (
        "aaron_marron",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Runner(RunnerEffect::Power(2))),
                on(Event::Stolen, Effect::Runner(RunnerEffect::Power(2))),
            ],
            abilities: &[action(
                Cost::Power(1),
                &[
                    Effect::Runner(RunnerEffect::Response(crate::Response::RemoveTags(1))),
                    Effect::Draw(1),
                ],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Text::Join(&Key("Remove 1 tag"), &Key("Draw 1 card")))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "data_leak_reversal",
        &Definition {
            requires: &[Condition::AnyCentral],
            abilities: &[click(&[Effect::TrashTopRd], |_| Offer {
                label: Label::Brief,
                badge: Badge::Verb(Text::Spaced(&Key("R&D"), &Text::Opaque("{0}", "−1"))),
                ..Offer::new(Key("Trash a card from R&D"))
            })
            .requires(Requirement::Tagged)],
            ..Definition::EMPTY
        },
    ),
    (
        "human_first",
        &Definition {
            triggers: &[
                crate::on_subject(Event::Scored, |agenda| Effect::GainAgendaValue {
                    agenda,
                    side: Side::Corp,
                }),
                crate::on_subject(Event::Stolen, |agenda| Effect::GainAgendaValue {
                    agenda,
                    side: Side::Runner,
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "fan_site",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Runner, 0))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "spoilers",
        &Definition {
            triggers: &[on(Event::Scored, Effect::TrashTopRd)],
            ..Definition::EMPTY
        },
    ),
    (
        "bhagat",
        &Definition {
            triggers: &[on(Event::FirstHqSuccess, Effect::TrashTopRd)],
            ..Definition::EMPTY
        },
    ),
    (
        "earthrise_hotel",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(Event::TurnStarted, Effect::Countdown),
                on(Event::TurnStarted, Effect::Draw(2)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "safety_first",
        &Definition {
            modifiers: &[Modifier::MaxHand(-2)],
            triggers: &[on(Event::DiscardEnded, Effect::Draw(1))],
            reactions: &[
                Reaction::new(Event::DiscardEnded, |_| None).only_if(|g| g.grip_size() < 3)
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "chrome_parlor",
        &Definition {
            modifiers: &[Modifier::ProtectCybernetics],
            ..Definition::EMPTY
        },
    ),
    (
        "crash_space",
        &Definition {
            bonuses: Bonuses::recurring(2, |purpose| matches!(purpose, Spend::RemoveTag)),
            prevention: Some(|f| {
                (f.kind == Damage::Meat).then_some(Prevention::amount(3, PreventionCost::Trash))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "bio_modeled_network",
        &Definition {
            prevention: Some(|f| {
                (f.kind == Damage::Net && f.remaining > 1)
                    .then(|| Prevention::confirm(f.remaining - 1, PreventionCost::Trash))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "biometric_spoofing",
        &Definition {
            prevention: Some(|_| Some(Prevention::confirm(2, PreventionCost::Trash))),
            ..Definition::EMPTY
        },
    ),
    (
        "caldera",
        &Definition {
            prevention: Some(|f| {
                (matches!(f.kind, Damage::Net | Damage::Core) && f.funds >= 3).then_some(
                    Prevention::amount((f.funds / 3) as usize, PreventionCost::Credits(3)),
                )
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "akshara_sareen",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                clicks: 1,
                opposing_clicks: 1,
                ..Changes::default()
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "compromised_employee",
        &Definition {
            bonuses: Bonuses::recurring(1, |purpose| matches!(purpose, Spend::Trace)),
            triggers: &[on(Event::IceRezzed, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "inside_man",
        &Definition {
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Install(id) if id.card().kind == trace7_catalog::Kind::Hardware),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "symmetrical_visage",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                basic_draw_reward: 1,
                ..Changes::default()
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "theophilius_bagbiter",
        &Definition {
            bonuses: Bonuses::continuous(|s| Changes {
                hand: s.credits - 5,
                ..Changes::default()
            }),
            triggers: &[when(Event::Installed, |_| {
                Decision::Apply(|g| g.gain(Side::Runner, -g.context().stats.runner_credits))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "access_to_globalsec",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "all_nighter",
        &Definition {
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::GainClicks(2)],
                |_| Offer {
                    label: Label::Custom(Key("Trash · gain 2 clicks")),
                    quick: Some(Quick::Trash),
                    ..Offer::new(Number("Gain {0} clicks", 2))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "armitage_codebusting",
        &Definition {
            ai: &[Hint::collect(2)],
            triggers: &[
                on(Event::Installed, Effect::Load(12)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<2>()],
            ..Definition::EMPTY
        },
    ),
    (
        "beach_party",
        &Definition {
            modifiers: &[Modifier::MaxHand(5)],
            triggers: &[on(Event::TurnStarted, Effect::LoseClick)],
            ..Definition::EMPTY
        },
    ),
    (
        "borrowed_satellite",
        &Definition {
            modifiers: &[Modifier::Link(1), Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "data_folding",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted).only_if(|g| g.unused_memory() >= 2)],
            triggers: &[on(Event::TurnStarted, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_defector",
        &Definition {
            modifiers: &[Modifier::RevealBasicCorpDraw],
            ..Definition::EMPTY
        },
    ),
    (
        "drug_dealer",
        &Definition {
            triggers: &[
                on(Event::OpponentTurnStarted, Effect::Draw(1)),
                on(
                    Event::TurnStarted,
                    Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "duggars",
        &Definition {
            abilities: &[action(Cost::Click(4), &[Effect::Draw(10)], |_| Offer {
                label: Label::Brief,
                badge: Badge::Hidden,
                ..Offer::new(Number("Draw {0} cards", 10))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "emptied_mind",
        &Definition {
            triggers: &[when(Event::TurnStarted, |g| {
                if g.stats.grip == 0 {
                    Decision::Apply(|g| g.gain_clicks(Side::Runner, 1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "fester",
        &Definition {
            triggers: &[when(Event::Purged, |g| {
                if g.stats.corp_credits >= 2 {
                    Decision::Apply(|g| g.gain(Side::Corp, -2))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "gene_conditioning_shoppe",
        &Definition {
            modifiers: &[Modifier::RepeatGenetics],
            ..Definition::EMPTY
        },
    ),
    (
        "grifter",
        &Definition {
            triggers: &[when(Event::DiscardEnded, |c| {
                if c.stats.successful_run {
                    Decision::Apply(|g| g.gain(Side::Runner, 1))
                } else {
                    Decision::Apply(|g| g.trash_source())
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hard_at_work",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(2)),
                on(Event::TurnStarted, Effect::LoseClick),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "investigative_journalism",
        &Definition {
            requires: &[Condition::BadPublicity],
            abilities: &[action(
                Cost::ClickAndTrash(4),
                &[Effect::BadPublicity(1)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("{0} bad publicity", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "john_masanori",
        &Definition {
            triggers: &[
                on(Event::FirstSuccessfulRun, Effect::Draw(1)),
                on(Event::FirstFailedRun, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "kati_jones",
        &Definition {
            turn_limits: &[TurnLimit::new("Payout", Usage::Source)],
            abilities: &[
                click(&[Effect::Load(3)], |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(crate::ability::Text::Join(&Key("Load"), &Number("{0}₡", 3)))
                })
                .once()
                .mode("load", 0),
                click(&[Effect::TakeAll], |p| Offer {
                    credit_gain: true,
                    ..Offer::new(Number("Take {0}₡", p.credits.into()))
                })
                .once()
                .mode("take", 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "laguna_velasco_district",
        &Definition {
            modifiers: &[Modifier::BasicDraw(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "liberated_account",
        &Definition {
            ai: &[Hint::collect(4)],
            triggers: &[
                on(Event::Installed, Effect::Load(16)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<4>()],
            ..Definition::EMPTY
        },
    ),
    (
        "power_tap",
        &Definition {
            triggers: &[on(Event::BeforeTrace, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "professional_contacts",
        &Definition {
            abilities: &[click(&[Effect::Gain(1), Effect::Draw(1)], |_| Offer {
                label: Label::Brief,
                ..Offer::new(crate::ability::Text::Numbers(
                    "Gain {0}₡, then draw {1} cards",
                    1,
                    1,
                ))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "public_sympathy",
        &Definition {
            modifiers: &[Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "scrubber",
        &Definition {
            modifiers: &[Modifier::TrashCredits(2)],
            triggers: &[on(Event::Installed, Effect::Load(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "synthetic_blood",
        &Definition {
            triggers: &[on(Event::GeneticsDamage, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "tech_trader",
        &Definition {
            triggers: &[on(Event::PaidTrash, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "wasteland",
        &Definition {
            triggers: &[on(Event::FirstTrashedOwn, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "temple_of_the_liberated_mind",
        &Definition {
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::Power(1))], |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("+1 power"))
                })
                .mode("power", 0),
                action(Cost::Power(1), &[Effect::GainClicks(1)], |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Gain 1 click"))
                })
                .requires(Requirement::OwnTurn)
                .once()
                .mode("gain-click", 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "tri_maf_contact",
        &Definition {
            abilities: &[click(&[Effect::Gain(2)], |_| Offer::gain(2)).once()],
            triggers: &[on(
                Event::TrashedFromRig,
                Effect::Damage(crate::behavior::Damage::Meat, 3),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "underworld_contact",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::GainForLink {
                    minimum: 2,
                    amount: 1,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "wyldside",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Draw(2)),
                on(Event::TurnStarted, Effect::LoseClick),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "xanadu",
        &Definition {
            modifiers: &[Modifier::IceRezTax(1)],
            ..Definition::EMPTY
        },
    ),
];
