use crate::behavior::{Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "touchstone",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Event credit",
                crate::limits::Usage::EventPlayed,
            )],
            modifiers: &[Modifier::RunCredits],
            reactions: &[Reaction::fixed(Event::FirstEventPlayed)],
            triggers: &[when(Event::FirstEventPlayed, |_| {
                Decision::Apply(|g| {
                    g.mark_used()?;
                    g.queue(&[Effect::Load(1)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "borrowed_goods",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            triggers: &[when(Event::Installed, |_| {
                Decision::Apply(|g| {
                    if g.context().stats.tags == 0 {
                        g.tag(1)?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
];
