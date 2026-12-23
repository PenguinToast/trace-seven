use crate::behavior::{Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "methuselah",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::RunCredits],
            triggers: &[on(
                Event::RunStarted,
                Effect::RunnerPile(crate::selection::RunnerPile::TrashHardwareToStore(2)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_tungsten_tailor",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Weak ice credit",
                crate::limits::Usage::FirstWeakBreak,
            )],
            modify_strength: Some(|target| {
                if target.card.kind == trace7_catalog::Kind::Ice {
                    -1
                } else {
                    0
                }
            }),
            triggers: &[on(Event::FirstWeakBreak, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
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
