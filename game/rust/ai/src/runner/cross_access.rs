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

#[derive(Clone, Copy)]
pub(in crate::runner) struct PaidBonus {
    pub extra: i64,
    pub cost: i64,
    /// Portion of the fee charged to the route budget, after installed accounts.
    pub pool: i64,
    ordinary_left: i64,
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

    pub(crate) fn companion_bank(&self, purpose: CompanionSpend) -> i64 {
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

    /// The fee is for the host's ability. Restricted trash credits
    /// cannot pay it. Return the amount needed from the permanent pool.
    pub(super) fn host_investment_fee(
        &self,
        target: PrintId,
        funds: access::Funding,
    ) -> Option<i64> {
        let fee = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| {
                let d = rules(p)?;
                let storage = d.storage.as_ref()?;
                if !p.held.is_empty()
                    || !p.hosted.is_empty()
                    || !storage.permits_print(p.id?, target)
                {
                    return None;
                }
                host_cost(d)
            })
            .min()?;
        (fee <= funds.cash + funds.temporary).then_some((fee - funds.temporary).max(0))
    }

    /// Holding an accessed card denies it without triggering trash effects
    /// and loads a later HQ breach. Preserve any payable steal in this run.
    pub(crate) fn host_access(&self, a: &Offer) -> Option<i64> {
        host_cost(rules(a)?)?;
        stored_hq_access(a.id?)?;
        let reserve = self.remaining_steal_fee(self.view.accessing.as_ref()?);
        let purse = self.credits
            + self.view.run.as_ref().map_or(0, |r| {
                r.credits + self.runner_accounts(self.server(&r.server)).ordinary
            });
        Some(if purse >= reserve && purse - cost(a) < reserve {
            -1
        } else {
            240
        })
    }

    /// Only a contiguous, remembered prefix can rule out a useful new
    /// card. Preserve independent access rewards and removal tools.
    fn blank_rd_purchase(&self, covered: usize, extra: usize) -> bool {
        let blank = self
            .memory
            .knowledge
            .prefix()
            .skip(covered)
            .take(extra)
            .filter(|id| {
                matches!(id.card().kind, Kind::Ice | Kind::Operation)
                    && id.card().trash.is_none()
                    && definition(*id).is_none_or(|d| {
                        !d.triggers
                            .iter()
                            .any(|t| AccessSite::Rd.events().contains(&t.on))
                    })
            })
            .count();
        if blank < extra || self.rig().any(|p| p.access_tool_grip.is_some()) {
            return false;
        }
        !self
            .view
            .runner
            .active_identity
            .into_iter()
            .chain(self.rig().filter(|p| !p.suppressed).filter_map(|p| p.id))
            .filter_map(definition)
            .any(|d| {
                d.triggers.iter().any(|t| {
                    matches!(
                        t.on,
                        Event::FirstOperationAccess
                            | Event::RdMultiAccess
                            | Event::PredictedAccess
                            | Event::FirstSuccessfulHqOrRdEnded
                    )
                }) || d.modifiers.iter().any(|m| {
                    matches!(
                        m,
                        Modifier::FreeAccessTrash { .. }
                            | Modifier::HostAccess(_)
                            | Modifier::AccessTrashForPrintedCostInViruses
                    )
                })
            })
    }

    pub(crate) fn useful_paid_access(
        &self,
        site: &Server,
        covered: usize,
        extra: i64,
        funds: i64,
        via: Option<PrintId>,
    ) -> bool {
        if extra <= 0
            || site.id == "rd" && via.is_none() && self.blank_rd_purchase(covered, extra as usize)
        {
            return false;
        }
        let top = (site.id == "rd")
            .then(|| self.memory.knowledge.top())
            .flatten();
        let fee = top
            .and_then(definition)
            .map_or(0, |d| i64::from(d.steal_fee));
        self.steal_taxes(site).pool + fee <= funds
            && self.virus_access(AccessSite::pile(&site.id), top, extra) > 0
    }

