use crate::eligibility::Timing;
use crate::run::BypassLimit;
use crate::shared::prelude::*;

const JOY_RIDE_DRAW: u8 = 5;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "the_price",
        &Definition {
            play: &[Effect::TrashStackAndInstall { count: 4, discount: 3 }],
            ..Definition::EMPTY
        },
    ),
    (
        "bahia_bands",
        &Definition {
            timing: Timing {
                reads_stack: Some(|w| w.name == "approach-server"),
                ..Timing::DEFAULT
            },
            run_notes: crate::RunNotes::CHOOSE,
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
        "s_dobrado",
        &Definition {
            run_notes: crate::RunNotes {
                bypasses: &[
                    BypassLimit { label: "First ice bypass", threat: 0, click_prompt: None },
                    BypassLimit { label: "Second ice bypass", threat: 4,
                        click_prompt: Some((1, "Spend 1 click to bypass {0}?")) },
                ],
                ..crate::RunNotes::CHOOSE
            },
            play: &[Effect::StartRun(Run { target: Target::Central, ..Run::ANY })],
            ..Definition::EMPTY
        },
    ),
    (
        "trick_shot",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                credits: 4,
                store_on_success: 2,
                extra_access: AccessCount::Extra(1),
                follow_up:Some(crate::FollowUp::Remote),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "spree",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            timing: Timing {
                smart_stop: Some(|w|w.name=="approach-ice" && w.runner.trojan_before_encounter()),
                ..Timing::DEFAULT
            },
            play: &[Effect::Runner(RunnerEffect::Power(3)),Effect::StartRun(Run::ANY)],
            abilities:&[action(Cost::Power(1),&[Effect::RehostTrojan],|_|Offer {
                label:Label::Custom(Key("Spend 1 power counter to move an installed trojan")),
                badge:Badge::Hidden,
                cost:Some(crate::ability::Text::Count("{n} power counter",1)),
                cue:Some("host"),
                ..Offer::new(Key("Host 1 installed trojan program on a piece of ice protecting the attacked server"))
            }).requires(Requirement::RehostTrojan)],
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
