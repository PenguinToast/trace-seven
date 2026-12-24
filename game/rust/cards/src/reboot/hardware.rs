use crate::ability::Text;
use crate::behavior::{Count, Damage, Decision, when};
use crate::bonuses::{Balance, Bonuses, Recurring, Spend};
use crate::selection::trade::{Area, Trade};
use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_archives_interface",
        &crate::historical::hardware::archives_interface::<3>(),
    ),
    (
        "reboot_p3tri",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::InstallForVirus(2)],
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::PlaceVirus(
                    crate::selection::VirusGrant::Installed,
                ))],
                |_| Offer {
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(Text::Wrapped(
                        "Place {0}",
                        &Text::Count("{n} virus counter", 1),
                    ))
                },
            )
            .requires(Requirement::OtherInstalled)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_refragmenter",
        &Definition {
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(3))),
                when(Event::LeftRdCard, |_| {
                    use crate::behavior::{Branch, Choice, Label, Prompt};
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::AccessedCard,
                        yes: Branch::new(
                            Label::AnswerTerms {
                                effect: &Key("Bottom of R&D"),
                                cost: &Number("{0} power", 1),
                            },
                            |g| {
                                if g.context().power > 0 && g.defer_accessed_rd() {
                                    g.queue(&[Effect::Countdown])?;
                                }
                                Ok(())
                            },
                        ),
                        no: Branch::new(Label::Answer, |_| Ok(())),
                    })
                }),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::Emptied, Effect::Draw(2)),
            ],
            reactions: &[
                Reaction::optional(Event::LeftRdCard, |g| g.power() > 0).only_if(|g| g.power() > 0)
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_p4inappl3",
        &Definition {
            reactions: &[Reaction::when(Event::IceRezzed, |g| {
                g.during_run()
                    && matches!(g.attacked_server(), Some("hq" | "rd" | "archives"))
                    && g.subject_rez_cost().is_some_and(|n| n <= 3)
            })],
            triggers: &[
                on(Event::IceRezzed, Effect::TrashSelf),
                on(Event::IceRezzed, Effect::Damage(Damage::Core, 1)),
                crate::on_subject(Event::IceRezzed, Effect::TrashInstalledIce),
                on(Event::IceRezzed, Effect::Runner(RunnerEffect::JackOut)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_stim_graft",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Run,
            run_notes: crate::RunNotes {
                retain_source: true,
                ..crate::RunNotes::CHOOSE
            },
            hosted_credits: Some(|why| matches!(why, Spend::Run { .. })),
            abilities: &[click(&[Effect::StartRun(Run::ANY)], |_| Offer {
                detail: Some(Key("Suffer 1 core damage")),
                badge: Badge::Verb(Key("Run")),
                ..Offer::new(Key("Make a run"))
            })],
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(6))),
                on(
                    Event::OwnRunStarted,
                    Effect::Runner(RunnerEffect::StoreRunCreditsFromPower),
                ),
                on(Event::OwnRunEnded, Effect::Damage(Damage::Core, 1)),
                on(
                    Event::OwnRunEnded,
                    Effect::Runner(RunnerEffect::ClearRunCredits),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_spite",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::IceStrengthPerVirus(-1)],
            triggers: &[when(Event::Purged, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, -1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_gyrodrive_soles",
        &Definition {
            ai: &[crate::ai::Hint::TrashPayoff],
            modifiers: &[Modifier::FirstActionRunTrashDiscount(2)],
            triggers: &[on(Event::Installed, Effect::Damage(Damage::Meat, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_subsidized_processor",
        &Definition {
            modifiers: &[Modifier::ProgramDiscount(1)],
            triggers: &[crate::on_subject(Event::MemoryFull, |_| Effect::TurnOver {
                reverse: trace7_catalog::id("reboot_borrowed_storage")
                    .expect("Borrowed Storage print"),
                attach_to: None,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_borrowed_storage",
        &Definition {
            modifiers: &[
                Modifier::FrontPrint("reboot_subsidized_processor"),
                Modifier::Memory(3),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_chronicle",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::FromHeapDiscount(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_furnace",
        &Definition {
            trade: Some(&Trade {
                hint: Some(Key("Access 1 additional card this breach?")),
                objective: Some("tradeForAccess"),
                ..Trade::trash(
                    Area::OtherInstalled,
                    "Trash one installed card",
                    &[Effect::Runner(RunnerEffect::ExtraAccess(1))],
                )
            }),
            reactions: &[
                Reaction::when(Event::HqBreach, |g| g.can_trade()),
                Reaction::when(Event::RdBreach, |g| g.can_trade()),
            ],
            triggers: &[
                on(
                    Event::HqBreach,
                    Effect::RunnerPile(crate::selection::RunnerPile::Trade),
                ),
                on(
                    Event::RdBreach,
                    Effect::RunnerPile(crate::selection::RunnerPile::Trade),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_glee",
        &Definition {
            ai: &[crate::ai::Hint::TrashPayoff],
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::fixed(Event::CorpTrashedDuringCentralRun)],
            triggers: &[on(Event::CorpTrashedDuringCentralRun, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_elysium",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Run,
            modifiers: &[Modifier::Memory(2)],
            bonuses: Bonuses {
                recurring: Some(Recurring {
                    amount: Balance::PerRunnerPoints(std::num::NonZeroU8::new(2).unwrap()),
                    accepts: |why| matches!(why, Spend::Run { .. }),
                }),
                ..Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_synaptic_remodulator",
        &Definition {
            ai: &[crate::ai::Hint::ReimburseClicksOnSuccess],
            triggers: &[
                on(Event::Installed, Effect::Damage(Damage::Meat, 1)),
                when(Event::SuccessfulRunEnded, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, g.count(Count::ClicksLostThisRun)))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_cortez_chip",
        &crate::historical::hardware::cortez::<3>(),
    ),
    (
        "reboot_capstone",
        &crate::historical::hardware::capstone::<3>(),
    ),
    (
        "reboot_lemuria_codecracker",
        &Definition {
            abilities: &[click(
                &[Effect::RunnerPile(crate::selection::RunnerPile::Expose)],
                |_| Offer::new(Key("Expose")),
            )
            .requires(Requirement::SuccessfulHq)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_respirocytes",
        &crate::historical::hardware::emergency_draw::<2>(),
    ),
    (
        "reboot_security_chip",
        &crate::historical::hardware::link_boost::<2>(),
    ),
    (
        "reboot_muresh_bodysuit",
        &crate::historical::hardware::first_meat_prevention::<2>(),
    ),
    (
        "reboot_brain_cage",
        &Definition {
            modifiers: &[Modifier::MaxHand(4)],
            triggers: &[on(Event::Installed, Effect::Damage(Damage::Core, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_desperado",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
];
