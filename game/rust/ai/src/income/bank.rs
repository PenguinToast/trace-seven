//! Income from assets and resources with no other purpose. Leave conditional triggers,
//! hosted cards, and alternate modes to their own evaluations.
use super::*;

/// A campaign can have reactions beyond its income. Count its last
/// payout even when those reactions rule out treating it as a pure bank.
pub(crate) fn empties_by_start(card: &Seen, starts: i64) -> bool {
    let Some(id) = card.id else { return false };
    effects(id, Event::TurnStarted).any(
        |effect| matches!(effect, Effect::Take(n) if i64::from(n) * starts >= card.counters.credit),
    ) && effects(id, Event::Emptied).any(|e| matches!(e, Effect::TrashSelf))
}

#[derive(Clone, Copy)]
pub(crate) enum AssetBank {
    Campaign { per_turn: i64, draw: i64 },
    Withdrawal { per_click: i64, draw: i64 },
    Refill { per_turn: i64, per_click: i64 },
    Stipend(i64),
}

pub(crate) struct Installments {
    pub(crate) clicks: i64,
    pub(crate) credits: i64,
}

impl AssetBank {
    /// Cash actually payable before a deadline. Emptying a smaller
    /// balance still takes a whole last action.
    pub(crate) fn collect(per_click: i64, balance: i64, actions: i64) -> Installments {
        let credits = balance.min(actions * per_click).max(0);
        Installments {
            clicks: (credits + per_click - 1) / per_click,
            credits,
        }
    }

