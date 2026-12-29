//! Reusable constructors and vocabulary for declarative card definitions.
use crate::{Breaker, Class, Effect, Ice, Pump, Subroutine, ice::BreakLimit};

/// The card marks an independent install. Other installations may use the
/// same effect alongside a simultaneous decision whose order matters.
pub(crate) const fn fixed_install(effect: Effect) -> crate::Trigger {
    const ORDER: crate::reactions::Reaction =
        crate::reactions::Reaction::fixed(crate::Event::Installed);
    crate::Trigger::ordered(&ORDER, effect)
}

/// Quote the last installment even when its consequences prevent Smart
/// ordering. Only the card knows when it trashes itself and what follows.
pub(crate) const fn campaign_order<const AMOUNT: i16, const DRAW: u8>() -> crate::reactions::Reaction
{
    use crate::ability::Text;
    use crate::reactions::{Change, Group, Hint, Quote, Reaction};
    use trace7_catalog::Side;
    Reaction {
        event: crate::Event::TurnStarted,
        // The last installment still trashes the source (and can draw
        // or grant clicks) if another effect took all its credits.
        condition: crate::reactions::Condition::State(|_| true),
        available: |_| true,
        decline_when_unavailable: false,
        decline_for_break: false,
        hint: |g| {
            if g.credits() > AMOUNT {
                return Some(Hint::FIXED);
            }
            if g.has_hosted() || g.observes(Change::Trash) {
                return None;
            }
            if DRAW > 0 {
                Hint::draw(g, Side::Corp, DRAW)?;
            }
            Some(Hint {
                group: Some(Group::SelfTrash),
                corp_draws: DRAW,
            })
        },
        quote: Some(|g| {
            let left = g.credits();
            if left > AMOUNT {
                return Quote {
                    parts: smallvec::smallvec![Text::Number("Gain {0}₡.", AMOUNT.into())],
                    income: Some(AMOUNT),
                    review: None,
                };
            }
            let mut parts = smallvec::smallvec![
                Text::Signed("{0}₡", left.into()),
                Text::Key("Trash this card"),
            ];
            match DRAW {
                0 => (),
                1 => parts.push(Text::Key("Draw 1 card")),
                n => parts.push(Text::Number("Draw {0} cards", n.into())),
            }
            Quote {
                parts,
                income: None,
                review: Some(left),
            }
        }),
    }
}

pub(crate) const fn campaign<const LOAD: i16, const AMOUNT: i16, const DRAW: u8>()
-> crate::Definition {
    use crate::{Definition, Event, ai::Hint, on, reactions::Reaction};
    Definition {
        ai: &[Hint::DeferredIncome],
        reactions: const {
            &[
                Reaction::fixed(Event::Rezzed),
                campaign_order::<AMOUNT, DRAW>(),
            ]
        },
        triggers: const {
            &[
                on(Event::Rezzed, Effect::Load(LOAD)),
                on(Event::TurnStarted, Effect::Take(AMOUNT)),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::Emptied, Effect::Draw(DRAW)),
            ]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn ice(subs: &'static [Subroutine]) -> Ice {
    Ice {
        subs,
        chosen_damage: None,
        printed_x: None,
        alternatives: &[],
        lose_rows: None,
        extra: None,
        rez_adjustment: None,
        server_label: None,
        encounter_impact: None,
        encounter_drain: None,
        paid_lock: None,
        break_clicks: 0,
        break_count: 1,
    }
}

pub(crate) const fn breaker(class: Class, pump_cost: i16, pump: Pump) -> Breaker {
    Breaker {
        class,
        payment: crate::ice::BreakPayment::Credits,
        break_cost: 1,
        break_count: BreakLimit::Fixed(1),
        fixed_batch: false,
        target_strength: crate::ice::StrengthRule::Normal,
        pump_cost,
        pump,
        after_break: crate::ice::AfterBreak::Done,
    }
}

pub(crate) const fn fixed(class: Class, price: i16, count: usize, fee: i16, boost: i16) -> Breaker {
    Breaker {
        break_cost: price,
        break_count: BreakLimit::Fixed(count),
        ..breaker(class, fee, Pump::Fixed(boost))
    }
}

pub(crate) const fn unlimited(class: Class, price: i16, fee: i16, boost: i16) -> Breaker {
    Breaker {
        break_cost: price,
        break_count: BreakLimit::Any,
        ..breaker(class, fee, Pump::Fixed(boost))
    }
}

pub(crate) const WEAKEN: crate::Ability = {
    use prelude::*;
    encounter(Cost::Virus(1), Encounter::Weaken(1), |_| Offer {
        blocked_at_ice: Some(crate::ability::QuickTarget::Encounter),
        cue: Some("weaken"),
        quick: Some(Quick::Spend),
        badge: Badge::Verb(Key("Weaken")),
        ..Offer::new(Number("This ice gets −{0} strength this encounter", 1))
    })
};

pub(crate) const VIRUS_WEAKENER: crate::Definition = {
    use prelude::*;
    Definition {
        timing: crate::eligibility::Timing::ice_removal(&[
            crate::eligibility::IceRemoval::ReducePerVirus,
        ]),
        reactions: &[Reaction::fixed(Event::SuccessfulCentral)],
        triggers: &[on(Event::SuccessfulCentral, Effect::AddVirus(1))],
        abilities: &[WEAKEN],
        ..Definition::EMPTY
    }
};

pub(crate) fn offer_corp_credit(_: &crate::behavior::Context) -> crate::behavior::Decision {
    use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
    use prelude::{Number, Side};
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::Message(Number("Gain {0} credits", 1)),
        yes: Branch::steps(Label::Answer, &[Effect::Gain(1)]),
        no: Branch::steps(Label::Answer, &[]),
    })
}

