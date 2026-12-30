//! Optional spending at an actual payment prompt. The first, compulsory
//! effect has resolved, so compare the two future positions directly.
use super::*;
use defense::Layer;
use trace7_rules::cards::economy::TrashReward;
use trace7_rules::{
    cards::orders::{Bonus, ThreatOffer},
    observation::Interaction,
};

#[derive(Clone, Copy)]
struct Clear {
    bank: i64,
    left: i64,
    clicks: i64,
}

impl Seat<'_> {
    fn clear_window(&self, count: i64, next: bool, mut bank: i64) -> Clear {
        let mut clicks = if next { 4 } else { self.view.runner.clicks };
        let mut left = if next {
            self.tags_at_next_corp_start(count)
        } else {
            self.tags_at_corp_action(count)
        };
        if next {
            for p in self.rig().filter(|p| !p.suppressed && p.counters.power > 0) {
                if left > 0
                    && rules(p)
                        .is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::ClearTagAtStart)))
                {
                    left -= 1;
                }
            }
        }
        while left > 0 {
            let fee = self.view.runner.basic_remove_tag_cost();
            let spent = 1 + (fee - bank).max(0);
            if clicks < spent {
                break;
            }
            clicks -= spent;
            bank = (bank - fee).max(0);
            left -= 1;
        }
        Clear { bank, left, clicks }
    }

    fn loses_window(&self, bank: i64, after: i64) -> bool {
        for site in &self.view.servers {
            for p in site.root.iter().filter(|p| agenda(*p)) {
                let need = left(p);
                let spare = 3 - need;
                if spare >= 0 && need <= bank + spare && need > after + spare {
                    return true;
                }
                if (self.view.active.is_corp() || self.view.runner.clicks > 0)
                    && near_win(
                        &self.view.runner,
                        printed(p)
                            .and_then(|p| p.points)
                            .map(i64::from)
                            .unwrap_or_default(),
                    )
                    && site.ice.iter().any(|p| !p.rezzed)
                    && self.guard(site, bank).stop
                    && !self.guard(site, after).stop
                {
                    return true;
                }
            }
        }
        false
    }

    /// Tags can bring an agenda within a turn's scoring range. Ignore
    /// extra counters once they can no longer reduce the printed cost.
    fn tag_discount(&self, id: PrintId, d: &Definition, before: i64, after: i64) -> bool {
        if !self.practice
            || self.level != ARCHITECT
            || id.card().kind != Kind::Agenda
            || before >= after
        {
            return false;
        }
        d.requirement.is_some_and(|discount| {
            let need = |tags| {
                (i64::from(id.card().advancement.unwrap_or_default())
                    + i64::from(discount(self.stats_after_tags(tags))))
                .max(0)
            };
            need(after) < need(before)
        })
    }

    fn tag_payoff(&self, id: PrintId, count: i64, bank: i64) -> bool {
        let Some(d) = definition(id) else {
            return false;
        };
        if !self.view.runner.tagged_with(count)
            || i64::from(id.card().cost.unwrap_or_default()) > bank + 2
        {
            return false;
        }
        if d.play
            .iter()
            .any(|e| matches!(e, Effect::TrashProgramOrHardware))
        {
            return self.rig().any(|p| {
                printed(p).is_some_and(|f| matches!(f.kind, Kind::Program | Kind::Hardware))
            });
        }
        self.tag_attack(id, d, count) > 0 || self.tag_discount(id, d, 0, count)
    }

    fn welcomes_tags(&self) -> bool {
        let tagged = |d: &Definition| d.tagged_central_access().is_some();
        self.rig()
            .any(|p| !p.suppressed && rules(p).is_some_and(tagged))
            || self.opponent.is_some_and(|list| {
                list.keys().any(|id| {
                    definition(*id).is_some_and(tagged)
                        && self.memory.knowledge.possible(self.opponent, id.name()) > 0
                })
            })
    }

    fn buys_pressure(&self, price: i64, tags: i64, next: bool) -> bool {
        self.additional_pressure(self.view.runner.tags, tags, self.credits, price, next, None)
    }

    fn additional_pressure(
        &self,
        current: i64,
        tags: i64,
        bank: i64,
        price: i64,
        next: bool,
        spent: Option<&str>,
    ) -> bool {
        if self.opponent.is_none() {
            return true;
        }
        let r = &self.view.runner;
        let after = bank - price;
        let base = self.clear_window(current, next, r.credits);
        let boosted = self.clear_window(current + tags, next, r.credits);
        let play = |id| self.tag_payoff(id, base.left, bank);
        let boost = |id| self.tag_payoff(id, boosted.left, after);
        let grows = |id| {
            boosted.left > base.left
                && definition(id).is_some_and(|d| {
                    self.tag_attack(id, d, boosted.left) > self.tag_attack(id, d, base.left)
                        || self.tag_discount(id, d, base.left, boosted.left)
                })
        };
        let held = || {
            self.hand
                .iter()
                .filter(|p| Some(p.uid.as_str()) != spent)
                .filter_map(Visible::print)
        };
        if r.tagged_with(base.left)
            && held().any(|id| {
                play(id)
                    && !boost(id)
                    && definition(id).is_some_and(|d| self.tag_attack(id, d, base.left) > 0)
            })
            || self.loses_window(bank, after)
        {
            return false;
        }
        if held().any(|id| boost(id) && (!play(id) || grows(id))) {
            return true;
        }
        if boosted.clicks == base.clicks && boosted.left == 0 {
            return false;
        }
        let pool = self.remaining_corp_deck().unwrap_or_default();
        if r.tagged_with(base.left) {
            return pool.iter().any(|(&id, &n)| {
                n > 0 && grows(id) && i64::from(id.card().cost.unwrap_or_default()) <= after
            });
        }
        let threat = held()
            .chain(
                self.view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter_map(Visible::print),
            )
            .chain(pool.iter().filter_map(|(&id, &n)| (n > 0).then_some(id)))
            .any(|id| self.tag_payoff(id, current + tags, after));
        if !threat
            && (self.welcomes_tags()
                || !self
                    .rig()
                    .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Resource)))
        {
            return false;
        }
        (threat && boosted.left > 0)
            || (base.clicks - boosted.clicks >= 2 && (after >= 2 || threat))
    }

    fn share_income(&self, amount: i64) -> bool {
        if self.opponent.is_none() {
            return true;
        }
        let r = &self.view.runner;
        if r.tags > 0
            && self.clear_window(r.tags, true, r.credits).left > 0
            && self.clear_window(r.tags, true, r.credits + amount).left == 0
        {
            return false;
        }
        for site in &self.view.servers {
            if let Some(p) = site.root.iter().find(|p| agenda(*p))
                && self.view.active.is_corp()
                && self.view.run.is_none()
                && self.funded_reveal_risk(
                    site,
                    Layer::Current,
                    self.credits + amount,
                    0,
                    p,
                    amount,
                ) > self.reveal_risk(site, Layer::Current, self.credits, 0, p)
            {
                return false;
            }
        }
        true
    }

    pub(super) fn paid_pressure(&self) -> Option<usize> {
        if !self.view.active.is_corp() && self.view.run.is_none() {
            return None;
        }
        if let Some((price, tags)) = self.view.offers.iter().find_map(|a| match a.interaction {
            Some(Interaction::ThreatPurchase(ThreatOffer {
                reward: Bonus::GiveTags(tags),
                ..
            })) if a.answer == Some(true) => Some((a.credit_cost, tags)),
            _ => None,
        }) {
            let yes = self.buys_pressure(price, tags.into(), true);
            return self.view.offers.iter().position(|a| a.answer == Some(yes));
        }
        let source = self.view.focus.as_ref()?;
        let d = rules(source)?;
        if !self
            .view
            .offers
            .iter()
            .any(|a| a.answer == Some(true) && a.pick_purpose == Some(PickPurpose::Optional))
        {
            return None;
        }
        // The same fee can buy both effects. A redundant tag must
        // not obscure a lethal hit, and a shield need not cancel a tag.
        let tags = d
            .access_tags()
            .map(|t| self.buys_pressure(t.credits.into(), t.tags.into(), false));
        let yes = d
            .ambush(AccessSite::Installed)
            .filter(|hit| hit.cost > 0)
            .map(|hit| {
                tags == Some(true)
                    || self
                        .severe_ambush(hit, self.credits, source.counters.advancement)
                        .is_some_and(|severe| {
                            severe
                                || self.opponent.is_none()
                                || !self
                                    .loses_window(self.credits, self.credits - i64::from(hit.cost))
                        })
            })
            .or(tags)
            .or_else(|| {
                d.shared_income()
                    .map(|amount| self.share_income(amount.into()))
            })?;
        self.view.offers.iter().position(|a| a.answer == Some(yes))
    }
}

