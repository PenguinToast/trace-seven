//! Legal first steps sharing the same two sites and scoring target.
use super::*;
use crate::plans::budget::Timeline;

/// A wage, withdrawal or profitable transaction. Unrestricted funds
/// arrive only after its actual play fee has been paid.
#[derive(Clone, Copy)]
struct Receipt {
    index: usize,
    fee: i64,
    profit: i64,
    consumes: bool,
    withdrawal: bool,
}

impl Receipt {
    fn take(self, timeline: &Timeline<'_>, b: Budget) -> Option<Budget> {
        // Settle a receipt on the shared wage curve exactly once.
        if self.withdrawal {
            let paid = timeline.earn(b, 1)?;
            return (paid.cash == b.cash + self.profit).then_some(paid);
        }
        Some(b.pay(1, self.fee)?.gain(self.fee + self.profit))
    }
}

struct Placement<'a> {
    center: Option<Wall<'a>>,
    wall: Wall<'a>,
    clicks: i64,
    cost: i64,
    lead: Option<usize>,
}

impl<'a> Placement<'a> {
    /// Use spare clicks for money. Income must lead when placing
    /// the ice first would leave too little to buy the transaction.
    fn compose(
        &self,
        timeline: &Timeline<'_>,
        start: Budget,
        income: Option<Receipt>,
        keep: i64,
        suggestion: usize,
    ) -> Option<(usize, Line<'a>)> {
        let install = |b: Budget| b.pay(self.clicks, self.cost);
        let mut index = suggestion;
        let b = match income {
            None => install(start)?,
            Some(op) if op.fee > start.cash - self.cost => {
                index = op.index;
                install(op.take(timeline, start)?)?
            }
            Some(op) => op.take(timeline, install(start)?)?,
        };
        let consumed = income.is_some_and(|op| op.consumes);
        Some((
            index,
            Line {
                central: self.center,
                wall: self.wall,
                funds: timeline.earn(b, b.clicks - keep)?,
                stage: keep > 0,
                removed: self.clicks as usize + usize::from(consumed),
                funding: lane::Funding {
                    can_play: !consumed,
                    ..Default::default()
                },
            },
        ))
    }
}

impl DeferredInstall {
    fn cash_out(self, b: Budget, spare: i64) -> Option<Budget> {
        let (rate, stock) = self.withdrawal?;
        let paid = crate::income::AssetBank::collect(rate, stock, spare);
        if paid.clicks == 0 {
            return None;
        }
        Some(b.pay(paid.clicks, self.fee)?.gain(paid.credits))
    }
}