    pub(crate) fn read(id: PrintId) -> Option<Self> {
        let d = definition(id)?;
        let opening = match id.card().kind {
            Kind::Asset => Event::Rezzed,
            Kind::Resource => Event::Installed,
            _ => return None,
        };
        if !d.modifiers.is_empty() {
            return None;
        }
        let (mut start, mut draw, mut self_trash) = (None, 0, false);
        let mut seen = 0;
        for event in [opening, Event::Emptied, Event::TurnStarted] {
            for effect in effects(id, event) {
                seen += 1;
                match (event, effect) {
                    (Event::Rezzed | Event::Installed, Effect::Load(_)) => {}
                    (Event::Emptied, Effect::Draw(n)) => draw += i64::from(n),
                    (Event::Emptied, Effect::TrashSelf) => self_trash = true,
                    (Event::TurnStarted, e) if start.is_none() => start = Some(e),
                    _ => return None,
                }
            }
        }
        if seen != d.triggers.len() {
            return None;
        }
        match (d.abilities, start) {
            ([], Some(Effect::Take(n))) if n > 0 && self_trash => Some(Self::Campaign {
                per_turn: n.into(),
                draw,
            }),
            ([], Some(Effect::Gain(n))) if n > 0 && d.triggers.len() == 1 => {
                Some(Self::Stipend(n.into()))
            }
            ([a], _)
                if matches!(a.cost, Cost::Click(1))
                    && !a.once
                    && a.requirement.is_none()
                    && a.extra.is_none() =>
            {
                match (start, a.effects()) {
                    (None, [Effect::Take(n)]) if *n > 0 && self_trash => Some(Self::Withdrawal {
                        per_click: (*n).into(),
                        draw,
                    }),
                    (Some(Effect::Take(n)), [Effect::Load(m)])
                        if n > 0 && *m > 1 && !self_trash =>
                    {
                        Some(Self::Refill {
                            per_turn: n.into(),
                            per_click: (*m).into(),
                        })
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Hosted credits are worth their future payouts less one basic
    /// credit per click spent loading or using them. Limit perpetual
    /// earnings to five turns. Count existing larger balances only to
    /// the extent they can pay out before R&D runs dry.
    pub(crate) fn surplus(self, turns: i64, balance: i64) -> i64 {
        let uses = |amount: i64, rate: i64| (amount + rate - 1) / rate;
        let horizon = turns.min(5);
        match self {
            Self::Campaign { per_turn, draw } => {
                let paid = balance.min(turns * per_turn);
                paid + draw.min((turns - uses(balance, per_turn)).max(0))
            }
            Self::Withdrawal { per_click, draw } => {
                let paid = Self::collect(per_click, balance, turns * 3);
                paid.credits - paid.clicks
                    + if paid.credits == balance {
                        draw.min(turns)
                    } else {
                        0
                    }
            }
            Self::Refill {
                per_turn,
                per_click,
            } => {
                let paid = (horizon * per_turn).max(balance.min(turns * per_turn));
                paid - uses((paid - balance).max(0), per_click)
            }
            Self::Stipend(n) => horizon * n,
        }
    }
}

impl Seat<'_> {
    /// Both seats compare the future payouts of this particular copy
    /// with a Corp click and the price of the basic trash action.
    pub(crate) fn resource_denial(&self, p: &Seen, fee: i64) -> Option<i64> {
        let id = p.id?;
        if id.card().kind != Kind::Resource
            || p.has_active_children()
            || p.suppressed
            || p.orientation == Some(trace7_rules::observation::Orientation::Facedown)
        {
            return None;
        }
        let bank = AssetBank::read(id)?;
        let turns = self.view.corp.deck + i64::from(self.view.active.is_corp());
        Some(bank.surplus(turns, p.counters.credit) - fee - 1)
    }

    pub(crate) fn remaining_bank_value(&self, p: &Seen) -> Option<i64> {
        // Only a live source has a known remaining balance. Leave the
        // uncertain cost of opening a hidden asset to the normal bid.
        if !p.rezzed || p.has_active_children() || p.suppressed {
            return None;
        }
        let id = p.print()?;
        if let Some(n) = opening_income(id) {
            return Some(self.opening_surplus(n));
        }
        if let Some(savings) = Savings::read(id) {
            // Deposits have already left the pool. Denial takes those
            // back too. Interest is only live above the threshold.
            let next = match savings {
                Savings::Interest { minimum, amount } if p.counters.credit >= minimum => amount,
                Savings::Income => self.next_payment(definition(id)?, 0),
                _ => 0,
            };
            return Some((Savings::net(p)? + next * self.view.corp.deck.min(3)).max(0));
        }
        if let Some(load) = deposit(definition(id)?) {
            let rounds = self.view.corp.deck.min(4);
            // Withdraw existing credit plus further loads, using one
            // of the remaining actions to make the withdrawal.
            return Some((p.counters.credit + (rounds - 1).max(0) * load - rounds).max(0));
        }
        let bank = AssetBank::read(id)?;
        let balance = p.counters.credit;
        let mut turns = self.view.corp.deck;
        // During the Runner turn an empty click-loaded source misses
        // the coming installment. The Corp cannot load it until after.
        if !self.view.active.is_corp() && balance == 0 && matches!(bank, AssetBank::Refill { .. }) {
            turns = (turns - 1).max(0);
        }
        Some(bank.surplus(turns, balance).max(0))
    }
}

#[test]
fn a_last_click_tag_exposes_remaining_payouts_not_the_sunk_install_price() {
    use crate::tests::pilot::Pilot;
    use serde_json::json;
    for balance in [2, 8] {
        let mut table = json!({
            "side":"runner", "clicks":1,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":15,
                "deck":vec!["hedge_fund";8]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":6,
                "deck":vec!["sure_gamble";8]},
            "rig":[{"id":"daily_casts","counters":{"credit":balance}}]
        });
        let mut p = Pilot::open(table.clone());
        p.opponent
            .insert(trace7_rules::id("hedge_fund").unwrap(), 8);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let now = seat.tag_price(6, 0, 4, 1);
        assert_eq!(now > seat.tag_price(6, 1, 4, 1), balance == 8);
        table["side"] = json!("corp");
        table["runner"]["tags"] = json!(1);
        let mut c = Pilot::open(table);
        c.game.phase = trace7_rules::Phase::Action;
        assert_eq!(c.pick().kind == OfferKind::TrashResource, balance == 8);
    }
}
