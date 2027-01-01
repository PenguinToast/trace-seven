//! An open agenda can carry damage and tags on access. Preparation, a
//! sacrifice and the post-run cleanup each have to fit in the same turn.
use super::economy::Income;
use super::*;
use trace7_rules::{
    Event,
    cards::{behavior::Damage, effects, preventable_damage},
    observation::Orientation,
};

#[derive(Default)]
struct Penalty {
    hits: [i64; 3],
    tags: i64,
}

#[derive(Default)]
pub(crate) struct AccessHits {
    /// Applied when the Runner accesses the faceup agenda, before victory.
    pub before: i64,
    /// Funded hits from the remaining roots. An immediate win skips these.
    pub later: i64,
}
impl AccessHits {
    pub fn total(&self) -> i64 {
        self.before + self.later
    }
}

fn open_agenda(site: &Server) -> Option<PrintId> {
    site.root.iter().find_map(|p| {
        p.id.filter(|id| {
            id.card().kind == Kind::Agenda && p.orientation != Some(Orientation::Facedown)
        })
    })
}

impl Seat<'_> {
    /// Damage on success resolves even when no agenda is accessed.
    /// Evaluate both a proposed rez and the active server with the same
    /// public prevention. No inference from facedown Corp cards here.
    pub(crate) fn hit_on_success(&self, prints: impl Iterator<Item = PrintId>) -> i64 {
        let mut hits = [0; 3];
        for e in prints.flat_map(|id| effects(id, Event::SuccessfulRun)) {
            if let Effect::Damage(kind, n) = e {
                hits[kind as usize] += i64::from(n);
            }
        }
        [Damage::Net, Damage::Core, Damage::Meat]
            .into_iter()
            .map(|kind| {
                let n = hits[kind as usize];
                if n == 0 {
                    0
                } else {
                    n - self.access_shield(kind, n)
                }
            })
            .sum()
    }

    pub(crate) fn success_hit(&self, site: &Server) -> i64 {
        if boundary::denies_success(site) {
            return 0;
        }
        self.hit_on_success(
            site.root
                .iter()
                .filter(|p| p.rezzed && !p.suppressed)
                .filter_map(Visible::print),
        )
    }

    fn faceup_cost(&self) -> Option<Penalty> {
        let mut cost = Penalty::default();
        for effect in effects(self.view.corp.active_identity?, Event::FaceupAgendaAccessed) {
            match effect {
                Effect::Damage(kind, n) => cost.hits[kind as usize] += i64::from(n),
                Effect::Tag(n) => cost.tags += i64::from(n),
                _ => (),
            }
        }
        (cost.tags > 0 || cost.hits != [0; 3]).then_some(cost)
    }

    /// Revealing a scoring plan is useful when the access penalty
    /// is real. A tag after a winning steal cannot buy another turn.
    pub(crate) fn disclose_agenda(&self) -> bool {
        let Some(target) = self.view.focus.as_ref() else {
            return false;
        };
        let Some(id) = target.print().filter(|p| p.card().kind == Kind::Agenda) else {
            return false;
        };
        let Some(cost) = self.faceup_cost() else {
            return false;
        };
        let r = &self.view.runner;
        let hit = [Damage::Net, Damage::Core, Damage::Meat]
            .into_iter()
            .map(|kind| {
                let n = cost.hits[kind as usize];
                n - self.access_shield(kind, n)
            })
            .sum::<i64>();
        let taxes = self.taxes_with_local(Default::default());
        if near_win(
            r,
            taxes.steal_points(id, AccessSite::Installed, target.suppressed),
        ) {
            return !self.flatline_blocked() && hit > r.hand_size as i64;
        }
        hit > 0 || cost.tags > 0 && self.tag_payoffs()
    }

    /// A previously exposed facedown agenda is remembered separately in
    /// seen_id or memory. Only the faceup root can trigger this penalty.
    pub(super) fn faceup_damage(&self, site: &Server) -> i64 {
        if open_agenda(site).is_none() {
            return 0;
        }
        self.root_hits(site, &mut 0, true).before
    }

    pub(super) fn faceup_tags(&self, site: &Server) -> i64 {
        open_agenda(site)
            .and_then(|_| self.faceup_cost())
            .map_or(0, |p| p.tags)
    }

    /// Spend the Corp's bank and the Runner's visible damage counters
    /// once. At a live steal the agenda's own access effects have resolved.
    pub(crate) fn root_hits(
        &self,
        site: &Server,
        bank: &mut i64,
        before_agenda: bool,
    ) -> AccessHits {
        self.known_hits(site, bank, before_agenda, false)
    }

    /// At arrival every known Archives trap is still ahead. The explicit
    /// access-order forecast resolves pile cards individually, so only
    /// reserve root hits there. Share protection across the whole breach.
    pub(crate) fn arrival_hits(&self, site: &Server, bank: &mut i64) -> AccessHits {
        self.known_hits(site, bank, true, site.id == "archives")
    }

    fn known_hits(
        &self,
        site: &Server,
        bank: &mut i64,
        before_agenda: bool,
        archives: bool,
    ) -> AccessHits {
        let mut first = [0; 3];
        if before_agenda
            && open_agenda(site).is_some()
            && let Some(p) = self.faceup_cost()
        {
            first = p.hits;
        }
        let mut all = first;
        for p in site.root.iter().filter(|p| p.rezzed && !p.suppressed) {
            if let Some(hit) = rules(p).and_then(Definition::rezzed_damage)
                && *bank >= i64::from(hit.credits)
            {
                all[hit.kind as usize] += i64::from(hit.amount);
                *bank -= i64::from(hit.credits);
            }
        }
        if archives {
            let mut removals: usize = self
                .runner_texts()
                .flat_map(|id| {
                    trace7_rules::cards::effects_on(id, Event::BeforeArchivesAccess, Some(0), None)
                })
                .filter_map(|effect| match effect {
                    Effect::OfferArchiveRemoval { limit, .. } => Some(usize::from(limit)),
                    _ => None,
                })
                .sum();
            for trap in self
                .view
                .corp
                .discard
                .iter()
                .filter_map(rules)
                .filter_map(|d| d.ambush(AccessSite::Archives))
            {
                if let Some(hit) = trap.affordable_damage(*bank, 0) {
                    if removals > 0 && hit > 0 {
                        removals -= 1;
                        continue;
                    }
                    all[trap.kind() as usize] += hit;
                    *bank -= i64::from(trap.cost);
                }
            }
        }
        let mut damage = AccessHits::default();
        for kind in [Damage::Net, Damage::Core, Damage::Meat] {
            let i = kind as usize;
            if all[i] > 0 {
                let cover = self.access_shield(kind, all[i]);
                let before = (first[i] - cover).max(0);
                damage.before += before;
                damage.later += all[i] - cover - before;
            }
        }
        damage
    }

    /// The Runner can take the agenda first. Only a payable winning
    /// steal avoids the rest of the breach. A hidden agenda remains a guess.
    pub(super) fn fatal_open_access(
        &self,
        site: &Server,
        mut bank: i64,
        grip: i64,
        funds: i64,
        clicks: i64,
        steal: bool,
    ) -> bool {
        if open_agenda(site).is_none()
            || self.flatline_blocked()
            || self.breach_reward(&site.id).is_some()
        {
            return false;
        }
        let damage = self.root_hits(site, &mut bank, true);
        if grip < damage.before {
            return true;
        }
        grip < damage.total()
            && !(steal
                && self.visible_win(site)
                && self.known_steal_cost(site).is_some_and(|price| {
                    price.cards <= grip && price.clicks <= clicks && price.credits <= funds
                }))
    }

    pub(crate) fn fatal_open_arrival(&self, site: &Server, grip: i64) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        if run.no_access || open_agenda(site).is_none() {
            return false;
        }
        self.success_budget(grip).is_some_and(|b| {
            self.fatal_open_access(
                site,
                self.view.corp.credits,
                b.funds.cards,
                b.funds.cash + b.funds.temporary,
                self.clicks,
                !run.no_steal,
            )
        })
    }

    // If the opposing registration is private, leave room for one
    // successful-run response, subject to the printed threat threshold.
    fn post_steal_reserve(&self, points: i64, grip: i64) -> i64 {
        let threat = self.view.corp.points.max(self.view.runner.points + points);
        preventable_damage()
            .iter()
            .filter_map(|&id| {
                let d = definition(id)?;
                let terms = d.timing.preventable_damage?;
                let (hit, armor) = self.damage_offer_hit(terms);
                (trace7_rules::play::PlayForecast::success_response(d, threat)
                    && self
                        .opponent
                        .is_none_or(|list| self.memory.knowledge.copies(Some(list), id) > 0)
                    && grip + armor < hit)
                    .then_some(i64::from(terms.credits))
            })
            .max()
            .unwrap_or(0)
    }

    pub(super) fn prepare_faceup_access(&self) -> Option<usize> {
        let v = self.view;
        if v.active.is_corp() || v.phase != "action" || v.run.is_some() || self.clicks <= 0 {
            return None;
        }
        let penalty = self.faceup_cost()?;
        let options = &v.offers;
        let basic = |kind| {
            options
                .iter()
                .position(|a| a.kind == kind && !a.early_answer)
        };
        if v.runner.tags > 0 && penalty.tags > 0 {
            return basic(OfferKind::RemoveTag).or_else(|| basic(OfferKind::Credit));
        }
        let hand = self.hand.len() as i64;
        for (i, a) in options
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == OfferKind::Run && !a.early_answer)
        {
            let site = self.server(a.server.as_deref()?);
            if !site.ice.is_empty() {
                continue;
            }
            let Some(root) = open_agenda(site) else {
                continue;
            };
            let prize = crate::prizes::prize(root, true)? as i64;
            let wins = near_win(&v.runner, prize);
            let must_contest = wins || near_win(&v.corp, prize);
            let fee = cost(a);
            let mut bank = v.corp.credits;
            let hits = self.root_hits(site, &mut bank, true);
            let terms = site
                .root
                .iter()
                .find(|p| p.id == Some(root) && !p.suppressed)
                .and_then(rules);
            let required = if wins { hits.before } else { hits.total() }
                + terms.map_or(0, prizes::steal_cards);
            if hand < required {
                return basic(OfferKind::Draw);
            }
            if let Some(d) = terms.filter(|d| self.steal_rig_shortfall(d) > 0) {
                if d.steal_requirement.trash_target().is_none() || !wins || self.clicks < 2 {
                    continue;
                }
                return options
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.kind == OfferKind::Play && !a.early_answer && !a.secondary)
                    .filter(|(_, a)| {
                        a.id.is_some_and(|id| {
                            id.card().kind == Kind::Program
                                && hand - 1 - self.install_core(id) >= required
                        })
                    })
                    .filter(|(_, a)| a.click_cost < self.clicks && cost(a) + fee <= self.credits)
                    .min_by_key(|(_, a)| cost(a))
                    .map(|(slot, _)| slot);
            }
            if must_contest {
                return Some(i);
            }
            if penalty.tags == 0 {
                continue;
            }
            let spare = self.clicks - 1 - penalty.tags;
            let clear = fee + self.view.runner.basic_remove_tag_cost() * penalty.tags;
            if spare < 0 {
                return basic(OfferKind::Draw).or_else(|| basic(OfferKind::Credit));
            }
            if spare > 0 && self.level == ARCHITECT {
                let reserve = clear + self.post_steal_reserve(prize, hand - required);
                if self.credits < reserve {
                    let payout = options
                        .iter()
                        .enumerate()
                        .filter_map(|(slot, a)| Some((slot, Income::from_offer(self, a)?)))
                        .filter(|(_, p)| {
                            p.clicks <= spare
                                && p.credits - p.cost > p.clicks
                                && hand - 1 + p.draw >= required
                        })
                        .max_by_key(|(_, p)| p.credits - p.cost);
                    if let Some((slot, p)) = payout
                        && self.credits + p.credits - p.cost >= reserve
                    {
                        return Some(slot);
                    }
                }
            }
            if self.credits < clear {
                return basic(OfferKind::Credit);
            }
            return Some(i);
        }
        None
    }
}
