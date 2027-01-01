//! Multi-step scoring lines rebuilt from the current seat's offers.
//! Paid abilities and operations may change legality between clicks; no offer
//! is replayed. In particular, check for basic advances before locking them.
use super::*;
use trace7_rules::cards::{
    CorpEffect,
    ai::ScoringTool,
    orders::{AmountHint, Batch, Orders, Rule},
};

mod diagnostics;

fn tool(p: &impl Visible) -> Option<ScoringTool> {
    rules(p)?.ai.iter().find_map(|h| match h {
        Hint::Scoring(role) => Some(*role),
        _ => None,
    })
}
fn placement(p: &impl Visible) -> Option<i64> {
    free_placement(rules(p)?)
}

pub(crate) fn free_placement(d: &Definition) -> Option<i64> {
    use trace7_rules::cards::orders::{Budget, Placement};
    if !matches!(
        d.play,
        [Effect::Corp(CorpEffect::Orders(Orders::ChooseAmount))]
    ) {
        return None;
    }
    let amount = d.amount?;
    let budget = Budget::default();
    let quote = amount.quote_for(budget, (amount.limit)(budget))?;
    match quote.then.as_slice() {
        [
            Effect::Corp(CorpEffect::Orders(Orders::PlaceOn {
                target: Placement::Advanceable,
                count,
            })),
        ] if quote.pay.is_none() && quote.remove_tags == 0 && *count > 0 => Some(i64::from(*count)),
        _ => None,
    }
}

fn arranges_top(p: &impl Visible) -> bool {
    rules(p).is_some_and(|d| {
        d.play
            .iter()
            .any(|e| matches!(e, Effect::Corp(CorpEffect::Batch(Batch::OrderTop(1..)))))
    })
}
fn transfer(p: &impl Visible) -> bool {
    rules(p).is_some_and(transfer_all)
}
pub(super) fn distributed(p: &impl Visible) -> bool {
    rules(p).is_some_and(|d| {
        d.play.iter().any(|e| {
            matches!(
                e,
                Effect::Corp(CorpEffect::Batch(Batch::Advance { max: 2.., .. }))
            )
        })
    })
}
fn focusable_ice(p: &Seen) -> bool {
    !p.rezzed
        && p.rez_cost != Some(0)
        && rules(p)
            .and_then(|d| d.ice)
            .is_some_and(|ice| ice.rez_adjustment.is_some())
}

