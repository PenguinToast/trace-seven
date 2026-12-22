use crate::ability::PassCoverage;
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "afterimage",
        &Definition {
            turn_limits: &[TurnLimit::new("Sentry bypass", Usage::Source)],
            breaker: Some(fixed(Class::Sentry, 1, 2, 0, 0)),
            modifiers: &[Modifier::StealthPump(2), Modifier::OptionalBypassSentry(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "bukhgalter",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 1)),
            reactions: &[Reaction::fixed(Event::FirstFullBreak)],
            turn_limits: &[TurnLimit::new("Refund", Usage::Source)],
            triggers: &[on(Event::FirstFullBreak, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "gauss",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 2)),
            strength: Some(|p| if p.installed_this_turn() { 3 } else { 0 }),
            ..Definition::EMPTY
        },
    ),
    (
        "makler",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 2, 2)),
            reactions: &[Reaction::fixed(Event::FirstFullBreak)],
            turn_limits: &[TurnLimit::new("Refund", Usage::Source)],
            triggers: &[on(Event::FirstFullBreak, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "mantle",
        &Definition {
            modifiers: &[Modifier::AbilityCredits(1)],
            triggers: &[on(Event::Installed, Effect::Load(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "self_modifying_code",
        &Definition {
            abilities: &[action(
                Cost::TrashAndPay(2),
                &[Effect::Runner(RunnerEffect::SearchProgram)],
                |_| Offer {
                    quick: Some(Quick::TrashAndPay),
                    detail: Some(Key("Pay the program’s install cost.")),
                    cue: Some("install"),
                    badge: Badge::Verb(Key("Install")),
                    ..Offer::new(Key("Install a program from your stack"))
                },
            )
            .requires(Requirement::Stack)
            .keep_pass(PassCoverage::StackInstall)],
            ..Definition::EMPTY
        },
    ),
    (
        "stargate",
        &Definition {
            turn_limits: &[TurnLimit::new("R&D run", Usage::Source)],
            abilities: &[click(
                &[Effect::StartRun(Run {
                    target: Target::Rd,
                    ..Run::ANY
                })],
                |_| Offer {
                    detail: Some(Key("Instead of breaching R&D, reveal 3 · Trash 1")),
                    cue: Some("run"),
                    ..Offer::new(Key("Run R&D"))
                },
            )
            .once()],
            modifiers: &[Modifier::ReplaceRevealTrash(3)],
            ..Definition::EMPTY
        },
    ),
];