    /// Compare one purchase per route so two tools cannot spend the same
    /// installed credit. Bank excludes hosted accounts. Reserve the whole
    /// approach bill against those accounts until the actual split is known.
    pub(in crate::runner) fn paid_access_bonus(
        &self,
        site: &Server,
        width: i64,
        via: Option<PrintId>,
        bank: i64,
        spent: i64,
    ) -> Option<PaidBonus> {
        let size = match site.id.as_str() {
            "hq" => self.view.corp.hand_size as i64,
            "rd" => self.view.corp.deck,
            _ => return None,
        };
        if size <= width || !self.view.rig.iter().any(|p| !p.access_funding.is_empty()) {
            return None;
        }
        let success_site = via
            .and_then(|id| self.alternate(id))
            .map_or(site.id.as_str(), |a| a.success.id());
        let succeeds = self.arrival_succeeds(success_site);
        let source = via.and_then(definition);
        if succeeds
            && (self.breach_reward(success_site).is_some()
                || self.replaces_with_remote_access(via)
                || source.is_some_and(|d| d.run_notes.instead.is_some())
                    && drain::Drain::from_source(via).is_none())
        {
            return None;
        }
        let spent = spent.max(0)
            + source
                .and_then(|d| d.run_notes.redirect)
                .map_or(0, |r| i64::from(r.stealth()));
        self.view
            .rig
            .iter()
            .filter(|p| !p.suppressed)
            .flat_map(|p| p.access_funding.iter())
            .filter(|quote| quote.site.id() == site.id)
            .filter_map(|quote| {
                let cost = i64::from(quote.cost);
                let accounts = (i64::from(quote.available) - spent).max(0);
                let pool = (cost - accounts).max(0);
                if pool > bank
                    || quote.stealth && (pool > 0 || !succeeds || success_site != site.id)
                {
                    return None;
                }
                let extra = (size - width).min(i64::from(quote.count));
                let ordinary_left = (i64::from(quote.ordinary_left) - spent).max(0);
                let left = bank - pool + ordinary_left;
                self.useful_paid_access(site, width as usize, extra, left, via)
                    .then_some(PaidBonus {
                        extra,
                        cost,
                        pool,
                        ordinary_left,
                    })
            })
            .max_by_key(|b| (b.extra, -b.pool, -b.cost))
    }

    /// Account for the actual crossing before pricing extra cards.
    /// Open lanes already receive the identity allowance in central_quota.
    pub(super) fn price_arrival(
        &self,
        site: &Server,
        access: Access,
        via: Option<PrintId>,
        bank: i64,
        spent: i64,
        after: &super::Approach,
        installed_spend: bool,
    ) -> (Access, i64, i64) {
        let rd = site.id == "rd";
        let extra = self.unbroken_bonus(rd, Some(after.unbroken)) - self.unbroken_bonus(rd, None)
            + if installed_spend {
                self.charge_on_spend(rd)
            } else {
                0
            };
        if extra == 0 || access == Access::Bottom {
            return self.price_breach(site, access, via, bank, spent, after.program_spent);
        }
        let wider = Access::Extra((self.source_access(access, via) + extra).clamp(0, 255) as u8);
        let (width, left, reward) =
            self.price_breach(site, wider, via, bank, spent, after.program_spent);
        (width, left, reward + 145 * extra)
    }

    /// Return the reachable quota, remaining budget and incremental value.
    /// When the purchase reaches past a known miss, ordinary pile valuation
    /// already awards the first useful access. Charge its fee only once.
    pub(super) fn price_breach(
        &self,
        site: &Server,
        access: Access,
        via: Option<PrintId>,
        bank: i64,
        spent: i64,
        program_spent: i64,
    ) -> (Access, i64, i64) {
        if !self.view.rig.iter().any(|p| !p.access_funding.is_empty()) {
            return (access, bank, 0);
        }
        let width = self.access_width(site.id == "rd", access, via);
        // The engine quote includes hosted accounts. Remove the
        // portion already in the route before applying that quote.
        let ordinary = (self.runner_accounts(site).ordinary - spent.max(0)).max(0);
        let pool = bank - ordinary;
        // A program or stealth balance spent on a break may also
        // appear in the purchase quote. Reserve that outlay as well.
        let Some(b) = self.paid_access_bonus(site, width, via, pool, spent + program_spent) else {
            return (access, bank, 0);
        };
        let mut premium = (145 * b.extra - 58 * b.cost).max(0);
        let quota = if access == Access::Bottom {
            access
        } else {
            Access::Extra((self.source_access(access, via) + b.extra).clamp(0, 255) as u8)
        };
        if site.id == "rd" && access != Access::Bottom {
            let misses = self
                .memory
                .knowledge
                .prefix()
                .take_while(|id| id.card().kind != Kind::Agenda)
                .count() as i64;
            let reach = self.access_width(true, quota, via).min(self.view.corp.deck);
            let gain = reach - width;
            premium = if self.opponent.is_some() && width <= misses && misses < reach {
                145 * (gain - 1) - 58 * b.cost
            } else {
                (145 * gain - 58 * b.cost).max(0)
            };
        }
        (quota, pool - b.pool + b.ordinary_left, premium)
    }