impl Seat<'_> {
    pub(crate) fn arranged_for_operations(&self, a: &Offer) -> bool {
        a.kind == OfferKind::Play && arranges_top(a) && self.hand.iter().any(diagnostics::play_top)
    }

    fn click_boost(&self, p: &impl Visible) -> bool {
        rules(p)
            .and_then(|d| self.operation_clicks(d))
            .is_some_and(|n| n > 1)
    }

    pub(super) fn scoring_setup(&self) -> Option<usize> {
        let offers = &self.view.offers;
        if self.hand.iter().any(diagnostics::play_top)
            && let Some(index) = self.diagnostics_setup()
        {
            return Some(index);
        }
        if self.hand.iter().any(transfer)
            && let Some(index) = self.transfer_stock()
        {
            return Some(index);
        }
        if let Some(p) = self.hand.iter().find(|p| agenda(*p)) {
            if let Some(i) = offers.iter().position(|a| {
                a.kind == OfferKind::Play && tool(a) == Some(ScoringTool::RecoverCopies) && legal(a)
            }) && self.view.corp.discard.iter().any(|p| self.click_boost(p))
                && !self.hand.iter().any(|p| self.click_boost(p))
            {
                return Some(i);
            }
            if left(p) == self.clicks
                && self.credits >= left(p) + 4
                && !self.hand.iter().any(|p| self.click_boost(p))
                && let Some(i) = offers.iter().position(|a| {
                    a.kind == OfferKind::Ability && tool(a) == Some(ScoringTool::Search) && legal(a)
                })
            {
                return Some(i);
            }
        }
        if let Some(amount) = self.hand.iter().filter_map(placement).max()
            && let Some((i, gain)) = offers.iter().enumerate().find_map(|(i, a)| {
                if a.kind == OfferKind::Ability
                    && legal(a)
                    && tool(a) == Some(ScoringTool::LockAdvance)
                    && let [Effect::GainClicks(clicks), ..] = a.direct_ability()?.effects()
                {
                    Some((i, i64::from(*clicks) - a.click_cost))
                } else {
                    None
                }
            })
        {
            let viable = |p: &Seen, c: i64| {
                let basic = (left(p) - amount).max(0);
                agenda(p) && basic + c + 2 <= self.clicks + gain && basic <= self.credits
            };
            for s in &self.view.servers {
                if let Some(p) = s.root_contents().find(|p| !p.cannot_score && viable(p, 0)) {
                    if left(p) > amount {
                        return self.offer(OfferKind::Advance, p);
                    }
                    return offers
                        .iter()
                        .position(|a| {
                            a.kind == OfferKind::Play
                                && legal(a)
                                && placement(a).is_some_and(|n| n >= left(p))
                        })
                        .or(Some(i));
                }
            }
            if let Some(p) = self.hand.iter().find(|p| viable(p, 1)) {
                return offers.iter().position(|a| {
                    a.kind == OfferKind::Play
                        && a.card.as_ref() == Some(&p.uid)
                        && a.server.as_deref() == Some("new")
                        && legal(a)
                });
            }
        }
        // Prepare a first live row before spending recurring advance credits
        // reducing the rez cost of a different defender.
        let mut ice = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| self.offer(OfferKind::Advance, p).is_some());
        if ice.clone().take(2).count() == 2
            && let Some(i) = offers
                .iter()
                .position(|a| a.kind == OfferKind::Play && distributed(a) && legal(a))
        {
            return Some(i);
        }
        if (self.view.corp.identity_counters.credit > 0 || self.credits >= 2)
            && self.view.corp.deck > 3
            && !self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .any(agenda)
            && let Some(p) = ice.find(|p| focusable_ice(p))
        {
            return self.offer(OfferKind::Advance, p);
        }
        None
    }

    fn transfer_stock(&self) -> Option<usize> {
        let stock = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .map(|p| p.counters.advancement)
            .sum::<i64>();
        let ops = &self.view.offers;
        if stock == 0 {
            return None;
        }
        for s in &self.view.servers {
            if let Some(p) = s
                .root_contents()
                .find(|p| !p.cannot_score && agenda(*p) && left(p) > 0)
            {
                if left(p) <= stock {
                    return ops
                        .iter()
                        .position(|a| a.kind == OfferKind::Play && transfer(a) && legal(a));
                }
                if left(p) - stock <= self.clicks {
                    return self.offer(OfferKind::Advance, p);
                }
            }
        }
        for p in self.hand.iter().filter(|p| agenda(*p) && left(p) >= 5) {
            let needed = (left(p) - stock).max(0);
            let bank = self.credits - needed - 5;
            if needed >= self.clicks || bank < 0 {
                continue;
            }
            for (i, a) in ops.iter().enumerate() {
                if a.kind != OfferKind::Play || a.card.as_ref() != Some(&p.uid) || !legal(a) {
                    continue;
                }
                let Some(site) = a.server.as_deref().map(|s| self.server(s)) else {
                    continue;
                };
                if !remote(site)
                    || site.ice.is_empty()
                    || site.root_slots().iter().any(|p| {
                        printed(p).is_some_and(|c| matches!(c.kind, Kind::Asset | Kind::Agenda))
                    })
                {
                    continue;
                }
                let guard = self.guard(site, bank);
                if guard.stop || guard.toll > self.view.runner.credits + 3 {
                    return Some(i);
                }
            }
        }
        None
    }

    pub(super) fn scoring_choice(&self) -> Option<usize> {
        let f = self.view.focus.as_ref()?;
        let offers = &self.view.offers;
        if placement(f).is_some() || transfer(f) {
            return offers
                .iter()
                .position(|a| a.kind == OfferKind::Select && agenda(a) && !a.unselect)
                .or_else(|| {
                    offers
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| a.amount.is_some())
                        .max_by_key(|(_, a)| a.amount)
                        .map(|(i, _)| i)
                });
        }
        if distributed(f) {
            return offers.iter().position(|a| {
                a.kind == OfferKind::Select
                    && !a.unselect
                    && printed(a).is_some_and(|p| p.kind == Kind::Ice)
            });
        }
        if tool(f) == Some(ScoringTool::RecoverCopies) {
            return offers.iter().position(|a| {
                !a.unselect
                    && self.click_boost(a)
                    && self.view.corp.discard.iter().any(|p| p.id == a.id)
            });
        }
        self.diagnostics_choice(f)
    }
}
