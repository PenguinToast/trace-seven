use crate::behavior::{
    Branch, Choice, Context, Count, Damage, Decision, Detail, Label as ChoiceLabel, ModeTerms,
    ModeWarning, Prompt, when,
};
use crate::orders::modes::ModeId;
use crate::orders::{Benefit, Install, Rule};
use crate::shared::prelude::*;

const DAMAGE_CAP: u8 = 3;
const DAMAGE_MODE: &str = "deal-net-damage-per-tag-up-to-3";

pub(crate) const CARDS: crate::Definitions = &[
    (
        "business_as_usual",
        &Definition {
            order_rule: Some(&Rule::Modes(crate::orders::modes::Menu {
                public_trigger: None,
                install: None,
                count: crate::orders::modes::Count::SecondAtThreat(3),
                rows: &[
                    (
                        ModeId::Advance,
                        crate::orders::modes::Benefit::Targeted {
                            label: "Place 1 advancement on each of up to 2 cards",
                            empty: "Place advancements (no eligible cards)",
                            empty_mode: None,
                            requires: crate::orders::modes::Target::Advanceable,
                            effect: Effect::Corp(CorpEffect::Batch(
                                crate::orders::Batch::Advance {
                                    max: 2,
                                    each: 1,
                                    single_prompt: true,
                                    focus: false,
                                },
                            )),
                        },
                    ),
                    (
                        ModeId::RemoveVirus,
                        crate::orders::modes::Benefit::Targeted {
                            label: "Remove all virus counters from 1 card",
                            empty: "Remove virus counters (none on the board)",
                            empty_mode: Some("remove-virus-none"),
                            requires: crate::orders::modes::Target::Virus,
                            effect: order(Orders::ClearViruses),
                        },
                    ),
                ],
            })),
            play: &[order(Orders::Modes(crate::orders::modes::Progress::First))],
            ..Definition::EMPTY
        },
    ),
    (
        "pivot",
        &Definition {
            play: &[
                Effect::Corp(CorpEffect::ToHq(crate::orders::Search::AgendaOrOperation(
                    3,
                ))),
                order(Orders::PlayOrInstallAtThreat(3)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "active_policing",
        &Definition {
            requires: &[Condition::InterferenceLastTurn],
            play: &[
                order(Orders::InstallFrom(Origin::Hand)),
                Effect::Corp(CorpEffect::NextActions(-1)),
                order(Orders::OfferAtThreat {
                    minimum: 3,
                    credits: 2,
                    reward: crate::orders::Bonus::LoseClick,
                }),
            ],
            order_rule: Some(&Rule::Install(Install {
                focus: false,
                quote: true,
                decline: Some("Skip install"),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "bring_them_home",
        &Definition {
            requires: &[Condition::InterferenceLastTurn],
            play: &[
                order(Orders::RevealToStack {
                    count: 2,
                    shuffle: false,
                }),
                order(Orders::OfferAtThreat {
                    minimum: 3,
                    credits: 2,
                    reward: crate::orders::Bonus::ShuffleGrip,
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "sudden_commandment",
        &Definition {
            play: &[Effect::Draw(2), order(Orders::PlayNonterminal)],
            triggers: &[on(
                Event::FirstMandate,
                order(Orders::OfferAtThreat {
                    minimum: 3,
                    credits: 3,
                    reward: crate::orders::Bonus::GainClick,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "greasing_the_palm",
        &Definition {
            play: &[Effect::Gain(5), order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                focus: false,
                quote: true,
                prompt: "Install a card from HQ?",
                decline: Some("Skip install"),
                hint: Some(|state| {
                    (state.removable_tags > 0).then_some(
                        "Then you may remove 1 tag to place an advancement counter on it.",
                    )
                }),
                after: Some(|s| (s.removable_tags > 0).then_some(Benefit::OfferTagForAdvancement)),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "armed_asset_protection",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let types = g.count(Count::FaceupArchiveTypes);
                    let bonus = if g.count(Count::FaceupAgendas) > 0 {
                        2
                    } else {
                        0
                    };
                    g.gain(Side::Corp, 3 + types + bonus)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_hospitality",
        &Definition {
            play: &[
                // Resolve credit reactions only after drawing both cards.
                Effect::GainAndDraw {
                    credits: 6,
                    cards: 2,
                },
                Effect::Corp(CorpEffect::ToHq(crate::orders::Search::Recover)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mindscaping",
        &Definition {
            timing: crate::eligibility::Timing {
                damage_threat: Some(|p| {
                    p.removable_tags > 0
                        && p.grip < usize::from(mindscaping_damage(p.effective_tags))
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            ai: &[Hint::DamagePerTag {
                cap: DAMAGE_CAP,
                mode: DAMAGE_MODE,
            }],
            triggers: &[when(Event::Played, mindscaping)],
            ..Definition::EMPTY
        },
    ),
    (
        "oppo_research",
        &Definition {
            requires: &[Condition::InterferenceLastTurn],
            play: &[
                Effect::Tag(2),
                Effect::Corp(CorpEffect::OptionalTagForCredits {
                    minimum: 3,
                    credits: 5,
                    tags: 2,
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "your_digital_life",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, g.count(Count::Hq)))
            })],
            ..Definition::EMPTY
        },
    ),
];

fn mindscaping_damage(tags: u16) -> u16 {
    tags.min(u16::from(DAMAGE_CAP))
}

fn mindscaping(ctx: &Context) -> Decision {
    const GAIN: i16 = 4;
    const DRAW: u8 = 2;
    let damage = mindscaping_damage(ctx.stats.effective_tags);
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::OneMode([
            Some(ModeWarning::Draw(DRAW)),
            (damage == 0).then_some(ModeWarning::Message(Key("No tags"))),
        ]),
        yes: Branch::new(
            ChoiceLabel::Mode {
                id: "gain-4-credits-draw-2-return-1-to-r-d",
                label: Key("Gain 4₡, draw 2, then put 1 on top of R&D"),
                terms: Some(&ModeTerms {
                    effect: Number("Gain {0}₡", GAIN as i32),
                    detail: Detail::Text(Number(
                        "Draw {0} cards, then put 1 from HQ on top of R&D.",
                        DRAW as i32,
                    )),
                    credit_gain: true,
                    damage: None,
                }),
            },
            |game| {
                game.queue(&[
                    Effect::GainAndDraw {
                        credits: GAIN,
                        cards: DRAW.into(),
                    },
                    selection(Selection::TopOfDeck),
                ])
            },
        ),
        no: Branch::new(
            ChoiceLabel::Mode {
                id: DAMAGE_MODE,
                label: Number("Deal {0} net damage", damage.into()),
                terms: None,
            },
            |game| {
                game.damage(
                    mindscaping_damage(game.context().stats.effective_tags).into(),
                    Damage::Net,
                )
            },
        ),
    })
}
