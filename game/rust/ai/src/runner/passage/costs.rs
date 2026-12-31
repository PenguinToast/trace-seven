use super::*;

impl<'a> Route<'a> {
    fn consume_viruses(&mut self, mut spend: i64, weaken_only: bool) {
        if spend == 0 {
            return;
        }
        for account in &mut self.tools {
            if self.disappeared.contains(&account.face.uid.as_str())
                || (weaken_only && !rules(account.face).is_some_and(allocation::weakener))
            {
                continue;
            }
            let take = account.virus.min(spend);
            account.virus -= take;
            spend -= take;
            if spend == 0 {
                return;
            }
        }
    }

    /// The shared inner forecast uses the observed rig. Keep the route
    /// ledger authoritative once a tool has changed, or a later run
    /// could reuse a spent counter or an encounter-limited breaker.
    fn partial_layer(&mut self, ice: &Seen, full: LayerCost) -> bool {
        let actor = self.actor;
        if full.total() <= 0
            || actor.level != ARCHITECT
            || !self.first_leg
            || self.via.is_some()
            || actor
                .view
                .run
                .as_ref()
                .is_some_and(|r| r.no_access || r.no_steal || r.no_spend || r.temporary)
            || !self.disappeared.is_empty()
            || !self.exposed.is_empty()
            || !self.moved.is_empty()
            || self.tools.iter().any(|t| {
                t.power != t.face.counters.power
                    || t.virus != t.face.counters.virus
                    || rules(t.face).is_some_and(|d| d.breaker_target.is_some())
            })
            || actor.breaks_needed(ice) != ice.subs.len()
            || actor.native_break(ice, ice.subs.len()).is_some()
            || tolls::passing(self.site) > 0
            || tolls::layer_damage(ice) > 0
            || encounters::encounter_hit(ice) > 0
            || actor
                .encounter_funds(ice, &self.site.id, Some(full.total()))
                .entry
                > 0
        {
            return false;
        }
        // Entry is already paid. The inner quote only checks feasibility.
        // Debit this ice alone, leaving the next step its own balances.
        let wallet = BreakWallet {
            cash: self.left.cash,
            temporary: self.left.temporary,
            held: self.carry.breaker_bank.clone(),
            increases: self.increases.clone(),
            grip: self.left.hand,
            clicks: self.left.clicks,
        };
        let Some(answer) = actor.subset_layer(self.site, ice, wallet, full) else {
            return false;
        };
        // Future runs do not yet project tags into their ice and costs.
        if answer.tags > 0 {
            return false;
        }
        self.left.cash = answer.left.cash;
        self.left.temporary = answer.left.temporary;
        self.carry.breaker_bank = answer.left.held;
        self.increases = answer.left.increases;
        self.left.hand = answer.left.grip;
        true
    }

