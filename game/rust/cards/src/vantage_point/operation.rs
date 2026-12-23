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
        "unleash",
        &Definition {
            pay_requires: &[Condition::RemovableTag],
            pay_extra: &[Effect::RemoveTags(1)],
            play: &[selection(Selection::RezToFire)],
            ..Definition::EMPTY
        },
    ),
    (
        "cultivate",
        &Definition {
            order_rule: Some(&Rule::DeferredOrder),
            play: &[Effect::SiftRd {
                count: 5,
                step: crate::selection::Sift::Trash,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "scapegoat",
        &Definition {
            order_rule: Some(&Rule::Target(crate::selection::Target {
                prompt: "Shuffle a Runner card into the stack",
                focus: false,
                purpose: "",
                destination: crate::selection::Destination::ShuffleIntoStack,
                ..crate::selection::Target::trash(|_| true)
            })),
            triggers: &[when(Event::Played, |ctx| {
                const fn terms(detail: &'static str) -> ModeTerms {
                    ModeTerms {
                        effect: Key("Shuffle 1 installed card into your stack"),
                        detail: Detail::Text(Key(detail)),
                        credit_gain: false,
                        damage: None,
                    }
                }
                let shuffle = if ctx.stats.runner_installed > 0 {
                    ChoiceLabel::Described(
                        Key("Corp picks 1 installed card to shuffle into your stack"),
                        &const { terms("Corp chooses") },
                    )
                } else {
                    ChoiceLabel::Described(
                        Key("Shuffle into stack · nothing installed"),
                        &const { terms("No eligible installed card") },
                    )
                };
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Choose what the Corp gets to do")),
                    yes: Branch::named_choice(
                        "publicity",
                        Number("Remove {0} bad publicity", ctx.stats.bad_pub.min(2).into()),
                        &[Effect::RemoveBadPublicity(2)],
                    ),
                    no: Branch::steps(
                        shuffle,
                        const { &[selection(Selection::Installed { margin: 0 })] },
                    )
                    .named("shuffle"),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "myoshu",
        &Definition {
            requires: &[Condition::ScoredOlderAgenda],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Corp, 2))
            })],
            ..Definition::EMPTY
        },
    ),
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
                crate::orders::Batch::SelectRezzed {
                    kind: trace7_catalog::Kind::Ice,
                    count: 2,
                },
            ))],
            batch: Some(|_| crate::batches::Plan {
                prompt: Some(crate::ability::Text::Key("Choose 2 pieces of ice to derez")),
                hint: Some(crate::ability::Text::Key(
                    "Gain the printed rez cost of each in credits.",
                )),
                focus: false,
                verb: Some("Derez"),
                purpose: Some("derez"),
                gain: Some(|id| id.card().cost.unwrap_or_default()),
                after: |result, _| {
                    let mut steps = crate::batches::Steps::new();
                    for ice in result.targets {
                        steps.push(Effect::Gain(ice.id.card().cost.unwrap_or_default()));
                        steps.push(Effect::DerezTarget(ice.uid));
                    }
                    Ok(steps)
                },
                ..crate::batches::Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "flood_the_market",
        &Definition {
            ai: &[crate::ai::Hint::ProtectedRemoteAdvancement],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let count = g.count(crate::behavior::Count::ProtectedRemotes);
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
                    yes: reward::<6, -1>("Gain 6₡ · Runner gets 1 fewer click").named("lose-click"),
                    no: reward::<10, 1>("Gain 10₡ · Runner gets 1 extra click").named("gain-click"),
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
