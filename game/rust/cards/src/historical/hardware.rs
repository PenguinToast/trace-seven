use crate::behavior::Damage;
use crate::bonuses::{Bonuses, Changes, Spend};
use crate::prevention::{Cost as PreventionCost, Offer as Prevention};
use crate::shared::prelude::*;
use trace7_catalog::Kind;

pub(crate) const fn first_meat_prevention<const N: usize>() -> Definition {
    Definition {
        prevention: Some(|f| {
            (f.kind == Damage::Meat && f.first).then_some(Prevention {
                limit: N,
                cost: PreventionCost::Free,
                choice: crate::prevention::Choice::Automatic,
            })
        }),
        ..Definition::EMPTY
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "dorm_computer",
        &Definition {
            modifiers: &[Modifier::PreventTagsOnOwnRun],
            triggers: &[on(Event::Installed, Effect::Runner(RunnerEffect::Power(4)))],
            abilities: &[action(
                Cost::ClickPower(1),
                &[Effect::StartRun(Run::ANY)],
                |_| Offer {
                    badge: Badge::Verb(Key("Run")),
                    quick: Some(Quick::Spend),
                    ..Offer::new(Key("Run any server"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "emp_device",
        &Definition {
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::LimitIceRezzes(1))],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Limit the Corp to 1 ice rez"))
                },
            )
            .requires(Requirement::DuringRun)],
            ..Definition::EMPTY
        },
    ),
    (
        "maui",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            bonuses: Bonuses {
                recurring: Some(crate::bonuses::Recurring {
                    amount: crate::bonuses::Balance::IceProtecting(crate::Central::Hq),
                    accepts: |spend| matches!(spend, Spend::Run { hq: true, .. }),
                }),
                ..Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "zer0",
        &Definition {
            ai: &[Hint::FlexibleIncome, Hint::ExtraDraw],
            abilities: &[click(&[Effect::Gain(1), Effect::Draw(2)], |_| {
                Offer::new(crate::ability::Text::Join(
                    &Number("Gain {0} credits", 1),
                    &Number("Draw {0} cards", 2),
                ))
            })
            .requires(Requirement::Grip)
            .once()
            .pay_extra(&crate::ability::ExtraCost {
                label: Key("Suffer 1 net damage"),
                effects: &[Effect::DamageCost(Damage::Net, 1)],
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "clone_chip",
        &Definition {
            heap_install: Some(&crate::ability::HeapInstall {
                discount: 0,
                prompt: "Choose a card to install",
                trade_hint: None,
            }),
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::InstallProgramFromHeap)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Install a program from the heap"))
                },
            )
            .requires(Requirement::HeapProgram)],
            ..Definition::EMPTY
        },
    ),
    (
        "q_coherence_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::InstalledProgramTrashed, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "astrolabe",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::new(Event::RemoteCreated, |g| {
                OrderHint::draw(g, Side::Runner, 1)
            })],
            triggers: &[on(Event::RemoteCreated, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "daredevil",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(2)],
            reactions: &[
                Reaction::new(Event::RunStarted, |g| OrderHint::draw(g, Side::Runner, 2))
                    .only_if(|g| !g.used() && g.protecting_ice() >= 2),
            ],
            triggers: &[crate::behavior::when(Event::RunStarted, |_| {
                crate::behavior::Decision::Apply(|g| {
                    g.mark_used()?;
                    g.queue(&[Effect::Draw(2)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("muresh_bodysuit", &first_meat_prevention::<1>()),
    (
        "plascrete_carapace",
        &Definition {
            triggers: &[on(
                Event::Installed,
                Effect::Runner(crate::RunnerEffect::Power(4)),
            )],
            prevention: Some(|f| {
                (f.kind == Damage::Meat && f.power > 0)
                    .then_some(Prevention::amount(f.power as usize, PreventionCost::Power))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "feedback_filter",
        &Definition {
            prevention: Some(|f| match f.kind {
                Damage::Net if f.funds >= 3 => Some(Prevention::amount(
                    (f.funds / 3) as usize,
                    PreventionCost::Credits(3),
                )),
                Damage::Core => Some(Prevention::amount(2, PreventionCost::Trash)),
                _ => None,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "heartbeat",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            prevention: Some(|_| Some(Prevention::confirm(1, PreventionCost::TrashInstalled))),
            ..Definition::EMPTY
        },
    ),
    (
        "ramujan_reliant_550_bmi",
        &Definition {
            prevention: Some(|f| {
                matches!(f.kind, Damage::Net | Damage::Core)
                    .then_some(Prevention::amount(f.copies, PreventionCost::TrashAndMill))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "recon_drone",
        &Definition {
            prevention: Some(|f| {
                f.access.then_some(Prevention::amount(
                    f.funds.max(0) as usize,
                    PreventionCost::TrashAndCredits(1),
                ))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "brain_cage",
        &Definition {
            modifiers: &[Modifier::MaxHand(3)],
            triggers: &[on(
                Event::Installed,
                Effect::CyberneticDamage(Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "cyberdelia",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::fixed(Event::FirstFullBreakObserved)],
            triggers: &[on(Event::FirstFullBreakObserved, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "cyberfeeder",
        &Definition {
            bonuses: Bonuses::recurring(1, |purpose| match purpose {
                Spend::Ability(id) => id.card().has_subtype("icebreaker"),
                Spend::Install(id) => {
                    id.card().kind == Kind::Program && id.card().has_subtype("virus")
                }
                _ => false,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "cybsoft_macrodrive",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Install(id) if id.card().kind == Kind::Program),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "dyson_fractal_generator",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("fracter")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "ekomind",
        &Definition {
            bonuses: Bonuses::continuous(|s| Changes {
                memory: s.grip - 4,
                ..Changes::default()
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "grimoire",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            triggers: &[crate::on_subject(Event::VirusInstalled, |target| {
                Effect::AddVirusToTarget { target, count: 1 }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "lockpick",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("decoder")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "prepaid_voicepad",
        &Definition {
            bonuses: Bonuses::recurring(1, |purpose| matches!(purpose, Spend::PlayEvent)),
            ..Definition::EMPTY
        },
    ),
    (
        "silencer",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("killer")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "skulljack",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                trash_cost: -1,
                ..Changes::default()
            }),
            triggers: &[on(
                Event::Installed,
                Effect::CyberneticDamage(Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "spinal_modem",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            triggers: &[on(
                Event::SuccessfulTraceDuringRun,
                Effect::Damage(Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sports_hopper",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            abilities: &[action(Cost::TrashAndPay(0), &[Effect::Draw(3)], |_| {
                Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Draw {0} cards", 3))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_toolbox",
        &Definition {
            modifiers: &[Modifier::Memory(2), Modifier::Link(2)],
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "ubax",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::TurnStarted, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "vigil",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.hq_at_limit())],
            triggers: &[on(Event::TurnStarted, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "akamatsu_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "box_e",
        &Definition {
            modifiers: &[Modifier::Memory(2), Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "brain_chip",
        &Definition {
            modifiers: &[Modifier::MemoryPerPoint, Modifier::HandPerPoint],
            ..Definition::EMPTY
        },
    ),
    (
        "cybersolutions_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "desperado",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "dyson_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "hq_interface",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Hq, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "llds_memory_diamond",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1), Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "r_d_interface",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Rd, 1)],
            ..Definition::EMPTY
        },
    ),
];
