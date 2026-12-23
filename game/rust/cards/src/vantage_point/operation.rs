use crate::behavior::{
    Branch, Choice, Decision, Detail, Label as ChoiceLabel, ModeTerms, Prompt, when,
};
use crate::orders::{Filter, Install, Rule};
use crate::shared::prelude::*;

fn reward<const GAIN: i16, const CHANGE: i16>(label: &'static str) -> Branch {
    Branch::new(
        ChoiceLabel::Described(
            Key(label),
            const {
                &ModeTerms {
                    effect: Number("Gain {0}₡", GAIN as i32),
                    detail: Detail::Text(Key(if CHANGE < 0 {
                        "Runner gets 1 fewer click next turn."
                    } else {
                        "Runner gets 1 extra click next turn."
                    })),
                    credit_gain: true,
                    damage: None,
                }
            },
        ),
        |g| {
            g.gain(Side::Corp, GAIN)?;
            g.change_next_clicks(CHANGE)
        },
    )
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "retirement_plan",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Archives))],
            order_rule: Some(&Rule::Install(Install {
                filter: Filter::ExceptUpgrade,
                focus: false,
                optional: false,
                quote: true,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "realloc",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(
                crate::orders::Batch::DerezIceForCost(2),
            ))],
            ..Definition::EMPTY
        },
    ),
    (
        "flood_the_market",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let count = u8::try_from(g.count(crate::behavior::Count::ProtectedRemotes))
                        .map_err(|_| "Advancement limit")?;
                    g.queue(&[order(Orders::PlaceOn {
                        count,
                        target: crate::orders::Placement::Advanceable,
                    })])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "caveat_emptor",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Adjust the Runner’s next turn")),
                    yes: reward::<6, -1>("Gain 6₡ · Runner gets 1 fewer click"),
                    no: reward::<10, 1>("Gain 10₡ · Runner gets 1 extra click"),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reanimation_protocol",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Archives))],
            order_rule: Some(&Rule::Install(Install {
                prompt: "Install and rez ice from Archives",
                filter: Filter::Ice,
                focus: false,
                optional: false,
                price: crate::orders::InstallPrice::Split(10),
                after_rez: Some(|p| {
                    if p.card().has_subtype("liability") {
                        &[]
                    } else {
                        &[Effect::BadPublicity(1)]
                    }
                }),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "vulture_fund",
        &Definition {
            play: &[Effect::Gain(14), Effect::BadPublicity(1)],
            ..Definition::EMPTY
        },
    ),
];
