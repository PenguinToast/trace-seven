use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "beta_build",
        &Definition {
            run_notes: crate::RunNotes {
                deferred_target: true,
                ..crate::RunNotes::CHOOSE
            },
            play: &[
                Effect::Runner(crate::RunnerEffect::SearchStack(
                    crate::selection::StackChoice::RunProgram,
                )),
                Effect::StartRun(Run::ANY),
            ],
            triggers: &[on(
                Event::OwnRunEnded,
                Effect::Runner(crate::RunnerEffect::ReturnProgramToStack),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "aircheck",
        &Definition {
            modifiers: &[Modifier::LockRunnerPool],
            run_notes: crate::RunNotes::CHOOSE,
            play: &[
                Effect::Load(4),
                Effect::StartRun(Run {
                    target: Target::HqOrRd,
                    follow_up: Some(crate::FollowUp {
                        when: crate::RunOutcome::Successful,
                        initiation: crate::Initiation::Affordable,
                        ..crate::FollowUp::to(Target::Remote)
                    }),
                    ..Run::ANY
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "chain_reaction",
        &Definition {
            requires: &[Condition::AllCentrals],
            play: &[
                Effect::RunnerPile(crate::selection::RunnerPile::TrashCorp(2)),
                selection(Selection::TrashInstalledRunner),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "take_a_dive",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                target: Target::HqOrRd,
                ..Run::ANY
            })],
            reactions: &[Reaction::when(Event::OwnTargetSuccessful, |g| {
                g.resolved_subroutine()
            })],
            triggers: &[on(Event::OwnTargetSuccessful, Effect::BadPublicity(1))],
            remove_after_play: Some(crate::Removal::LeaveGame),
            ..Definition::EMPTY
        },
    ),
    (
        "kompromat",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                target: Target::Protected,
                ..Run::ANY
            })],
            reactions: &[Reaction::when(Event::OwnRunEnded, |g| g.successful_run())],
            triggers: &[on(Event::OwnRunEnded, order(Orders::DerezOrPublicity(1)))],
            remove_after_play: Some(crate::Removal::LeaveGame),
            ..Definition::EMPTY
        },
    ),
    (
        "sell_out",
        &Definition {
            pay_requires: &[Condition::InstalledKind(trace7_catalog::Kind::Resource)],
            pay_extra: &[Effect::TrashAsCost(trace7_catalog::Kind::Resource)],
            play: &[Effect::Gain(4), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "tailgate",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                extra_access: AccessCount::Extra(2),
                ..Run::ANY
            })],
            reactions: &[Reaction::fixed(Event::OwnTargetSuccessful)],
            triggers: &[on(
                Event::OwnTargetSuccessful,
                Effect::Runner(RunnerEffect::GrantRunAccess),
            )],
            modifiers: &[Modifier::HqIceDiscount(1)],
            ..Definition::EMPTY
        },
    ),
];
