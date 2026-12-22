use crate::eligibility::{Pass, Timing, Window};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "b_1001",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| w.name == "approach-server" || !w.passed_tag),
                smart_rez: Some(|w| w.name == "approach-server" && tagged_elsewhere(w)),
                on_pass: Some(|w| tagged_elsewhere(w).then_some(Pass::UntilNextTag)),
                ..Timing::DEFAULT
            },
            paid: Some(|_, g| g.attacking_other_server()),
            abilities: &[action(
                Cost::RemoveTag,
                &[Effect::Corp(CorpEffect::RemoveTagAndEndRun)],
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "balanced_coverage",
        &Definition {
            triggers: &[on(Event::TurnStarted, order(Orders::Predict(2)))],
            ..Definition::EMPTY
        },
    ),
    (
        "federal_fundraising",
        &Definition {
            triggers: &[on(Event::TurnStarted, order(Orders::Look(3)))],
            ..Definition::EMPTY
        },
    ),
    (
        "the_powers_that_be",
        &Definition {
            triggers: &[on(
                Event::AgendaScored,
                order(Orders::InstallFrom(Origin::HandOrArchives)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "wage_workers",
        &Definition {
            triggers: &[on(
                Event::ThirdAction,
                Effect::Corp(CorpEffect::GainClicks(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "warm_reception",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, order(Orders::InstallFrom(Origin::Hand))),
                on(Event::TurnStarted, order(Orders::PairDerez)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "working_prototype",
        &Definition {
            ai: &[Hint::EconomyAction {
                mode: Some("gain"),
                payout: Payout::Fixed(3),
            }],
            triggers: &[on(
                Event::CardRezzed,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[
                action(Cost::ClickPower(1), &[Effect::Gain(3)]).mode("gain", 0),
                action(
                    Cost::ClickPower(5),
                    &[Effect::Gain(6), order(Orders::ReturnResource)],
                )
                .mode("return-resource", 1),
            ],
            ..Definition::EMPTY
        },
    ),
];

fn tagged_elsewhere(w: &Window<'_>) -> bool {
    w.tags > 0 && w.server.is_some() && !w.at_server
}
