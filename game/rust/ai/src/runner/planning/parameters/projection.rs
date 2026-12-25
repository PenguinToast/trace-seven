//! Project a specific installation on a public host. A hidden layer
//! contributes only its weighted public candidates, never its live print.
use super::*;
use crate::encounter::LayerCost;
use crate::runner::{horizon::possible_layer, objectives::hosted_breaks};
use trace7_rules::cards::{Event, effects, ice::StrengthTarget};

pub(super) fn eligible(program: PrintId, ice: &Seen) -> bool {
    definition(program).is_some_and(|d| {
        d.modifiers.contains(&Modifier::HostIce)
            && (ice.rezzed || !d.modifiers.contains(&Modifier::HostRezzedIce))
    }) && (!ice.rezzed
        || ice.suppressed
        || !rules(ice).is_some_and(|d| d.modifiers.contains(&Modifier::CannotHost)))
}

fn viruses(e: Effect) -> i16 {
    match e {
        Effect::AddVirus(n) | Effect::AddVirusToTarget { count: n, .. } => i16::from(n),
        _ => 0,
    }
}

fn offset(program: PrintId, face: PrintId, viruses: i16, cannot_lower: bool) -> i64 {
    let offset = definition(program)
        .and_then(|d| d.modify_strength)
        .map_or(0, |change| {
            change(StrengthTarget {
                encountered: false,
                card: face.card(),
                host: true,
                hosted: false,
                protects_host_server: true,
                viruses,
            })
        });
    i64::from(if cannot_lower { offset.max(0) } else { offset })
}

fn removes_host(program: PrintId, strength: Option<i64>, viruses: i16) -> bool {
    definition(program).is_some_and(|d| {
        d.modifiers.iter().any(|m| match *m {
            Modifier::TrashHostAtStrength(limit) => strength.is_some_and(|n| n <= i64::from(limit)),
            Modifier::TrashHostAtViruses(limit) => viruses >= limit,
            _ => false,
        })
    })
}

impl Seat<'_> {
    /// Observed ice strength includes its hosted programs. Preserve other
    /// modifiers when projecting a change to just those attachments.
    pub(crate) fn hosted_strength(ice: &Seen) -> i64 {
        let Some(face) = ice.print() else { return 0 };
        let fixed = !ice.suppressed
            && rules(ice).is_some_and(|d| d.modifiers.contains(&Modifier::CannotLower));
        ice.hosted
            .iter()
            .filter(|p| !p.suppressed)
            .filter_map(|p| Some(offset(p.print()?, face, p.counters.virus as i16, fixed)))
            .sum()
    }

    /// An installed virus may destroy its ice before the first Runner click.
    /// Observed strength includes the current counters. Apply only their
    /// change and count only unconditional turn-start growth.
    pub(crate) fn host_expires(&self, ice: &Seen, purge: bool) -> bool {
        if ice.hosted.is_empty() || !self.view.active.is_corp() || self.view.run.is_some() {
            return false;
        }
        let Some(face) = ice.print() else {
            return false;
        };
        let protects = |m| !ice.suppressed && rules(ice).is_some_and(|d| d.modifiers.contains(&m));
        if protects(Modifier::ImmuneToTrash) {
            return false;
        }
        let fixed = protects(Modifier::CannotLower);
        let future = || {
            ice.hosted
                .iter()
                .filter(|tool| !tool.suppressed)
                .filter_map(|tool| {
                    let program = tool.print()?;
                    let before = tool.counters.virus as i16;
                    let after = if purge { 0 } else { before }
                        + effects(program, Event::TurnStarted)
                            .map(viruses)
                            .sum::<i16>();
                    Some((program, before, after))
                })
        };
        let delta = future()
            .map(|(p, old, new)| offset(p, face, new, fixed) - offset(p, face, old, fixed))
            .sum::<i64>();
        let strength = ice.strength.map(|n| n + delta);
        future().any(|(p, _, new)| removes_host(p, strength, new))
    }
}

/// One physical installation. A card removed when counters are placed
/// contributes neither a subroutine nor a memory cost to the route.
pub(super) struct Attachment<'a> {
    pub host: &'a Seen,
    pub strength: Option<i64>,
    pub released: i64,
    tool: Seen,
    pub(super) removed: bool,
}