impl Seat<'_> {
    /// At most two different prints and a second physical copy when
    /// both installations can use it. Keep the incumbent in the set.
    pub(super) fn first_layers<'a>(
        &'a self,
        site: &'a Server,
        ranks: &[f64],
        first: usize,
    ) -> Vec<Wall<'a>> {
        if site.ice.iter().any(|p| !self.simple_wall(p)) {
            return Vec::new();
        }
        let installed = self.installed_wall(site);
        // Once a central has ice, reprice a proposed extra layer
        // against keeping the current wall. Do not enumerate a new
        // stack on both sites in every assessment.
        let layered = !remote(site) && installed.is_some();
        if layered && self.view.offers[first].server.as_deref() != Some(&site.id) {
            return installed.into_iter().collect();
        }
        let mut choices = Vec::new();
        for (i, a) in self.view.offers.iter().enumerate() {
            if legal(a)
                && a.kind == OfferKind::Play
                && a.click_cost <= 1
                && (!layered || first == i)
                && a.server
                    .as_deref()
                    .is_some_and(|s| std::ptr::eq(self.server(s), site))
                && printed(a).is_some_and(|p| p.kind == Kind::Ice)
                && let Some(p) = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())
                && self.simple_wall(p)
            {
                choices.push((i, p));
            }
        }
        choices.sort_by(|&(i, _), &(j, _)| priority(ranks, first, j, i));
        let mut kept = std::collections::BTreeMap::new();
        choices
            .into_iter()
            .filter_map(|(i, ice)| {
                let id = ice.id?;
                if kept.len() == 2 && !kept.contains_key(&id) {
                    return None;
                }
                let n = kept.entry(id).or_insert(0);
                *n += 1;
                if *n > 2 {
                    return None;
                }
                let rez = self.protection_price(site, Layer::Outside(ice));
                Some(Wall {
                    buy: Some(i),
                    ice,
                    rez,
                })
            })
            .chain(installed)
            .collect()
    }

    /// One offered cash receipt can replace a wage. A terminal,
    /// contingent payout or operation with additional costs cannot.
    pub(in crate::corp) fn joint_income(&self, a: &Offer) -> bool {
        a.click_cost <= 1
            && legal(a)
            && self.cash_gain(a) > 0
            && (a.kind == OfferKind::Credit
                || a.kind == OfferKind::Ability
                    && a.click_cost == 1
                    && a.direct_ability().is_some()
                || a.kind == OfferKind::Play
                    && rules(a).is_some_and(|d| {
                        matches!(d.play, [Effect::Gain(_)])
                            && d.pay_extra.is_empty()
                            && !d.requires_first_action()
                    }))
    }

    /// Compare a campaign to preparing or using a defended
    /// room. Credit its full scheduled income if it
    /// survives. The draw on depletion is never added to the bank.
    pub(super) fn deferred_install(&self, a: &Offer) -> Option<DeferredInstall> {
        use crate::income::AssetBank;
        if a.kind != OfferKind::Play
            || a.click_cost > 1
            || a.server.as_deref() != Some("new")
            || !printed(a).is_some_and(|f| f.kind == Kind::Asset)
        {
            return None;
        }
        let id = a.id?;
        let d = definition(id)?;
        // A click-draw engine has no action left before this attack.
        // Its independent recovery can still matter immediately.
        if research::recycler(d).is_some() && crate::income::click_draw(d).is_some() {
            let c = &self.view.corp;
            if self.clicks != 1
                || c.deck <= 3
                || self.hand.len() as i64 > c.limit
                || c.discard.iter().any(agenda)
                || self
                    .rig()
                    .any(|p| !p.suppressed && rules(p).is_some_and(Self::tagged_mill))
            {
                return None;
            }
            return Some(DeferredInstall::default());
        }
        let load = d.credits_loaded_on_rez();
        let card = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
        let fee = defense::fee(card);
        let income = match AssetBank::read(id)? {
            AssetBank::Withdrawal { per_click, .. } if per_click > 1 && load > 1 => {
                return Some(DeferredInstall {
                    fee,
                    withdrawal: Some((per_click, load)),
                    ..Default::default()
                });
            }
            AssetBank::Campaign { per_turn, .. } => AssetBank::Campaign { per_turn, draw: 0 },
            stipend @ AssetBank::Stipend(_) => stipend,
            _ => return None,
        };
        Some(DeferredInstall {
            fee,
            withdrawal: None,
            receipts: [0, 1, 2, 3].map(|t| income.surplus(t, load)),
        })
    }

    pub(super) fn paired_steps<'a>(
        &'a self,
        ranks: &[f64],
        first: usize,
        stage: Option<usize>,
        pair: Pair<'a>,
        side: Option<DeferredInstall>,
        mut quote: impl FnMut(usize, Line<'a>),
    ) {
        let acts = &self.view.offers;
        let Pair {
            central,
            room,
            target,
            ..
        } = pair;
        let centers = self.first_layers(central, ranks, first);
        let walls = self.first_layers(room, ranks, first);
        let income = |index: usize| Receipt {
            index,
            fee: cost(&acts[index]),
            profit: self.cash_gain(&acts[index]),
            consumes: acts[index].kind == OfferKind::Play,
            withdrawal: acts[index].kind == OfferKind::Ability
                && matches!(
                    acts[index].id.and_then(crate::income::AssetBank::read),
                    Some(crate::income::AssetBank::Withdrawal { .. })
                ),
        };
        let receipt = (0..acts.len())
            .filter(|&i| self.joint_income(&acts[i]))
            .map(income)
            .max_by_key(|r| (r.profit, r.index == first, Reverse(r.index)));
        // Spending a card concentrates the prizes in HQ. Taking
        // wages instead can preserve both the cover and the card.
        let wage = receipt
            .filter(|r| r.consumes)
            .and_then(|_| {
                acts.iter()
                    .position(|a| a.kind == OfferKind::Credit && legal(a))
            })
            .map(income);
        let early = stage.map_or(0, |_| schedule::Advances::early(left(target), 0) + 1);
        let better = |&i: &usize, &j: &usize| priority(ranks, first, i, j);
        let timeline = self.corp_timeline(self.credits, self.clicks);
        let prepared = side.and_then(|c| Some((c, timeline.start().pay(1, cost(&acts[first]))?)));
        // One immediately spendable account. No assumed withdrawal
        // after the Runner gets a chance to trash the exposed copy.
        let account = if let Some((c, b)) = prepared.filter(|(c, _)| c.withdrawal.is_some()) {
            Some((first, c, b))
        } else if self.clicks > 1 && !room.ice.is_empty() {
            acts.iter()
                .enumerate()
                .filter(|(i, a)| ranks[*i] > 0. && legal(a))
                .filter_map(|(i, a)| {
                    let c = self.deferred_install(a)?;
                    let b = timeline.start().pay(1, cost(a))?;
                    let paid = c.cash_out(b, b.clicks)?;
                    (paid.cash > self.credits + self.clicks).then_some((paid.cash, i, c, b))
                })
                .max_by_key(|&(n, i, _, _)| (n, Reverse(i)))
                .map(|(_, i, c, b)| (i, c, b))
        } else {
            None
        };
        for center in centers
            .iter()
            .copied()
            .map(Some)
            .chain(central.ice.is_empty().then_some(None))
        {
            for &wall in &walls {
                if center.is_some_and(|c| c.ice.uid == wall.ice.uid) {
                    continue;
                }
                let buys = [center.and_then(|c| c.buy), wall.buy];
                let placement = Placement {
                    wall,
                    center,
                    lead: buys.into_iter().flatten().max_by(better),
                    clicks: buys.iter().flatten().count() as i64,
                    cost: buys.iter().flatten().map(|&i| cost(&acts[i])).sum(),
                };
                let left = self.clicks - placement.clicks;
                for keep in 0..=early.min(left) {
                    if let Some((i, c, b)) = account
                        && let Some(b) = c.cash_out(b, left - keep - 1)
                        && let Some((_, mut paid)) = placement.compose(&timeline, b, None, keep, i)
                    {
                        paid.removed += 1;
                        quote(i, paid);
                    }
                    let lead_stage = stage.filter(|_| keep > 0 && wall.buy.is_none());
                    let receipt = receipt.filter(|_| keep < left);
                    let basic = wage.filter(|_| keep < left);
                    for op in std::iter::once(receipt).chain(basic.map(Some)) {
                        let options = [placement.lead, lead_stage, op.map(|r| r.index)];
                        if let Some(i) = options.into_iter().flatten().max_by(better)
                            && let Some((i, line)) =
                                placement.compose(&timeline, timeline.start(), op, keep, i)
                        {
                            quote(i, line);
                        }
                        // Give the incumbent the same purchases
                        // *after* installing, within the remaining
                        // clicks. Funding and activation are optional.
                        if let Some((c, start)) = prepared
                            && keep < left
                            && let Some((_, mut line)) = placement.compose(
                                &timeline,
                                start,
                                op.filter(|_| keep + 1 < left),
                                keep,
                                first,
                            )
                        {
                            line.removed += 1;
                            quote(first, line);
                            if c.receipts[3] > 0
                                && let Some(funds) = line.funds.pay(0, c.fee)
                            {
                                line.funds = funds;
                                line.funding.receipts = c.receipts;
                                quote(first, line);
                            }
                        }
                    }
                }
            }
        }
    }
}