/// A private look before deciding whether to trash. The card supplies
/// the full accepted branch, including any work after trash reactions.
pub(crate) fn top_rd_question(
    facts: &crate::behavior::Context,
    prompt: &'static str,
    accept: &'static [Effect],
) -> crate::behavior::Decision {
    use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
    if facts.rd_size == 0 {
        return Decision::Done;
    }
    Decision::Choose(Choice {
        side: trace7_catalog::Side::Corp,
        prompt: Prompt::TopRd(prompt),
        yes: Branch::steps(Label::Answer, accept),
        no: Branch::steps(Label::Answer, &[]),
    })
}

pub(crate) mod prelude {
    pub(crate) use super::{breaker, fixed, ice, unlimited};
    pub(crate) use crate::ability::{
        Badge, Encounter, Label, Offer, Quick, Requirement,
        Text::{Key, Number, Source},
        action, click, collect, encounter,
    };
    pub(crate) use crate::ai::Hint;
    pub(crate) use crate::eligibility::PaidWindow;
    pub(crate) use crate::ice::BreakLimit;
    pub(crate) use crate::reactions::{Change, Hint as OrderHint, Reaction};
    pub(crate) use crate::{
        Access as AccessCount, Breaker, Class, Condition, CorpEffect, Cost, Definition, Dividend,
        Effect, Event, Ice, Modifier, Orders, Origin, Pump, Response, Run, RunnerEffect, Selection,
        Subroutine, Target, Warning, on,
    };
    pub(crate) use crate::{orders::order, selection::selection};
    pub(crate) use trace7_catalog::Side;
}

/// Both sides can invest and collect interest. The unsplit sequence also
/// handles balances that cannot reach the threshold in a single deposit.
pub(crate) const fn credit_fund() -> crate::Definition {
    use crate::{
        Definition,
        Event::*,
        ability::Text::*,
        on,
        reactions::{Part, Split},
    };
    const LIMIT: i16 = 3;
    const THRESHOLD: i16 = 6;
    const PAYOUT: i16 = 2;
    const DEPOSIT: Effect = Effect::Deposit(LIMIT);
    const INTEREST: Effect = Effect::Interest {
        minimum: THRESHOLD,
        amount: PAYOUT,
    };
    const {
        Definition {
            triggers: &[
                on(TurnStarted, DEPOSIT),
                on(TurnStarted, INTEREST),
                on(FundDeposit, DEPOSIT),
                on(FundInterest, INTEREST),
            ],
            split_start: Some(&Split {
                when: |g| g.credits() >= THRESHOLD - LIMIT,
                parts: &[
                    Part {
                        event: FundDeposit,
                        key: "fundDeposit",
                        instruction: Separated(
                            " → ",
                            &Key("Credit pool"),
                            &Opaque("Place {0}₡", "0–3"),
                        ),
                        effective_now: |_| true,
                    },
                    Part {
                        event: FundInterest,
                        key: "fundInterest",
                        instruction: Number("Place {0}₡", PAYOUT as i32),
                        effective_now: |g| g.credits() >= THRESHOLD,
                    },
                ],
            }),
            ..Definition::EMPTY
        }
    }
}
