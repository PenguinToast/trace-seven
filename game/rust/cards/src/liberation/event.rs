use crate::eligibility::Timing;
use crate::shared::prelude::*;

const JOY_RIDE_DRAW: u8 = 5;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "bahia_bands",
        &Definition {
            timing: Timing {
                reads_stack: Some(|w| w.name == "approach-server"),
                ..Timing::DEFAULT
            },
            run_notes: crate::RunNotes {
                server_prompt: "Choose a server",
                ..crate::RunNotes::STANDARD
            },
            modes: Some(&BAHIA_BANDS),
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[on(
                Event::SuccessfulRun,
                Effect::Runner(RunnerEffect::ChooseModes),
            )],
            modifiers: &[Modifier::TrashBudget],
            ..Definition::EMPTY
        },
    ),
    (
        "joy_ride",
        &Definition {
            timing: Timing {
                reads_stack: Some(|w| w.name == "approach-server" && w.server == Some("rd")),
                ..Timing::DEFAULT
            },
            reactions: &[Reaction::new(Event::SuccessfulRun, |g| {
                OrderHint::draw(g, Side::Runner, JOY_RIDE_DRAW)
            })
            .quoted(|_| crate::reactions::Quote::text("Draw 5 cards."))],
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                draw_on_success: JOY_RIDE_DRAW,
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
