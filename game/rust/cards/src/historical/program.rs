use crate::ability::Text;
use crate::behavior::Damage;
use crate::behavior::{Branch, Choice, Count, Decision, Label as SelectionLabel, Prompt, when};
use crate::bonuses::{Bonuses, Spend};
use crate::ice::BreakPayment;
use crate::limits::{TurnLimit, Usage};
use crate::prevention::{Cost as PreventionCost, Offer as Prevention};
use crate::shared::prelude::*;

// Match the current ice first. Otherwise maximize the number of rezzed
// defenses covered and stay closest to the card's usual strength.
fn exact_power(
    b: &crate::ice::Budget,
    ice: &mut dyn Iterator<Item = crate::ice::Defense>,
) -> Option<i16> {
    let standard = (4 - b.strength).clamp(0, b.credits);
    let mut frequency = std::collections::BTreeMap::new();
    for target in ice {
        let amount = target.strength - b.strength;
        if (0..=b.credits).contains(&amount) {
            if target.current {
                return Some(amount);
            }
            *frequency.entry(amount).or_insert(0usize) += 1;
        }
    }
    Some(
        frequency
            .into_iter()
            .min_by_key(|&(n, count)| (std::cmp::Reverse(count), n.abs_diff(standard), n))
            .map_or(standard, |(n, _)| n),
    )
}

fn temporary_power(
    b: &crate::ice::Budget,
    ice: &mut dyn Iterator<Item = crate::ice::Defense>,
) -> Option<i16> {
    // Short menus display direct choices. In a long menu, reserve enough
    // credits to actually reach the strength of the chosen defense.
    if b.credits < 4 {
        return None;
    }
    let mut best = 0;
    for target in ice {
        let boosts = (i32::from(target.strength - b.strength).max(0) + 1) / 2;
        let need = i16::try_from(target.rows).ok()? - b.power;
        if need > best && i32::from(need) + boosts * 2 <= i32::from(b.credits) {
            best = need;
        }
    }
    Some(best)
}

const fn returning(class: Class) -> crate::Ability {
    encounter(Cost::Pay(2), Encounter::ReturnAfterFullBreak(class), |_| {
        Offer {
            cost: Some(Text::Join(
                &Number("{0}₡", 2),
                &Key("Return an installed card to the grip"),
            )),
            badge: Badge::Hidden,
            ..Offer::new(Key("Derez a card"))
        }
    })
}

const fn escape(class: Class) -> crate::Ability {
    encounter(Cost::TrashAndPay(0), Encounter::Bypass(class), |_| Offer {
        badge: Badge::Hidden,
        ..Offer::new(Key("Bypass"))
    })
}

fn central_only(target: &dyn crate::BreakTarget) -> Option<&'static str> {
    (!target.central()).then_some("Central server only.")
}

const fn memory_breaker(class: Class) -> Definition {
    Definition {
        strength: Some(|p| p.unused_memory()),
        breaker: Some(fixed(class, 2, 1, 0, 0)),
        alternate_break: Some(crate::ice::Alternate {
            class: Class::Barrier,
            credits: 2,
            requires: |_| None,
        }),
        ..Definition::EMPTY
    }
}

const fn disposable(class: Class) -> Definition {
    Definition {
        breaker: Some(Breaker {
            payment: BreakPayment::TrashSelf,
            ..fixed(class, 0, 3, 0, 0)
        }),
        modifiers: &[Modifier::MemoryWaivedAtLink(2)],
        strength: Some(|p| p.icebreakers()),
        ..Definition::EMPTY
    }
}

const fn power_break(class: Class, amount: u8) -> Breaker {
    Breaker {
        payment: BreakPayment::Power(1),
        ..fixed(class, 0, amount, 1, 1)
    }
}

const fn cerberus(class: Class) -> Definition {
    const LOAD: &[crate::Trigger] = &[on(Event::Installed, Effect::Runner(RunnerEffect::Power(4)))];
    Definition {
        breaker: Some(power_break(class, 2)),
        triggers: LOAD,
        ..Definition::EMPTY
    }
}