/// A terminal action consumes every remaining click. Include its extra
/// payment only when both the action and the payment condition are live.
struct Terminal {
    cost: i64,
    count: i64,
    extra: i64,
    price: i64,
    offer: ThreatOffer,
    clicks: i64,
}

fn terminal(a: &Offer) -> Option<Terminal> {
    if a.kind != OfferKind::Play || !legal(a) || !printed(a)?.has_subtype("terminal") {
        return None;
    }
    let play = rules(a)?.tag_play()?;
    Some(Terminal {
        count: play.initial.into(),
        cost: cost(a),
        clicks: a.click_cost.max(1),
        extra: play.additional.into(),
        price: play.purchase.credits.into(),
        offer: play.purchase,
    })
}
/// Unlike a purchased tag bonus, a trace gives no tags at all
/// unless the Corp wins. Its bid comes after the play cost.
pub(super) fn terminal_tag_trace(id: PrintId) -> Option<(i64, i64)> {
    if id.card().kind != Kind::Operation || !id.card().has_subtype("terminal") {
        return None;
    }
    let trace = definition(id)?.trace?;
    let [Effect::Tag(tags @ 1..)] = trace.success else {
        return None;
    };
    trace
        .only_stake(Effect::Tag(*tags))
        .then_some((i64::from(trace.base), i64::from(*tags)))
}