    fn removal_value(&self, site: &Server, target: &Seen, bank: i64, grip: i64) -> Option<i64> {
        let denial = (self.remote_denial(site, target) * 100.).round() as i64;
        let price = |id: PrintId| {
            let print = id.card();
            if print.kind == Kind::Agenda {
                return None;
            }
            // Hypotheses keep the physical handle, local fee and counters.
            // The same purchase quote drives ordinary and replaced breaches.
            let guess;
            let face = if target.print() == Some(id) {
                target
            } else {
                guess = Seen {
                    seen_id: Some(id),
                    ..target.clone()
                };
                &guess
            };
            let damage = if target.suppressed {
                0
            } else {
                self.single_access_damage(id, AccessSite::Installed, target.counters.advancement)
            };
            if damage > grip {
                return None;
            }
            let temporary = self.companion_bank(CompanionSpend::AfterSuccess).min(bank);
            let funds = access::Funding {
                cash: bank - temporary,
                temporary,
                restricted_spent: 0,
                cards: grip - damage,
            };
            let before = funds.cash;
            let funds = self.enter_root(site, funds)?;
            let triggered = self.trash_hits(true) as i64;
            let host = self.host_investment_fee(id, funds);
            let (fee, damage) = if let Some(fee) = host {
                (fee, damage)
            } else if self.tool_trash(face, funds.cards) {
                (0, damage + self.trash_damage(face, true, triggered))
            } else {
                let left = self.purchase(face, true, false, funds)?;
                (funds.cash - left.cash, grip - left.cards)
            };
            if damage > grip {
                return None;
            }
            let value = self.removal_reward(face) + denial;
            Some((value - 35 * (before - funds.cash + fee) - 100 * damage).max(0))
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

    pub(super) fn remote_access_value(&self, entry: &str, bank: i64, grip: i64) -> i64 {
        let bank = bank + self.companion_bank(CompanionSpend::AfterSuccess);
        self.view
            .servers
            .iter()
            .filter(|s| s.id != entry && !s.ice.is_empty())
            .flat_map(|site| {
                site.root
                    .iter()
                    .filter_map(move |target| self.removal_value(site, target, bank, grip))
            })
            .max()
            .unwrap_or_default()
    }

    pub(super) fn other_root(&self) -> Option<usize> {
        let v = self.view;
        let run = v.run.as_ref()?;
        if !self.replaces_with_remote_access(run.source) {
            return None;
        }
        let bank = self.credits
            + run.credits
            + self.runner_accounts(self.server(&run.server)).ordinary
            + self.companion_bank(CompanionSpend::AfterSuccess);
        if let Some(card) = &v.accessing {
            if let Some(index) = v
                .offers
                .iter()
                .position(|a| a.kind == "ability" && rules(a).and_then(host_cost).is_some())
                && (self.trash_hits(true) > 0
                    || card
                        .id
                        .and_then(|id| self.trash_price(v.focus.as_ref().unwrap_or(card), id, true))
                        .is_some_and(|fee| fee > cost(&v.offers[index])))
            {
                return Some(index);
            }
            if self.trash_hits(true) <= self.hand.len() {
                // Delegate the actual decision to the normal paid-trash
                // policy. The target or available funds may have changed.
                return None;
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
