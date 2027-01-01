use crate::behavior::Immediate;
use crate::shared::prelude::*;

use crate::selection::RunnerPile;
const INSTALL_BONUS: crate::modes::Menu = {
    use crate::modes::{Count, Label, Menu, OptionText, Reward, Terms};
    Menu {
        count: Count::Fixed(1),
        choices: &[
            OptionText::new(
                "gain-1-credit",
                Reward::Gain(1),
                Label::Number("Gain {0}₡", 1),
            )
            .terms(Terms {
                effect: None,
                detail: None,
                cue: None,
            }),
            OptionText::new("draw-1-card", Reward::Draw(1), Label::Text("Draw 1 card")).terms(
                Terms {
                    effect: None,
                    detail: None,
                    cue: Some("draw"),
                },
            ),
        ],
    }
};

pub(crate) const CARDS: crate::Definitions = &[
    (
        "khusyuk",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(crate::selection::Instead::Execute(
                    crate::selection::RunInstruction::MatchRigCosts(6),
                )),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "in_the_groove",
        &Definition {
            reactions: &[Reaction::new(Event::NonzeroCostInstall, |_| {
                Some(OrderHint::CHOICE)
            })],
            requires: &[Condition::FirstAction],
            play: &[Effect::DelayUntilTurnEnd],
            triggers: &[on(
                Event::NonzeroCostInstall,
                Effect::Runner(crate::RunnerEffect::ChooseModes),
            )],
            modes: Some(&INSTALL_BONUS),
            ..Definition::EMPTY
        },
    ),
    (
        "always_have_a_backup_plan",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                follow_up: Some(crate::FollowUp {
                    when: crate::RunOutcome::Unsuccessful,
                    destination: crate::NextServer::Previous,
                    initiation: crate::Initiation::Free,
                    bypass_last: true,
                    carry_credits: false,
                    gain_on_success: 0,
                }),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "direct_access",
        &Definition {
            modifiers: &[Modifier::BlankIdentitiesWhileResolving],
            play: &[Effect::StartRun(Run::ANY)],
            run_notes: crate::RunNotes::CHOOSE,
            triggers: &[crate::behavior::when(Event::PlayEnded, |_| {
                crate::behavior::Decision::runner_offer(
                    Source("Shuffle {0} into the stack?"),
                    crate::behavior::Branch::immediate(
                        crate::behavior::Label::Answer,
                        Immediate::ShuffleSelf,
                    ),
                )
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "moshing",
        &Definition {
            pay_requires: &[Condition::OtherCardsInGrip(
                3,
                "Requires 3 other cards in your grip.",
            )],
            pay_extra: &[Effect::RunnerPile(RunnerPile::TrashGrip(3))],
            play: &[Effect::Gain(3), Effect::Draw(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "blueberry_diesel",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::Look(2)), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "isolation",
        &Definition {
            pay_requires: &[Condition::InstalledKind(trace7_catalog::Kind::Resource)],
            pay_extra: &[Effect::TrashAsCost(trace7_catalog::Kind::Resource)],
            play: &[Effect::Gain(7)],
            ..Definition::EMPTY
        },
    ),
    (
        "spec_work",
        &Definition {
            pay_requires: &[Condition::InstalledKind(trace7_catalog::Kind::Program)],
            pay_extra: &[Effect::TrashAsCost(trace7_catalog::Kind::Program)],
            play: &[Effect::Gain(4), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "harmony_ar_therapy",
        &Definition {
            remove_after_play: Some(crate::Removal::LeaveGame),
            play: &[Effect::RunnerPile(RunnerPile::RecycleDifferent(5))],
            ..Definition::EMPTY
        },
    ),
    (
        "bravado",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Protected,
                gain_after: 6,
                gain_after_per_passed: 1,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "rejig",
        &Definition {
            pay_requires: &[Condition::HardwareOrProgramInstalled],
            pay_extra: &[Effect::Runner(RunnerEffect::ReturnForDiscount)],
            after_payment: Some(crate::payment::AfterPayment::Amount(
                crate::payment::Value::ReturnedPrice,
                |discount| {
                    Effect::Runner(RunnerEffect::InstallEquipment {
                        discount,
                        charge: false,
                    })
                },
            )),
            ..Definition::EMPTY
        },
    ),
];
