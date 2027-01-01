//! A facedown card only works as an agenda bluff if the public deck list
//! and the number of counters still allow a viable score in this room.
use super::*;
use trace7_rules::Event;

struct Ambush {
    base: i64,
    fee: i64,
    core: bool,
}

fn ambush(p: &impl Visible) -> Option<Ambush> {
    let hit = rules(p)?.ambush(AccessSite::Installed)?;
    hit.grows().then(|| Ambush {
        base: hit.amount(0),
        fee: i64::from(hit.cost),
        core: hit.kind() == trace7_rules::cards::behavior::Damage::Core,
    })
}

// Only use the registered pool when the observed zones completely account
// for it. No inference depends on the identity of a sealed or unseen card.
fn exclude(pool: &mut List, p: &Seen) -> Option<()> {
    if let Some(id) =
        p.id.filter(|id| id.card().side.is_corp())
            .and_then(trace7_rules::cards::deck_print)
    {
        let copies = pool.get_mut(&id)?;
        *copies = copies.checked_sub(1)?;
    }
    Some(())
}

impl Seat<'_> {
    pub(crate) fn remaining_corp_deck(&self) -> Option<List> {
        let v = self.view;
        let c = &v.corp;
        let mut pool = self.own?.clone();
        for p in self
            .hand
            .iter()
            .chain(&c.discard)
            .chain(&c.other)
            .chain(&c.scored)
            .chain(&v.runner.scored)
            .chain(&v.rig)
            .chain(v.servers.iter().flat_map(Server::rows))
            .chain(v.attachments().map(|a| a.card))
        {
            exclude(&mut pool, p)?;
        }
        pool.retain(|_, n| *n > 0);
        (pool.values().map(|n| i64::from(*n)).sum::<i64>() == c.deck).then_some(pool)
    }

    fn asset_cover(&self, trap: &Seen, advanced: bool) -> bool {
        let Some(pool) = self.remaining_corp_deck() else {
            return false;
        };
        let held = self.hand.iter().any(|p| p.uid == trap.uid);
        let bank = self.credits + self.clicks - i64::from(held) - 2 * i64::from(advanced);
        pool.keys()
            .copied()
            .chain(self.hand.iter().filter_map(|p| p.id))
            .any(|id| {
                let face = id.card();
                if Some(id) == trap.id
                    || face.kind != Kind::Asset
                    || i64::from(face.cost.unwrap_or(0)) > bank
                {
                    return false;
                }
                definition(id).is_some_and(|d| {
                    (d.advanceable && d.triggers.iter().any(|t| t.on == Event::TurnStarted))
                        || (!advanced && income(d))
                })
            })
    }

    pub(super) fn plausible_decoy(&self, site: &Server, trap: &Seen) -> bool {
        if self.opponent.is_none()
            || self.view.phase != "action"
            || !rules(trap).is_some_and(|d| d.advanceable)
        {
            return true;
        }
        let Some(pool) = self.remaining_corp_deck() else {
            return true;
        };
        let placed = site.root_contents().any(|p| p.uid == trap.uid);
        let shown = if placed {
            trap.counters.advancement + 1
        } else {
            i64::from(ambush(trap).is_some_and(|h| h.base == 0))
        };
        // Reprice the original installation, giving back only actions spent
        // this turn. Hidden operations need not be used to finish a score.
        let spent = if placed && trap.installed_this_turn {
            trap.counters.advancement
        } else {
            0
        };
        let probe = Seat {
            clicks: self.clicks + i64::from(placed) + spent,
            credits: self.credits + spent,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let stages = |change: defense::Layer<'_>| {
            pool.keys()
                .copied()
                .chain(self.hand.iter().filter_map(|p| p.id))
                .any(|id| {
                    let face = id.card();
                    if face.kind != Kind::Agenda || face.has_subtype("public") {
                        return false;
                    }
                    let need = i64::from(face.advancement.unwrap_or(0));
                    if shown >= need
                        || (probe.clicks > need && probe.credits >= need)
                        || (shown > (need - 3).max(0)
                            && definition(id)
                                .and_then(Definition::advancement_income)
                                .is_none())
                    {
                        return false;
                    }
                    let grade = probe.stage_behind(Some(id), face, site, change);
                    grade > 0
                        && !self.view.servers.iter().any(|s| {
                            s.id != site.id
                                && remote(s)
                                && s.root_slots()
                                    .iter()
                                    .all(|p| printed(p).is_some_and(|f| f.kind == Kind::Upgrade))
                                && probe.stage_agenda(Some(id), face, s) > grade
                        })
                })
        };
        if stages(defense::Layer::Current) {
            return true;
        }
        // The Runner can plausibly assign one still-hidden layer a
        // different title, but only if a copy remains unaccounted for.
        let Some(slot) = site.ice.iter().find(|p| !p.rezzed && p.seen_id.is_none()) else {
            return false;
        };
        pool.keys()
            .copied()
            .filter(|&print| {
                let f = print.card();
                Some(print) != slot.id
                    && f.kind == Kind::Ice
                    && i64::from(f.cost.unwrap_or_default()) <= probe.credits
                    && (slot.counters.advancement == 0
                        || definition(print).is_some_and(|d| d.advanceable))
            })
            .take(4)
            .any(|id| {
                let mut alternative = Seen {
                    id: Some(id),
                    ..Seen::default()
                };
                alternative.counters.advancement = slot.counters.advancement;
                stages(defense::Layer::Substitute {
                    slot,
                    alternative: &alternative,
                })
            })
    }

    /// Compare an extra counter with the same paid threat a delayed
    /// installation creates. Core damage can exhaust a reduced hand limit
    /// even if the current grip can survive the hit.
    pub(super) fn severe_ambush(
        &self,
        hit: trace7_rules::cards::combat::Ambush,
        cash: i64,
        counters: i64,
    ) -> Option<bool> {
        let total = hit.affordable_damage(cash, counters)?;
        let damage = total - self.access_shield(hit.kind(), total);
        let runner = &self.view.runner;
        let core = hit.kind() == trace7_rules::cards::behavior::Damage::Core;
        // When damage cannot flatline, only lost grip cards become
        // core damage. During access the grip size is already known.
        let damage = if core && self.view.run.is_some() && self.flatline_blocked() {
            damage.min(runner.hand_size as i64)
        } else {
            damage
        };
        (damage > 0).then_some(
            damage > runner.hand_size as i64 && !self.flatline_blocked()
                || core && damage >= runner.limit,
        )
    }

    pub(super) fn advance_decoy(&self, a: &Offer) -> i64 {
        let Some((site, card)) = self.view.servers.iter().find_map(|s| {
            Some((
                s,
                s.root_contents()
                    .find(|p| Some(&p.uid) == a.card.as_ref())?,
            ))
        }) else {
            return 0;
        };
        let Some(hit) = ambush(card) else { return 0 };
        if card.rezzed
            || card.suppressed
            || !printed(card).is_some_and(|f| f.kind == Kind::Asset)
            || (!self.plausible_decoy(site, card) && !self.asset_cover(card, true))
        {
            return 0;
        }
        let n = card.counters.advancement;
        if n >= 2 {
            let crosses = self.level == ARCHITECT
                && hit.core
                && rules(card)
                    .and_then(|d| d.ambush(AccessSite::Installed))
                    .is_some_and(|trap| {
                        self.severe_ambush(trap, self.credits, n) == Some(false)
                            && self.severe_ambush(trap, self.credits - cost(a), n + 1) == Some(true)
                    });
            return if crosses { 68 } else { 0 };
        }
        if hit.core && self.credits > hit.fee {
            68
        } else if hit.base == 0 {
            0
        } else if card.counters.advancement == 0 {
            61
        } else {
            31
        }
    }

    pub(super) fn install_decoy(&self, a: &Offer, site: &Server) -> i64 {
        let Some(hit) = ambush(a) else { return 0 };
        if self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .any(|p| p.id == a.id || (hit.base > 0 && agenda(p)))
        {
            return 0;
        }
        let armed = self.clicks >= 2 && self.credits > hit.fee;
        if let Some(card) = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())
            && !self.plausible_decoy(site, card)
        {
            if hit.base == 0 {
                return if armed && self.asset_cover(card, true) {
                    46
                } else if hit.core {
                    -10
                } else {
                    27
                };
            }
            if self.credits < hit.fee || !self.asset_cover(card, false) {
                return 0;
            }
            let guard = self.guard(site, self.credits - hit.fee);
            let cheap = !guard.stop && guard.tax <= 2.;
            let weight =
                if cheap && self.clicks >= 2 && hit.base >= self.view.runner.hand_size as i64 {
                    69
                } else {
                    33
                };
            return weight + if cheap && !site.ice.is_empty() { 5 } else { 0 };
        }
        let weight = if hit.base == 0 {
            if hit.core && armed { 68 } else { 34 }
        } else if self.level == APPRENTICE {
            16
        } else if self.level == ARCHITECT && self.view.runner.hand_size < 4 && self.clicks >= 2 {
            69
        } else {
            33
        };
        let advances = (self.clicks - 1).min(2).min(self.credits - hit.fee);
        if self.level == APPRENTICE
            || (site.ice.is_empty() && site.root_slots().is_empty())
            || advances < 0
            || hit.base + advances <= 0
        {
            return weight;
        }
        let guard = self.guard(site, self.credits - advances - hit.fee);
        weight
            + if guard.stop {
                5
            } else if guard.tax >= 1. {
                10.min(4 + guard.tax.round() as i64)
            } else {
                0
            }
    }
}