const GROW_VIRUS: crate::Trigger = when(Event::SuccessfulRun, |_| {
    Decision::Choose(Choice {
        side: Side::Runner,
        prompt: Prompt::Message(Key("Place 1 virus counter here.")),
        yes: Branch::new(SelectionLabel::Answer, |g| g.change_virus(1)),
        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
    })
});

pub(crate) const CARDS: crate::Definitions = &[
    (
        "takobi",
        &Definition {
            triggers: &[when(Event::FullBreakObserved, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Wrapped(
                        "+{0}",
                        &Text::Count("{n} power counter", 1),
                    )),
                    yes: Branch::new(SelectionLabel::Answer, |g| {
                        g.queue(&[Effect::Runner(RunnerEffect::Power(1))])
                    }),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            abilities: &[encounter(
                Cost::Power(2),
                Encounter::BoostBreaker {
                    amount: 3,
                    allow_ai: false,
                },
                |_| Offer::new(Number("+{0} strength", 3)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "plague",
        &Definition {
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| {
                g.at_designated_server()
            })],
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::DesignateServer),
                ),
                when(Event::SuccessfulRun, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Text::Wrapped(
                            "+{0}",
                            &Text::Count("{n} virus counters", 2),
                        )),
                        yes: Branch::new(SelectionLabel::Answer, |g| g.change_virus(2)),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "puffer",
        &Definition {
            modifiers: &[Modifier::MemoryPerPower(1)],
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 1)),
            strength: Some(|p| p.power()),
            abilities: &[click(&[Effect::Runner(RunnerEffect::AdjustPower)], |_| {
                Offer {
                    badge: Badge::Verb(Key("Counter")),
                    ..Offer::new(Key("Power counters"))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "parasite",
        &Definition {
            modifiers: &[
                Modifier::HostIce,
                Modifier::HostRezzedIce,
                Modifier::TrashHostAtStrength(0),
            ],
            modify_strength: Some(|t| if t.host { -t.viruses } else { 0 }),
            triggers: &[
                on(
                    Event::HostThreshold,
                    Effect::Runner(RunnerEffect::CheckHost),
                ),
                on(Event::TurnStarted, Effect::AddVirus(1)),
                on(Event::TurnStarted, Effect::Runner(RunnerEffect::CheckHost)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "trypano",
        &Definition {
            modifiers: &[Modifier::HostIce, Modifier::TrashHostAtViruses(5)],
            triggers: &[
                on(
                    Event::HostThreshold,
                    Effect::Runner(RunnerEffect::CheckHost),
                ),
                when(Event::TurnStarted, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Text::Wrapped(
                            "+{0}",
                            &Text::Count("{n} virus counter", 1),
                        )),
                        yes: Branch::new(SelectionLabel::Answer, |g| {
                            g.change_virus(1)?;
                            g.queue(&[Effect::Runner(RunnerEffect::CheckHost)])
                        }),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "incubator",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::AddVirus(1))],
            abilities: &[crate::ability::cash_out(
                Cost::ClickAndTrash(1),
                |c| Effect::Runner(RunnerEffect::TransferViruses(c.physical_viruses)),
                |_| Offer {
                    quick: Some(Quick::Trash),
                    badge: Badge::Verb(Key("Move")),
                    ..Offer::new(Key("Move virus counters"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "imp",
        &Definition {
            triggers: &[on(Event::Installed, Effect::AddVirus(2))],
            modifiers: &[Modifier::AccessTrashWithVirus],
            ..Definition::EMPTY
        },
    ),
    (
        "hemorrhage",
        &Definition {
            triggers: &[on(Event::SuccessfulRun, Effect::AddVirus(1))],
            abilities: &[action(
                Cost::ClickVirus(2),
                &[Effect::Corp(CorpEffect::TrashFromHand)],
                |_| Offer {
                    quick: Some(Quick::Spend),
                    badge: Badge::Verb(Text::Spaced(&Key("HQ"), &Text::Opaque("{0}", "−1"))),
                    ..Offer::new(Key("Trash from HQ"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "yusuf",
        &Definition {
            triggers: &[GROW_VIRUS],
            abilities: &[
                encounter(
                    Cost::AnyInstalledVirus,
                    Encounter::BreakType {
                        class: Class::Barrier,
                        count: 1,
                    },
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Number("Break {0}", 1))
                    },
                ),
                action(
                    Cost::AnyInstalledVirus,
                    &[Effect::Runner(RunnerEffect::Boost(1))],
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Number("+{0} strength", 1))
                    },
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "musaazi",
        &Definition {
            triggers: &[GROW_VIRUS],
            abilities: &[
                encounter(
                    Cost::AnyInstalledVirus,
                    Encounter::BreakType {
                        class: Class::Sentry,
                        count: 1,
                    },
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Number("Break {0}", 1))
                    },
                ),
                action(
                    Cost::AnyInstalledVirus,
                    &[Effect::Runner(RunnerEffect::Boost(1))],
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Number("+{0} strength", 1))
                    },
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "hivemind",
        &Definition {
            modifiers: &[Modifier::SharesViruses],
            triggers: &[on(Event::Installed, Effect::AddVirus(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "aumakua",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 0, 0)),
            strength: Some(|p| p.viruses()),
            triggers: &[
                on(Event::Exposed, Effect::AddVirus(1)),
                on(Event::CleanBreach, Effect::AddVirus(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "snitch",
        &Definition {
            reactions: &[Reaction::when(Event::ApproachUnrezzedIce, |g| {
                g.unused_in_run()
            })],
            triggers: &[
                when(Event::ApproachUnrezzedIce, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Expose")),
                        yes: Branch::new(SelectionLabel::Answer, |g| {
                            g.queue(&[Effect::Runner(RunnerEffect::ExposeApproached)])
                        }),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
                when(Event::ExposureFinished, |g| {
                    if !g.can_jack_out {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Jack out")),
                        yes: Branch::new(SelectionLabel::Answer, |g| {
                            g.queue(&[Effect::Runner(RunnerEffect::JackOut)])
                        }),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "consume",
        &Definition {
            triggers: &[on(Event::RunnerTrashedCorp, Effect::AddVirus(1))],
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::ConvertVirus(2))], |p| {
                    Offer::new(Number("Gain {0} credits", 2 * i32::from(p.viruses)))
                })
                .requires(crate::ability::Requirement::Virus(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "gravedigger",
        &Definition {
            triggers: &[on(Event::InstalledCorpTrashed, Effect::AddVirus(1))],
            abilities: &[action(Cost::ClickVirus(1), &[Effect::TrashTopRd], |_| {
                Offer {
                    quick: Some(Quick::Spend),
                    badge: Badge::Verb(Text::Spaced(&Key("R&D"), &Text::Opaque("{0}", "−1"))),
                    ..Offer::new(Key("Trash the top card of R&D"))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "bankroll",
        &Definition {
            triggers: &[when(Event::SuccessfulRun, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Nested("+{0}", "{0}₡", Some(1))),
                    yes: Branch::new(SelectionLabel::Answer, |g| g.queue(&[Effect::Load(1)])),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            abilities: &[crate::ability::cash_out(
                Cost::TrashAndPay(0),
                |p| Effect::Gain(p.credits),
                |p| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Gain {0} credits", p.credits.into()))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "hyperdriver",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        SelectionLabel::AnswerTerms {
                            effect: &Number("Gain {0} clicks", 3),
                            cost: &Key("Remove from game"),
                        },
                        |g| {
                            g.remove_from_game()?;
                            g.gain_clicks(Side::Runner, 3)
                        },
                    ),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "crescentus",
        &Definition {
            abilities: &[encounter(
                Cost::TrashAndPay(0),
                Encounter::DerezAfterFullBreak,
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Derez"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ixodidae",
        &Definition {
            modifiers: &[Modifier::CorpLossReward(1)],
            triggers: &[on(Event::Purged, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "gorman_drip_v1",
        &Definition {
            triggers: &[on(Event::CorpBasicCreditOrDraw, Effect::AddVirus(1))],
            abilities: &[click(
                &[Effect::Runner(RunnerEffect::CashInVirus(1))],
                |p| Offer {
                    quick: Some(Quick::Trash),
                    ..Offer::gain(p.viruses.into())
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "tapwrm",
        &Definition {
            requires: &[Condition::AnyCentral],
            triggers: &[
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, g.context().stats.corp_credits / 5))
                }),
                on(Event::Purged, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "kyuban",
        &Definition {
            modifiers: &[Modifier::HostIce],
            triggers: &[on(Event::HostPassed, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "pheromones",
        &Definition {
            bonuses: Bonuses {
                recurring: Some(crate::bonuses::Recurring {
                    amount: crate::bonuses::Balance::Virus,
                    accepts: |s| matches!(s, Spend::Run { hq: true, .. }),
                }),
                ..Bonuses::NONE
            },
            triggers: &[on(Event::SuccessfulHq, Effect::AddVirus(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "medium",
        &Definition {
            triggers: &[
                on(Event::SuccessfulRd, Effect::AddVirus(1)),
                on(
                    Event::RdAccessCount,
                    Effect::Runner(RunnerEffect::ExtraAccessPerVirus),
                ),
            ],
            reactions: &[Reaction::when(Event::RdAccessCount, |g| g.viruses() > 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "nerve_agent",
        &Definition {
            triggers: &[
                on(Event::SuccessfulHq, Effect::AddVirus(1)),
                on(
                    Event::HqAccessCount,
                    Effect::Runner(RunnerEffect::ExtraAccessPerVirus),
                ),
            ],
            reactions: &[Reaction::when(Event::HqAccessCount, |g| g.viruses() > 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "nyashia",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(
                    Event::RdBreach,
                    Effect::Runner(RunnerEffect::ExtraAccessForPower(1)),
                ),
            ],
            reactions: &[Reaction::when(Event::RdBreach, |g| g.power() > 0)],
            ..Definition::EMPTY
        },
    ),
    (
        "upya",
        &Definition {
            triggers: &[on(
                Event::SuccessfulRd,
                Effect::Runner(RunnerEffect::Power(1)),
            )],
            abilities: &[
                action(Cost::ClickPower(3), &[Effect::GainClicks(2)], |_| Offer {
                    quick: Some(Quick::Spend),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Gain {0} clicks", 2))
                })
                .once(),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dai_v",
        &Definition {
            breaker: Some(fixed(Class::Any, 0, 0, 1, 1)),
            abilities: &[encounter(Cost::Stealth(2), Encounter::Sweep, |_| Offer {
                badge: Badge::Hidden,
                ..Offer::new(Key("Break all subroutines"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "switchblade",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 0, 0, 0, 0)),
            modifiers: &[Modifier::StealthPump(7)],
            abilities: &[encounter(
                Cost::Stealth(1),
                Encounter::Interface(u8::MAX),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break any number"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "atman",
        &Definition {
            breaker: Some(Breaker {
                target_strength: crate::ice::StrengthRule::Exact,
                ..fixed(Class::Any, 1, 1, 0, 0)
            }),
            triggers: &[on(Event::Installed, Effect::Runner(RunnerEffect::BuyPower))],
            power_purchase: Some(crate::ice::PowerPurchase {
                prompt: "Pay for power counters",
                suggest: exact_power,
            }),
            strength: Some(|p| p.power()),
            ..Definition::EMPTY
        },
    ),
    (
        "mammon",
        &Definition {
            breaker: Some(Breaker {
                payment: BreakPayment::Power(1),
                ..fixed(Class::Any, 0, 1, 2, 2)
            }),
            triggers: &[
                on(Event::TurnStarted, Effect::Runner(RunnerEffect::BuyPower)),
                on(
                    Event::DiscardEnded,
                    Effect::Runner(RunnerEffect::ClearPower),
                ),
            ],
            power_purchase: Some(crate::ice::PowerPurchase {
                prompt: "Power counters",
                suggest: temporary_power,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "femme_fatale",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 1)),
            triggers: &[on(Event::Installed, Effect::Runner(RunnerEffect::MarkIce))],
            bypass: Some(crate::ice::Bypass {
                subtypes: &[],
                target: crate::ice::BypassTarget::ChosenIce,
                once: false,
                cost: crate::ice::BypassCost::PerSubroutine(1),
                prompt: crate::ice::BypassPrompt::AmountAndIce("Pay {0}₡ to bypass {1}?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "saker",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 2)),
            abilities: &[returning(Class::Barrier)],
            ..Definition::EMPTY
        },
    ),
    (
        "golden",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 2, 2, 4)),
            abilities: &[returning(Class::Sentry)],
            ..Definition::EMPTY
        },
    ),
    (
        "peregrine",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 3, 3)),
            abilities: &[returning(Class::CodeGate)],
            ..Definition::EMPTY
        },
    ),
    (
        "wyrm",
        &Definition {
            breaker: Some(Breaker {
                target_strength: crate::ice::StrengthRule::Maximum(0),
                ..fixed(Class::Any, 3, 1, 1, 1)
            }),
            abilities: &[encounter(
                Cost::Pay(1),
                Encounter::WeakenIfStrong(1),
                |_| Offer {
                    cue: Some("weaken"),
                    badge: Badge::Verb(Key("Weaken")),
                    ..Offer::new(Number("This ice gets −{0} strength this encounter", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "d4v1d",
        &Definition {
            triggers: &[on(Event::Installed, Effect::Runner(RunnerEffect::Power(3)))],
            reactions: &[Reaction::fixed(Event::Installed)],
            abilities: &[encounter(
                Cost::Power(1),
                Encounter::ManualBreak(|_, strength| strength >= 5),
                |_| Offer {
                    badge: Badge::Hidden,
                    cost: Some(Text::Count("{n} power counter", 1)),
                    ..Offer::new(Key("Break 1"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "datasucker",
        &Definition {
            abilities: &[crate::shared::WEAKEN.requires(Requirement::InstalledIce)],
            ..crate::shared::VIRUS_WEAKENER
        },
    ),
    (
        "cache",
        &Definition {
            triggers: &[on(Event::Installed, Effect::AddVirus(3))],
            reactions: &[Reaction::fixed(Event::Installed)],
            abilities: &[action(Cost::Virus(1), &[Effect::Gain(1)], |_| Offer {
                quick: Some(Quick::SpendForCredits),
                ..Offer::gain(1)
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "chakana",
        &Definition {
            triggers: &[on(Event::SuccessfulRd, Effect::AddVirus(1))],
            reactions: &[Reaction::fixed(Event::SuccessfulRd)],
            modifiers: &[Modifier::AdvancementAtVirus { count: 3, bonus: 1 }],
            ..Definition::EMPTY
        },
    ),
    (
        "reaver",
        &Definition {
            triggers: &[on(Event::FirstRigTrash, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "multithreader",
        &Definition {
            bonuses: Bonuses::recurring(
                2,
                |usage| matches!(usage, Spend::Ability(id) if id.card().kind == trace7_catalog::Kind::Program),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "paricia",
        &Definition {
            bonuses: Bonuses::recurring(
                2,
                |usage| matches!(usage, Spend::Trash(id) if id.card().kind == trace7_catalog::Kind::Asset),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "collective_consciousness",
        &Definition {
            triggers: &[on(Event::IceRezzed, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "au_revoir",
        &Definition {
            triggers: &[on(Event::JackedOut, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "origami",
        &Definition {
            modifiers: &[Modifier::HandPerCopy(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "lamprey",
        &Definition {
            triggers: &[
                when(Event::SuccessfulHq, |_| {
                    Decision::Apply(|g| g.gain(Side::Corp, -1))
                }),
                on(Event::Purged, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "abagnale",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            abilities: &[escape(Class::CodeGate)],
            ..Definition::EMPTY
        },
    ),
    (
        "demara",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 2, 3)),
            abilities: &[escape(Class::Barrier)],
            ..Definition::EMPTY
        },
    ),
    (
        "lustig",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 5)),
            abilities: &[escape(Class::Sentry)],
            ..Definition::EMPTY
        },
    ),
    (
        "flashbang",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 0, 0, 1, 1)),
            abilities: &[encounter(
                Cost::Pay(6),
                Encounter::Derez(Class::Sentry),
                |_| Offer {
                    badge: Badge::Hidden,
                    cost: Some(Number("Pay {0}₡", 6)),
                    ..Offer::new(Key("Derez"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "net_shield",
        &Definition {
            prevention: Some(|f| {
                (f.kind == Damage::Net && f.first && f.funds >= 1)
                    .then_some(Prevention::confirm(1, PreventionCost::Credits(1)))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "savant",
        &Definition {
            strength: Some(|p| p.unused_memory()),
            breaker: Some(Breaker {
                fixed_batch: true,
                ..fixed(Class::CodeGate, 2, 2, 0, 0)
            }),
            alternate_break: Some(crate::ice::Alternate {
                class: Class::Sentry,
                credits: 2,
                requires: |_| None,
            }),
            ..Definition::EMPTY
        },
    ),
    ("sage", &memory_breaker(Class::CodeGate)),
    ("adept", &memory_breaker(Class::Sentry)),
    (
        "crypsis",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            abilities: &[click(&[Effect::AddVirus(1)], |_| Offer {
                stores: Some("virus"),
                ..Offer::new(Key("Place 1 virus counter here."))
            })],
            triggers: &[when(Event::EncounterEndedAfterBreak, |p| {
                if p.viruses == 0 {
                    return Decision::Apply(|g| g.trash_source());
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        SelectionLabel::Mode {
                            id: "virus",
                            label: Key("Spend virus counter"),
                            terms: None,
                        },
                        |g| g.change_virus(-1),
                    ),
                    no: Branch::new(
                        SelectionLabel::Mode {
                            id: "trash",
                            label: Source("Trash {0}"),
                            terms: None,
                        },
                        |g| g.trash_source(),
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "darwin",
        &Definition {
            breaker: Some(fixed(Class::Any, 2, 1, 0, 0)),
            strength: Some(|p| p.viruses()),
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Join(
                        &Number("Pay {0}₡", 1),
                        &Key("Place 1 virus counter here."),
                    )),
                    yes: Branch::new(SelectionLabel::Answer, |g| g.change_virus(1))
                        .paying_ability(1),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "god_of_war",
        &Definition {
            breaker: Some(Breaker {
                payment: BreakPayment::Virus(1),
                ..fixed(Class::Any, 0, 1, 2, 1)
            }),
            triggers: &[when(Event::TurnStarted, |ctx| {
                if ctx.cannot_pay_tag {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Join(
                        &Key("Take 1 tag"),
                        &Text::Count("{n} virus counters", 2),
                    )),
                    yes: Branch::new(SelectionLabel::Answer, |g| {
                        g.unpreventable_tag(1)?;
                        g.change_virus(2)
                    }),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "deus_x",
        &Definition {
            breaker: Some(Breaker {
                payment: BreakPayment::TrashSelf,
                ..fixed(Class::Ap, 0, u8::MAX, 0, 0)
            }),
            prevention: Some(DEUS_X),
            ..Definition::EMPTY
        },
    ),
    (
        "sharpshooter",
        &Definition {
            breaker: Some(Breaker {
                payment: BreakPayment::TrashSelf,
                ..fixed(Class::Destroyer, 0, u8::MAX, 1, 2)
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "alias",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 3)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    (
        "alpha",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            breaker_target: Some(|t| (!t.outermost()).then_some("Outermost")),
            ..Definition::EMPTY
        },
    ),
    (
        "amina",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 3, 2, 3)),
            turn_limits: &[TurnLimit::new("Refund", Usage::Source)],
            triggers: &[when(Event::FirstFullBreak, |ctx| {
                if ctx.stats.corp_credits > 0 {
                    Decision::Apply(|g| g.gain(Side::Corp, -1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ankusa",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 1, 1, 1)),
            triggers: &[when(Event::FullBreak, |_| {
                Decision::Apply(|g| g.return_encountered_ice())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "aurora",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "battering_ram",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 1, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "berserker",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 0, 0)),
            modifiers: &[Modifier::EncounterBoostPerSubroutine(Class::Barrier)],
            ..Definition::EMPTY
        },
    ),
    (
        "breach",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 3, 2, 4)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    ("cerberus_cuj_0_h3", &cerberus(Class::Sentry)),
    ("cerberus_lady_h1", &cerberus(Class::Barrier)),
    ("cerberus_rex_h2", &cerberus(Class::CodeGate)),
    (
        "cloak",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "corroder",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "cradle",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, u8::MAX, 0, 0)),
            strength: Some(|p| -p.grip()),
            ..Definition::EMPTY
        },
    ),
    (
        "creeper",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 1, 1)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    ("crowbar", &disposable(Class::CodeGate)),
    (
        "dagger",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "eater",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.prevent_access())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "force_of_nature",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 2, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "garrote",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "faerie",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 0, 1, 1, 1)),
            triggers: &[on(Event::EncounterEndedAfterBreak, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "gingerbread",
        &Definition {
            breaker: Some(fixed(Class::Tracer, 1, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "gordian_blade",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_sherman_m3",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, u8::MAX, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_shrike_m2",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, u8::MAX, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_striker_m1",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, u8::MAX, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "inti",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "leviathan",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 3, 3, 3, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "magnum_opus",
        &Definition {
            ai: &[Hint::EconomyAction {
                mode: None,
                payout: Payout::Fixed(2),
            }],
            abilities: &[click(&[Effect::Gain(2)], |_| Offer::gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "mass_driver",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 1, 1, 1)),
            triggers: &[when(Event::FullBreak, |_| {
                Decision::Apply(|g| g.skip_next_subroutines(3))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "maven",
        &Definition {
            breaker: Some(fixed(Class::Any, 2, 1, 0, 0)),
            strength: Some(|p| p.programs()),
            ..Definition::EMPTY
        },
    ),
    (
        "mimic",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "mongoose",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 2, 2, 2)),
            breaker_target: Some(|target| {
                target.broke_other_ice().then_some("Breaking is prevented.")
            }),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.remember_encountered_ice())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "morning_star",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, u8::MAX, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "nanotk",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 2)),
            strength: Some(|p| p.attacked_ice()),
            ..Definition::EMPTY
        },
    ),
    (
        "nfr",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 0, 0)),
            strength: Some(|p| p.power()),
            triggers: &[on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1)))],
            ..Definition::EMPTY
        },
    ),
    (
        "ninja",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "omega",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            breaker_target: Some(|t| (!t.innermost()).then_some("Innermost")),
            ..Definition::EMPTY
        },
    ),
    (
        "overmind",
        &Definition {
            breaker: Some(power_break(Class::Any, 1)),
            triggers: &[when(Event::Installed, |_| {
                Decision::Apply(|g| {
                    let counters = g.count(Count::UnusedMemory).max(0);
                    g.queue(&[Effect::Runner(RunnerEffect::Power(counters))])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "passport",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    (
        "peacock",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "pipeline",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "refractor",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "sahasrara",
        &Definition {
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Install(id) if id.card().kind == trace7_catalog::Kind::Program),
            ),
            ..Definition::EMPTY
        },
    ),
    ("shiv", &disposable(Class::Sentry)),
    (
        "snowball",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.add_run_strength(1))
            })],
            ..Definition::EMPTY
        },
    ),
    ("spike", &disposable(Class::Barrier)),
    (
        "study_guide",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            strength: Some(|p| p.power()),
            abilities: &[action(
                Cost::Pay(2),
                &[Effect::Runner(RunnerEffect::Power(1))],
                |_| Offer {
                    quick: Some(Quick::Pay),
                    badge: Badge::Verb(Key("+1 power")),
                    cue: Some("charge"),
                    stores: Some("power"),
                    ..Offer::new(Key("Add 1 power counter"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sunya",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 0, 0)),
            strength: Some(|p| p.power()),
            triggers: &[on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1)))],
            ..Definition::EMPTY
        },
    ),
    (
        "torch",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "yog_0",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 0, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "tycoon",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 2, 2, 3)),
            triggers: &[when(Event::EncounterEndedAfterBreak, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, 2))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "zu_13_key_master",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
];

const DEUS_X: crate::prevention::Rule = |f| {
    (f.kind == Damage::Net).then_some(Prevention {
        limit: f.remaining,
        cost: PreventionCost::Trash,
        choice: crate::prevention::Choice::TrashAmount,
    })
};
