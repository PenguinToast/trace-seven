//! An activation buys a batch, not individual rows. Price executable
//! prefixes of the break picker and carry the remaining funds through
//! the same inner approach before comparing them with the full break.
use super::*;
use trace7_rules::observation::row::Passage;

#[derive(Clone, Copy, Default)]
struct Harm {
    cards: i64,
    tags: i64,
    loss: i64,
}

impl Harm {
    fn add(&mut self, row: &Row) -> Option<()> {
        if !row.unresolved() || row.effect.safe_to_fire {
            return Some(());
        }
        match row.passage {
            Passage::Damage {
                amount,
                requires: None,
                ..
            } if !row.effect.core => self.cards += i64::from(amount),
            Passage::LoseCredits(n) if n > 0 => self.loss += i64::from(n),
            Passage::Tags(n) => self.tags += i64::from(n),
            _ => return None,
        }
        Some(())
    }
}

#[derive(Clone)]
pub(crate) struct BreakWallet {
    pub cash: i64,
    pub temporary: i64,
    pub held: AbilityFunds,
    pub increases: Increases,
    pub grip: i64,
    pub clicks: i64,
}

impl BreakWallet {
    fn pay(mut self, seat: &Seat<'_>, fee: LayerCost, harm: Harm) -> Option<Self> {
        fee.pay_from(&mut self.cash, &mut self.temporary, &mut self.held)?;
        self.increases
            .buy(seat, fee, seat.access_scope.current_run());
        self.cash = (self.cash - harm.loss).max(0);
        self.grip -= harm.cards;
        (self.grip >= 0).then_some(self)
    }
}

pub(crate) struct Subset {
    pub risk: i64,
    pub left: BreakWallet,
    pub tags: i64,
    pub loss: i64,
}

