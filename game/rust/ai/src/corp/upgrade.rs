//! Price the upgrade at the last window where its trigger can still apply.
//! A paid toll, a discard gate and a power counter are alternative stops.
use super::*;
use trace7_rules::cards::{Event, ability::Requirement, effects, orders::Rule};

fn power_tax(d: &Definition) -> bool {
    d.modifiers
        .iter()
        .any(|m| matches!(m, Modifier::RunTollPerPower { credits, clicks: 0 } if *credits > 0))
}
fn protected_copies(d: &Definition) -> bool {
    d.abilities
        .iter()
        .any(|a| matches!(a.requirement, Some(Requirement::RevealFromHqDuringRun(_))))
}
fn score_counter(d: &Definition) -> bool {
    d.triggers.iter().any(|t| t.on == Event::FirstAgenda)
        && d.abilities.iter().any(|a| {
            a.effects()
                .contains(&Effect::Corp(trace7_rules::cards::CorpEffect::EndRun))
        })
}
fn value(p: &impl Visible) -> i64 {
    printed(p).and_then(|c| c.points).map_or(0, i64::from)
}
fn ice_tax(p: &Seen) -> Option<i64> {
    effects(p.id?, Event::ApproachServer).find_map(|e| {
        if let Effect::PayPerAdvancedIce(n) = e {
            Some(i64::from(n))
        } else {
            None
        }
    })
}
impl Seat<'_> {
    pub(super) fn theft_risk(&self, s: &Server) -> bool {
        match s.id.as_str() {
            "hq" => self.hand.iter().any(agenda),
            "rd" => self.view.corp.deck > 0,
            "archives" => self.view.corp.discard.iter().any(agenda),
            _ => s.root.iter().any(agenda),
        }
    }
    fn can_use_gate(&self, s: &Server, (fee, needed): (i64, i64), bank: i64) -> bool {
        if bank < fee || self.hand.len() < (needed as usize) {
            return false;
        }
        if self.level != ARCHITECT {
            return true;
        }
        let spare = self.hand.iter().filter(|p| !agenda(*p)).count() as i64;
        let prize = s.root.iter().find(|p| agenda(*p));
        if prize.is_none() && remote(s) {
            return spare >= needed + 2 && bank >= fee + 4;
        }
        let points = prize.map_or(0, value);
        spare >= needed
            || [&self.view.corp, &self.view.runner]
                .into_iter()
                .any(|p| p.points + points >= p.goal)
    }
    fn guaranteed_gate(&self, s: &Server, p: &Seen) -> bool {
        let v = self.view;
        let liquid = v.runner.credits
            + v.run.as_ref().map_or(0, |r| r.credits)
            + self.run_accounts(s, false);
        if let Some((fee, clicks)) = p.id.and_then(crate::tolls::approach_toll) {
            return v.runner.clicks < clicks && liquid < fee;
        }
        if let Some(n) = ice_tax(p) {
            return liquid < n * s.ice.iter().filter(|i| i.counters.advancement > 0).count() as i64;
        }
        defense::stop_price(p).is_some_and(|price| self.can_use_gate(s, price, self.credits))
    }
    fn service_reserve(&self, s: &Server, bank: i64) -> i64 {
        let Some(room) = self.view.servers.iter().find(|s| s.root.iter().any(agenda)) else {
            return bank.min(4);
        };
        if room.id == s.id && 2 * bank.min(4) > self.view.runner.credits + 3 {
            return bank.min(4);
        }
        (bank - self.guard(room, bank).paid).clamp(0, 4)
    }
    fn recall(&self, s: &Server) -> Option<PrintId> {
        let shown = match s.id.as_str() {
            "hq" => self.hand,
            "archives" => self.view.corp.discard.as_slice(),
            _ => s.root.as_slice(),
        };
        self.hand
            .iter()
            .filter(|p| agenda(*p) && shown.iter().any(|q| q.id == p.id))
            .max_by_key(|p| value(*p))?
            .id
    }
    pub(super) fn save_counter(&self) -> Option<usize> {
        self.view
            .offers
            .iter()
            .position(|a| a.kind == "rez" && rules(a).is_some_and(score_counter))
    }
    pub(super) fn upgrade_before(&self, pick: &Offer) -> Option<usize> {
        let v = self.view;
        let server = match pick.kind {
            "play" if printed(pick).is_some_and(|p| p.kind != Kind::Ice) => {
                v.servers.iter().find(|s| {
                    Some(&s.id) == pick.server.as_ref()
                        && !s.root.iter().any(|p| p.installed_this_turn)
                })?
            }
            "rez" if printed(pick).is_some_and(|p| p.kind == Kind::Ice) => {
                self.server(&v.run.as_ref()?.server)
            }
            _ => return None,
        };
        v.offers.iter().position(|a| {
            if a.kind != "rez"
                || !legal(a)
                || !server.root.iter().any(|p| Some(&p.uid) == a.card.as_ref())
            {
                return false;
            }
            let Some(d) = rules(a) else {
                return false;
            };
            if pick.kind == "play" {
                cost(a) < 2
                    && d.triggers
                        .iter()
                        .any(|t| t.on == Event::FirstRootInstallHere)
            } else {
                d.modifiers.iter().any(|m| match *m {
                    Modifier::IceRezDiscountHere(n) => i64::from(n).min(cost(pick)) > cost(a),
                    _ => false,
                })
            }
        })
    }

    pub(super) fn upgrade_window(&self, a: &Offer) -> Option<i64> {
        if !matches!(a.kind, "rez" | "ability") || printed(a)?.kind != Kind::Upgrade {
            return None;
        }
        let v = self.view;
        let (s, f) = v.servers.iter().find_map(|s| {
            s.root
                .iter()
                .find(|p| Some(&p.uid) == a.card.as_ref())
                .map(|p| (s, p))
        })?;
        let d = rules(f)?;
        if purge::purge_upgrade(d) {
            return Some(self.local_purge(s, a.kind == "rez"));
        }
        if let Some(rank) = self.local_defense(a, d, s) {
            return Some(rank);
        }
        let bank = self.credits - cost(a);
        if power_tax(d) {
            return Some(
                if v.active.is_corp()
                    && v.phase == "end-window"
                    && self.theft_risk(s)
                    && self.service_reserve(s, bank) > 0
                {
                    95
                } else {
                    0
                },
            );
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::RezDiscountAfterAgenda(_)))
        {
            return Some(if v.phase == "end-window" && cost(a) == 0 {
                101
            } else {
                0
            });
        }
        if ice_tax(f).is_some()
            && v.active.is_corp()
            && v.window == Some("start-window")
            && !s.ice.is_empty()
        {
            return Some(98);
        }
        let run = v.run.as_ref();
        let local = run.filter(|r| r.server == s.id);
        let approach = run
            .filter(|r| r.phase == "approach-server")
            .map(|r| self.server(&r.server));
        let stopped = |s: &Server| {
            s.root
                .iter()
                .any(|p| p.rezzed && !p.suppressed && self.guaranteed_gate(s, p))
        };
        // An access cap has no effect before the final approach. Keep the
        // funds available for ice while the Runner can still withdraw.
        if d.modifiers.contains(&Modifier::LimitOtherAccess) {
            let useful = local.is_some() && approach.is_some() && !stopped(s);
            return Some(if useful { 120 } else { 0 });
        }
        // A payoff for a steal only needs to be active at the breach.
        // Keep it hidden while the Runner can jack out or a gate can stop entry.
        if d.triggers.iter().any(|t| t.on == Event::RunEndedWithSteal) {
            let useful = local.is_some() && approach.is_some() && self.theft_risk(s) && !stopped(s);
            return Some(if useful { 90 } else { 0 });
        }
        if score_counter(d) {
            return Some(
                if a.kind == "ability"
                    && approach.is_some_and(|s| self.theft_risk(s) && !stopped(s))
                {
                    107
                } else {
                    0
                },
            );
        }
        if protected_copies(d) {
            return Some(
                if approach.is_some_and(|s| !stopped(s) && self.recall(s).is_some()) {
                    119
                } else {
                    0
                },
            );
        }
        if let Some(price) = defense::stop_price(f) {
            return Some(
                if approach.is_some()
                    && local.is_some()
                    && !stopped(s)
                    && self.can_use_gate(s, price, bank)
                {
                    126
                } else {
                    0
                },
            );
        }
        if ice_tax(f).is_some() || f.id.and_then(crate::tolls::approach_toll).is_some() {
            return Some(
                if approach.is_none()
                    || local.is_none()
                    || stopped(s)
                    || (ice_tax(f).is_some() && !s.ice.iter().any(|i| i.counters.advancement > 0))
                {
                    0
                } else if self.guaranteed_gate(s, f) {
                    138
                } else {
                    120
                },
            );
        }
        if matches!(d.order_rule, Some(Rule::ReplaceIce { .. })) {
            return Some(
                if local.is_some_and(|r| r.position > 0)
                    && matches!(v.window, Some("initiation" | "inward"))
                {
                    130
                } else {
                    0
                },
            );
        }
        if d.triggers.iter().any(|t| t.on == Event::EncounteredHere) {
            // Passing a grouped window also passes on paying for this
            // defense at the already-rezzed layer immediately ahead.
            let ice = local.and_then(|r| match v.window {
                Some("approach-ice") => r.ice.as_ref(),
                Some("initiation" | "inward") => s.ice.get(r.position.checked_sub(1)?),
                _ => None,
            });
            let useful = ice.is_some_and(|i| {
                i.rezzed
                    && i.subs.iter().any(|row| row.effect.end == Some("run"))
                    && self.route_price(i).is_some()
            });
            return Some(if useful { 124 } else { 0 });
        }
        if d.triggers.iter().any(|t| t.on == Event::AccessedInstalled)
            && let Some((amount, price)) = d.ai.iter().find_map(|h| {
                if let Hint::RezzedAccessDamage { amount, credits } = *h {
                    Some((amount, credits))
                } else {
                    None
                }
            })
            && price > 0
        {
            return Some(
                if local.is_some() && approach.is_some() && bank >= i64::from(price) && !stopped(s)
                {
                    if usize::from(amount) > v.runner.hand_size {
                        145
                    } else {
                        92
                    }
                } else {
                    0
                },
            );
        }
        None
    }
    pub(super) fn upgrade_answer(&self, a: &Offer) -> Option<i64> {
        let f = self.view.focus.as_ref()?;
        if printed(f)?.kind != Kind::Upgrade {
            return None;
        }
        let d = rules(f)?;
        let room = || {
            self.view
                .servers
                .iter()
                .find(|s| s.root.iter().any(|p| p.uid == f.uid))
        };
        if d.triggers
            .iter()
            .any(|t| t.on == Event::FirstRootInstallHere)
        {
            return Some(if a.mode.as_deref() == Some("gain") {
                115
            } else {
                0
            });
        }
        if let Some(yes) = a.answer {
            let access_price = d.ai.iter().find_map(|h| match h {
                Hint::AccessOrClicks { credits } | Hint::RezzedAccessDamage { credits, .. } => {
                    Some(i64::from(*credits))
                }
                _ => None,
            });
            if let Some(price) = access_price
                && price > 0
                && self.view.accessing.is_some()
            {
                return Some(if yes == (self.credits >= price) {
                    128
                } else {
                    0
                });
            }
            if d.triggers.iter().any(|t| t.on == Event::EncounteredHere)
                && self
                    .view
                    .run
                    .as_ref()
                    .and_then(|r| r.ice.as_ref())
                    .is_some_and(|ice| {
                        ice.subs.iter().any(|s| s.effect.end == Some("run"))
                            && self.route_price(ice).is_some()
                    })
            {
                return Some(if yes { 128 } else { 0 });
            }
        }
        if protected_copies(d) && a.kind == "select" {
            let s = self.server(&self.view.run.as_ref()?.server);
            return Some(if a.id == self.recall(s) { 150 } else { 0 });
        }
        if let Some(price) = defense::stop_price(f) {
            if let Some(answer) = a.answer {
                return Some(
                    if self.can_use_gate(room()?, price, self.credits) == answer {
                        140
                    } else {
                        0
                    },
                );
            }
            if a.kind == "select" {
                return Some(if agenda(a) { 20 - value(a) } else { 100 });
            }
        }
        if power_tax(d)
            && let Some(n) = a.amount
        {
            return Some(140 - (self.service_reserve(room()?, self.credits) - n).abs());
        }
        if ice_tax(f).is_some()
            && let Some(p) = room()?.ice.iter().find(|p| Some(&p.uid) == a.card.as_ref())
        {
            return Some(120 - p.counters.advancement);
        }
        if matches!(d.order_rule, Some(Rule::ReplaceIce { .. }))
            && let Some(yes) = a.answer
        {
            return Some(if yes { 125 } else { 0 });
        }
        None
    }
}
