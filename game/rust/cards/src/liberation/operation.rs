use crate::behavior::{
    Branch, Choice, Context, Count, Damage, Decision, Detail, Label as ChoiceLabel, ModeTerms,
    ModeWarning, Prompt, when,
};
use crate::combat::{Amount, Facts, Hit, Instruction, Mode};
use crate::orders::modes::ModeId;
use crate::orders::{Benefit, Bonus, Install, Rule, ThreatOffer};
use crate::shared::prelude::*;

const DIGITAL_INCOME: Count = Count::Hq;
const MIND_DAMAGE: Hit = Hit(
    Damage::Net,
    Amount::PerTag {
        each: 1,
        cap: Some(3),
    },
);
const DAMAGE_MODE: &str = "deal-net-damage-per-tag-up-to-3";

const fn threat_purchase(credits: i16, reward: Bonus) -> Effect {
    order(Orders::OfferAtThreat(ThreatOffer {
        minimum: 3,
        credits,
        reward,
    }))
}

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
                threat_purchase(2, Bonus::LoseClick),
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
                threat_purchase(2, Bonus::ShuffleGrip),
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
                threat_purchase(3, Bonus::GainClick),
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
                Effect::gain_and_draw(6, 2),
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
            triggers: &[Instruction::DamageMode {
                id: DAMAGE_MODE,
                hit: MIND_DAMAGE,
                alternate: MIND_REFILL,
                offer: mindscaping,
            }
            .on(Event::Played)],
            ..Definition::EMPTY
        },
    ),
    (
        "oppo_research",
        &Definition {
            requires: &[Condition::InterferenceLastTurn],
            play: &[Effect::Tag(2), threat_purchase(5, Bonus::GiveTags(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "your_digital_life",
        &Definition {
            ai: &[Hint::IncomeCount(DIGITAL_INCOME)],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, g.count(DIGITAL_INCOME)))
            })],
            ..Definition::EMPTY
        },
    ),
];

fn mindscaping_damage(tags: u16) -> u16 {
    MIND_DAMAGE.amount(Facts {
        effective_tags: tags,
        ..Default::default()
    }) as u16
}

const MIND_GAIN: i16 = 4;
const MIND_DRAW: u8 = 2;
const MIND_REFILL: &[Effect] = &[
    Effect::gain_and_draw(MIND_GAIN, MIND_DRAW as u16),
    selection(Selection::TopOfDeck),
];

fn mindscaping(_ctx: &Context, mode: Mode, refill: &'static [Effect]) -> Decision {
    let damage = mode.amount;
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::OneMode([
            Some(ModeWarning::Draw(MIND_DRAW)),
            (damage == 0).then_some(ModeWarning::Message(Key("No tags"))),
        ]),
        yes: Branch::steps(
            ChoiceLabel::Mode {
                id: "gain-4-credits-draw-2-return-1-to-r-d",
                label: Key("Gain 4₡, draw 2, then put 1 on top of R&D"),
                terms: Some(&ModeTerms {
                    effect: Number("Gain {0}₡", MIND_GAIN as i32),
                    detail: Detail::Text(Number(
                        "Draw {0} cards, then put 1 from HQ on top of R&D.",
                        MIND_DRAW as i32,
                    )),
                    credit_gain: true,
                    damage: None,
                }),
            },
            refill,
        ),
        no: mode.branch(Number("Deal {0} net damage", damage as i32)),
    })
}
