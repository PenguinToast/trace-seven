use crate::behavior::{
    Branch, Choice, Context, Count, Damage, Decision, Detail, Label as ChoiceLabel, ModeTerms,
    ModeWarning, Prompt, when,
};
use crate::orders::{Benefit, Install, Rule};
use crate::shared::prelude::*;

const DAMAGE_CAP: u8 = 3;
const DAMAGE_MODE: &str = "deal-net-damage-per-tag-up-to-3";

pub(crate) const CARDS: crate::Definitions = &[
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
                    (state.tags > 0).then_some(
                        "Then you may remove 1 tag to place an advancement counter on it.",
                    )
                }),
                after: Some(|s| (s.tags > 0).then_some(Benefit::OfferTagForAdvancement)),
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
                Effect::Gain(6),
                Effect::Draw(2),
                Effect::Corp(CorpEffect::ToHq(crate::orders::Search::Recover)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mindscaping",
        &Definition {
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

fn mindscaping(ctx: &Context) -> Decision {
    const GAIN: i16 = 4;
    const DRAW: u8 = 2;
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::OneMode([Some(ModeWarning::Draw(DRAW)), Some(ModeWarning::NoTags)]),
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
                    Effect::Gain(GAIN),
                    Effect::Draw(DRAW),
                    selection(Selection::TopOfDeck),
                ])
            },
        ),
        no: Branch::new(
            ChoiceLabel::Mode {
                id: DAMAGE_MODE,
                label: Number("Deal {0} net damage", ctx.stats.tags.min(DAMAGE_CAP).into()),
                terms: None,
            },
            |game| {
                game.damage(
                    game.context().stats.tags.min(DAMAGE_CAP).into(),
                    Damage::Net,
                )
            },
        ),
    })
}
