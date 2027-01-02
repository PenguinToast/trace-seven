use crate::eligibility::Timing;
use crate::run::BypassLimit;
use crate::shared::prelude::*;

const JOY_RIDE_DRAW: u8 = 5;

use crate::modes::{Count as MenuCount, Label as MenuLabel, Menu, OptionText, Reward};
use crate::selection::{Instead, RunInstruction as Instruction};

const HEAP_INSTALLS: Menu = Menu {
    count: MenuCount::OrderAtThreat {
        below: crate::modes::Key::InstallFromHeap(trace7_catalog::Kind::Resource),
        prompt: "Choose the order. You can skip either install.",
    },
    choices: &[
        OptionText::new(
            "install-a-resource",
            Reward::InstallFromHeap {
                kind: trace7_catalog::Kind::Resource,
                discount: 2,
            },
            MenuLabel::Text("Install a resource from the heap for 2₡ less"),
        )
        .warn("No eligible resource"),
        OptionText::new(
            "install-a-program",
            Reward::InstallFromHeap {
                kind: trace7_catalog::Kind::Program,
                discount: 0,
            },
            MenuLabel::Text("Install a program from the heap"),
        )
        .warn("No eligible program"),
    ],
};

pub(crate) const CARDS: crate::Definitions = &[
    ("chrysopoeian_skimming", &Definition { play:&[Effect::RunnerPile(crate::selection::RunnerPile::AgendaOrPeek(3))], ..Definition::EMPTY }),
    ("meeting_of_minds", &Definition { play:&[Effect::OfferResourceSearch(None)], ..Definition::EMPTY }),
    ("burner", &Definition { play:&[Effect::StartRun(Run{target:Target::Hq,..Run::ANY})],
        run_notes:crate::RunNotes{instead: Some(crate::selection::Instead::PlaceHqSample(3)),..crate::RunNotes::STANDARD}, ..Definition::EMPTY }),
    ("eye_for_an_eye", &Definition { requires:&[Condition::RunnerUntagged],
        play:&[Effect::StartRun(Run{target:Target::Hq,extra_access:AccessCount::Extra(1),..Run::ANY})],
        triggers:&[
            on(Event::OwnTargetSuccessful, Effect::Tag(1)),
            on(Event::OwnTargetSuccessful, Effect::Runner(RunnerEffect::GrantRunAccess)),
        ],
        modifiers:&[Modifier::AccessTrashWithGrip(1)], ..Definition::EMPTY }),
    ("window_of_opportunity",&Definition{
        play:&[
            Effect::Runner(RunnerEffect::DiscountInstall {
                review_target:false,
                cards:crate::selection::GripInstall::OptionalEquipment,
                amount:0
            }),
            Effect::StartRun(Run::ANY),
        ],
        run_notes:crate::RunNotes{
            deferred_target:true,
            server_prompt:"Where will you run and derez ice?",
            install_before_run:Some(("Install a program or hardware before the run?","Then choose a server and derez 1 ice there if you can.")),
            ..crate::RunNotes::CHOOSE
        },
        triggers:&[
            on(Event::OwnRunStarted,Effect::RunInstruction(Instruction::DerezProtector)),
            on(Event::OwnRunEnded,Effect::RunInstruction(Instruction::RestoreIce)),
        ],
        reactions:&[
            Reaction::when(Event::OwnRunStarted,|facts|facts.has_rezzed_protector()),
            Reaction::when(Event::OwnRunEnded,|facts|facts.can_restore_ice()),
        ],
        ..Definition::EMPTY
    }),
    ("privileged_access",&Definition{
        requires:&[Condition::RunnerUntagged],
        play:&[Effect::StartRun(Run{target:Target::Archives,..Run::ANY})],
        run_notes:crate::RunNotes{
            instead:Some(Instead::Execute(Instruction::SourceTag(1))),
            ..crate::RunNotes::CHOOSE
        },
        triggers:&[on(Event::OwnTagApplied,Effect::RunInstruction(Instruction::AllModesAtThreat(3)))],
        modes:Some(&HEAP_INSTALLS),
        ..Definition::EMPTY
    }),
    ("ashen_epilogue", &Definition { play:&[Effect::ShuffleHandAndDiscard, Effect::RemoveFromTop(5, crate::Removal::LeaveGame),Effect::Draw(5)],
        remove_after_play: Some(crate::Removal::LeaveGame), ..Definition::EMPTY }),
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
                reads_stack: Some(|w| w.paid == PaidWindow::ApproachServer),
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
                reads_stack: Some(|w| w.paid == PaidWindow::ApproachServer && w.server == Some("rd")),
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
            play: &[
                Effect::Load(4),
                Effect::StartRun(Run {
                    target: Target::Rd,
                    credits: 4,
                    store_on_success: 2,
                    extra_access: AccessCount::Extra(1),
                    follow_up: Some(crate::FollowUp {
                        initiation: crate::Initiation::Affordable,
                        carry_credits: true,
                        ..crate::FollowUp::to(Target::Remote)
                    }),
                    ..Run::ANY
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "spree",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            timing: Timing {
                smart_stop: Some(|w|w.paid==PaidWindow::ApproachIce && w.runner.trojan_before_encounter()),
                ..Timing::DEFAULT
            },
            play: &[Effect::Runner(RunnerEffect::Power(3)),Effect::StartRun(Run::ANY)],
            abilities:&[action(Cost::Power(1),&[Effect::MoveTrojan],|_|Offer {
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
            ai: &[Hint::Refill],
            play: &[Effect::Gain(4)],
            triggers: &[crate::economy::TrashReward::Gain(2).optional()],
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