impl<'a> Attachment<'a> {
    pub fn project(s: &Seat<'_>, program: PrintId, ice: &'a Seen, turn: u8) -> Option<Self> {
        let d = definition(program)?;
        let face = ice.print()?;
        let protects =
            |m| !ice.suppressed && definition(face).is_some_and(|d| d.modifiers.contains(&m));
        let muted =
            protects(Modifier::SuppressHosted) && !d.modifiers.contains(&Modifier::SuppressHost);
        let mut tool = Seen {
            id: Some(program),
            suppressed: muted,
            installed_this_turn: turn == 0,
            ..Default::default()
        };
        let viruses = if !muted && program.card().has_subtype("virus") {
            let initial = s.fresh_virus_bonus(program) as i16
                + effects(program, Event::Installed).map(viruses).sum::<i16>();
            let growth = effects(program, Event::TurnStarted)
                .map(viruses)
                .sum::<i16>();
            initial + i16::from(turn) * growth
        } else {
            0
        };
        tool.counters.virus = i64::from(viruses);
        let offset = if muted {
            0
        } else {
            offset(program, face, viruses, protects(Modifier::CannotLower))
        };
        let strength = ice
            .strength
            .or_else(|| face.card().strength.map(i64::from))
            .map(|n| n + offset);
        let removed = !muted
            && !protects(Modifier::ImmuneToTrash)
            && removes_host(program, strength, viruses);
        let released = if removed {
            ice.hosted
                .iter()
                .filter_map(Seen::print)
                .chain([program])
                .map(|id| i64::from(id.card().memory.unwrap_or(0)))
                .sum()
        } else {
            0
        };
        Some(Self {
            host: ice,
            strength,
            released,
            removed,
            tool,
        })
    }

    fn pass(&self, s: &Seat<'_>, ice: &Seen, site: &Server, held: i64) -> Option<LayerCost> {
        let host = ice.uid == self.host.uid;
        if host && self.removed {
            return Some(LayerCost::paid());
        }
        let strength = if host { self.strength } else { ice.strength }.unwrap_or(0);
        let entry = LayerCost::enter(ice);
        let rows = s.breaks_needed(ice);
        let mut price = s
            .rig()
            .filter_map(|tool| s.breaker_price_at(tool, ice, strength, rows))
            .min()
            .map(|p| entry.with_break(p));
        let mut consider = |quote: LayerCost| {
            let key = |q: LayerCost| (q.ordinary(held), q.restricted(held));
            if price.is_none_or(|prior| key(quote) < key(prior)) {
                price = Some(quote);
            }
        };
        if !self.removed && !self.tool.suppressed {
            if host && hosted_breaks(rules(&self.tool)?, self.tool.counters.virus) >= rows {
                consider(entry);
            }
            if host
                && rules(&self.tool)?.bypass.is_some()
                && !bypass_blocked(ice, site)
                && let Some(fee) = hosted_bypass(ice, ice.subs.len(), Some(&self.tool))
            {
                consider(LayerCost::bypass(fee));
            }
            let prior = EarlierBreaks {
                installation_host: Some(self.host.uid.as_str()),
                ..Default::default()
            };
            if let Some(quote) = s.break_cost(&self.tool, ice, strength, rows, prior)
                && quote.grip == 0
                && quote.power == 0
                && quote.virus == 0
            {
                consider(entry.with_break(quote.credits));
            }
        }
        price
    }
    fn funds(&self, s: &Seat<'_>, site: &Server, bank: i64) -> bool {
        let accounts = s.accounts_after(site, Some(&self.tool), None, false);
        let mut left = bank + accounts.ordinary;
        let mut held = accounts.program;
        for ice in site.ice.iter().rev() {
            let layer = if ice.uid == self.host.uid {
                self.host
            } else if ice.rezzed {
                ice
            } else {
                return false;
            };
            let Some(cost) = self.pass(s, layer, site, held) else {
                return false;
            };
            if cost.pay(&mut left, &mut held).is_none() {
                return false;
            }
        }
        left >= 0
    }
}

