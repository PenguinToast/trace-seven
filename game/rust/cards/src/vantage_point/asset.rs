use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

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
                        yes: Branch::new(Label::PublicPurpose("draw"), |g| {
                            g.change_bad_publicity_counters(1, None)?;
                            g.queue(&[
                                Effect::RemoveBadPublicity(1),
                                Effect::Gain(3),
                                Effect::Draw(1),
                            ])
                        }),
                        no: Branch::new(Label::PublicPurpose("draw"), |_| Ok(())),
                    })
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "nihilo_agent",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_rez: Some(|w| w.name == "end-window" && w.active == Side::Corp),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[Reaction::fixed(Event::Rezzed)],
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::LoadPower(3))),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        let facts = g.context().stats;
                        if facts.bad_pub > 0 {
                            g.queue(&[Effect::RemoveBadPublicity(1)])?;
                        }
                        if facts.tags > 0 {
                            g.remove_tags(1)?;
                        }
                        Ok(())
                    })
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
                    if g.stats.tags > 0 {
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
                smart_rez: Some(|w| w.name == "approach-server" && w.may_steal),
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
