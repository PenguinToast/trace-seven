use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "anemone",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                rule(CampaignEffect::TrashForNet(2)),
            )],
            ice: Some(ice(&[Subroutine::NetDamage(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "envelopment",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::ChangePower(4))),
                on(
                    Event::TurnStarted,
                    Effect::Corp(CorpEffect::ChangePower(-1)),
                ),
            ],
            modifiers: &[Modifier::EndRunPerPower],
            ice: Some(ice(&[Subroutine::TrashThisIce])),
            ..Definition::EMPTY
        },
    ),
    (
        "hakarl_1_0",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                Effect::Corp(CorpEffect::DerezToLockBioroids),
            )],
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[Subroutine::CoreDamage(1), Subroutine::EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "mestnichestvo",
        &Definition {
            advanceable: true,
            triggers: &[on(
                Event::Encountered,
                rule(CampaignEffect::AdvanceForLoss(3)),
            )],
            ice: Some(ice(&[Subroutine::LoseCredits(3), Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
];