impl Seat<'_> {
    pub(in crate::runner) fn removes_on_install(&self, program: PrintId, ice: &Seen) -> bool {
        eligible(program, ice)
            && Attachment::project(self, program, ice, 0).is_some_and(|a| a.removed)
    }

    /// A reachable site on its own does not justify an attachment.
    /// Require a cheaper crossing if we already have an answer.
    pub(in crate::runner) fn improves_host(
        &self,
        program: PrintId,
        site: &Server,
        ice: &Seen,
        turn: u8,
        bank: i64,
    ) -> bool {
        if !eligible(program, ice) || site.ice.iter().any(|i| !i.rezzed) {
            return false;
        }
        let modified = crate::runner::altered_host(ice, program, &site.id);
        let host = modified.as_ref().unwrap_or(ice);
        let Some(a) = Attachment::project(self, program, host, turn) else {
            return false;
        };
        let held = self
            .accounts_after(site, Some(&a.tool), None, false)
            .program;
        // Admit removal during encounter as a candidate. The traversal
        // below must still pay from one counter pool across all layers.
        let removal = !a.removed
            && a.strength
                .and_then(|n| {
                    crate::runner::allocation::weaken_to_remove(
                        host,
                        n + host.encounter_delta,
                        &a.tool,
                    )
                })
                .is_some_and(|n| n > 0 && n <= self.weaken_pool());
        let price = if removal {
            Some(LayerCost::enter(host))
        } else {
            a.pass(self, host, site, held)
        };
        let Some(price) = price else {
            return false;
        };
        // Destroying the host also saves grip. A break paid with
        // cards is not a free crossing just because it costs no credits.
        let prior = if a.removed {
            self.row_price_with_grip(ice, 0, crate::runner::BreakGoal::Pass)
        } else {
            self.row_price(ice)
        };
        if prior.is_some_and(|old| {
            let prior = LayerCost::enter(ice).with_break(old);
            (prior.ordinary(held), prior.restricted(held))
                <= (price.ordinary(held), price.restricted(held))
        }) {
            return false;
        }
        // A standard breaker must be in the candidate rig with this
        // exact host. Its target and activation limit still apply.
        if definition(program).is_some_and(|d| d.breaker.is_some()) {
            return a.funds(self, site, bank);
        }
        // Project only the changed layer. Use the ordinary traversal
        // so the rest of this server shares one grip and counter pool.
        let changed = (!a.removed).then(|| {
            let mut layer = host.clone();
            layer.strength = a.strength;
            layer.hosted.push(a.tool);
            layer
        });
        let layers = site.ice.iter().filter_map(|layer| {
            if layer.uid == ice.uid {
                changed.as_ref()
            } else {
                Some(layer)
            }
        });
        self.approach_cost(
            &site.id,
            layers,
            bank + self.runner_accounts(site).ordinary,
            (self.hand.len() as i64 - 1).max(0),
            0,
            Some(crate::runner::routes::Entry {
                event: None,
                clicks: (self.clicks - 2).max(0),
                cash: bank,
                pending_install: false,
                setup: Default::default(),
            }),
        )
        .is_some()
    }

    /// Moving a breaker is distinct from installing directly on ice.
    /// The caller checks the move's legality and reserves its clicks.
    pub(in crate::runner) fn mobile_passage(
        &self,
        program: PrintId,
        site: &Server,
        ice: &Seen,
        bank: i64,
    ) -> bool {
        if !ice.suppressed
            && rules(ice).is_some_and(|d| d.modifiers.contains(&Modifier::CannotHost))
        {
            return false;
        }
        Attachment::project(self, program, ice, 0).is_some_and(|a| a.funds(self, site, bank))
    }

    pub(in crate::runner) fn hosted_odds(
        &self,
        program: PrintId,
        site: &Server,
        ice: &Seen,
        turn: u8,
        bank: i64,
    ) -> f64 {
        if !eligible(program, ice) {
            return 0.;
        }
        let reaches = |target: &Seen| {
            let modified = crate::runner::altered_host(target, program, &site.id);
            Attachment::project(self, program, modified.as_ref().unwrap_or(target), turn)
                .is_some_and(|a| a.funds(self, site, bank))
        };
        if ice.rezzed {
            return if reaches(ice) { 1. } else { 0. };
        }
        self.host_share(site, ice, |target, affordable| {
            !affordable || reaches(target)
        })
    }

    /// Spending a click or a card to open a lane is different from
    /// choosing a host after committing. An unaffordable rez or an
    /// existing cheaper solution contributes no installation benefit.
    pub(in crate::runner) fn blind_host_gain(
        &self,
        program: PrintId,
        site: &Server,
        ice: &Seen,
        bank: i64,
    ) -> f64 {
        if site.ice.len() != 1 || !eligible(program, ice) {
            return 0.;
        }
        self.host_share(site, ice, |target, affordable| {
            if !affordable || self.breaks_needed(target) == 0 {
                return false;
            }
            let mut revealed = site.clone();
            revealed.ice[0] = target.clone();
            self.improves_host(program, &revealed, target, 0, bank)
        })
    }

    fn host_share(&self, site: &Server, ice: &Seen, accepts: impl Fn(&Seen, bool) -> bool) -> f64 {
        let cards = if let Some(id) = ice.print() {
            List::from([(id, 1)])
        } else {
            self.available_guards()
        };
        let mut fleet = 0u32;
        let mut pass = 0u32;
        for (id, n) in cards {
            if n == 0 {
                continue;
            }
            fleet += u32::from(n);
            let mut target = possible_layer(ice, id, &site.id);
            target.rezzed = true;
            let fee = target
                .rez_cost
                .unwrap_or(i64::from(id.card().cost.unwrap_or_default()));
            if accepts(&target, fee <= self.view.corp.credits) {
                pass += u32::from(n)
            }
        }
        f64::from(pass) / f64::from(fleet.max(1))
    }
}

#[cfg(test)]
mod tests;
