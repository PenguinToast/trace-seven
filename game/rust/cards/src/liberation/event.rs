use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "bahia_bands",
        &Definition {
            modes: Some(&BAHIA_BANDS),
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[on(
                Event::SuccessfulRun,
                Effect::Runner(RunnerEffect::Response(Response::Rewards(0))),
            )],
            modifiers: &[Modifier::TrashBudget],
            ..Definition::EMPTY
        },
    ),
    (
        "joy_ride",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                draw_on_success: 5,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "strike_fund",
        &Definition {
            ai: &[Hint::credits(4)],
            play: &[Effect::Gain(4)],
            triggers: &[on(
                Event::GripOrDeckTrash,
                Effect::Runner(RunnerEffect::OptionalTrashGain(2)),
            )],
            ..Definition::EMPTY
        },
    ),
];

const BAHIA_BANDS: crate::modes::Menu = {
    use crate::modes::{Count, Label::Text, Menu, OptionText, Reward};
    Menu {
        count: Count::Fixed(2),
        choices: &[
            OptionText::new("draw-2-cards", Reward::Draw(2), Text("Draw 2 cards")),
            OptionText::new(
                "install-at-a-1-credit-discount",
                Reward::Install { discount: 1 },
                Text("Install from your grip for 1₡ less"),
            )
            .warn("Nothing to install"),
            OptionText::new("remove-1-tag", Reward::RemoveTags(1), Text("Remove 1 tag"))
                .warn("No tags"),
            OptionText::new(
                "get-4-credits-for-trashing",
                Reward::TrashBudget(4),
                Text("4₡ for trash costs this run"),
            ),
        ],
    }
};
