//! Accessing one installed card outside the attacked server grants no
//! access to either pile. Price only legal removals, then re-evaluate
//! actual offers after paid windows and the success response.
use super::*;
use trace7_rules::cards::CompanionSpend;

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

    fn host_fee(&self) -> Option<i64> {
        self.rig()
            .filter(|p| !p.suppressed && p.hosted.is_empty())
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
            .filter_map(|m| {
                if let Modifier::HostAccess(n) = m {
                    Some(i64::from(*n))
                } else {
                    None
                }
            })
            .min()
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
            let trash = i64::from(print.trash?);
            let host = self
                .host_fee()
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
            let value = self.trash_value(&card, true) + denial + 200 * i64::from(combo);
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
            if let Some(index) = v.offers.iter().position(|a| {
                a.kind == "ability"
                    && rules(a).is_some_and(|d| {
                        d.modifiers
                            .iter()
                            .any(|m| matches!(m, Modifier::HostAccess(_)))
                    })
            }) && (self.installed_trash_damage() > 0
                || card
                    .id
                    .and_then(|id| id.card().trash)
                    .is_some_and(|fee| i64::from(fee) > cost(&v.offers[index])))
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
