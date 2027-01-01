use crate::behavior::Immediate;
use crate::behavior::{Branch, Choice, Confirmation, Damage, Decision, Prompt, when};
use crate::shared::prelude::*;

const NIHILO_START: &[Effect] = &[Effect::RemoveTags(1), Effect::RemoveBadPublicity(1)];

pub(crate) const CARDS: crate::Definitions = &[
    (
        "luana_campos",
        &Definition {
            modifiers: &[crate::Modifier::HostsBadPublicity],
            reactions: &[Reaction::optional(Event::TurnStarted, |f| {
                f.bad_publicity() > 0
            })],
            triggers: &[crate::Trigger::preview_if(
                Event::TurnStarted,
                crate::TurnQuestion::HostBadPublicityForCreditsAndDraw(3, 1),
                |g| g.stats.bad_pub > 0,
                |ctx| {
                    if ctx.stats.bad_pub == 0 {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Key("Host 1 bad publicity, gain 3 and draw 1?")),
                        yes: Branch::before(
                            Confirmation::Draw,
                            Immediate::AddPublicityCounters(1),
                            &[
                                Effect::RemoveBadPublicity(1),
                                Effect::Gain(3),
                                Effect::Draw(1),
                            ],
                        ),
                        no: Branch::pass(Confirmation::Draw),
                    })
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "nihilo_agent",
        &Definition {
            ai: &[crate::ai::Hint::MandatoryTurnStart(NIHILO_START)],
            timing: crate::eligibility::Timing {
                smart_rez: Some(|w| w.paid == PaidWindow::End && w.active == Side::Corp),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[Reaction::fixed(Event::Rezzed)],
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::LoadPower(3))),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| g.queue(NIHILO_START))
                }),
                on(Event::TurnEnded, Effect::Tag(1)),
                on(Event::TurnEnded, Effect::BadPublicity(1)),
                on(Event::TurnEnded, Effect::Countdown),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "esca",
        &Definition {
            reactions: &[Reaction::new(Event::Accessed, |g| {
                (g.runner_credits() == 0 && !g.tagged()).then_some(OrderHint::FIXED)
            })],
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[
                on(
                    Event::Accessed,
                    Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
                ),
                when(Event::Accessed, |g| {
                    if g.stats.tagged {
                        Decision::Apply(|g| g.damage(1, Damage::Net))
                    } else {
                        Decision::Done
                    }
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "magistrate_revontulet",
        &Definition {
            ai: &[crate::ai::Hint::GlobalThreat],
            timing: crate::eligibility::Timing {
                before_steal: true,
                smart_rez: Some(|w| w.paid == PaidWindow::ApproachServer && w.may_steal),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::StealTax(3)],
            triggers: &[on(
                Event::AgendaScored,
                Effect::Corp(CorpEffect::LoseRunnerCredits(3)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "synchrocyclotron",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Double discount",
                crate::limits::Usage::DoubleOperation,
            )],
            modifiers: &[Modifier::FirstDoubleDiscount],
            ..Definition::EMPTY
        },
    ),
];
