use crate::ability::Text::Numbers;
use crate::behavior::Immediate;
use crate::behavior::{
    Branch, Choice, Damage, Decision, Detail, Label, ModeTerms, Price, Prompt, when,
};
use crate::orders::modes::ModeId;
use crate::orders::modes::{Benefit as Mode, Count, Menu, Progress};
use crate::orders::{Amount, Benefit, Budget, Filter, Install, Quote, Rule};
use crate::shared::prelude::*;
use smallvec::smallvec;

const RESPONSE: crate::combat::DamageOffer = crate::combat::DamageOffer {
    kind: Damage::Meat,
    amount: 4,
    credits: 8,
};
const PER_TAG: i16 = 5;
const CASH: crate::orders::ArchivePlay = crate::orders::ArchivePlay { gain: 5, refund: 1 };

fn enforcement_limit(budget: Budget) -> i16 {
    if budget.waive_additional {
        budget.credits
    } else {
        budget.credits.min(budget.removable_tags)
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "top_down_solutions",
        &Definition {
            play: &[
                Effect::Draw(2),
                order(Orders::InstallSeveral {
                    origin: Origin::Hand,
                    left: 2,
                }),
            ],
            order_rule: Some(&Rule::Install(Install {
                focus: false,
                quote: true,
                decline: Some("Skip install"),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "touch_ups",
        &Definition {
            play: &[Effect::Inspect(
                crate::selection::Inspection::AdvanceThenName {
                    amount: 2,
                    next: crate::selection::GripMatch::Shuffle(2),
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "key_performance_indicators",
        &Definition {
            order_rule: Some(&Rule::Modes(Menu {
                public_trigger: None,
                count: Count::TwoDifferent,
                rows: &[
                    (
                        ModeId::DrawAndShuffle,
                        Mode::DrawThenShuffle("Draw 1, then shuffle 1 from HQ into R&D"),
                    ),
                    (
                        ModeId::InstallIceForFree,
                        Mode::Install {
                            label: "Install ice from HQ for free",
                            empty: "No eligible ice",
                        },
                    ),
                    (
                        ModeId::PlaceAdvancement,
                        Mode::Advance("Place 1 advancement"),
                    ),
                    (ModeId::GainCredits, Mode::Credits(2)),
                ],
                install: Some(Install {
                    filter: Filter::Ice,
                    price: crate::orders::InstallPrice::Free,
                    quote: true,
                    optional: false,
                    focus: false,
                    ..Install::DEFAULT
                }),
            })),
            play: &[order(Orders::Modes(Progress::First))],
            ..Definition::EMPTY
        },
    ),
    (
        "petty_cash",
        &Definition {
            requires: &[Condition::FirstAction],
            play: &[Effect::Gain(CASH.gain)],
            played_outside_hand: &[Effect::GainClicks(CASH.refund)],
            archive_play: Some(CASH),
            ..Definition::EMPTY
        },
    ),
    (
        "peer_review",
        &Definition {
            play: &[
                order(Orders::KeepHidden),
                Effect::Gain(7),
                order(Orders::InstallFrom(Origin::Hand)),
            ],
            order_rule: Some(&Rule::Install(Install {
                focus: false,
                quote: true,
                remote: true,
                destination: Some("Choose a remote"),
                prompt: "Install in the root of a remote server?",
                filter: Filter::Root,
                decline: Some("Skip install"),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "bigger_picture",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[when(Event::Played, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Add a tag or take credits from the Runner?")),
                    yes: Branch::impact(
                        crate::behavior::BranchChoice::Mode {
                            id: "tag",
                            label: Key("Give 1 tag"),
                            terms: None,
                        },
                        crate::combat::Impact::Tags(1),
                    ),
                    no: Branch::steps(
                        crate::behavior::BranchChoice::Mode {
                            id: "take",
                            label: Key("Remove tags · take up to 5₡ each"),
                            terms: Some(&ModeTerms {
                                effect: Key("Remove tags"),
                                detail: Detail::Text(Number(
                                    "Take up to {0}₡ from the Runner per tag removed.",
                                    PER_TAG as i32,
                                )),
                                credit_gain: false,
                                damage: None,
                            }),
                        },
                        const { &[order(Orders::ChooseAmount)] },
                    ),
                })
            })],
            amount: Some(&Amount {
                play_cost: false,
                // Being tagged can allow the play with no counters to spend.
                confirm_zero: true,
                numeric: true,
                prompt: |_| Some(Key("How many tags will you remove?")),
                purpose: crate::selection::PickPurpose::RemoveTags,
                limit: |b| b.removable_tags,
                preferred: |b, _| {
                    b.removable_tags.min(
                        b.runner_credits / PER_TAG + i16::from(b.runner_credits % PER_TAG != 0),
                    )
                },
                quote: |b, n| {
                    let maximum = n.saturating_mul(PER_TAG);
                    let take = maximum.min(b.runner_credits);
                    Quote {
                        label: Some(if n == 0 {
                            Key("Keep all tags")
                        } else {
                            Numbers("Remove {0} · take {1}₡", n.into(), take.into())
                        }),
                        pay: None,
                        remove_tags: n as u16,
                        then: smallvec![Effect::TakeCredits(maximum)],
                    }
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "ip_enforcement",
        &Definition {
            order_rule: Some(&Rule::RecoverAgenda(crate::orders::Install {
                prompt: "Install a stolen agenda",
                price: crate::orders::InstallPrice::Standard,
                after: Some(|state| state.tagged.then_some(Benefit::Advance(1))),
                ..crate::orders::Install::DEFAULT
            })),
            amount: Some(&Amount {
                play_cost: true,
                confirm_zero: false,
                numeric: true,
                prompt: |b| {
                    Some(Key(if b.waive_additional {
                        "spend how many credits?"
                    } else {
                        "Pay X credits and remove X tags"
                    }))
                },
                purpose: crate::selection::PickPurpose::RecoverAgenda,
                limit: enforcement_limit,
                // The price is printed. Prioritize the points actually removed.
                preferred: |b, agendas| {
                    agendas
                        .filter(|p| (0..=enforcement_limit(b)).contains(&p.printed))
                        .max_by_key(|p| (p.value, -p.printed))
                        .map_or(0, |p| p.printed)
                },
                quote: |b, n| Quote {
                    label: None,
                    pay: Some(n),
                    remove_tags: if b.waive_additional { 0 } else { n as u16 },
                    then: smallvec![order(Orders::Recover(n))],
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "measured_response",
        &Definition {
            timing: crate::eligibility::Timing {
                preventable_damage: Some(RESPONSE),
                ..crate::eligibility::Timing::DEFAULT
            },
            requires: &[Condition::Threat(4), Condition::SuccessfulLastTurn],
            triggers: &[when(Event::Played, |ctx| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Number(
                        "Prevent 4 meat damage? You have {0} in grip.",
                        ctx.stats.grip as i32,
                    )),
                    yes: Branch::immediate(
                        Label::Prevent(RESPONSE.kind, RESPONSE.amount),
                        Immediate::PreventDamage {
                            clicks: 0,
                            kind: RESPONSE.kind,
                            amount: RESPONSE.amount,
                        },
                    )
                    .paying(Price::credits(RESPONSE.credits)),
                    no: Branch::impact(
                        Label::Prevent(RESPONSE.kind, RESPONSE.amount),
                        crate::combat::Impact::Damage(RESPONSE.kind, RESPONSE.amount.into()),
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "nanomanagement",
        &Definition {
            play: &[Effect::GainClicks(2)],
            ..Definition::EMPTY
        },
    ),
];
