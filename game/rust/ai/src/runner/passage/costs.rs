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
        let strength = ice.strength.unwrap_or_default()
            - if self.transient {
                0
            } else {
                ice.temporary_strength
            };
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
        let mut best = None;
        for (i, tool) in self.tools.iter().enumerate() {
            if self.disappeared.contains(&tool.face.uid.as_str()) {
                continue;
            }
            if let Some(virus) =
                allocation::shared_price(tool.face, ice, strength, rows).filter(|&n| n <= shared)
            {
                self.consume_viruses(virus, false);
                return true;
            }
            let prior = EarlierBreaks {
                run_event: self.via.is_some_and(|id| {
                    id.card().kind == Kind::Event && id.card().has_subtype("run")
                }),
                installation_host: None,
                used_elsewhere: tool.prior.is_some_and(|prior| prior != self.ahead),
                new_run: !self.transient,
            };
            // A fixed-strength breaker may need a counter-funded reduction.
            // An account spent here cannot fund the next ice or a second run.
            for used in 0..=weak.min(strength.max(0)) {
                let Some(price) =
                    self.actor
                        .break_cost(tool.face, ice, strength - used, rows, prior)
                else {
                    continue;
                };
                if price.power > tool.power
                    || price.virus > tool.virus
                    || price.grip > self.left.hand
                    || price.credits
                        > self.left.cash + self.left.temporary + self.carry.breaker_bank
                {
                    continue;
                }
                if best
                    .as_ref()
                    .is_none_or(|(_, held, loss): &(usize, BreakCost, i64)| {
                        (price.credits + price.grip, used) < (held.credits + held.grip, *loss)
                    })
                {
                    best = Some((i, price, used));
                }
            }
        }
        if let Some((i, price, used)) = best {
            self.consume_viruses(used, true);
            // Run-only credits expire before the restricted breaker bank.
            let held = (price.credits - self.left.temporary).clamp(0, self.carry.breaker_bank);
            if !self.pay(price.credits - held) {
                return false;
            }
            self.carry.breaker_bank -= held;
            self.left.hand -= price.grip;
            let mut_tool = &mut self.tools[i];
            mut_tool.prior = Some(self.ahead);
            mut_tool.power -= price.power;
            mut_tool.virus -= price.virus;
            return true;
        }
        if !self
            .lock
            .is_some_and(|t| printed(ice).is_some_and(|f| f.has_subtype(t)))
            && let Some((clicks, cash)) = printed_break(ice)
            && clicks <= self.left.clicks
            && self.pay(cash)
        {
            self.left.clicks -= clicks;
            return true;
        }
        false
    }
}