impl Seat<'_> {
    /// Keep the most dangerous rows on the legal picker's side of the
    /// split. Never price a cheaper subset the picker could not execute.
    pub(crate) fn float_candidates(&self, ice: &Seen) -> Vec<usize> {
        if Self::incomplete_damage(ice) > 0
            || !ice.subs.iter().any(|r| {
                r.unresolved() && !r.effect.safe_to_fire && Harm::default().add(r).is_some()
            })
        {
            return vec![];
        }
        let mut rows: Vec<_> = ice
            .subs
            .iter()
            .enumerate()
            .filter(|(_, r)| self.threat(r) > 0)
            .map(|(i, _)| i)
            .collect();
        rows.sort_unstable_by_key(|&i| (self.threat(&ice.subs[i]), std::cmp::Reverse(i)));
        if let Some(end) = rows
            .iter()
            .position(|&i| Harm::default().add(&ice.subs[i]).is_none())
        {
            rows.truncate(end);
        }
        rows
    }

    /// The encounter fee has already been paid. Restricted credits may
    /// fund the next activation but cannot pay an agenda's steal cost.
    pub(super) fn finish_inner(
        &self,
        site: &Server,
        inner: &[Seen],
        w: BreakWallet,
    ) -> Option<Approach> {
        self.approach_from(
            &site.id,
            inner.iter(),
            w.cash + w.temporary,
            w.grip,
            0,
            Some(routes::Entry {
                event: None,
                clicks: w.clicks,
                cash: w.cash,
                setup: Default::default(),
                pending_install: false,
            }),
            Some((w.held, w.increases)),
            BreakGoal::Access,
            None,
        )
        .filter(|path| !path.pending_install)
    }

    /// A price for breaking just the damaging rows misses bypasses,
    /// counters and pooled clicks. Recheck the whole known remainder
    /// with the actual grip and funds before abandoning it in movement.
    pub(crate) fn covered_to_arrival(&self, site: &Server, ahead: usize) -> bool {
        self.view
            .run
            .as_ref()
            .is_some_and(|r| !r.no_spend && !r.temporary)
            && site.ice.get(..ahead).is_some_and(|inner| {
                inner.iter().all(|p| p.rezzed)
                    && self
                        .finish_inner(site, inner, self.encounter_wallet(site))
                        .is_some()
            })
    }

    pub(super) fn float_finish(
        &self,
        site: &Server,
        inner: &[Seen],
        mut w: BreakWallet,
        steal: planning::Spend,
    ) -> Option<BreakWallet> {
        if !inner.is_empty() || site_tolls(site).next().is_some() || self.success_hit(site) > 0 {
            let path = self.finish_inner(site, inner, w.clone())?;
            w.cash = path.pool_left(w.cash);
            w.held.set_ordinary_stealth(path.run_stealth);
            w.temporary = path.credits - w.cash;
            w.clicks = path.clicks;
            w.grip = path.grip;
        }
        // A faceup prize already includes mandatory before-access hits.
        let cover = self.steal_cover(site, steal);
        if w.grip < cover
            || w.clicks < steal.clicks
            || !self.corp()
                && (self.ambush_shortfall(site, w.grip)
                    || self.central_danger(&site.id, w.grip).is_some())
        {
            return None;
        }
        LayerCost::paid().with_pool(steal.credits).pay_from(
            &mut w.cash,
            &mut w.temporary,
            &mut w.held,
        )?;
        w.clicks -= steal.clicks;
        w.grip -= cover;
        Some(w)
    }

    /// Compare two ways through an optional stop. Only the break can
    /// use program credits. Reuse the inner approach and steal quote
    /// before pricing the permanent cash saved by discarding cards.
    pub(super) fn toll_saves_grip(
        &self,
        site: &Server,
        ice: &Seen,
        wallet: BreakWallet,
        bill: LayerCost,
        cards: i64,
        fee: i64,
    ) -> bool {
        use trace7_rules::cards::ice::Penalty;
        if self.level != ARCHITECT
            || self.corp()
            || cards == 0
            || !ice.subs.iter().filter(|r| r.unresolved()).all(|r| {
                matches!(
                    r.passage,
                    Passage::PayOr {
                        penalty: Penalty::EndRun,
                        ..
                    } | Passage::Dormant
                )
            })
            || self.encounter_funds(ice, &site.id, None).unbroken > 0
            || self
                .view
                .run
                .as_ref()
                .is_some_and(|r| r.no_spend || r.temporary || r.no_access || r.no_steal)
        {
            return false;
        }
        let Some(slot) = site.ice.iter().position(|p| p.uid == ice.uid) else {
            return false;
        };
        let inner = &site.ice[..slot];
        if inner.iter().any(|p| !p.rezzed) {
            return false;
        }
        let steal = self.known_steal_cost(site).unwrap_or_default();
        let finish = |price: LayerCost, lost| {
            let mut w = wallet.clone().pay(self, price, Harm::default())?;
            w.grip -= lost;
            self.float_finish(site, inner, w, steal)
        };
        let Some(toll) = finish(LayerCost::paid().with_pool(fee), 0) else {
            return false;
        };
        let Some(broken) = finish(bill, cards) else {
            return true;
        };
        let saved = broken.cash - toll.cash;
        let preserved = toll.grip - broken.grip;
        preserved > 0
            && (saved <= 0
                || self
                    .trade_price(site, broken, 0, preserved, Some(saved))
                    .is_none())
    }

    /// Decline the break now. Re-evaluate the actual payment prompt
    /// when the row resolves, including any intervening changes.
    pub(super) fn let_toll_fire(&self) -> Option<usize> {
        if self.level != ARCHITECT || self.view.phase != "encounter-ice" {
            return None;
        }
        let run = self.view.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        let fee = tolls::row_tolls(&ice.subs)?;
        let pay = self.encounter_payment(ice, BreakGoal::Access)?;
        let site = self.server(&run.server);
        let bill = pay.bill(ice);
        if !self.toll_saves_grip(
            site,
            ice,
            self.encounter_wallet(site),
            bill,
            pay.price.grip,
            fee,
        ) {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Continue)
    }

    fn compare_subset(
        &self,
        site: &Server,
        ice: &Seen,
        w: BreakWallet,
        harm: Harm,
        fee: LayerCost,
        full: Option<LayerCost>,
    ) -> Option<Subset> {
        if full.is_some_and(|price| fee.ordinary(&w.held) >= price.ordinary(&w.held))
            || harm.cards > w.grip
        {
            return None;
        }
        let slot = site.ice.iter().position(|p| p.uid == ice.uid)?;
        let inner = &site.ice[..slot];
        if inner.iter().any(|p| !p.rezzed) {
            return None;
        }
        if harm.tags > 0
            && (self.tag_stops_run(&site.id)
                || !inner.is_empty()
                || ice.subs.iter().any(|p| {
                    p.unresolved()
                        && (p.effect.damage_per_tag
                            || matches!(
                                p.passage,
                                Passage::Damage {
                                    requires: Some(_),
                                    ..
                                }
                            ))
                }))
        {
            return None;
        }
        // Activation-dependent drains need an ordered per-source quote.
        // Do not treat the printed price alone as their cost.
        let flows = self.encounter_funds(ice, &site.id, Some(full.unwrap_or(fee).total()));
        if flows.after + flows.between + flows.gain > 0 {
            return None;
        }
        let steal = self.known_steal_cost(site).unwrap_or_default();
        let left = w.clone().pay(self, fee, harm)?;
        let after = self.float_finish(site, inner, left.clone(), steal)?;
        if !self.corp() && self.damage_at_success(&site.id, after.grip) {
            return None;
        }
        let safe = full
            .and_then(|price| w.clone().pay(self, price, Harm::default()))
            .and_then(|paid| self.float_finish(site, inner, paid, steal));
        let savings = safe.as_ref().map(|safe| after.cash - safe.cash);
        if savings.is_some_and(|n| n <= 0) {
            return None;
        }
        let risk = if self.corp() {
            // Defensive forecasts cannot know which grip cards matter
            // next turn. Cover the alternative if it opens this route.
            if savings.is_some() || harm.tags > 0 {
                return None;
            }
            0
        } else if safe.is_none() && self.visible_win(site) {
            0
        } else {
            self.trade_price(site, after, harm.tags, harm.cards, savings)?
        };
        let loss = harm.loss.min(w.pay(self, fee, Harm::default())?.cash);
        Some(Subset {
            risk,
            left,
            tags: harm.tags,
            loss,
        })
    }

    pub(super) fn encounter_wallet(&self, site: &Server) -> BreakWallet {
        let funds = self.runner_funds(site);
        BreakWallet {
            cash: self.view.runner.credits,
            temporary: funds.ordinary - self.view.runner.credits,
            held: funds.program,
            increases: Increases::default(),
            grip: self.view.runner.hand_size as i64,
            clicks: self.clicks,
        }
    }

    /// Cycling HQ before access can hide a prize and undo the Corp's next
    /// mandatory draw. Value a credit-only break against the cash left
    /// after the known approach and steal, without spending the reserve.
    pub(crate) fn prevent_hq_return(&self, action: &Offer, fee: i64, worth: f64) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        let Some(ice) = &run.ice else { return false };
        if self.level != ARCHITECT
            || self.corp()
            || run.temporary
            || run.no_spend
            || run.no_access
            || !ice.rezzed
            || ice.suppressed
            || !ice
                .subs
                .iter()
                .any(|row| row.unresolved() && row.effect.return_hq_to_rd)
        {
            return false;
        }
        let site = self.server(&run.server);
        self.covers_shuffle(
            site,
            ice,
            self.encounter_wallet(site),
            action.ability_print(),
            LayerCost::offered(ice, action, fee),
            worth,
        )
    }

    pub(super) fn covers_shuffle(
        &self,
        site: &Server,
        ice: &Seen,
        mut wallet: BreakWallet,
        source: Option<PrintId>,
        bill: LayerCost,
        worth: f64,
    ) -> bool {
        use trace7_rules::cards::ice::{AfterBreak, BreakPayment};
        if !source
            .and_then(definition)
            .and_then(|d| d.breaker)
            .is_some_and(|b| {
                b.payment == BreakPayment::Credits && b.after_break == AfterBreak::Done
            })
        {
            return false;
        }
        let fee = bill.total();
        if fee as f64 <= worth {
            return true;
        }
        let Some(slot) = site.ice.iter().position(|p| p.uid == ice.uid) else {
            return false;
        };
        let inner = &site.ice[..slot];
        // Charge the whole quote to the pool. A restricted credit might
        // belong to a different breaker on the remaining route.
        wallet.cash -= fee;
        wallet
            .increases
            .buy(self, bill, self.access_scope.current_run());
        if wallet.cash < self.money_goal() || inner.iter().any(|p| !p.rezzed) {
            return false;
        }
        let steal = self.known_steal_cost(site).unwrap_or_default();
        self.float_finish(site, inner, wallet, steal)
            .is_some_and(|left| {
                left.cash >= self.money_goal() && self.cash_price(left.cash + fee, fee) <= worth
            })
    }

    /// At a mid-subroutine escape offer the first hit is already reflected
    /// in the grip. Price the rest against the same funds and inner layers
    /// used when considering leaving a row unbroken.
    pub(crate) fn finish_after_hit(&self, site: &Server, ice: &Seen, grip: i64) -> Option<bool> {
        let run = self.view.run.as_ref()?;
        if run.temporary || run.no_access || run.no_steal || run.no_spend {
            return None;
        }
        let slot = site.ice.iter().position(|p| p.uid == ice.uid)?;
        let inner = &site.ice[..slot];
        if inner.iter().any(|p| !p.rezzed) || self.access_cover(&site.id, 0) > 0 {
            return None;
        }
        let mut wallet = self.encounter_wallet(site);
        wallet.grip = grip;
        Some(
            self.float_finish(
                site,
                inner,
                wallet,
                self.known_steal_cost(site).unwrap_or_default(),
            )
            .is_some(),
        )
    }

    pub(crate) fn float_live(
        &self,
        ice: &Seen,
        unbroken: &[usize],
        payment: LayerCost,
        full_price: Option<LayerCost>,
    ) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        if run.no_access || run.no_steal || run.no_spend || run.temporary {
            return false;
        }
        let site = self.server(&run.server);
        let w = self.encounter_wallet(site);
        let mut harm = Harm::default();
        for &i in unbroken {
            harm.tags += Self::decoder_pass_tags(ice, i);
            let Some(row) = ice.subs.get(i) else {
                return false;
            };
            if self.no_clicks_to_lose(row) {
                continue;
            }
            if harm.add(row).is_none() {
                return false;
            }
        }
        self.compare_subset(site, ice, w, harm, payment, full_price)
            .is_some()
    }

    pub(crate) fn subset_layer(
        &self,
        site: &Server,
        ice: &Seen,
        w: BreakWallet,
        full: LayerCost,
    ) -> Option<Subset> {
        if full.total() <= 0 || self.level != ARCHITECT || !ice.rezzed {
            return None;
        }
        let candidates = self.float_candidates(ice);
        if candidates.is_empty() {
            return None;
        }
        let needed = self.breaks_needed(ice);
        if needed != ice.subs.iter().filter(|r| self.threat(r) > 0).count() {
            return None;
        }
        let mut harm = Harm::default();
        for (n, i) in candidates.into_iter().enumerate() {
            // Approach already charges the pass when no funded decoder
            // exists. Count only the additional tags from declining it.
            let tags = Self::decoder_pass_tags(ice, i);
            if tags > 0
                && self.rig().any(|p| {
                    printed(p).is_some_and(|c| c.has_subtype("decoder"))
                        && self
                            .tool_bill_after(ice, p, w.increases.on(p))
                            .is_some_and(|bill| bill.ordinary(&w.held) <= w.cash + w.temporary)
                })
            {
                harm.tags += tags;
            }
            harm.add(&ice.subs[i])?;
            let rows = needed - n - 1;
            let fee = if rows == 0 {
                LayerCost::paid()
            } else {
                let Some(price) = self
                    .rig()
                    .filter(|t| BreakGoal::Access.allows(*t))
                    .filter_map(|t| {
                        let rule = rules(t)?.breaker?;
                        if rule.payment != BreakPayment::Credits
                            || rule.fixed_batch
                            || rule.trash_after_run()
                        {
                            return None;
                        }
                        let p = self.breaker_quote_after(
                            t,
                            ice,
                            self.encounter_strength(ice),
                            rows,
                            w.increases.on(t),
                        )?;
                        (p.grip + p.virus + p.power == 0).then(|| LayerCost::ability(ice, t, p))
                    })
                    .min_by_key(|p| (p.ordinary(&w.held), p.total()))
                else {
                    continue;
                };
                price
            };
            if let Some(result) = self.compare_subset(site, ice, w.clone(), harm, fee, Some(full)) {
                return Some(result);
            }
        }
        None
    }
}