    /// Keep finite charges in the route ledger. Engine terms are shared
    /// with isolated breaker quotes and the current layer's target test.
    pub(super) fn break_layer(&mut self, ice: &Seen) -> bool {
        let rows = if self.transient {
            self.actor.breaks_needed(ice)
        } else {
            ice.subs.len()
        };
        if rows == 0 {
            return true;
        }
        let strength = self.actor.ice_strength_for(ice, !self.transient);
        let shared = self
            .tools
            .iter()
            .filter(|a| !self.disappeared.contains(&a.face.uid.as_str()))
            .map(|a| a.virus)
            .sum::<i64>();
        let weak = self
            .tools
            .iter()
            .filter(|t| {
                !self.disappeared.contains(&t.face.uid.as_str())
                    && rules(t.face).is_some_and(allocation::weakener)
            })
            .map(|t| t.virus)
            .sum::<i64>();
        let weak = if ice.can_lower_in_encounter() {
            weak
        } else {
            0
        };
        let mut best = None;
        for (i, tool) in self.tools.iter().enumerate() {
            if self.disappeared.contains(&tool.face.uid.as_str())
                || self.transient && self.actor.break_locked(&tool.face.uid)
            {
                continue;
            }
            let prior = EarlierBreaks {
                increase: self.increases.on(tool.face),
                run_event: self.via.is_some_and(|id| id.card().is_run_event()),
                installation_host: None,
                used_elsewhere: tool.prior.is_some_and(|prior| prior != self.ahead),
                new_run: !self.transient,
                successful: self.carry.successes().next().is_some(),
            };
            if let Some(price) = allocation::shared_price(
                tool.face,
                ice,
                self.actor.breaker_strength_for(tool.face, ice, prior),
                strength,
                rows,
            )
            .filter(|p| p.virus <= shared)
            {
                let bill = LayerCost::ability(ice, tool.face, price);
                self.increases.buy(self.actor, bill, self.transient);
                self.consume_viruses(price.virus, false);
                self.unbroken = false;
                return true;
            }
            // A fixed-strength breaker may need a counter-funded reduction.
            // An account spent here cannot fund the next ice or a second run.
            let ending = retention::Ending::of(tool.face);
            for used in 0..=weak.min(strength.max(0)) {
                let Some(price) = self.actor.break_cost_with_grip(
                    tool.face,
                    ice,
                    strength - used,
                    rows,
                    prior,
                    self.left.hand,
                ) else {
                    continue;
                };
                let price = ending.settle(price, tool.power, tool.virus);
                let bill = LayerCost::ability(ice, tool.face, price);
                let due = bill.estimate(
                    self.left.cash,
                    self.left.temporary,
                    &self.carry.breaker_bank,
                );
                if price.subtype && tool.changed
                    || price.power > tool.power
                    || price.virus > tool.virus
                    || price.grip > self.left.hand
                    || !bill.eligible(&self.carry.breaker_bank)
                    || due.pool > self.left.cash
                {
                    continue;
                }
                let key = (
                    due.pool + due.temporary + price.grip,
                    price.retire,
                    used,
                    price.credits,
                );
                if best.as_ref().is_none_or(|(old, _, _, _)| key < *old) {
                    best = Some((key, i, price, bill));
                }
            }
        }
        let returns = self.actor.exposed_hq_returns(
            self.site,
            ice,
            best.as_ref().map(|(_, _, _, price)| *price),
            || BreakWallet {
                cash: self.left.cash,
                temporary: self.left.temporary,
                held: self.carry.breaker_bank.clone(),
                increases: self.increases.clone(),
                grip: self.left.hand,
                clicks: self.left.clicks,
            },
        );
        if returns > 0 {
            self.hq_unknown = true;
            self.hq_returns += returns;
            if !ice.subs.iter().any(|r| r.granted && r.unresolved()) {
                return true;
            }
        }
        if let Some(fee) = crate::tolls::row_tolls(&ice.subs)
            && best.as_ref().is_none_or(|(_, _, price, cost)| {
                let bill = cost.estimate(
                    self.left.cash,
                    self.left.temporary,
                    &self.carry.breaker_bank,
                );
                fee < bill.pool + bill.temporary
                    || fee == bill.pool + bill.temporary && price.grip > 0
                    || price.grip > 0
                        && self.actor.toll_saves_grip(
                            self.site,
                            ice,
                            BreakWallet {
                                cash: self.left.cash,
                                temporary: self.left.temporary,
                                held: self.carry.breaker_bank.clone(),
                                increases: self.increases.clone(),
                                grip: self.left.hand,
                                clicks: self.left.clicks,
                            },
                            *cost,
                            price.grip,
                            fee,
                        )
            })
            && self.pay(fee)
        {
            return true;
        }
        if let Some(((_, _, used, _), i, price, bill)) = best {
            self.unbroken = false;
            if price.power + price.virus + price.grip + used == 0
                && !price.retire
                && !price.subtype
                && self.partial_layer(ice, bill)
            {
                return true;
            }
            self.consume_viruses(used, true);
            if !self.pay_layer(bill) {
                return false;
            }
            self.increases.buy(self.actor, bill, self.transient);
            self.left.hand -= price.grip;
            let mut_tool = &mut self.tools[i];
            mut_tool.prior = Some(self.ahead);
            mut_tool.changed |= price.subtype;
            mut_tool.power -= price.power;
            mut_tool.virus -= price.virus;
            if price.retire {
                self.disappeared.push(&mut_tool.face.uid);
            }
            return true;
        }
        if !self.lock.is_some_and(|t| ice.ice_has_type(t))
            && let Some((clicks, cash)) = printed_break(ice, &self.actor.view.runner)
            && clicks <= self.left.clicks
            && self.pay(cash)
        {
            self.left.clicks -= clicks;
            self.unbroken = false;
            return true;
        }
        for i in 0..self.tools.len() {
            let tool = &self.tools[i];
            if tool.changed
                || self.disappeared.contains(&tool.face.uid.as_str())
                || self.transient && self.actor.break_locked(&tool.face.uid)
            {
                continue;
            }
            if let Some((width, clicks)) = ready_click_break(tool.face, false)
                && clicks <= self.left.clicks
                && self.actor.permits_break_source(ice, Some(tool.face))
                && let Some(extra) = self.actor.extend_break_for(rows, width, self.transient)
                && self.pay(extra)
            {
                // Like an already purchased subtype change, the copy
                // remains spent on subsequent visits this turn.
                self.tools[i].changed = true;
                self.left.clicks -= clicks;
                return true;
            }
        }
        false
    }
}
