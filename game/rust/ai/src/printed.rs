//! Price public alternatives using the terms attached to a choice or printed
//! assignment. A hypothetical run and its eventual prompt share one budget.
use super::*;
use trace7_rules::{
    cards::{CorpEffect, behavior::Damage},
    observation::Interaction,
};

#[derive(Default, Debug, PartialEq)]
pub(crate) struct Loss {
    pub clicks: i64,
    pub credits: i64,
}

fn tax(d: &Definition) -> Option<i64> {
    d.modifiers.iter().find_map(|m| match m {
        Modifier::MarkedServerToll(n) => Some((*n).into()),
        _ => None,
    })
}

impl Seat<'_> {
    fn click_or_credits(&self, rate: i64, credits: i64, clicks: i64) -> Loss {
        let loss = rate.min(credits.max(0));
        let clear = self.view.runner.tags >= clicks && credits - loss >= 2;
        if clicks > 0 && loss > 1 && !clear {
            Loss {
                clicks: 1,
                credits: 0,
            }
        } else {
            Loss {
                clicks: 0,
                credits: loss,
            }
        }
    }

    pub(crate) fn server_tolls(&self, server: &str, credits: i64, clicks: i64) -> Loss {
        let mut paid = Loss::default();
        for rate in self
            .view
            .corp
            .scored
            .iter()
            .filter(|c| !c.suppressed && c.marked_server.as_deref() == Some(server))
            .filter_map(|p| rules(p).and_then(tax))
        {
            let owed = self.click_or_credits(rate, credits - paid.credits, clicks - paid.clicks);
            paid.credits += owed.credits;
            paid.clicks += owed.clicks;
        }
        paid
    }

    pub(super) fn partition_value(&self, mask: u8) -> Option<i64> {
        let p = rules(self.view.focus.as_ref()?)?.partition?;
        let loss = |group| {
            let mut damage = 0;
            let mut cost = 0;
            for clause in p.group(group) {
                match clause.effect {
                    Effect::Damage(kind, n) => {
                        damage += i64::from(n);
                        if kind == Damage::Core {
                            cost += 16 * i64::from(n);
                        }
                    }
                    Effect::Corp(CorpEffect::NextActions(n)) => cost += 10 * i64::from((-n).max(0)),
                    Effect::Corp(CorpEffect::RunnerTrash(kind)) => {
                        cost += self
                            .rig()
                            .filter_map(printed)
                            .filter(|c| c.kind == kind)
                            .map(|c| 6 * (1 + i64::from(c.cost.unwrap_or(0))))
                            .min()
                            .unwrap_or(0)
                    }
                    _ => (),
                }
            }
            if damage > self.view.runner.hand_size as i64 {
                500
            } else {
                cost + 10 * damage
            }
        };
        let own = loss(mask);
        Some(if self.corp() {
            own.min(loss(p.complement(mask)))
        } else {
            -own
        })
    }

    fn extra_access_trade(&self, a: &Offer) -> i64 {
        let ample = match self.view.run.as_ref().map(|r| r.server.as_str()) {
            Some("hq") => self.view.corp.hand_size > 1,
            Some("rd") => self.view.corp.deck > 1,
            _ => false,
        };
        let spare = self.rig().filter(|p| p.id == a.id).nth(1).is_some();
        let cheap = a.id.is_none_or(|id| {
            id.card().cost.unwrap_or(0) <= 1
                && definition(id).is_none_or(|d| d.breaker.is_none() && !income(d))
        });
        if ample && (spare || cheap) { 120 } else { 0 }
    }

    fn virus_target(&self, a: &Offer) -> Option<i64> {
        let ice = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .find(|p| a.card.as_ref() == Some(&p.uid))?;
        if !ice.rezzed || ice.counters.virus > 0 {
            return Some(0);
        }
        let saved = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.abilities)
            .filter_map(|ability| {
                use trace7_rules::cards::{Cost, ability::Encounter};
                match (ability.cost, ability.encounter()?) {
                    (Cost::Pay(n), Encounter::Infect(class))
                        if runner::matches_class(ice, class) =>
                    {
                        Some(n)
                    }
                    _ => None,
                }
            })
            .max()
            .unwrap_or(0);
        Some(50 + i64::from(saved))
    }

    pub(super) fn hosted_event_value(&self, id: PrintId) -> i64 {
        let gain = definition(id).map_or(0, |d| d.play_economy().credits);
        if gain > 0 {
            100 + gain
        } else {
            (if id.card().has_subtype("run") { 50 } else { 10 })
                - 2 * i64::from(id.card().cost.unwrap_or(0))
        }
    }

    /// The first selection remains outside HQ until the whole group resolves.
    /// Its observed print affects the next purchase but never escapes the prompt.
    fn search_pick(&self, id: PrintId, first: Option<PrintId>) -> i64 {
        let p = id.card();
        let held = || {
            self.hand
                .iter()
                .chain(self.view.servers.iter().flat_map(|s| &s.root))
                .filter_map(|c| c.id)
                .chain(first)
        };
        let agenda = held().any(|id| id.card().kind == Kind::Agenda);
        let score = if p.kind == Kind::Agenda {
            if agenda {
                1
            } else {
                10 + p.points.unwrap_or(0) - (p.advancement.unwrap_or(0) - 3).max(0)
            }
        } else if held().any(|other| other == id) {
            1
        } else if definition(id)
            .and_then(|d| self.operation_clicks(d))
            .is_some_and(|n| n > 1)
        {
            if agenda && self.credits >= i64::from(p.cost.unwrap_or(0)) + 3 {
                16
            } else {
                8
            }
        } else if p.has_subtype("transaction") && self.credits >= i64::from(p.cost.unwrap_or(0)) {
            if self.credits < 6 { 13 } else { 6 }
        } else if p.kind == Kind::Ice {
            if held().any(|id| id.card().kind == Kind::Ice) {
                4
            } else {
                7
            }
        } else {
            3
        };
        100 + i64::from(score)
    }

    pub(super) fn printed_choice(&self, a: &Offer) -> Option<i64> {
        if let Some(rank) = self.free_ice_counter(a) {
            return Some(rank);
        }
        if self.corp()
            && a.kind == OfferKind::Select
            && let Some(copy) = a.card.as_deref()
            && let Some(d) = self.view.focus.as_ref().and_then(rules)
            && let Some(amount) = self
                .ice_dividend(d, Some(copy))
                .or_else(|| self.ice_grant(d, Some(copy), 0))
        {
            return Some(120 + amount);
        }
        if self.corp()
            && let Some(Interaction::AddCounters(n)) = a.interaction
        {
            return Some(110 + i64::from(n));
        }
        if self.corp()
            && let Some(Interaction::Search { first }) = a.interaction
        {
            // The optional search comes before any card is chosen. Accepting
            // it still permits the Corp to leave every candidate in R&D.
            if let Some(yes) = a.answer {
                return Some(if yes { 50 } else { -5 });
            }
            return Some(self.search_pick(a.id?, first));
        }
        if self.corp()
            && a.kind == OfferKind::Select
            && self
                .view
                .focus
                .as_ref()
                .and_then(rules)
                .and_then(|d| d.target())
                .is_some_and(|p| {
                    matches!(
                        p.destination,
                        trace7_rules::cards::selection::Destination::OfferCounters(..)
                    )
                })
        {
            return Some(if a.id?.card().side.is_corp() {
                if agenda(a) { 130 } else { 110 }
            } else {
                0
            });
        }
        match a.pick_purpose {
            Some(PickPurpose::PriceSearch) => {
                let bank = self.view.corp.credits;
                let target = if self.credits <= 2 {
                    (bank + 1).max(self.credits)
                } else if bank <= 1 {
                    bank + 1
                } else {
                    2
                };
                return Some(100 - (target - a.amount?).abs());
            }
            Some(PickPurpose::PayToSearch) if a.answer == Some(true) => {
                let worth_it = self.view.corp.deck > 1
                    && (a.credit_cost == 0
                        || a.credit_cost < 3 && self.credits - a.credit_cost >= 2);
                return Some(if worth_it { 120 } else { 0 });
            }
            Some(PickPurpose::Reverse) if self.corp() => {
                let damage = trace7_rules::cards::effects(a.id?, trace7_rules::Event::RunStarted)
                    .any(|e| matches!(e, Effect::Damage(..)));
                return Some(if damage {
                    90
                } else if rules(a).is_some_and(income) {
                    50
                } else {
                    30
                });
            }
            Some(PickPurpose::NameDiscard) if !self.corp() => {
                let id = a.id?;
                if !id.card().side.is_corp()
                    || matches!(id.card().kind, Kind::Identity | Kind::Agenda)
                {
                    return Some(0);
                }
                let copies = self.memory.knowledge.possible(self.opponent, id.name());
                let roots = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter(|p| p.id.or(p.seen_id) == Some(id))
                    .count();
                return Some(
                    10 * i64::from(copies)
                        + 15 * (roots as i64)
                        + 2 * i64::from(
                            id.card().has_subtype("transaction") && rules(a).is_some_and(income),
                        ),
                );
            }
            Some(PickPurpose::HostEvent) => return Some(self.hosted_event_value(a.id?)),
            Some(PickPurpose::GrantCounters | PickPurpose::RemoveBadPublicity) => {
                return Some(110 + a.amount?);
            }
            Some(PickPurpose::Virus) => return self.virus_target(a),
            Some(PickPurpose::TradeForAccess) => return Some(self.extra_access_trade(a)),
            _ => (),
        }
        if let Some(Interaction::EffectsGroup(mask)) = a.interaction {
            return self.partition_value(mask);
        }
        if !self.corp()
            && let Some(rate) = self.view.focus.as_ref().and_then(rules).and_then(tax)
            && let Some(mode @ ("click" | "lose")) = a.mode.as_deref()
        {
            let lose = self.click_or_credits(rate, self.credits, self.clicks);
            return Some(if (mode == "click") == (lose.clicks > 0) {
                120
            } else {
                0
            });
        }
        None
    }
}
