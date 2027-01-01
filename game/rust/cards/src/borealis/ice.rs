use crate::behavior::Immediate;
use crate::behavior::{Branch, Choice, Confirmation, Decision, Prompt, when};
use crate::ice::Hit;
use crate::shared::prelude::*;

const MESTNICHESTVO: crate::ice::EncounterDrain = crate::ice::EncounterDrain {
    advancement: 1,
    credits: 3,
};

pub(crate) const CARDS: crate::Definitions = &[
    (
        "klevetnik",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                order(Orders::MuteResource(2)),
            )],
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "wave",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                order(Orders::OfferIceSearch),
            )],
            ice: Some(ice(&[Subroutine::Dynamic(
                crate::ice::Risk::Credits,
                |p| Some(Effect::Gain(p.rezzed_subtype("harmonic"))),
            )])),
            ..Definition::EMPTY
        },
    ),
    (
        "hafrun",
        &Definition {
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: true,
                prompt: crate::ability::Text::Key(
                    "Trash a card to disable a breaker during this run",
                ),
                effects: &[order(Orders::PreventBreaking)],
            }),
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                selection(Selection::TrashFromHq),
            )],
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "anvil",
        &Definition {
            triggers: &[on(Event::Encountered, order(Orders::ProtectPrinted))],
            ice: Some(ice(&[
                Subroutine::Resolve(&[
                    Effect::Gain(1),
                    Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
                ]),
                Subroutine::Trash(crate::ice::Trash {
                    target: crate::ice::TrashTarget::OneInstalled,
                    ..crate::ice::Trash::OWN
                }),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "unsmiling_tsarevna",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                order(Orders::BuyBreakLimit {
                    credits: 2,
                    count: 1,
                }),
            )],
            ice: Some(ice(&[
                Subroutine::Tag(1),
                Subroutine::Damage(Hit::net(2)),
                Subroutine::Resolve(&[Effect::OptionalDraw(2)]),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "vasilisa",
        &Definition {
            triggers: &[when(Event::Encountered, |ctx| {
                if ctx.stats.corp_credits < 1 {
                    return Decision::Done;
                }
                Decision::Apply(|g| g.queue(&[selection(Selection::Installed { margin: 0 })]))
            })],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Pay {0} credit to place an advancement counter",
                purpose: crate::selection::PickPurpose::Advance,
                optional: true,
                owner: Some(Side::Corp),
                destination: crate::selection::Destination::PayToAdvance(1),
                ..crate::selection::Target::trash(|p| p.advanceable)
            })),
            ice: Some(ice(&[Subroutine::Tag(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "stavka",
        &Definition {
            triggers: &[on(
                Event::Rezzed,
                selection(Selection::Installed { margin: 0 }),
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Trash another installed card for +5 strength this run",
                optional: true,
                owner: Some(Side::Corp),
                destination: crate::selection::Destination::TrashForStrength(5),
                ..crate::selection::Target::trash(|p| !p.source)
            })),
            ice: Some(ice(&[Subroutine::Trash(crate::ice::Trash::PROGRAM); 2])),
            ..Definition::EMPTY
        },
    ),
    (
        "bloop",
        &Definition {
            rez_cost: Some(crate::rez::Cost::DerezIce {
                subtype: "harmonic",
                prompt: "Derez another harmonic ice",
                requirement: "Requires another rezzed harmonic ice.",
            }),
            ice: Some(ice(&[
                Subroutine::Damage(Hit::core(1)),
                Subroutine::Trash(crate::ice::Trash::PROGRAM),
                Subroutine::Trash(crate::ice::Trash::PROGRAM),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "pulse",
        &Definition {
            timing: crate::eligibility::Timing {
                click_threat: Some(0),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                Effect::LoseClicks(Side::Runner, 1),
            )],
            ice: Some(ice(&[
                Subroutine::Dynamic(crate::ice::Risk::Credits, |p| {
                    Some(Effect::Corp(CorpEffect::LoseRunnerCredits(
                        p.rezzed_subtype("harmonic"),
                    )))
                }),
                Subroutine::Dynamic(crate::ice::Risk::EndUnless, |_| {
                    Some(Effect::SpendOr {
                        clicks: 1,
                        penalty: crate::ice::Penalty::EndRun,
                    })
                }),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "vampyronassa",
        &Definition {
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: true,
                prompt: |_| Some(Key("How many cards?")),
                purpose: crate::selection::PickPurpose::Draw,
                limit: |_| 2,
                preferred: |_, _| 0,
                quote: |_, n| crate::orders::Quote {
                    label: Some(Key(match n {
                        0 => "None",
                        1 => "Draw 1",
                        _ => "Draw 2",
                    })),
                    pay: None,
                    remove_tags: 0,
                    then: if n == 0 {
                        smallvec::SmallVec::new()
                    } else {
                        smallvec::smallvec![Effect::Draw(n as u8)]
                    },
                },
            }),
            ice: Some(ice(&[
                Subroutine::LoseCredits(2),
                Subroutine::Gain(2),
                Subroutine::Damage(Hit::net(2)),
                Subroutine::Resolve(&[order(Orders::ChooseAmount)]),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "echo",
        &Definition {
            reactions: &[Reaction::fixed(Event::CardRezzed)],
            triggers: &[crate::on_print(Event::CardRezzed, |id| {
                id.card()
                    .has_subtype("harmonic")
                    .then_some(Effect::Corp(CorpEffect::ChangePower(1)))
            })],
            ice: Some(Ice {
                extra: Some(crate::ice::ExtraRows {
                    label: Key("End the run."),
                    instruction: Subroutine::EndRun,
                    count: crate::ice::RowCount::Before(|p| p.power().max(0) as usize),
                }),
                ..ice(&[])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "bathynomus",
        &Definition {
            protection: Some(crate::ice::Protection::Server("archives", 3)),
            ice: Some(ice(&[Subroutine::Damage(Hit::net(3))])),
            ..Definition::EMPTY
        },
    ),
    (
        "ivik",
        &Definition {
            ice: Some(Ice {
                rez_adjustment: Some(|p| -p.rezzed_subtype("code gate")),
                ..ice(&[Subroutine::Damage(Hit::net(2)), Subroutine::EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "maskirovka",
        &Definition {
            ice: Some(ice(&[Subroutine::Gain(2), Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "anemone",
        &Definition {
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: true,
                prompt: crate::ability::Text::Key("Trash a card from HQ to do 2 net damage"),
                effects: &[Effect::Damage(crate::behavior::Damage::Net, 2)],
            }),
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                selection(Selection::TrashFromHq),
            )],
            ice: Some(ice(&[Subroutine::Damage(Hit::net(1))])),
            ..Definition::EMPTY
        },
    ),
    (
        "envelopment",
        &Definition {
            triggers: &[
                crate::Trigger::ordered(
                    &Reaction::fixed(Event::Rezzed),
                    Effect::Corp(CorpEffect::LoadPower(4)),
                ),
                crate::Trigger::ordered(
                    &Reaction::fixed(Event::TurnStarted),
                    Effect::Corp(CorpEffect::ChangePower(-1)),
                ),
            ],
            ice: Some(Ice {
                extra: Some(crate::ice::ExtraRows {
                    label: Key("End the run."),
                    instruction: Subroutine::EndRun,
                    count: crate::ice::RowCount::Before(|p| p.power().max(0) as usize),
                }),
                ..ice(&[Subroutine::Resolve(&[Effect::TrashSelf])])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "hakarl_1_0",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                Effect::Corp(CorpEffect::DerezToLockIceAbilities),
            )],
            ice: Some(Ice {
                paid_lock: Some(crate::ice::PrintedAbilityLock {
                    subtype: "bioroid",
                    label: "Bioroid",
                    prompt: "Derez a card to prevent bioroid click breaks",
                    effect: "The Runner can’t use paid abilities printed on bioroid ice this turn.",
                }),
                break_clicks: 1,
                ..ice(&[Subroutine::Damage(Hit::core(1)), Subroutine::EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "mestnichestvo",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::Encountered, |ice| {
                if !MESTNICHESTVO.offered(ice.physical_advancement) {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Remove 1 advancement to drain 3 credits?")),
                    yes: Branch::before(
                        Confirmation::Optional,
                        Immediate::SpendAdvancement(MESTNICHESTVO.advancement),
                        &[Effect::Corp(CorpEffect::LoseRunnerCredits(
                            MESTNICHESTVO.credits,
                        ))],
                    ),
                    no: Branch::pass(Confirmation::Optional),
                })
            })],
            ice: Some(Ice {
                encounter_drain: Some(MESTNICHESTVO),
                ..ice(&[Subroutine::LoseCredits(3), Subroutine::EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
];
