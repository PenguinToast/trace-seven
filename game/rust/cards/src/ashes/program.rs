use crate::ability::PassCoverage;
use crate::bonuses::{Bonuses, Spend};
use crate::ice::AlternateContext;
use crate::limits::{TurnLimit, Usage};
use crate::selection::{ExchangeTerms, IceExchange, IceScope, PartnerPrompt};
use crate::shared::prelude::*;

fn installed_now(p: AlternateContext) -> Option<&'static str> {
    (!p.installed_this_turn).then_some("Only on the turn this card was installed.")
}

fn three_virtual_resources(p: AlternateContext) -> Option<&'static str> {
    (p.virtual_resources < 3).then_some("Requires 3 installed virtual resources.")
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "utae",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 0, 0, 1, 1)),
            alternate_break: Some(crate::ice::Alternate {
                class: Class::CodeGate,
                credits: 1,
                requires: three_virtual_resources,
            }),
            break_mode: Some(crate::ability::AbilityMode {
                id: Some("virtual"),
                order: Some(0),
            }),
            abilities: &[encounter(
                Cost::Pay(1),
                Encounter::PerRow(crate::ability::AdditionalCost::OncePerRun),
                |_| Offer::new(Key("Break any number")),
            )
            .requires(Requirement::OncePerRunAtThreat {
                minimum: 0,
                label: "Break X code gate subroutines",
            })
            .mode("paid", 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "cordyceps",
        &Definition {
            turn_limits: &[TurnLimit::new("Ice swap", Usage::Source)],
            ice_exchange: Some(&IceExchange {
                terms: ExchangeTerms {
                    first: IceScope::ProtectingAttackedServer,
                    viruses: 1,
                    once_per_turn: true,
                },
                prompt: "Spend 1 virus counter to swap ice?",
                partner: PartnerPrompt::ByLocation {
                    rezzed: "Swap with {0} on {1}",
                    unrezzed: "Swap with {0}",
                },
                hint: Some("Pick ice here, then the ice it trades places with."),
                verb: Some("Swap"),
                decline: Some("Keep counter"),
            }),
            triggers: &[
                crate::shared::fixed_install(Effect::AddVirus(2)),
                on(
                    Event::SuccessfulCentral,
                    Effect::Runner(RunnerEffect::SwapIce),
                ),
            ],
            reactions: &[Reaction::when(Event::SuccessfulCentral, |f| {
                f.can_exchange_ice()
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "pelangi",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| w.live_subroutine),
                ..crate::eligibility::Timing::DEFAULT
            },
            turn_limits: &[TurnLimit::new("Add ice subtype", Usage::Source)],
            triggers: &[crate::shared::fixed_install(Effect::AddVirus(2))],
            abilities: &[
                encounter(Cost::Virus(1), Encounter::GrantSubtype, |_| Offer {
                    blocked_at_ice: Some(crate::ability::QuickTarget::Encounter),
                    label: Label::Brief,
                    badge: Badge::Verb(Key("Add type")),
                    quick: Some(Quick::SpendOnce),
                    ..Offer::new(Key("Spend a virus counter to add an ice subtype"))
                })
                .once(),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "chisel",
        &Definition {
            modifiers: &[Modifier::HostIce],
            modify_strength: Some(|t| if t.host { -t.viruses } else { 0 }),
            triggers: &[crate::behavior::when(Event::HostEncountered, |_| {
                crate::behavior::Decision::Apply(|g| match g.encountered_strength() {
                    Some(s) if s > 0 => g.change_virus(1),
                    Some(_) => g.trash_encountered_ice(),
                    None => Ok(()),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "rezeki",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::Gain(1))],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            ..Definition::EMPTY
        },
    ),
    (
        "euler",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 2, 1, 1)),
            alternate_break: Some(crate::ice::Alternate {
                class: Class::CodeGate,
                credits: 0,
                requires: installed_now,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "penrose",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(3)],
            pump_order: Some(0),
            break_mode: Some(crate::ability::AbilityMode {
                id: None,
                order: Some(1),
            }),
            alternate_break: Some(crate::ice::Alternate {
                class: Class::Barrier,
                credits: 1,
                requires: installed_now,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "odore",
        &Definition {
            breaker: Some(unlimited(Class::Sentry, 2, 3, 3)),
            alternate_break: Some(crate::ice::Alternate {
                class: Class::Sentry,
                credits: 0,
                requires: three_virtual_resources,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "afterimage",
        &Definition {
            turn_limits: &[TurnLimit::new("Sentry bypass", Usage::Source)],
            breaker: Some(fixed(Class::Sentry, 1, 2, 0, 0)),
            modifiers: &[Modifier::StealthPump(2)],
            bypass: Some(crate::ice::Bypass {
                decline: Some(crate::ice::JointDecline::Plain),
                subtypes: &["sentry"],
                target: crate::ice::BypassTarget::Any,
                once: true,
                cost: crate::ice::BypassCost::Stealth(2),
                prompt: crate::ice::BypassPrompt::Ice("Pay 2 stealth credits to bypass {0}?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "bukhgalter",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 1)),
            reactions: &[Reaction::fixed(Event::FirstFullBreak)],
            turn_limits: &[TurnLimit::new("Refund", Usage::Source)],
            triggers: &[on(Event::FirstFullBreak, Effect::Refund(2))],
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
            triggers: &[on(Event::FirstFullBreak, Effect::Refund(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "mantle",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::ProgramOrHardware,
            bonuses: Bonuses::recurring(1, |spend| {
                use trace7_catalog::Kind::{Hardware, Program};
                matches!(spend, Spend::Ability(id) if matches!(id.card().kind, Hardware | Program))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "self_modifying_code",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| {
                    w.runner.hidden_install_window(w.name)
                        || (w.name == "approach-ice"
                            && !w.passed_setup
                            && w.runner.unrezzed_program_search(w.uid, 1))
                }),
                on_pass: Some(|w| {
                    (w.name == "approach-ice"
                        && !w.passed_setup
                        && w.runner.unrezzed_program_search(w.uid, 1))
                    .then_some(crate::eligibility::Pass::FirstSetup)
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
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
