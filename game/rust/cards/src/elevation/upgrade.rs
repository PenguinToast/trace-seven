use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
use crate::eligibility::Timing;
use crate::orders::Rule;
use crate::shared::prelude::*;

const MITRA_GAIN: i16 = 3;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "mercia_b4ll4rd",
        &Definition {
            prompt_alias: Some("Mercia"),
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                prompt: "Install ice with a {0}-credit discount and move {1}?",
                filter: crate::orders::Filter::Ice,
                price: crate::orders::InstallPrice::Discount(1),
                quote: true,
                after: Some(|_| Some(crate::orders::Benefit::MoveSourceHere)),
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[on(
                Event::CorpActionPhaseEnded,
                crate::orders::order(Orders::InstallFrom(Origin::Hand)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "mahkota_langit_grid",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::LocalRezIceOrAsset,
            modifiers: &[Modifier::AssetTrashCostHere(2)],
            bonuses: crate::bonuses::Bonuses::recurring(2, |payment| {
                matches!(payment, crate::bonuses::Spend::Rez { here: true, card }
                if matches!(card.card().kind, trace7_catalog::Kind::Ice | trace7_catalog::Kind::Asset))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "mitra_aman",
        &Definition {
            timing: Timing {
                before_approach: true,
                smart_rez: Some(|w| {
                    matches!(w.paid, PaidWindow::Initiation | PaidWindow::Inward)
                        && w.at_server
                        && w.has_ice_ahead
                }),
                ..Timing::DEFAULT
            },
            triggers: &[crate::Trigger::preview(
                Event::ApproachIce,
                crate::TurnQuestion::TrashForCreditsAndSwap(MITRA_GAIN),
                |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Source(
                            "Trash {0} for 3 credits and a possible swap?",
                        )),
                        yes: Branch::steps(
                            Label::Preview(crate::ability::Text::Key("Trash")),
                            const {
                                &[
                                    Effect::TrashSelf,
                                    Effect::Gain(MITRA_GAIN),
                                    selection(Selection::SwapApproached),
                                ]
                            },
                        ),
                        no: Branch::new(
                            Label::Preview(crate::ability::Text::Key("Keep upgrade")),
                            |_| Ok(()),
                        ),
                    })
                },
            )],
            order_rule: Some(&Rule::ReplaceIce {
                archives: true,
                prompt: "Replace {0}?",
                hint: "The old ice goes to HQ or Archives, wherever the new ice came from. You keep the 3 credits either way.",
                verb: "Swap in",
                decline: "Keep current ice",
            }),
            ..Definition::EMPTY
        },
    ),
];
