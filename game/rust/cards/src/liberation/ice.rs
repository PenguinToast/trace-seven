use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "starlit_knight",
        &Definition {
            modifiers: &[Modifier::ThreatEndRunPerTag(4)],
            ice: Some(ice(&[Subroutine::Tag(1), Subroutine::Tag(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "tree_line",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::StrengthPerAdvancement],
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[Effect::Corp(CorpEffect::AdvanceIce(3))],
            )],
            ice: Some(ice(&[Subroutine::GainAndEndRun(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "virtual_service_agent",
        &Definition {
            triggers: &[on(Event::PassedWithoutDecoder, Effect::Tag(1))],
            ice: Some(ice(&[Subroutine::LoseCredits(1)])),
            ..Definition::EMPTY
        },
    ),
];
