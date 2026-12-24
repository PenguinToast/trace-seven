//! Accessing one installed card outside the attacked server grants no
//! access to either pile. Price only legal removals, then re-evaluate
//! actual offers after paid windows and the success response.
use super::*;
use trace7_rules::cards::{CompanionSpend, Event, effects};

fn host_cost(d: &Definition) -> Option<i64> {
    d.modifiers.iter().find_map(|m| match m {
        Modifier::HostAccess(fee) => Some(i64::from(*fee)),
        _ => None,
    })
}

pub(super) fn stored_hq_access(id: PrintId) -> Option<(i64, i64)> {
    effects(id, Event::HqBreach).find_map(|effect| match effect {
        Effect::ExtraAccessForHost { cost, count } => Some((cost.into(), count.into())),
        _ => None,
    })
}

impl Seat<'_> {
    pub(super) fn replaces_with_remote_access(&self, via: Option<PrintId>) -> bool {
        self.opponent.is_some()
            && self.view.mission.is_none()
            && self.view.heist.is_none()
            && via
                .and_then(definition)
                .is_some_and(|d| d.modifiers.contains(&Modifier::OtherRootAccess))
    }

    pub(super) fn companion_bank(&self, purpose: CompanionSpend) -> i64 {
        self.rig()
            .filter(|p| {
                !p.suppressed
                    && rules(*p).is_some_and(|d| {
                        d.modifiers.iter().any(
                            |m| matches!(m,Modifier::CompanionCredits{spend,..} if *spend==purpose),
                        )
                    })
            })
            .map(|p| p.counters.credit)
            .sum()
    }

    fn host_fee(&self, target: PrintId) -> Option<i64> {
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| {
                let d = rules(p)?;
                let storage = d.storage.as_ref()?;
                // Noninstalled cards occupy storage even with no installed children.
                if p.held.len() >= storage.limit || !storage.permits_print(p.id?, target) {
                    return None;
                }
                host_cost(d)
            })
            .min()
    }

    /// Holding an accessed card denies it without triggering trash effects
    /// and loads a later HQ breach. Preserve any payable steal in this run.
    pub(crate) fn host_access(&self, a: &Offer) -> Option<i64> {
        host_cost(rules(a)?)?;
        stored_hq_access(a.id?)?;
        let reserve = self.remaining_steal_fee(self.view.accessing.as_ref()?);
        let purse = self.credits
            + self.view.run.as_ref().map_or(0, |r| {
                r.credits + self.run_accounts(self.server(&r.server), false)
            });
        Some(if purse >= reserve && purse - cost(a) < reserve {
            -1
        } else {
            240
        })
    }

    /// Value one loaded tool only when the approach leaves its payment
    /// and the steal tax. Existing accesses may already cover all of HQ.
    pub(super) fn loaded_hq_value(
        &self,
        site: &Server,
        access: Access,
        via: Option<PrintId>,
        cash: i64,
    ) -> i64 {
        let paid = self
            .rig()
            .filter(|p| !p.suppressed && !p.held.is_empty())
            .find_map(|p| stored_hq_access(p.id?));
        let Some((fee, count)) = paid else {
            return 0;
        };
        // Reserve the bonus for a direct breach or a transfer whose
        // value the planner compares with breaching. A replacement
        // such as an HQ reveal never spends the hosted card.
        if via
            .and_then(definition)
            .is_some_and(|d| d.run_notes.instead.is_some())
            && drain::Drain::from_source(via).is_none()
        {
            return 0;
        }
        if self.breach_reward("hq").is_some()
            || cash + self.run_accounts(site, false) < fee + self.steal_taxes(site).pool
        {
            return 0;
        }
        let more = self.view.corp.hand_size as i64 - self.access_width(false, access, via);
        (145 * count.min(more) - 58 * fee).max(0)
    }

    fn removal_value(&self, site: &Server, target: &Seen, bank: i64, grip: i64) -> Option<i64> {
        let denial = (self.remote_denial(site, target) * 100.).round() as i64;
        let price = |id: PrintId| {
            let print = id.card();
            if print.kind == Kind::Agenda {
                return None;
            }
            let card = Seen {
                id: Some(id),
                suppressed: target.suppressed,
                ..Default::default()
            };
            let hit = self.installed_trash_damage() as i64;
            let damage = if target.suppressed {
                0
            } else {
                self.single_access_damage(id, AccessSite::Installed, target.counters.advancement)
            };
            let trash = self.trash_price(target, id, true)?;
            let host = self
                .host_fee(id)
                .filter(|fee| *fee <= bank && (*fee < trash || hit != 0));
            let damage = damage + if host.is_some() { 0 } else { hit };
            let fee = host.unwrap_or_else(|| (trash - self.trash_credits(id)).max(0));
            if fee > bank || damage > grip {
                return None;
            }
            // A discard outlet can set up a scored agenda retrieving a
            // second one. This inference uses the public opposing list only.
            use trace7_rules::cards::{
                CorpEffect, Event, Orders, effects,
                orders::{AgendaSource, Rule},
            };
            let combo = matches!(definition(id)?.order_rule, Some(Rule::TrashOrReveal { .. }))
                && self.opponent?.keys().any(|&prize| {
                    self.memory.knowledge.copies(self.opponent, prize) > 0
                        && effects(prize, Event::Scored).any(|fx| {
                            matches!(
                                fx,
                                Effect::Corp(CorpEffect::Orders(Orders::AddAgenda(
                                    AgendaSource::FacedownArchives { .. }
                                )))
                            )
                        })
                });
            let value = self.trash_value(
                if target.print() == Some(id) {
                    target
                } else {
                    &card
                },
                true,
            ) + denial
                + 200 * i64::from(combo);
            let almost_empty = i64::from((1..=3).contains(&target.counters.credit));
            Some((value * 3 / 4 - 10 * fee - 100 * damage - 40 * almost_empty).max(1))
        };
        if let Some(id) = target
            .print()
            .or_else(|| self.memory.knowledge.known_root(&target.uid))
        {
            return price(id);
        }
        if denial == 0 || target.counters.advancement != 0 {
            return None;
        }
        let mut total = 0;
        let mut value = 0;
        for &id in self
            .opponent?
            .keys()
            .filter(|id| matches!(id.card().kind, Kind::Asset | Kind::Upgrade))
        {
            let copies = i64::from(self.memory.knowledge.copies(self.opponent, id));
            total += copies;
            if copies > 0 {
                value += copies * price(id).unwrap_or_default();
            }
        }
        let agenda = self
            .memory
            .knowledge
            .remote(self.view, site, self.opponent)
            .estimate;
        if value == 0 {
            return None;
        }
        Some(((value as f64 / total as f64) * (1. - agenda)).round() as i64)
    }

    pub(super) fn remote_access_value(&self, entry: &str, after: &Approach) -> i64 {
        let bank = after.credits + self.companion_bank(CompanionSpend::AfterSuccess);
        self.view
            .servers
            .iter()
            .filter(|s| s.id != entry && !s.ice.is_empty())
            .flat_map(|site| {
                site.root
                    .iter()
                    .filter_map(move |target| self.removal_value(site, target, bank, after.grip))
            })
            .max()
            .map_or(0, |score| (1050 + score - after.risk).max(0))
    }

    pub(super) fn other_root(&self) -> Option<usize> {
        let v = self.view;
        let run = v.run.as_ref()?;
        if !self.replaces_with_remote_access(run.source) {
            return None;
        }
        let bank = self.credits + run.credits + self.companion_bank(CompanionSpend::AfterSuccess);
        if let Some(card) = &v.accessing {
            if let Some(index) = v
                .offers
                .iter()
                .position(|a| a.kind == "ability" && rules(a).and_then(host_cost).is_some())
                && (self.installed_trash_damage() > 0
                    || card
                        .id
                        .and_then(|id| self.trash_price(v.focus.as_ref().unwrap_or(card), id, true))
                        .is_some_and(|fee| fee > cost(&v.offers[index])))
            {
                return Some(index);
            }
            if self.installed_trash_damage() <= self.hand.len() {
                return v.offers.iter().position(|a| a.access == Some("trash"));
            }
            return v.offers.iter().position(|a| a.access == Some("leave"));
        }
        v.offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.pick_purpose == Some("access"))
            .filter_map(|(index, a)| {
                let uid = a.card.as_ref()?;
                let (site, target) = v
                    .servers
                    .iter()
                    .filter(|s| s.id != run.server)
                    .find_map(|s| s.root.iter().find(|p| p.uid == *uid).map(|p| (s, p)))?;
                Some((
                    self.removal_value(site, target, bank, self.hand.len() as i64)?,
                    index,
                ))
            })
            .max()
            .map(|(_, i)| i)
    }
}
