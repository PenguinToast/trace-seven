use crate::behavior::{Branch, Choice, Count, Decision, Label as SelectionLabel, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const PASS_GAIN: u8 = 1;
const KEEP_THROUGH: u8 = 1;
const MURAL_THREAT: i16 = 4;
const CUPELLATION_BREACH_COST: i16 = 1;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "banner",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| w.live_subroutine),
                ..crate::eligibility::Timing::DEFAULT
            },
            abilities: &[encounter(
                Cost::Pay(2),
                Encounter::PreventEnd(Class::Barrier),
                |_| Offer {
                    cost: Some(Number("Pay {0}₡", 2)),
                    blocked_at_ice: Some(crate::ability::QuickTarget::Matching(Class::Barrier)),
                    badge: Badge::Verb(crate::ability::Text::Join(
                        &Key("Prevent"),
                        &Number("{0}₡", 2),
                    )),
                    quote_credits: false,
                    ..Offer::new(Key(
                        "This ice’s subroutines can’t end the run this encounter",
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "malandragem",
        &Definition {
            turn_limits: &[TurnLimit::new("Power counter bypass", Usage::Source)],
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                RunnerEffect::Power(2),
            ))],
            bypass: Some(crate::ice::Bypass {
                decline: Some(crate::ice::JointDecline::Quoted(|q| {
                    use crate::ability::Text;
                    if q.spend.is_none() {
                        Text::Source("Remove {0} from the game to bypass this ice.")
                    } else if q.last_power() {
                        Text::Source(
                            "Spend the last power counter to bypass this ice. Remove {0} from the game.",
                        )
                    } else if q.remove.is_some() {
                        Text::Source(
                            "Spend 1 power counter or remove {0} from the game to bypass this ice.",
                        )
                    } else {
                        Text::Key("Spend 1 power counter to bypass this ice.")
                    }
                })),
                subtypes: &[],
                target: crate::ice::BypassTarget::Any,
                once: false,
                cost: crate::ice::BypassCost::Alternatives(|cx| {
                    use crate::ice::{BypassPayment, BypassQuote, BypassSource};
                    let power = cx.source.power;
                    let spend = power > 0
                        && !cx.source.used
                        && cx.strength.is_some_and(|strength| strength <= 3);
                    BypassQuote {
                        spend: spend.then(|| BypassPayment {
                            power: 1,
                            after: (power > 1).then_some(BypassSource {
                                power: power - 1,
                                used: true,
                            }),
                        }),
                        remove: (cx.threat >= 4).then_some(BypassPayment::REMOVE),
                    }
                }),
                prompt: crate::ice::BypassPrompt::Ice("Bypass {0}?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "lobisomem",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 2)),
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(1))),
                on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1))),
            ],
            reactions: &[Reaction::when(Event::FullBreak, |facts| {
                facts.encountering_subtype("code gate")
            })],
            abilities: &[crate::ability::per_row(
                crate::ability::AdditionalCost::Power {
                    class: Class::Barrier,
                    count: 1,
                },
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break all"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "umbrella",
        &Definition {
            breaker: Some(Breaker {
                after_break: crate::ice::AfterBreak::OfferBothDrawIfBroken,
                ..fixed(Class::CodeGate, 2, 3, 0, 0)
            }),
            breaker_target: Some(|target| {
                (!target.hosts("trojan")).then_some("Requires a trojan on this ice.")
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "heliamphora",
        &Definition {
            storage: Some(crate::selection::Storage::CORP),
            decline_archives: true,
            reactions: &[
                Reaction::new(Event::BeforeArchivesAccess, |_| None).quoted(|_| {
                    crate::reactions::Quote::text("Host this card instead of accessing it.")
                }),
            ],
            triggers: &[
                crate::on_subject(Event::BeforeArchivesAccess, |target| {
                    Effect::OfferArchiveHost { target }
                }),
                on(
                    Event::Purged,
                    Effect::TrashRandomHq {
                        by: Side::Corp,
                        count: 2,
                    },
                ),
                on(Event::Purged, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "cupellation",
        &Definition {
            storage: Some(crate::selection::Storage {
                limit: 1,
                accepts: |_, child| child.card().kind != trace7_catalog::Kind::Agenda,
                ..crate::selection::Storage::CORP
            }),
            decline_archives: true,
            modifiers: &[Modifier::HostAccess(1)],
            reactions: &[Reaction::optional(Event::HqBreach, |g| {
                g.can_spend_host(CUPELLATION_BREACH_COST)
            })],
            triggers: &[on(
                Event::HqBreach,
                Effect::ExtraAccessForHost {
                    cost: CUPELLATION_BREACH_COST,
                    count: 2,
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "muse",
        &Definition {
            program_host: Some(crate::selection::ProgramHost {
                slots: 1,
                ordinary: false,
                accepts: |id| !id.card().has_subtype("daemon") && !id.card().has_subtype("trojan"),
                search: Some(crate::selection::ProgramSearch {
                    accepts: |id| !id.card().has_subtype("daemon"),
                    prompt: "Choose a non-daemon program",
                }),
                ..crate::selection::ProgramHost::ANY
            }),
            triggers: &[on(
                Event::Installed,
                Effect::Runner(RunnerEffect::HostFromPile),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "physarum_entangler",
        &Definition {
            modifiers: &[Modifier::HostIce],
            triggers: &[on(Event::Purged, Effect::TrashSelf)],
            bypass: Some(crate::ice::Bypass {
                decline: Some(crate::ice::JointDecline::Plain),
                subtypes: &[],
                target: crate::ice::BypassTarget::HostExcept(Class::Barrier),
                once: false,
                cost: crate::ice::BypassCost::PerSubroutine(1),
                prompt: crate::ice::BypassPrompt::AmountAndIce("Pay {0}₡ to bypass {1}?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "audrey_v2",
        &Definition {
            ai: &[crate::ai::Hint::TrashPayoff],
            triggers: &[on(Event::AccessTrash, Effect::AddVirus(1))],
            reactions: &[Reaction::fixed(Event::AccessTrash)],
            breaker: Some(Breaker {
                payment: crate::ice::BreakPayment::Virus(1),
                ..fixed(Class::Any, 0, 2, 0, 0)
            }),
            break_mode: Some(crate::ability::AbilityMode {
                id: None,
                order: Some(0),
            }),
            abilities: &[action(
                Cost::TrashGrip,
                &[Effect::Runner(RunnerEffect::Boost(3))],
                |_| Offer {
                    label: Label::Custom(Key("Trash 1 grip card for +3 strength")),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("+{0} strength", 3))
                },
            )
            .pump()
            .ordered(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "pressure_spike",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 3)),
            abilities: &[action(
                Cost::Pay(2),
                &[Effect::Runner(RunnerEffect::Boost(9))],
                |_| Offer {
                    label: Label::Custom(Key("Pay 2 credits for +9 strength")),
                    cost: Some(Number("{0}₡", 2)),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("+{0} strength", 9))
                },
            )
            .pump()
            .named("threat-pump")
            .requires(Requirement::OncePerRunAtThreat {
                minimum: 4,
                label: "+9 strength",
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "coalescence",
        &Definition {
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                RunnerEffect::Power(2),
            ))],
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| {
                    w.new_runner_install_at_end()
                        || w.paid != PaidWindow::Response
                            && w.runner.emergency_credits(w.paid, w.source, 2)
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            abilities: &[action(Cost::Power(1), &[Effect::Gain(2)], |_| Offer {
                label: Label::Custom(Key("Spend 1 power counter to gain 2 credits")),
                quick: Some(Quick::SpendForCredits),
                blocked_at_ice: Some(crate::ability::QuickTarget::Encounter),
                ..Offer::gain(2)
            })
            .requires(Requirement::OwnTurn)
            .income()],
            ..Definition::EMPTY
        },
    ),
    (
        "pichacao",
        &Definition {
            ai: &[crate::ai::Hint::PassClicks {
                gain: PASS_GAIN,
                keep_through: KEEP_THROUGH,
            }],
            timing: crate::eligibility::Timing {
                before_rez: true,
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::HostIce],
            turn_limits: &[TurnLimit::new(
                "Click without returning to grip",
                Usage::ClickGainedDuringRun,
            )],
            triggers: &[when(Event::HostPassed, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Source("Gain 1 click from {0}?")),
                    yes: Branch::new(SelectionLabel::Answer, |g| {
                        g.gain_clicks(Side::Runner, PASS_GAIN)?;
                        if g.count(Count::ClickGainsDuringRuns) > i16::from(KEEP_THROUGH) {
                            g.return_to_hand()?;
                        }
                        Ok(())
                    }),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "saci",
        &Definition {
            timing: crate::eligibility::Timing {
                before_rez: true,
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::HostIce],
            reactions: &[
                Reaction::fixed(Event::HostRezzed),
                Reaction::fixed(Event::HostDerezzed),
            ],
            triggers: &[
                on(Event::HostRezzed, Effect::Gain(3)),
                on(Event::HostDerezzed, Effect::Gain(3)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "laser_pointer",
        &Definition {
            bypass: Some(crate::ice::Bypass {
                decline: Some(crate::ice::JointDecline::Plain),
                subtypes: &["ap", "destroyer", "observer"],
                target: crate::ice::BypassTarget::Any,
                once: false,
                cost: crate::ice::BypassCost::Trash,
                prompt: crate::ice::BypassPrompt::Source("Trash {0} to bypass this ice?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "curupira",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            triggers: &[on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1)))],
            reactions: &[Reaction::fixed(Event::FullBreak)],
            bypass: Some(crate::ice::Bypass {
                decline: Some(crate::ice::JointDecline::Quoted(|_| {
                    crate::ability::Text::Key("Spend 3 power counters to bypass this barrier.")
                })),
                subtypes: &["barrier"],
                target: crate::ice::BypassTarget::Any,
                once: false,
                cost: crate::ice::BypassCost::Power(3),
                prompt: crate::ice::BypassPrompt::Question(
                    "Spend 3 power counters to bypass this barrier?",
                ),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "monkeywrench",
        &Definition {
            modifiers: &[Modifier::HostIce],
            modify_strength: Some(|t| {
                if t.host {
                    -2
                } else if t.protects_host_server {
                    -1
                } else {
                    0
                }
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "boi_tata",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 2, 3, 3)),
            modifiers: &[Modifier::OwnTrashDiscount {
                activation: 1,
                pump: 1,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "living_mural",
        &Definition {
            reactions: &[Reaction::new(Event::Installed, |g| {
                (g.threat() < MURAL_THREAT).then_some(OrderHint::NO_TARGETS)
            })],
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 2)),
            breaker_target: Some(|target| {
                (!target.protects_host_server())
                    .then_some("Only on ice protecting the same server as the host.")
            }),
            modifiers: &[Modifier::HostIce],
            triggers: &[when(Event::Installed, |ctx| {
                if ctx.stats.threat >= MURAL_THREAT {
                    Decision::Apply(|g| g.mark_used())
                } else {
                    Decision::Done
                }
            })],
            strength: Some(|p| if p.used_this_turn() { 3 } else { 0 }),
            ..Definition::EMPTY
        },
    ),
    (
        "slap_vandal",
        &Definition {
            breaker: Some(Breaker {
                payment: crate::ice::BreakPayment::OncePerEncounter,
                ..fixed(Class::Any, 1, 1, 0, 0)
            }),
            breaker_target: Some(|target| {
                (!target.on_host()).then_some("Only on the ice hosting this card.")
            }),
            modifiers: &[Modifier::HostIce],
            ..Definition::EMPTY
        },
    ),
    (
        "shibboleth",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            strength: Some(|p| if p.threat() >= 4 { -2 } else { 0 }),
            ..Definition::EMPTY
        },
    ),
];
