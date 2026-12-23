use crate::ability::Text;
use crate::behavior::{Damage, Decision, paid_trigger, when};
use crate::campaigns::{income, public_question};
use crate::reactions::Quote;
use crate::shared::prelude::*;

const ANTHILL_PAYOUT: i16 = 4;
const PHAT_BASE: u16 = 1;
const PHAT_MAX_POWER: i16 = 2;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "plutus",
        &Definition {
            rez_cost: Some(crate::rez::Cost::ForfeitOrTrashHq(3)),
            reactions: &[crate::reactions::Reaction::optional(
                Event::TurnStarted,
                |g| g.facedown_archive() || g.visible_transaction(),
            )],
            triggers: &[on(
                Event::TurnStarted,
                selection(Selection::PaidTransaction),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "humanoid_resources",
        &Definition {
            ai: &[crate::ai::Hint::RemoteDevelopment],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                quote: true,
                ..crate::orders::Install::DEFAULT
            })),
            abilities: &[action(
                Cost::ClickAndTrash(3),
                &[
                    Effect::Gain(4),
                    Effect::Draw(3),
                    order(Orders::InstallSeveral {
                        origin: Origin::Hand,
                        left: 2,
                    }),
                    selection(Selection::GrantedPlay),
                ],
                |_| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    cost: Some(Key("Trash this card")),
                    credit_gain: true,
                    detail: Some(Number(
                        "Install up to {0} cards from HQ. You may then play 1 operation from HQ.",
                        2,
                    )),
                    ..Offer::new(Text::Numbers("Gain {0}₡, then draw {1} cards", 4, 3))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "phat_gioan_baotixita",
        &Definition {
            ai: &[
                crate::ai::Hint::GlobalThreat,
                crate::ai::Hint::FirstAgendaDamage {
                    base: PHAT_BASE,
                    max_power: PHAT_MAX_POWER,
                },
            ],
            turn_limits: &[crate::limits::TurnLimit::new(
                "Agenda damage",
                crate::limits::Usage::FirstAgenda,
            )],
            timing: crate::eligibility::Timing {
                before_steal: true,
                smart_rez: Some(|w| {
                    (w.active == Side::Corp && w.name == "end-window")
                        || (w.first_agenda && w.may_steal)
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[
                on(Event::TurnEnded, Effect::Corp(CorpEffect::ChangePower(1))),
                on(Event::FirstAgenda, order(Orders::ChooseAmount)),
            ],
            reactions: &[Reaction::fixed(Event::TurnEnded)],
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: true,
                prompt: |_| Some(Key("Remove power to increase damage")),
                purpose: "",
                limit: |b| b.power.min(PHAT_MAX_POWER),
                preferred: |b, _| b.power.min(PHAT_MAX_POWER),
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: None,
                    remove_tags: 0,
                    then: smallvec::smallvec![
                        Effect::Corp(CorpEffect::ChangePower(-n)),
                        Effect::Damage(Damage::Net, PHAT_BASE + n as u16)
                    ],
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "byte",
        &Definition {
            ai: &[
                crate::ai::Hint::NetAmbush,
                crate::ai::Hint::AccessDamage {
                    cost: 4,
                    base: 3,
                    per_advance: 0,
                    installed_only: false,
                },
            ],
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::AccessedOutsideArchives, |_| {
                paid_trigger(Side::Corp, 4, |g| {
                    g.queue(&[Effect::TagThenNet { tags: 1, net: 3 }])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "idiosyncresis",
        &Definition {
            timing: crate::eligibility::Timing {
                uses_advancement_at_start: true,
                ..crate::eligibility::Timing::DEFAULT
            },
            advanceable: true,
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                crate::TurnQuestion::TrashForCreditSwing,
                |c| {
                    let n = c.advancement as i32;
                    public_question(
                        Text::Numbers("Trash to gain {0} and drain {1}?", 3 * n, 2 * n),
                        |g| {
                            let n = g.context().advancement;
                            let gain = i16::try_from(3 * n).map_err(|_| "Credit limit")?;
                            let drain = i16::try_from(2 * n).map_err(|_| "Credit limit")?;
                            g.queue(&[
                                Effect::TrashSelf,
                                Effect::Gain(gain),
                                Effect::Corp(CorpEffect::LoseRunnerCredits(drain)),
                            ])
                        },
                    )
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "otto_campaign",
        &Definition {
            transcript: &crate::TranscriptStyle::POOL_FIRST,
            ai: &[Hint::DeferredIncome],
            reactions: &[crate::shared::campaign_order::<2, 0>().quoted(|g| {
                if g.credits() > 2 {
                    return income(2);
                }
                Quote {
                    parts: smallvec::smallvec![
                        Text::Signed("{0}₡", g.credits().into()),
                        Key("Trash this card"),
                        Text::Signed("{0}[click]", 2),
                    ],
                    income: None,
                    review: Some(g.credits()),
                }
            })],
            triggers: &[
                on(Event::Rezzed, Effect::Load(6)),
                on(Event::TurnStarted, Effect::Take(2)),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::Emptied, Effect::GainClicks(2)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "anthill_excavation_contract",
        &Definition {
            transcript: &crate::TranscriptStyle::POOL_FIRST,
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                if g.credits() <= ANTHILL_PAYOUT {
                    return None;
                }
                OrderHint::draw(g, Side::Corp, 1)
            })],
            ai: &[Hint::DeferredIncome],
            triggers: &[
                on(Event::Rezzed, Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(ANTHILL_PAYOUT)),
                on(Event::TurnStarted, Effect::Draw(1)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "public_access_plaza",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted).quoted(|_| income(1))],
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                when(Event::TrashedRezzedByRunner, |ctx| {
                    if ctx.stats.threat >= 2 {
                        Decision::Apply(|game| game.tag(1))
                    } else {
                        Decision::Done
                    }
                }),
            ],
            ..Definition::EMPTY
        },
    ),
];