impl Seat<'_> {
    fn trace_play_price(&self, a: &Offer, base: i64) -> Option<i64> {
        let bid = self.trace_boost_needed(base);
        (bid <= self.trace_limit()).then_some(cost(a) + bid)
    }

    pub(super) fn terminal_trace_priority(&self, a: &Offer) -> Option<i64> {
        let (base, count) = terminal_tag_trace(a.id?)?;
        if self.clicks != a.click_cost.max(1)
            || self
                .trace_play_price(a, base)
                .is_none_or(|price| price > self.credits)
        {
            return Some(0);
        }
        let tags = self.view.runner.tags;
        Some(if tags == 0 || self.available_tag_hit(tags + count, None) {
            130
        } else {
            40
        })
    }

    /// Threatening start-of-turn assets are worth deploying on a spare
    /// click when the final click is already reserved for a tag play.
    pub(super) fn stage_start_threat(&self) -> Option<usize> {
        if self.level != ARCHITECT
            || self.clicks < 2
            || !self.view.offers.iter().any(|a| terminal(a).is_some())
        {
            return None;
        }
        self.view.offers.iter().position(|a| {
            a.kind == OfferKind::Play
                && legal(a)
                && a.server.as_deref() == Some("new")
                && printed(a).is_some_and(|p| p.kind == Kind::Asset)
                && rules(a).is_some_and(|d| d.timing.threatens_start.is_some())
        })
    }

    pub(super) fn fund_terminal_tags(&self) -> Option<(usize, f64)> {
        if self.level != ARCHITECT || self.opponent.is_none() || self.clicks < 2 {
            return None;
        }
        let v = self.view;
        let mut best = None;
        let r = &v.runner;
        for a in v
            .offers
            .iter()
            .filter(|a| legal(a) && a.kind == OfferKind::Play)
        {
            let (before, extra) = if let Some(play) = terminal(a) {
                let gap = play.price + play.cost - self.credits;
                let before = r.tags + play.count;
                if gap <= 0
                    || gap > self.clicks - play.clicks
                    || !play
                        .offer
                        .unlocked(r.points.max(v.corp.points), r.hand_size)
                    || !self
                        .additional_pressure(before, play.extra, play.price, play.price, true, None)
                {
                    continue;
                }
                (before, play.extra)
            } else if let Some((base, count)) = a.id.and_then(terminal_tag_trace) {
                if !self.trace_play_price(a, base).is_some_and(|price| {
                    price > self.credits
                        && price <= self.credits + self.clicks - a.click_cost.max(1)
                }) || !self.available_tag_hit(r.tags + count, None)
                {
                    continue;
                }
                (r.tags, count)
            } else {
                continue;
            };
            let base = self.clear_window(before, true, r.credits);
            let added = self.clear_window(before + extra, true, r.credits);
            // Count only the extra cleanup enabled by this credit.
            // Unremoved tags threaten the next action window as well.
            let burden = base.clicks - added.clicks + base.bank - added.bank
                + (added.left - base.left) * (1 + r.basic_remove_tag_cost());
            best = Some(best.map_or(burden, |old: i64| old.max(burden)));
        }
        let burden = best?;
        let i = v
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Credit && legal(a))?;
        Some((i, (burden as f64 / 4.).clamp(0., 1.)))
    }

    pub(super) fn forced_rebuild(&self, played: &Offer, hit: i64) -> bool {
        let Some(list) = self.opponent else {
            return false;
        };
        let r = &self.view.runner;
        let grip = r.hand_size as i64 - hit;
        let funds = self.credits - cost(played);
        if grip > 1 || funds < 0 {
            return false;
        }
        let mut forced = 0;
        let mut reserve = funds;
        for play in self.view.offers.iter().filter_map(terminal) {
            let left = funds - play.cost;
            if self.clicks < played.click_cost.max(1) + play.clicks || left < 0 {
                continue;
            }
            let boost =
                play.offer
                    .available(r.points.max(self.view.corp.points), left, r.hand_size)
                    && self.additional_pressure(
                        play.count,
                        play.extra,
                        left,
                        play.price,
                        true,
                        played.card.as_deref(),
                    );
            let n = play.count + if boost { play.extra } else { 0 };
            if n > forced {
                forced = n;
                reserve = left - if boost { play.price } else { 0 };
            }
        }
        if forced < 2 {
            return false;
        }
        let mut refill = 0.;
        for m in self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
        {
            if let Modifier::FirstDraw(n) = m {
                refill += f64::from(*n);
            }
        }
        // Estimate the refill from the public pool, never individual
        // hidden grip cards. Known copies in the heap have already left.
        for id in list.keys() {
            let Some(d) = definition(*id) else { continue };
            if let Some(TrashReward::Draw(draw)) = d.trash_reward() {
                let copies = self.memory.knowledge.possible(self.opponent, id.name());
                refill += f64::from(draw) * hit as f64 * copies as f64
                    / (r.deck + r.hand_size as i64).max(1) as f64;
            }
        }
        let follow = self
            .hand
            .iter()
            .filter(|p| Some(&p.uid) != played.card.as_ref())
            .filter_map(|p| {
                if i64::from(printed(p)?.cost?) > reserve + 2 {
                    return None;
                }
                let d = rules(p)?;
                Some(self.tag_attack(p.id?, d, 1))
            })
            .max()
            .unwrap_or(0);
        let spare = self.clear_window(forced, true, 2 * forced).clicks;
        (follow - grip - spare) as f64 > refill.min(r.deck as f64)
    }
}
