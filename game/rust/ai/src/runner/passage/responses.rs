use super::super::trace_passage::TraceBudget;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Reply {
    /// Additional choices materially change the board. Never certify a
    /// future run sequence behind this branch.
    Uncertain,
    Pay(Rez),
    Decline,
}
impl Reply {
    pub(super) fn payment(self) -> Option<Rez> {
        if let Self::Pay(rez) = self {
            Some(rez)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rez {
    pub id: PrintId,
    pub fee: i64,
    pub keep: bool,
}

pub(super) fn rez_damage(rez: Rez, hq: usize) -> i64 {
    if rez.keep || hq == 0 {
        return 0;
    }
    hq_rez(rez.id)
        .unwrap_or_default()
        .iter()
        .filter_map(|e| match *e {
            Effect::Damage(_, n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

impl Seat<'_> {
    /// Price the outer payment before a breaker, bypass or jack-out
    /// could help. Count a hidden print only once across its payment
    /// options, weighting by the remaining physical copies.
    pub(in crate::runner) fn lethal_rez_copies(
        &self,
        site: &Server,
        via: Option<PrintId>,
        grip: i64,
        pool: &List,
    ) -> usize {
        let hq = self.view.corp.hand_size;
        if hq == 0
            || !pool
                .keys()
                .any(|&id| crate::encounter::hq_rez_hit(id).is_some())
        {
            return 0;
        }
        let via = via.filter(|id| id.card().kind == Kind::Event || self.alternate(*id).is_some());
        let Some(route) = Route::launch(self, site, via) else {
            return 0;
        };
        route
            .replies(pool)
            .filter_map(Reply::payment)
            .filter(|&r| self.lethal_pass_at(rez_damage(r, hq), grip))
            .map(|r| r.id)
            .collect::<std::collections::BTreeSet<_>>()
            .iter()
            .filter_map(|id| pool.get(id))
            .map(|&n| usize::from(n))
            .sum()
    }

    /// Delay a speculative attack only while there is time to recover.
    /// Keep visible wins, contested scores and a race against a Corp
    /// that can already score out on the board.
    pub(super) fn urgent_rez_race(&self, site: &Server) -> bool {
        self.visible_win(site)
            || self.remote_forecast(site).is_some_and(|f| f.urgent)
            || near_win(&self.view.corp, 3)
                && self
                    .view
                    .servers
                    .iter()
                    .any(|s| self.remote_forecast(s).is_some_and(|f| f.window.wins > 0.))
    }

    /// A bypass cannot undo a payment made at rez. Recheck the next
    /// layer after losing grip. For an unidentified guard, require an
    /// observed copy on this approach and a possible unlocated copy.
    pub(crate) fn withdraw_before_rez(&self, site: &Server, ahead: usize) -> bool {
        let Some(next) = ahead.checked_sub(1).and_then(|i| site.ice.get(i)) else {
            return false;
        };
        if next.rezzed || next.suppressed || self.view.corp.hand_size == 0 {
            return false;
        }
        let known = next.print().is_some();
        if !known
            && (self.opponent.is_none()
                || self.available_draws(self.clicks) <= 0
                || !site.ice[ahead..]
                    .iter()
                    .any(|p| p.print().and_then(hq_rez).is_some()))
        {
            return false;
        }
        let Some(route) = Route::launch(self, site, None) else {
            return false;
        };
        let pool = self.available_guards();
        let danger = route.replies(&pool).filter_map(Reply::payment).any(|r| {
            (known || site.ice[ahead..].iter().any(|p| p.print() == Some(r.id)))
                && self.lethal_pass(rez_damage(r, self.view.corp.hand_size))
        });
        danger && (known || !self.urgent_rez_race(site))
    }
}

impl<'a> Route<'a> {
    pub(super) fn replies<'b>(&'b self, pool: &'b List) -> impl Iterator<Item = Reply> + 'b {
        let layer = self
            .ahead
            .checked_sub(1)
            .and_then(|i| self.site.ice.get(i))
            .filter(|layer| {
                !layer.rezzed && !self.exposed.iter().any(|(i, _)| *i + 1 == self.ahead)
            })
            .filter(|_| {
                self.instruction()
                    .and_then(|r| r.ice_rez_limit)
                    .is_none_or(|n| self.exposed.len() < usize::from(n))
            });
        let known = layer.and_then(|f| f.id.or(f.seen_id));
        let possible = pool.iter().filter_map(move |(&id, &copies)| {
            (known.is_none() && copies > 0 && id.card().kind == Kind::Ice).then_some(id)
        });
        let uncertain = layer.is_some() && known.is_none() && possible.clone().next().is_none();
        uncertain
            .then_some(Reply::Uncertain)
            .into_iter()
            .chain(known.into_iter().chain(possible).flat_map(move |id| {
                layer
                    .into_iter()
                    .flat_map(move |layer| self.guard_replies(layer, id))
            }))
            .chain([Reply::Decline])
    }

    /// Among unlocated guards, count each print once even when the
    /// Corp has several ways to rez it. Use the paid first encounter
    /// so an unaffordable rez, a bypass or another breaker can save
    /// the tool. Other hidden layers remain unassigned.
    pub(in crate::runner) fn retirement_risk(&self, tool: &Seen, pool: &List) -> f64 {
        if self.actor.view.runner.passage.outer_ice_block {
            return 0.;
        }
        let total: u32 = pool.values().copied().map(u32::from).sum();
        let mut risk = std::collections::BTreeSet::new();
        for rez in self.replies(pool).filter_map(Reply::payment) {
            if self
                .step(Some(rez))
                .iter()
                .any(|next| !next.stopped && next.disappeared.contains(&tool.uid.as_str()))
            {
                risk.insert(rez.id);
            }
        }
        let exposed: u32 = risk
            .iter()
            .filter_map(|id| pool.get(id))
            .copied()
            .map(u32::from)
            .sum();
        f64::from(exposed) / f64::from(total.max(1))
    }

    /// An uncertain additional payment still counts as a possible defense.
    pub(in crate::runner) fn might_rez(&self, layer: &'a Seen) -> bool {
        layer
            .print()
            .is_none_or(|id| self.guard_replies(layer, id).next().is_some())
    }

    fn guard_replies(&self, layer: &'a Seen, id: PrintId) -> impl Iterator<Item = Reply> {
        use trace7_rules::cards::rez;
        let price = self.estimate(layer, id);
        let cost = definition(id).and_then(|d| d.rez_cost);
        let paid = price.filter(|fee| *fee <= self.left.corp);
        let corp = &self.actor.view.corp;
        let uncertain = match cost {
            Some(rez::Cost::Forfeit {
                discount: Some(d), ..
            }) => {
                price.is_some_and(|fee| i64::from(d.price(fee as i16)) <= self.left.corp)
                    && corp.forfeitable_agendas().next().is_some()
            }
            Some(cost) if cost.requires_forfeit() => {
                paid.is_some() && corp.forfeit_cost_capacity() > 0
            }
            Some(rez::Cost::DerezIce { subtype, .. }) => {
                paid.is_some()
                    && (self
                        .actor
                        .layers()
                        .any(|p| p.rezzed && p.ice_has_type(subtype))
                        || self
                            .exposed
                            .iter()
                            .any(|(_, id)| id.card().has_subtype(subtype)))
            }
            Some(_) => paid.is_some(),
            None => false,
        };
        let ordinary = paid.filter(|_| !cost.is_some_and(|c| c.additional()));
        let payment = |fee| {
            Reply::Pay(Rez {
                id,
                fee,
                keep: false,
            })
        };
        [
            uncertain.then_some(Reply::Uncertain),
            ordinary.map(payment),
            ordinary
                .filter(|_| self.left.hq > 0 && hq_rez(id).is_some())
                .map(|fee| {
                    Reply::Pay(Rez {
                        id,
                        fee,
                        keep: true,
                    })
                }),
        ]
        .into_iter()
        .flatten()
    }

    fn resolve_rez(&mut self, ice: &'a Seen, rez: Rez) {
        self.left.corp -= rez.fee;
        self.exposed.push((self.ahead - 1, rez.id));
        if !rez.keep && self.left.hq > 0 && hq_rez(rez.id).is_some() {
            self.left.hand -= rez_damage(rez, self.left.hq);
            self.left.hq -= 1;
            self.hq_unknown = true;
        }
        for e in effects(rez.id, Event::RezzedAgainstThisServer) {
            match e {
                Effect::Corp(CorpEffect::OptionalTrashTrojan) => {
                    if let Some(p) = ice
                        .hosted
                        .iter()
                        .find(|p| printed(*p).is_some_and(|f| f.has_subtype("trojan")))
                    {
                        self.disappeared.push(&p.uid);
                    }
                }
                Effect::Corp(CorpEffect::DerezToLockIceAbilities) => {
                    self.lock =
                        definition(rez.id).and_then(|d| d.ice?.paid_lock.map(|l| l.subtype));
                }
                _ => (),
            }
        }
    }

    fn advance(&mut self, ice: &'a Seen) {
        if self.left.cash < 0 || self.left.hand < 0 || self.left.clicks < 0 {
            self.stopped = true;
        }
        if !self.stopped {
            self.pass(ice);
        }
    }

    /// Explore all relevant trace bids, including a Corp that reserves
    /// credits for inner ice. Preserve the caller's unspent balances.
    pub(super) fn step(&self, rez: Option<Rez>) -> Vec<Self> {
        if self.ahead == 0 || self.stopped {
            return vec![];
        }
        let ice = &self.site.ice[self.ahead - 1];
        let mut next = self.clone();
        if let Some(r) = rez {
            next.resolve_rez(ice, r);
        } else if !ice.rezzed && !next.exposed.iter().any(|(i, _)| *i + 1 == self.ahead) {
            next.advance(ice);
            return vec![next];
        }
        next.encounters += 1;
        if !crate::runner::central::bypass_blocked(ice, self.site) && next.bypass() {
            next.advance(ice);
            return vec![next];
        }
        let id = if ice.rezzed {
            ice.print().expect("visible rezzed defender")
        } else {
            next.exposed
                .iter()
                .find(|(i, _)| *i + 1 == self.ahead)
                .unwrap()
                .1
        };
        let defender = self
            .actor
            .defending_layer(ice, id, self.site, next.left.corp);
        let layer = defender.as_ref();
        let entry = next
            .encounter_tags
            .enter(self.actor, &self.site.id, layer, self.via);
        if !entry.is_some_and(|cost| next.pay_layer(cost)) {
            next.stopped = true;
            return vec![next];
        }
        if self.actor.break_would_divert(layer) {
            // Firing keeps the destination and the breaker budget, but
            // the Corp can change both central piles before access.
            next.hq_unknown = true;
            next.hq_returns += 1;
        } else if let Some(mut trace) = TraceBudget::new(self.actor, self.site)
            && trace.pay_with_bid(layer, 0).is_some()
        {
            let mut replies = vec![];
            for bid in 0..=next.left.corp {
                let mut candidate = next.clone();
                let mut trace = TraceBudget::new(self.actor, self.site).unwrap();
                let price = trace.pay_with_bid(layer, bid).unwrap();
                candidate.left.corp -= bid;
                candidate.left.clicks = (candidate.left.clicks - trace.lost_clicks).max(0);
                candidate.stopped = !candidate.pay(price);
                candidate.advance(ice);
                let stop = candidate.stopped;
                replies.push(candidate);
                if stop {
                    break;
                }
            }
            return replies;
        } else if !next.break_layer(layer) {
            if let Some(mut branches) = next.restoration(layer) {
                for path in &mut branches {
                    path.advance(ice);
                }
                return branches;
            }
            next.stopped = true;
        }
        next.advance(ice);
        vec![next]
    }
}
