use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "lilypad",
    &Definition {
        ai: &[Hint::ExtraDraw],
        turn_limits: &[TurnLimit::new(
            "Draw on program install",
            Usage::ProgramInstall,
        )],
        modifiers: &[Modifier::Memory(2)],
        reactions: &[Reaction::new(Event::FirstProgramInstalled, |_| {
            Some(OrderHint::CHOICE)
        })],
        triggers: &[on(Event::FirstProgramInstalled, Effect::OptionalDraw(1))],
        ..Definition::EMPTY
    },
)];
