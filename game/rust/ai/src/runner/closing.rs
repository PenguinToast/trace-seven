//! A possible game-ending steal and a block can be the same physical
//! card. Score the better prospect, without counting that card twice.
use super::*;
use crate::prizes::{combinations, prize};
mod access;
mod goals;
mod pairs;
mod visits;

pub(super) const PAYABLE_HIT: f64 = 1390.;

/// Only early receipts can fund the steal. Both early and end-of-run
/// receipts matter when deciding whether a speculative trip drains the bank.
#[derive(Clone, Copy, Default)]
pub(super) struct Receipts {
    pub bank: i64,
    pub tax: f64,
    pub success: i64,
    pub after_run: i64,
}

/// An ordinary breach and a possible win refer to the same sample. Keep
/// the eligible pool with its price so the race cannot buy the extra
/// accesses and then spend their price again to steal an agenda.
#[derive(Clone, Copy)]
pub(super) struct Sample {
    pool: Pool,
    pub reward: i64,
    pub possible: bool,
    pub hit: f64,
    /// A known, individually payable final steal is in every sample.
    /// This alone does not certify survival or resolution of the breach.
    pub includes_winner: bool,
    unclaimed: f64,
}

#[derive(Clone, Copy)]
enum Pile {
    Rd { seen: usize },
    Hq { size: usize, held: usize },
}

impl Pile {
    /// Conditional on missing every qualifying held card, the same
    /// width samples the rest of HQ, including other known misses.
    fn miss_held(self, width: usize, hits: usize) -> (Self, f64) {
        let Self::Hq { size, held } = self else {
            return (self, 1.);
        };
        let width = width.min(size);
        let hits = hits.min(held).min(size);
        if hits == 0 {
            return (self, 1.);
        }
        (
            Self::Hq {
                size: size - hits,
                held: held - hits,
            },
            combinations(size - hits, width) / combinations(size, width),
        )
    }

    fn including(self, width: usize, hits: usize, hidden: impl FnOnce(Self) -> f64) -> f64 {
        let (rest, miss) = self.miss_held(width, hits);
        if miss == 0. {
            1.
        } else {
            (1. - miss) + miss * hidden(rest)
        }
    }

    /// Condition on the one remote most likely to hold a payable prize.
    /// Conditioning on several independent reads could remove the same
    /// physical copy from the central pool more than once.
    fn central_hit(self, slots: usize, prizes: usize, width: usize, placed: Option<f64>) -> f64 {
        if prizes == 0 || slots < prizes {
            return 0.;
        }
        let Some(chance) = placed else {
            return self.hit(slots, prizes, width);
        };
        let remaining = slots - 1;
        (1. - chance) * self.hit(remaining, prizes.min(remaining), width)
            + chance * self.hit(remaining, prizes - 1, width)
    }

    fn hit(self, slots: usize, prizes: usize, width: usize) -> f64 {
        if slots == 0 || prizes == 0 || prizes > slots {
            return 0.;
        }
        let chance = |n: usize| {
            let n = n.min(slots);
            1. - combinations(slots - prizes, n) / combinations(slots, n)
        };
        match self {
            Self::Rd { seen } => chance(width.saturating_sub(seen)),
            Self::Hq { held: 0, .. } => chance(width),
            // A random HQ access can draw a known miss. Marginalize over
            // the number of accesses that actually sample the unseen pool.
            Self::Hq { size, held } => {
                let unknown = size.saturating_sub(held);
                (width.saturating_sub(held)..=width.min(unknown))
                    .map(|n| combinations(unknown, n) * combinations(held, width - n) * chance(n))
                    .sum::<f64>()
                    / combinations(size, width)
            }
        }
    }
}

pub(super) fn reserved_slots(seat: &Seat<'_>, server: &Server) -> usize {
    // Counts exclude faceup ice. A remembered facedown guard
    // belongs neither to those counts nor to the blind reserve.
    // Revealing its type cannot change the central pile size.
    let remembered = server
        .ice
        .iter()
        .filter(|p| p.id.is_none() && p.seen_id.is_some())
        .count();
    access::Reserve::on(seat, server).count() + remembered
}

impl Seat<'_> {
    /// Value a central sample at the price actually left after buying
    /// extra accesses. HQ samples without replacement within each run.
    /// R&D revisits the same prefix until a card moves or the pile shuffles.
    pub(super) fn central_sample(
        &self,
        site: &Server,
        quota: impl Into<ProjectedAccess>,
        via: Option<PrintId>,
        funds: super::access::Funding,
        clicks: i64,
    ) -> Option<Sample> {
        let quota = quota.into();
        if self.opponent.is_none() || quota.source == Access::Bottom {
            return None;
        }
        let rd = match site.id.as_str() {
            "rd" => true,
            "hq" => false,
            _ => return None,
        };
        self.sample_width(site, self.access_width(rd, quota, via), via, funds, clicks)
    }

    /// A breach visits every face-down card. A deliberate discard is
    /// weaker evidence than a random mill, but enough hidden cards can
    /// account for most of the remaining places to find a winning steal.
    pub(super) fn archive_reward(&self, site: &Server, breach: BreachEstimate<'_>) -> Option<i64> {
        let list = self.opponent?;
        let mut funds = breach.arrival?;
        if self.level != ARCHITECT {
            return None;
        }
        let corp = &self.view.corp;
        let hidden = corp.discard.iter().filter(|p| p.id.is_none()).count();
        let mills = self.memory.knowledge.unseen_mills().min(hidden);
        let discards = hidden > mills
            && corp.identity.is_some_and(|id| {
                list.values().map(|&n| usize::from(n)).sum::<usize>()
                    >= usize::from(id.card().min_size)
            });
        if mills == 0 && !discards {
            return None;
        }
        funds.cards += breach.drawn - self.known_access_damage(site);
        // Archives accesses the entire pile. A payable blind sample
        // must leave room for the traps still possible there, including
        // chosen discards. Never count a face-up trap twice.
        if !self.flatline_blocked() {
            let mut hits = Vec::new();
            for &id in list.keys().filter(|id| id.card().kind != Kind::Agenda) {
                let hit = self.single_access_damage(id, AccessSite::Archives, 0);
                if hit > 0 {
                    let copies = self.memory.knowledge.unlocated(list, id)?;
                    hits.extend(std::iter::repeat_n(hit, copies.min(hidden)));
                }
            }
            hits.sort_unstable_by(|a, b| b.cmp(a));
            funds.cards -= hits.into_iter().take(hidden).sum::<i64>();
        }
        let pool = self.funded_pool(site, funds, breach.clicks)?;
        let blind = Pile::Rd { seen: 0 };
        let random = (mills > 0 && mills <= pool.slots)
            .then(|| pool.value(blind, pool.payable, mills, pool.placed_payable));
        // Take the better of two overlapping estimates, never two payouts
        // from one purse. Discount the whole pile for the winning line so
        // a mixed pile cannot promote chosen discards to random mills.
        let win = discards.then(|| pool.archive_win(hidden)).flatten();
        random
            .into_iter()
            .chain(win)
            .reduce(f64::max)
            .map(|chance| (PAYABLE_HIT * chance).round() as i64)
    }

    /// A direct breach doesn't initiate a run. Use the same Archives
    /// sample without ice, run-only damage or successful-run income.
    pub(super) fn direct_archive_breach(&self, a: &Offer) -> Option<i64> {
        let ability = a.direct_ability()?;
        if self.view.phase != "action"
            || self.view.run.is_some()
            || a.click_cost != 0
            || cost(a) != 0
            || !matches!(ability.cost, Cost::TrashAndPay(0))
            || ability.extra.is_some()
            || !matches!(
                ability.effects(),
                [Effect::Breach {
                    server: trace7_rules::cards::Central::Archives,
                    ..
                }]
            )
        {
            return None;
        }
        let site = self.server("archives");
        if !site.root_slots().is_empty() {
            return None;
        }
        let breach = BreachEstimate {
            arrival: Some(super::access::Funding {
                cash: self.credits,
                cards: self.hand.len() as i64,
                ..Default::default()
            }),
            clicks: self.clicks,
            ..Default::default()
        };
        self.archive_reward(site, breach).map(route_rank)
    }

    fn funded_pool(
        &self,
        site: &Server,
        funds: super::access::Funding,
        clicks: i64,
    ) -> Option<Pool> {
        if !self.steal_window().may_steal(site.id == "archives") {
            return None;
        }
        // A partial opponent profile can identify a particular threat
        // without establishing the base rate of unknown prizes. Never
        // interpret omitted agendas as evidence of an empty pile.
        let printed = self
            .opponent?
            .iter()
            .map(|(id, n)| i64::from(id.card().points.unwrap_or_default()) * i64::from(*n))
            .sum::<i64>();
        if printed < self.view.corp.goal {
            return None;
        }
        self.prize_pool(site, funds.cash + funds.temporary, clicks, funds.cards)
    }

    fn sample_width(
        &self,
        site: &Server,
        width: i64,
        via: Option<PrintId>,
        funds: super::access::Funding,
        clicks: i64,
    ) -> Option<Sample> {
        let rd = site.id == "rd";
        let size = if rd {
            self.view.corp.deck.max(0) as usize
        } else {
            self.view.corp.hand_size
        };
        let width = size.min(width.max(0) as usize);
        if width == 0 {
            return None;
        }
        let k = &self.memory.knowledge;
        let bank = funds.cash + funds.temporary;
        let pool = self.funded_pool(site, funds, clicks)?;
        let mut known = k.known_hq().take(if rd { 0 } else { size }).count();
        let mut good = pool.held_payable;
        let mut winners = pool.held_wins;
        for id in k.rd_sample(if rd { width } else { 0 }) {
            known += 1;
            if id.card().kind == Kind::Agenda
                && self
                    .future_steal(site, id)
                    .is_some_and(|(cash, time, grip)| {
                        cash <= bank && time <= clicks && grip <= funds.cards
                    })
            {
                good += 1;
                winners += usize::from(
                    prize(id, false)
                        .is_some_and(|n| near_win(&self.view.runner, n as i64 - pool.point_tax)),
                );
            }
        }
        // Conditional on missing every known payable agenda, the draw
        // is from the remaining slots, which still include known misses.
        let (pile, miss, fresh) = if rd {
            (
                Pile::Rd { seen: known },
                f64::from(good == 0),
                (width - known) as f64,
            )
        } else {
            let (rest, miss) = Pile::Hq { size, held: known }.miss_held(width, good);
            (rest, miss, (width * (size - known)) as f64 / size as f64)
        };
        // Expected non-steals add across draws even though the chance
        // of at least one steal does not. In HQ each known card gets
        // the same sampling probability as each other hand slot.
        let known_paid = if rd {
            good as f64
        } else {
            (width * good) as f64 / size as f64
        };
        let unclaimed = if Self::free_run_trash(via).is_some() {
            let hidden = if rd {
                Pile::Rd { seen: 0 }
            } else {
                Pile::Hq {
                    size: size - known,
                    held: 0,
                }
            };
            let one = if fresh == 0. {
                0.
            } else {
                pool.value(hidden, pool.payable, 1, pool.placed_payable)
            };
            (width as f64 - known_paid - one * fresh).max(0.)
        } else {
            0.
        };
        if miss == 0. {
            return Some(Sample {
                pool,
                reward: 10 * self.known_agenda_reward(),
                possible: true,
                hit: 1.,
                includes_winner: winners > if rd { 0 } else { size - width },
                unclaimed,
            });
        }
        let prob = 1. - miss * (1. - pool.value(pile, pool.payable, width, pool.placed_payable));
        // A fresh non-prize gives information or a removal opportunity.
        // Closing pressure separately accounts for an imminent win.
        let info = if rd { 125. } else { 100. } * fresh.sqrt();
        Some(Sample {
            pool,
            reward: (PAYABLE_HIT * prob + (1. - prob) * info).round() as i64,
            possible: prob > 0.,
            hit: prob,
            includes_winner: false,
            unclaimed,
        })
    }

    /// Compare both orders before a payment closes a wider breach.
    /// Reserve the actual clear, including its live click. An income
    /// or refund received later cannot fund this attack or its steals.
    pub(super) fn breach_before_clear(&self, clear: usize, bids: &[i64]) -> Option<usize> {
        let r = &self.view.runner;
        if self.clicks < 2 || r.tags != 1 || r.tagged_with(0) {
            return None;
        }
        let offers = &self.view.offers;
        let a = &offers[clear];
        let (cash, extra, draw) = if a.kind == OfferKind::RemoveTag {
            (-cost(a), 0, 0)
        } else if a.kind == OfferKind::Ability && a.direct_ability()?.requirement.is_none() {
            if let Some(q) = tags::relief(a) {
                (q.cash, 0, q.cards)
            } else {
                let (gain, _) = tags::click_refund(a.direct_ability()?).filter(|x| x.1 > 0)?;
                (0, gain, 0)
            }
        } else {
            return None;
        };
        let bonus = self.tagged_access_bonus();
        if bonus == 0 || self.after_success_tagged_hit(r.tags) > 0 {
            return None;
        }
        let refund: i64 = self
            .rig()
            .filter(|p| !p.suppressed)
            .map(|p| routes::gain_on(p.id, trace7_rules::cards::Event::RunnerRemovedTag))
            .sum();
        // The earlier action displaces a purchase or refill. The urgency
        // of clearing cannot itself justify a weaker use of that click.
        let ready = |o: &Offer| !o.secondary && !o.early_answer && !o.play_warning;
        let alternative = offers
            .iter()
            .zip(bids)
            .filter_map(|(o, &bid)| {
                (ready(o)
                    && matches!(
                        o.kind,
                        OfferKind::Draw | OfferKind::Credit | OfferKind::Play
                    )
                    && cost(o) <= self.credits + cash + refund
                    && action_clicks(o) <= self.clicks - action_clicks(a) + extra)
                    .then_some(bid)
            })
            .max()
            .unwrap_or(0);
        offers
            .iter()
            .enumerate()
            .filter_map(|(i, run)| {
                let name = run.server.as_deref()?;
                if run.kind != OfferKind::Run
                    || !ready(run)
                    || bids[i] < alternative
                    || !matches!(name, "hq" | "rd")
                {
                    return None;
                }
                let mut result = None;
                let score = self.quote_offer(run, name, 0, Launch::Now, Some(&mut result));
                let visit = result?;
                let w = visit.wallet;
                let clicks = w.clicks - action_clicks(a);
                if !visit.certain
                    || !visit.succeeds
                    || visit.site != name
                    || visit.replacement.is_some()
                    || w.tags != 1
                    || clicks < 0
                    || w.cash < cost(a)
                    || a.card.as_ref().is_some_and(|uid| visit.spent.contains(uid))
                    || self.central_loss(name, w.grip, w.corp, true).is_some()
                {
                    return None;
                }
                let site = self.server(name);
                let mut funds = super::access::Funding {
                    cash: w.cash - cost(a),
                    cards: w.grip,
                    temporary: visit.temporary,
                    ..Default::default()
                };
                let quota = visit.access?;
                let wide = self.central_sample(site, quota, None, funds, clicks)?;
                let mut narrow = self.central_quota(name == "rd", false);
                narrow.cards -= i64::from(bonus);
                funds.cash = w.cash + cash + refund;
                funds.cards += draw;
                let early = self.sample_width(
                    site,
                    narrow
                        .width(self.source_access(quota.source, None))
                        .min(quota.limit),
                    None,
                    funds,
                    clicks + extra,
                )?;
                (wide.hit > early.hit
                    && wide.pool.wins >= early.pool.wins
                    && score >= early.reward
                    && score > 0)
                    .then_some((score, i))
            })
            .max()
            .map(|(_, i)| i)
    }

    /// Does this run give free trash choices, and only on the first HQ card?
    pub(crate) fn free_run_trash(via: Option<PrintId>) -> Option<bool> {
        via.and_then(definition).and_then(|d| {
            d.modifiers.iter().find_map(|m| match *m {
                Modifier::FreeAccessTrash { first_hq } => Some(first_hq),
                _ => None,
            })
        })
    }

    /// An event that trashes otherwise untrashable cards can empty a
    /// small HQ or replace a stale R&D prefix for the following click.
    /// Count only accessible pile cards. A steal already earns its own
    /// bid, and a first-HQ permission cannot remove the whole hand.
    pub(super) fn removal_breach(
        &self,
        site: &Server,
        quota: ProjectedAccess,
        via: Option<PrintId>,
        clicks: i64,
        sample: Option<Sample>,
    ) -> i64 {
        let Some(first) = Self::free_run_trash(via) else {
            return 0;
        };
        let rd = site.id == "rd";
        if rd && first || !rd && site.id != "hq" || quota.source == Access::Bottom {
            return 0;
        }
        let size = if rd {
            self.view.corp.deck
        } else {
            self.view.corp.hand_size as i64
        };
        let width = self.access_width(rd, quota, via).min(size);
        let count = if first { width.min(1) } else { width };
        if count <= 0 {
            return 0;
        }
        let misses = count as f64 * sample.map_or(0.8, |s| s.unclaimed / width as f64);
        let rate = if !rd {
            190.
        } else if clicks > 0 && site.ice.is_empty() {
            210.
        } else {
            95.
        };
        (rate * misses).round() as i64
    }

    /// Covering all of HQ can deny a scoring window before an agenda
    /// moves behind a remote defense. Only pay for that window once.
    /// Use the funded sample, not printed width or hypothetical credits.
    pub(super) fn hq_denial(
        &self,
        site: &Server,
        quota: impl Into<ProjectedAccess>,
        via: Option<PrintId>,
        funds: super::access::Funding,
        clicks: i64,
        sample: Option<Sample>,
    ) -> i64 {
        let quota = quota.into();
        let size = self.view.corp.hand_size;
        if site.id != "hq"
            || size < 2
            || quota.source == Access::Bottom
            || self.access_width(false, quota, via) < size as i64
            || !self.steal_window().may_steal(false)
            || sample.is_none()
                && self.memory.runs.repeated(
                    self.view,
                    "hq",
                    self.level,
                    self.opponent.is_some(),
                    false,
                )
        {
            return 0;
        }
        let hit = sample.map(|s| s.hit).unwrap_or_else(|| {
            // A fragment can identify costs, but cannot establish
            // density. Discount the ordinary prior by known misses.
            let affordable = |id| {
                self.future_steal(site, id)
                    .is_some_and(|(cash, time, grip)| {
                        cash <= funds.cash + funds.temporary
                            && time <= clicks
                            && grip <= funds.cards
                    })
            };
            let known = || self.memory.knowledge.known_hq().take(size);
            if known().any(|id| id.card().kind == Kind::Agenda && affordable(id)) {
                return 1.;
            }
            let unknown = size - known().count();
            let mut total = 0;
            let mut paid = 0;
            for (&id, &n) in self.opponent.into_iter().flatten() {
                if id.card().kind == Kind::Agenda {
                    total += usize::from(n);
                    if affordable(id) {
                        paid += usize::from(n);
                    }
                }
            }
            let chance = if total > 0 {
                0.20 * paid as f64 / total as f64
            } else if prizes::SiteTax::forecast(site, self.view.corp.credits)
                != prizes::SiteTax::default()
            {
                // With no candidate print, do not assume an additional
                // payment or title restriction can be cleared.
                0.
            } else {
                0.20
            };
            1. - (1. - chance).powi(unknown as i32)
        });
        // Only some agendas can be converted into a secure score next
        // turn. Discount the ordinary hit value for that uncertainty.
        (0.4 * PAYABLE_HIT * hit).round() as i64
    }

    /// When we already intend to attack a central, check whether
    /// spending some spare clicks first opens a known winning steal.
    /// A hidden guard or a narrow HQ sample rules out a guaranteed
    /// finish, but arriving without the steal cost rules out even a hit.
    pub(crate) fn prepare_known_steal(&self, index: usize) -> Option<usize> {
        let v = self.view;
        let run = &v.offers[index];
        if run.kind != OfferKind::Run || self.clicks < run.click_cost.max(1) {
            return None;
        }
        let name = run.server.as_deref()?;
        if !matches!(name, "rd" | "hq") || self.breach_reward(name).is_some() {
            return None;
        }
        let site = self.server(name);
        let rd = name == "rd";
        let width = self.access_width(rd, Access::None, None).max(0) as usize;
        if width == 0 || self.changes_known_pile(site, None) {
            return None;
        }
        let k = &self.memory.knowledge;
        // A wide retry may reach the same contested agenda deeper
        // than the top card, even with a non-agenda in front of it.
        let contested = rd
            && k.rd_sample(width)
                .any(|id| id.card().kind == Kind::Agenda && self.pile_steal_bid(id) > 0);
        if !contested && self.clicks == run.click_cost.max(1) {
            return None;
        }
        let costs: Vec<_> = k
            .rd_sample(if rd { width } else { 0 })
            .chain(k.known_hq().filter(|_| !rd))
            .filter(|&id| prize(id, false).is_some_and(|n| near_win(&v.runner, n as i64)))
            .filter_map(|id| self.future_steal(site, id))
            .collect();
        if costs.is_empty() {
            return None;
        }
        let pick = |kind| v.offers.iter().position(|a| a.kind == kind && !a.secondary);
        let draw = pick(OfferKind::Draw);
        let credit = pick(OfferKind::Credit);
        let left = self.clicks - run.click_cost.max(1);
        for setup in 0..=left.min(3) {
            for cards in (0..=setup).rev() {
                let money = setup - cards;
                if cards > 0 && (draw.is_none() || self.available_draws(cards) < cards)
                    || money > 0 && credit.is_none()
                {
                    continue;
                }
                let cash = self.credits - cost(run) + money;
                let toll = self.server_tolls(name, cash, left - setup);
                let entry = routes::Entry {
                    cash: cash - toll.credits,
                    clicks: left - setup - toll.clicks,
                    event: None,
                    setup: Default::default(),
                    pending_install: false,
                };
                if entry.cash < 0 || entry.clicks < 0 {
                    continue;
                }
                let bank = entry.cash + self.runner_accounts(site).ordinary + v.corp.bad_pub;
                let grip = self.hand.len() as i64 + self.available_draws(cards);
                let Some(path) =
                    self.approach_cost(name, site.ice.iter(), bank, grip, 0, Some(entry))
                else {
                    continue;
                };
                if setup == 0
                    && contested
                    && self.available_draws(1) > 0
                    && self.exposed_on_miss(path.grip, path.clicks)
                    && !self
                        .known_rd_points(
                            site,
                            Access::None,
                            None,
                            path.credits,
                            path.clicks,
                            path.grip,
                        )
                        .is_some_and(|points| near_win(&v.runner, points))
                {
                    return draw;
                }
                if costs.iter().any(|&(fee, time, hit)| {
                    fee <= path.credits + self.successful_run_income(name)
                        && time <= path.clicks
                        && hit + self.scored_run_hit() <= path.grip
                }) {
                    return if setup == 0 {
                        None
                    } else if cards > 0 {
                        draw
                    } else {
                        credit
                    };
                }
            }
        }
        None
    }

    /// A future multiaccess event or a separate run ability can justify
    /// drawing instead of paying for a single risky access this turn.
    fn wider_breach_available(&self) -> bool {
        let wider = |d: &Definition| {
            d.play_runs()
                .chain(d.run_abilities().map(|(_, step)| step))
                .any(|step| step.run.extra_access != Access::None)
                || d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::FirstBreachHq(_) | Modifier::ExtraBreach(..)))
        };
        self.hand
            .iter()
            .chain(self.rig())
            .filter_map(rules)
            .any(wider)
            || self.remaining_stack().is_some_and(|stack| {
                stack
                    .into_iter()
                    .any(|(id, n)| n > 0 && definition(id).is_some_and(wider))
            })
    }

    /// Resolution and opening estimates use the same public access count.
    pub(crate) fn access_width(
        &self,
        rd: bool,
        access: impl Into<ProjectedAccess>,
        via: Option<PrintId>,
    ) -> i64 {
        let quota = access.into();
        self.central_quota(rd, false)
            .width(self.source_access(quota.source, via))
            .min(quota.limit)
    }

    /// Before launch use the best available copy. During play only the
    /// actual public initiator can contribute its virus counters.
    pub(super) fn source_access(&self, access: Access, via: Option<PrintId>) -> i64 {
        let run = self.view.run.as_ref();
        let viruses = if access == Access::Virus {
            if let Some(n) = run.filter(|r| r.source == via).and_then(|r| r.virus_access) {
                return n as i64;
            }
            self.rig()
                .filter(|p| {
                    !p.suppressed
                        && p.id == via
                        && run.is_none_or(|r| r.source_handle.as_ref() == Some(&p.uid))
                })
                .map(|p| self.counted_viruses(p, false))
                .max()
                .unwrap_or_default()
        } else {
            0
        };
        access.count(self.projected_memory().unused(), viruses)
    }

    pub(super) fn installed_multiaccess(&self, rd: bool, first_hq: bool) -> i64 {
        self.breach_bonus(if rd { "rd" } else { "hq" }, first_hq)
    }

    pub(crate) fn first_hq_bonus(&self) -> bool {
        self.breach_bonus("hq", true) > self.breach_bonus("hq", false)
    }

    /// Test a payable, immediate alternative before tying up a turn
    /// or more in an engine. Leave the ordinary response, installation
    /// and funding plans alone when the access is unsafe or already seen.
    pub(crate) fn contest_before_income(&self, choice: usize) -> Option<usize> {
        let v = self.view;
        if self.level != ARCHITECT
            || self.opponent.is_none()
            || v.run.is_some()
            || v.phase != "action"
            || v.active.is_corp()
            || !(near_win(&v.runner, 2) || near_win(&v.corp, 3))
            || self.income_payback(&v.offers[choice])? <= self.clicks
        {
            return None;
        }
        let m = &self.memory.knowledge;
        v.offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.kind != OfferKind::Run || a.early_answer {
                    return None;
                }
                let name = a.server.as_deref()?;
                let site = self.server(name);
                if self.memory.runs.reached_server(name) || self.breach_reward(name).is_some() {
                    return None;
                }
                if matches!(name, "rd" | "hq") {
                    if !site.ice.is_empty()
                        || !site.root_slots().is_empty()
                        || self.can_remove_prize(site, None)
                    {
                        return None;
                    }
                    let grip = self.hand.len() as i64 - self.entry_damage(site)
                        + self.access_cover(name, 0);
                    let cash = self.credits - cost(a);
                    if self.central_danger(name, grip).is_some()
                        || self.response_risk(grip, cash, self.steal_threat())
                    {
                        return None;
                    }
                    let pool =
                        self.prize_pool(site, cash, self.clicks - a.click_cost.max(1), grip)?;
                    let rd = name == "rd";
                    let (pile, size) = if rd {
                        (
                            Pile::Rd {
                                seen: m
                                    .rd_sample(
                                        self.access_width(rd, Access::None, None).max(0) as usize
                                    )
                                    .count(),
                            },
                            v.corp.deck.max(0) as usize,
                        )
                    } else {
                        (
                            Pile::Hq {
                                size: v.corp.hand_size,
                                held: m.known_hq().count(),
                            },
                            v.corp.hand_size,
                        )
                    };
                    let width = self.access_width(rd, Access::None, None).max(0) as usize;
                    if pool.win(pile, width.min(size)) < 0.1 {
                        return None;
                    }
                } else if name == "archives" || self.score_window(site).wins < 0.35 {
                    return None;
                }
                let bid = self.rank(a);
                (bid >= if matches!(name, "rd" | "hq") { 30 } else { 80 }).then_some((bid, i))
            })
            .max()
            .map(|(_, i)| i)
    }

    pub(super) fn hq_win_density(&self, site: &Server) -> f64 {
        // At setup time we are deciding whether it is worth raising the
        // money. Test affordability only after quoting the proposed route.
        self.payable_hq_density(|| self.eligible_prizes(site, None))
    }

    /// Expected winning draws use the cash and time actually left at access.
    /// Do not apply known HQ or R&D prints to a second unknown slot.
    fn payable_hq_density(&self, pool: impl FnOnce() -> Option<Pool>) -> f64 {
        let v = self.view;
        if self.opponent.is_none()
            || v.corp.hand_size == 0
            || v.corp.deck == 0
            || !near_win(&v.runner, 3)
        {
            return 0.;
        }
        let hq = Pile::Hq {
            size: v.corp.hand_size,
            held: self.memory.knowledge.known_hq().count(),
        };
        pool().map_or(0., |p| p.win(hq, 1))
    }

    /// A run and its HQ density premium spend the same credits, clicks
    /// and cards. Build one eligible prize pool for this particular path.
    pub(super) fn access_pressure(
        &self,
        site: &Server,
        access: ProjectedAccess,
        via: Option<PrintId>,
        after: &Approach,
        income: Receipts,
        sample: Option<Sample>,
    ) -> f64 {
        let prizes = OnceCell::new();
        if let Some(current) = sample {
            let _ = prizes.set(Some(current.pool));
        }
        let pool = || {
            *prizes.get_or_init(|| {
                self.prize_pool(
                    site,
                    after.credits + income.success,
                    after.clicks,
                    after.grip,
                )
            })
        };
        let pressure = self.pressure_for(site, access, via, after, income, pool);
        if site.id == "hq"
            && !self.can_remove_prize(site, via)
            && self.known_steal_cost(site).is_none()
        {
            pressure + 24. * (self.payable_hq_density(pool) - 0.25).max(0.)
        } else {
            pressure
        }
    }

    #[cfg(test)]
    pub(super) fn closing_pressure(
        &self,
        site: &Server,
        access: Access,
        via: Option<PrintId>,
        after: &Approach,
        income: Receipts,
    ) -> f64 {
        self.pressure_for(site, access.into(), via, after, income, || {
            self.prize_pool(
                site,
                after.credits + income.success,
                after.clicks,
                after.grip,
            )
        })
    }

    fn pressure_for(
        &self,
        site: &Server,
        access: ProjectedAccess,
        via: Option<PrintId>,
        after: &Approach,
        income: Receipts,
        pool: impl FnOnce() -> Option<Pool>,
    ) -> f64 {
        let v = self.view;
        let name = site.id.as_str();
        if (!near_win(&v.runner, 3) && !near_win(&v.corp, 3)) || access.source == Access::Bottom {
            return 0.;
        }
        let memory = &self.memory.knowledge;
        let held = memory.known_hq().count();
        let rd = name == "rd";
        let size = if rd {
            v.corp.deck.max(0) as usize
        } else {
            v.corp.hand_size
        };
        let spent = after.pool_spent(income.bank);
        let permanent = income.bank - spent + income.success;
        let mut source = self.source_access(access.source, via);
        for p in self.rig().filter(|p| !p.suppressed) {
            if rules(p).is_some_and(|d| {
                d.ai.iter().any(|h| {
                    matches!(
                        h,
                        Hint::Optional(trace7_rules::cards::ai::Optional::TagForAccess)
                    )
                })
            }) && self.can_clear_tag_after(after.clicks, permanent - self.steal_taxes(site).pool)
            {
                source += 1;
            }
        }
        let width = self
            .central_quota(rd, false)
            .width(source)
            .min(access.limit);
        let width = size.min(width.max(0) as usize);
        if width == 0 {
            return 0.;
        }
        let pile = if rd {
            Pile::Rd {
                seen: memory.rd_sample(width).count(),
            }
        } else {
            Pile::Hq { size, held }
        };
        let Some(pool) = pool() else {
            return 0.;
        };
        if self.can_remove_prize(site, via) {
            return 0.;
        }
        let race =
            if near_win(&v.corp, 3) && near_win(&v.runner, 3) && pool.wins + pool.held_wins > 0 {
                40. * self.central_race(site, pile, pool, width, after, income.success)
            } else {
                0.
            };
        // The HQ pool already includes the chance of revisiting
        // every known miss. An earlier breach does not rule out a
        // distinct payable win or block on this crossing.
        if name != "hq" && self.memory.runs.repeated(v, name, self.level, true, false) {
            return race;
        }
        let win = pool.win(pile, width);
        let block = pile.including(width, pool.held_blocks, |rest| {
            pool.value(rest, pool.blocks, width, pool.placed_block)
        });
        if win == 0.
            && v.servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| p.counters.advancement > 0 && self.unknown_prize(p))
        {
            return race;
        }
        let remaining = permanent + income.after_run;
        if block == 0.
            && width == 1
            && (remaining < self.credits || after.grip < 3)
            && self.wider_breach_available()
        {
            return race;
        }
        race + 12.5 * win.max(0.6 * block) + win * (0.6 * income.tax).clamp(0., 3.)
    }

    /// A central can win the race even before the last click. Reserve
    /// the specific would-be Corp winner in each scoring scenario.
    /// A known root is already out of the pool. A hidden one consumes
    /// a winning out only if the Runner can pay for that print here.
    fn central_race(
        &self,
        site: &Server,
        pile: Pile,
        pool: Pool,
        width: usize,
        after: &Approach,
        success: i64,
    ) -> f64 {
        let v = self.view;
        let cash = after.credits + success;
        let chance = |slots, wins| {
            pile.including(width, pool.held_wins, |rest| rest.hit(slots, wins, width))
        };
        let overlap = |id: PrintId| {
            near_win(&v.corp, i64::from(id.card().points.unwrap_or_default()))
                && prize(id, false)
                    .is_some_and(|points| near_win(&v.runner, points as i64 - pool.point_tax))
                && self
                    .future_steal(site, id)
                    .is_some_and(|(fee, clicks, cards)| {
                        fee <= cash && clicks <= after.clicks && cards <= after.grip
                    })
        };
        v.servers
            .iter()
            .filter(|room| {
                !matches!(room.id.as_str(), "hq" | "rd" | "archives")
                    && !room.root_slots().is_empty()
            })
            .map(|room| {
                if room.root_contents().any(|p| {
                    p.print()
                        .or_else(|| self.memory.knowledge.known_root(&p.uid))
                        .is_some_and(|id| id.card().kind == Kind::Agenda)
                }) {
                    return self.score_window(room).wins * chance(pool.slots, pool.wins);
                }
                let Some(read) = self.remote_forecast(room) else {
                    return 0.;
                };
                let shared = read
                    .candidates()
                    .filter(|(id, _)| overlap(*id))
                    .map(|(_, ready)| ready)
                    .sum::<f64>();
                let slots = pool.slots.saturating_sub(1);
                shared * chance(slots, pool.wins.saturating_sub(1))
                    + (read.window.wins - shared).max(0.) * chance(slots, pool.wins)
            })
            .fold(0., f64::max)
    }

    fn prize_pool(&self, site: &Server, cash: i64, clicks: i64, grip: i64) -> Option<Pool> {
        self.eligible_prizes(site, Some((cash, clicks, grip)))
    }

    fn eligible_prizes(&self, site: &Server, budget: Option<(i64, i64, i64)>) -> Option<Pool> {
        self.opponent?;
        let price = || self.price_prizes(site, budget);
        let Some(slot) = self.view.servers.iter().position(|s| std::ptr::eq(s, site)) else {
            return price();
        };
        self.estimates
            .runner_prices
            .prizes
            .get_or_price((slot, budget), price)
    }

    fn price_prizes(&self, site: &Server, budget: Option<(i64, i64, i64)>) -> Option<Pool> {
        let list = self.opponent?;
        let v = self.view;
        let memory = &self.memory.knowledge;
        let held = memory.known_hq().count();
        let mut slots = 0;
        let mut wins = 0;
        let mut blocks = 0;
        let mut agendas = 0;
        let mut payable = 0;
        let mut hidden_payable = 0;
        let mut hidden_agendas = 0;
        let mut hidden_wins = 0;
        let mut hidden_blocks = 0;
        let point_tax = self.steal_taxes(site).points;
        let mut held_payable = 0;
        let mut held_wins = 0;
        let mut held_blocks = 0;
        let archives = site.id == "archives";
        let wins_here =
            |id| prize(id, archives).is_some_and(|n| near_win(&v.runner, n as i64 - point_tax));
        let affordable = |id| {
            budget.is_none_or(|(cash, clicks, grip)| {
                self.future_steal(site, id)
                    .is_some_and(|(price, action, cards)| {
                        price <= cash
                            && action <= clicks
                            && cards <= grip
                            && (!archives
                                || wins_here(id)
                                || self.flatline_blocked()
                                || self.theft_hit(
                                    id,
                                    true,
                                    &mut (clicks - action),
                                    &mut (cash - price),
                                ) <= grip - cards)
                    })
            })
        };
        let blocks_here =
            |id: PrintId| near_win(&v.corp, i64::from(id.card().points.unwrap_or_default()));
        if site.id == "hq" {
            for id in memory.known_hq().take(v.corp.hand_size) {
                if id.card().kind == Kind::Agenda && affordable(id) {
                    held_payable += 1;
                    held_wins += usize::from(wins_here(id));
                    held_blocks += usize::from(blocks_here(id));
                }
            }
        }
        for &id in list.keys() {
            let count = memory.unlocated(list, id)?;
            slots += count;
            if count == 0 || id.card().kind != Kind::Agenda {
                continue;
            }
            agendas += count;
            let hidden = !id.card().has_subtype("public");
            if hidden {
                hidden_agendas += count;
            }
            if !affordable(id) {
                continue;
            }
            payable += count;
            if hidden {
                hidden_payable += count;
            }
            if wins_here(id) {
                wins += count;
                if hidden {
                    hidden_wins += count;
                }
            }
            if blocks_here(id) {
                blocks += count;
                if hidden {
                    hidden_blocks += count;
                }
            }
        }

        // Face-down ice and additional root slots cannot contain agendas.
        let mut placement: Option<f64> = None;
        for server in &v.servers {
            slots = slots.checked_sub(reserved_slots(self, server))?;
            if self.hidden_prize_slot(server) {
                let agenda = self.remote_forecast(server).map_or(0., |f| f.agenda);
                placement = Some(placement.unwrap_or_default().max(agenda));
            }
        }
        if slots + held + memory.rd_sample(usize::MAX).count()
            < v.corp.deck.max(0) as usize + v.corp.hand_size
        {
            return None;
        }
        let placed =
            |count: usize| placement.map(|p| p * count as f64 / hidden_agendas.max(1) as f64);
        Some(Pool {
            agendas,
            payable,
            placed_payable: placed(hidden_payable),
            placement,
            pile_odds: {
                let (hq, rd) = memory.central_odds(
                    v,
                    list,
                    slots.saturating_sub(usize::from(placement.is_some())),
                    agendas as f64 - placement.unwrap_or_default(),
                );
                if site.id == "hq" { hq } else { rd }
            },
            slots,
            wins,
            blocks,
            held_payable,
            held_wins,
            held_blocks,
            point_tax,
            placed_win: placed(hidden_wins),
            placed_block: placed(hidden_blocks),
            hidden_win_share: hidden_wins as f64 / hidden_agendas.max(1) as f64,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pool {
    agendas: usize,
    payable: usize,
    placed_payable: Option<f64>,
    placement: Option<f64>,
    pile_odds: f64,
    slots: usize,
    wins: usize,
    blocks: usize,
    held_payable: usize,
    held_wins: usize,
    held_blocks: usize,
    point_tax: i64,
    placed_win: Option<f64>,
    placed_block: Option<f64>,
    hidden_win_share: f64,
}

impl Pool {
    /// The Corp can deliberately discard misses. Keep the ordinary
    /// scouting value unless a breach covers more candidate slots than
    /// all other locations combined, or the winners cannot all fit there.
    fn archive_win(mut self, hidden: usize) -> Option<f64> {
        let elsewhere = self.slots.checked_sub(hidden)?;
        if self.wins == 0 || (hidden <= elsewhere && self.wins <= elsewhere) {
            return None;
        }
        self.pile_odds *= crate::knowledge::DISCARD_ODDS;
        Some(self.win(Pile::Rd { seen: 0 }, hidden))
    }

    fn win(&self, pile: Pile, width: usize) -> f64 {
        pile.including(width, self.held_wins, |rest| {
            self.value(rest, self.wins, width, self.placed_win)
        })
    }

    /// Keep the exact probability of drawing only known misses. The
    /// defense read applies to the remaining hands and cannot change
    /// a forced outcome when every unlocated card must be in HQ.
    fn value(&self, pile: Pile, prizes: usize, width: usize, placed: Option<f64>) -> f64 {
        let chance = pile.central_hit(self.slots, prizes, width, placed);
        if self.pile_odds == 1. || chance == 0. {
            return chance;
        }
        let Pile::Hq { size, held } = pile else {
            let any = pile.central_hit(self.slots, self.agendas, width, self.placement);
            return chance * crate::knowledge::likelihood(any, self.pile_odds);
        };
        if self.agendas >= self.slots || self.slots <= size.saturating_sub(held) {
            return chance;
        }
        let fresh = if held == 0 || width > held {
            1.
        } else {
            1. - combinations(held, width) / combinations(size, width)
        };
        // Guarding HQ suggests an agenda, without saying which print
        // is there. Preserve the share that pays or wins at access.
        let any = pile.central_hit(self.slots, self.agendas, width, self.placement);
        let estimate = (any / fresh).min(1.);
        chance * crate::knowledge::likelihood(estimate, self.pile_odds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    fn card(name: &str) -> Seen {
        Seen {
            uid: name.into(),
            id: Some(id(name).unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn a_confirmed_winner_in_hq_counts_only_if_the_approach_keeps_its_steal_payment() {
        use trace7_rules::observation::HqChange;
        let mut v = position(Runner, "action");
        v.runner.points = 4;
        v.corp.hand_size = 5;
        v.corp.deck = 8;
        let site = Server {
            id: "hq".into(),
            ..Default::default()
        };
        v.servers.push(site.clone());
        let seen = id("obokata_protocol").unwrap();
        v.hq_changes.count = 1;
        v.hq_changes
            .recent
            .push((v.corp_draws, HqChange::Seen(seen)));
        let list = List::from([(seen, 1), (id("hedge_fund").unwrap(), 12)]);
        let mut m = Memory::default();
        m.knowledge.observe(&v, ARCHITECT, true);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let s = Seat::new(&v, &m, ctx);
        let chance = |grip| {
            s.prize_pool(&site, 0, 1, grip)
                .unwrap()
                .win(Pile::Hq { size: 5, held: 1 }, 2)
        };
        assert_eq!(chance(3), 0.);
        assert!((chance(4) - 2. / 5.).abs() < 1e-12);
    }

    #[test]
    fn prepare_for_a_known_winning_hit_even_without_a_guaranteed_hq_sample() {
        use trace7_rules::observation::HqChange;
        let mut v = position(Runner, "action");
        v.runner.points = 4;
        v.runner.clicks = 3;
        v.runner.deck = 6;
        v.corp.hand_size = 4;
        v.hand = (0..3).map(|_| Seen::default()).collect();
        v.servers.push(Server {
            id: "hq".into(),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                kind: OfferKind::Run,
                server: Some("hq".into()),
                click_cost: 1,
                ..Default::default()
            },
            Offer {
                kind: OfferKind::Draw,
                ..Default::default()
            },
        ];
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            ..Default::default()
        };
        let mut m = Memory::default();
        let seen = id("obokata_protocol").unwrap();
        v.hq_changes.count = 1;
        v.hq_changes
            .recent
            .push((v.corp_draws, HqChange::Seen(seen)));
        m.knowledge.observe(&v, ARCHITECT, true);
        assert_eq!(Seat::new(&v, &m, ctx).prepare_known_steal(0), Some(1));
        v.hand.push(Seen::default());
        assert_eq!(Seat::new(&v, &m, ctx).prepare_known_steal(0), None);
        let mut hit = card("house_of_knives");
        hit.counters.agenda = 1;
        v.corp.scored.push(hit);
        assert_eq!(Seat::new(&v, &m, ctx).prepare_known_steal(0), Some(1));
        v.runner.clicks = 1;
        assert_eq!(Seat::new(&v, &m, ctx).prepare_known_steal(0), None);
    }

    #[test]
    fn choosing_nonagendas_out_of_hq_and_scoring_the_surplus_reverse_the_central_read() {
        use crate::tests::pilot::{deck, registered};
        let list = registered("starter-corp");
        let mut v = position(Runner, "action");
        v.corp.identity = Some(deck("starter-corp").identity);
        v.corp.hand_size = 5;
        v.corp.deck = 18;
        for name in ["hq", "rd"] {
            v.servers.push(Server {
                id: name.into(),
                ..Default::default()
            });
        }
        for (name, n) in [
            ("government_subsidy", 2),
            ("seamless_launch", 2),
            ("tithe", 2),
            ("palisade", 2),
            ("hedge_fund", 3),
        ] {
            for i in 0..n {
                let mut p = card(name);
                p.uid = format!("{name}-{i}");
                v.corp.discard.push(p);
            }
        }
        let hits = |v: &Observation| {
            let m = Memory::default().observed(v);
            let s = Seat::new(
                v,
                &m,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&list),
                    ..Default::default()
                },
            );
            ["hq", "rd"].map(|name| {
                let aggregate = s
                    .central_sample(
                        s.server(name),
                        Access::None,
                        None,
                        super::super::access::Funding {
                            cash: 8,
                            cards: 4,
                            ..Default::default()
                        },
                        1,
                    )
                    .unwrap()
                    .hit;
                let rows = s.access_samples(name, 1).unwrap();
                let settled = rows
                    .iter()
                    .filter(|row| row.cards[0].print.card().kind == Kind::Agenda)
                    .map(|row| row.probability)
                    .sum::<f64>();
                assert!((settled - aggregate).abs() < 1e-10);
                aggregate
            })
        };
        let [hq, rd] = hits(&v);
        assert!(hq > rd);
        v.corp.discard.truncate(8);
        v.corp
            .scored
            .extend([card("offworld_office"), card("superconducting_hub")]);
        v.corp.points = 3;
        v.runner.scored.push(card("send_a_message"));
        v.runner.points = 3;
        let [hq, rd] = hits(&v);
        assert!(hq < rd);
    }

    #[test]
    fn blind_archives_prices_one_winning_steal_with_the_money_left_on_arrival() {
        let mut v = position(Runner, "action");
        v.corp.identity = Some(id("weyland_consortium_building_a_better_world").unwrap());
        v.runner.points = 4;
        let list = List::from([(id("hedge_fund").unwrap(), 42), (id("bellona").unwrap(), 3)]);
        let site = Server {
            id: "archives".into(),
            ..Default::default()
        };
        let price = |v: &Observation, cash, temporary, list: &List| {
            let mut memory = Memory::default();
            memory.knowledge.observe(v, ARCHITECT, true);
            assert_eq!(memory.knowledge.unseen_mills(), 0);
            let ctx = Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(list),
                ..Default::default()
            };
            Seat::new(v, &memory, ctx).archive_reward(
                &site,
                BreachEstimate {
                    arrival: Some(super::super::access::Funding {
                        cash,
                        temporary,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
        };
        let mut previous = 0;
        for hidden in [22, 23, 35, 43] {
            v.corp.discard = (0..hidden)
                .map(|i| Seen {
                    uid: format!("discard-{i}"),
                    ..Default::default()
                })
                .collect();
            v.corp.deck = 45 - hidden;
            assert_eq!(price(&v, 4, 0, &list), None);
            if hidden == 22 {
                assert_eq!(price(&v, 4, 1, &list), None);
                continue;
            }
            let next = price(&v, 4, 1, &list).unwrap();
            assert!(next > previous);
            previous = next;
        }
        // Only two other slots remain. Even a Corp that prefers to
        // keep agendas must have discarded at least one of the three.
        assert_eq!(previous, PAYABLE_HIT as i64);
        v.runner.points = 3;
        assert_eq!(price(&v, 5, 0, &list), None);
        v.runner.points = 4;
        let mut partial = list.clone();
        partial.insert(id("hedge_fund").unwrap(), 41);
        assert_eq!(price(&v, 5, 0, &partial), None);
    }

    #[test]
    fn ordinary_central_access_uses_the_same_funding_threshold_as_a_winning_steal() {
        let mut v = position(Runner, "action");
        v.corp.deck = 8;
        v.corp.hand_size = 2;
        let list = List::from([(id("hedge_fund").unwrap(), 7), (id("bellona").unwrap(), 3)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let mut memory = Memory::default();
        memory.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(&v, &memory, ctx);
        for name in ["rd", "hq"] {
            let site = Server {
                id: name.into(),
                ..Default::default()
            };
            let sample = |cash, extra| {
                seat.central_sample(
                    &site,
                    Access::Extra(extra),
                    None,
                    super::super::access::Funding {
                        cash,
                        cards: 3,
                        ..Default::default()
                    },
                    1,
                )
                .unwrap()
            };
            let coverage = |cash, extra| {
                let funds = super::super::access::Funding {
                    cash,
                    cards: 3,
                    ..Default::default()
                };
                seat.hq_denial(
                    &site,
                    Access::Extra(extra),
                    None,
                    funds,
                    1,
                    Some(sample(cash, extra)),
                )
            };
            assert_eq!(coverage(4, 1), 0);
            assert_eq!(coverage(5, 0), 0);
            assert_eq!(coverage(5, 1) > 0, name == "hq");
            assert!(!sample(4, 1).possible);
            assert!(sample(5, 0).possible);
            assert!(sample(5, 1).reward > sample(5, 0).reward);
        }
    }

    #[test]
    fn a_blind_central_prize_is_nearly_worthless_behind_a_payable_unanswerable_wall() {
        let mut v = position(Runner, "action");
        v.runner.credits = 6;
        v.runner.clicks = 4;
        v.hand = vec![card("sure_gamble"); 4];
        v.corp.hand_size = 4;
        v.corp.deck = 6;
        v.servers = vec![Server {
            id: "hq".into(),
            ice: vec![Seen {
                uid: "guard".into(),
                ..Default::default()
            }],
            ..Default::default()
        }];
        let list = List::from([
            (id("offworld_office").unwrap(), 3),
            (id("project_atlas").unwrap(), 1),
            (id("hedge_fund").unwrap(), 3),
            (id("government_subsidy").unwrap(), 3),
            (id("ice_wall").unwrap(), 1),
        ]);
        for name in ["rd", "hq"] {
            v.servers[0].id = name.into();
            let quote = |v: &Observation| {
                let m = Memory::default().observed(v);
                Seat::new(
                    v,
                    &m,
                    Context {
                        practice: true,
                        level: ARCHITECT,
                        opponent: Some(&list),
                        ..Default::default()
                    },
                )
                .run(name, 0)
            };
            v.corp.credits = 0;
            let open = quote(&v);
            v.corp.credits = 1;
            let closed = quote(&v);
            v.rig.push(card("corroder"));
            let covered = quote(&v);
            v.rig.clear();
            assert!(
                closed * 2 < open && closed * 2 < covered,
                "{name} {open} {closed} {covered}"
            );
        }
    }

    #[test]
    fn shared_access_counts_the_donor_once_and_protects_only_its_own_stock() {
        let mut v = position(Runner, "action");
        let conduit = card("conduit");
        let mut donor = card("hivemind");
        donor.hosted_side = Some(Runner);
        donor.counters.virus = 3;
        let mut host = card("progenitor");
        let memory = Memory::default();
        // A viewer can see a held card without it being installed.
        host.held = vec![donor.clone()].into_boxed_slice();
        v.rig = vec![host, conduit.clone()];
        let seat = Seat::new(&v, &memory, Context::default());
        assert_eq!(seat.source_access(Access::Virus, conduit.id), 0);
        assert_eq!(seat.rig().map(|p| p.counters.virus).sum::<i64>(), 0);
        v.rig[0].hosted = std::mem::take(&mut v.rig[0].held).into_vec();
        let seat = Seat::new(&v, &memory, Context::default());
        assert_eq!(seat.source_access(Access::Virus, conduit.id), 3);
        assert_eq!(seat.counted_viruses(&conduit, true), 1);
        assert_eq!(seat.virus_stock(&conduit, false), 0);
        assert_eq!(seat.counted_viruses(&donor, false), 3);
        assert_eq!(seat.virus_stock(&donor, true), 1);
        v.rig[0].hosted[0].suppressed = true;
        let seat = Seat::new(&v, &memory, Context::default());
        assert_eq!(seat.source_access(Access::Virus, conduit.id), 0);
    }

    #[test]
    fn one_payable_prize_can_both_win_and_block_without_being_counted_twice() {
        let mut v = position(Runner, "action");
        v.runner.points = 6;
        v.corp.points = 6;
        v.corp.deck = 40;
        v.corp.identity = Some(id("the_syndicate_profit_over_principle").unwrap());
        let mut tool = card("conduit");
        tool.counters.virus = 2;
        let via = tool.id;
        v.rig.push(tool);
        let rd = Server {
            id: "rd".into(),
            ..Default::default()
        };
        let list = List::from([(id("hedge_fund").unwrap(), 39), (id("bellona").unwrap(), 1)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let quote = |v: &Observation, credits, access| {
            let mut memory = Memory::default();
            memory.knowledge.observe(v, ARCHITECT, true);
            let after = Approach {
                unbroken: false,
                corp_credits: 0,
                credits,
                program_spent: 0,
                run_stealth: 0,
                drained: 5,
                grip: 3,
                risk: 0,
                anonymous: 0,
                discard_stop: 0.,
                pending_install: false,
                clicks: 1,
            };
            Seat::new(v, &memory, ctx).closing_pressure(
                &rd,
                access,
                via,
                &after,
                Receipts {
                    bank: credits + after.drained,
                    tax: 5.,
                    ..Receipts::default()
                },
            )
        };
        assert_eq!(quote(&v, 4, Access::None), 0.);
        let single = quote(&v, 5, Access::None);
        let triple = quote(&v, 5, Access::Virus);
        // The sole remaining root print is now necessarily installed.
        // Knowing only its location is sufficient to stop chasing R&D.
        v.corp.deck = 39;
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![Seen {
                uid: "hidden".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        assert_eq!(quote(&v, 5, Access::Virus), 0.);
        v.servers.clear();
        v.corp.deck = 40;
        v.phase = "access";
        v.run = Some(Default::default());
        v.focus = Some(card("hedge_fund"));
        v.access_server = Some("rd".into());
        v.access_origin = Some(trace7_rules::observation::AccessOrigin::Deck);
        v.access_index = 1;
        v.access_total = Some(1);
        assert_eq!(quote(&v, 5, Access::None), 0.);
        v.run = None;
        v.access_origin = None;
        v.focus = None;
        v.phase = "action";
        v.corp.deck = 1;
        v.corp.discard = (0..39)
            .map(|i| Seen {
                uid: i.to_string(),
                ..card("hedge_fund")
            })
            .collect();
        let certain = quote(&v, 5, Access::None);
        assert_eq!(certain, 15.5);
        assert!((single / certain - 1. / 40.).abs() < 1e-9);
        assert!((triple / certain - 3. / 40.).abs() < 1e-9);
    }

    #[test]
    fn after_a_miss_a_second_hq_breach_can_still_win_if_the_fee_is_funded() {
        let mut v = position(Runner, "action");
        v.runner.points = 4;
        v.corp.hand_size = 2;
        v.corp.deck = 8;
        v.central_runs.push("hq".into());
        let list = List::from([
            (id("bellona").unwrap(), 3),
            (id("hedge_fund").unwrap(), 6),
            (id("ice_wall").unwrap(), 1),
        ]);
        let site = Server {
            id: "hq".into(),
            ..Default::default()
        };
        let value = |cash, known: &[&str]| {
            let mut m = Memory::default().observed(&v);
            m.knowledge.remember_public(&[], known);
            let s = Seat::new(
                &v,
                &m,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&list),
                    ..Default::default()
                },
            );
            let path = Approach {
                unbroken: false,
                credits: cash,
                grip: 4,
                clicks: 1,
                corp_credits: 0,
                drained: 0,
                pending_install: false,
                program_spent: 0,
                run_stealth: 0,
                anonymous: 0,
                discard_stop: 0.,
                risk: 0,
            };
            s.closing_pressure(
                &site,
                Access::None,
                None,
                &path,
                Receipts {
                    bank: cash,
                    ..Default::default()
                },
            )
        };
        assert!(value(5, &["hedge_fund"]) > 0.);
        assert_eq!(value(4, &["hedge_fund"]), 0.);
        assert_eq!(value(5, &["hedge_fund", "ice_wall"]), 0.);
    }

    #[test]
    fn a_staged_winner_leaves_only_other_physical_copies_for_a_central_race() {
        let mut v = position(Runner, "action");
        v.runner.points = 5;
        v.corp.points = 5;
        v.corp.credits = 10;
        v.corp.deck = 4;
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![Seen {
                uid: "staged".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let rd = Server {
            id: "rd".into(),
            ..Default::default()
        };
        let after = Approach {
            unbroken: false,
            credits: 6,
            grip: 4,
            clicks: 2,
            corp_credits: 10,
            drained: 0,
            pending_install: false,
            program_spent: 0,
            run_stealth: 0,
            anonymous: 0,
            discard_stop: 0.,
            risk: 0,
        };
        for copies in [1, 2] {
            let list = List::from([
                (id("project_ingatan").unwrap(), copies),
                (id("hedge_fund").unwrap(), 5 - copies),
            ]);
            let mut memory = Memory::default();
            memory.knowledge.observe(&v, ARCHITECT, true);
            let seat = Seat::new(
                &v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&list),
                    ..Default::default()
                },
            );
            let value = seat.closing_pressure(
                &rd,
                Access::None,
                None,
                &after,
                Receipts {
                    bank: 6,
                    ..Default::default()
                },
            );
            // The only possible root needs no counters this turn.
            // With two copies, the other one is in four unknown slots.
            let expected = if copies == 1 { 0. } else { (40. + 12.5) / 4. };
            assert!((value - expected).abs() < 1e-9, "{value}");
        }
    }

    #[test]
    fn only_income_received_before_access_can_pay_a_winning_steal_fee() {
        let mut v = position(Runner, "action");
        v.runner.points = 4;
        v.runner.credits = 6;
        v.corp.deck = 2;
        v.rig.push(card("conduit"));
        let rd = Server {
            id: "rd".into(),
            ..Default::default()
        };
        let list = List::from([(id("hedge_fund").unwrap(), 1), (id("bellona").unwrap(), 1)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let mut memory = Memory::default();
        memory.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(&v, &memory, ctx);
        let quote = |credits, success, after_run| {
            let after = Approach {
                unbroken: false,
                corp_credits: 0,
                credits,
                program_spent: 0,
                run_stealth: 0,
                drained: 0,
                grip: 4,
                risk: 0,
                anonymous: 0,
                discard_stop: 0.,
                pending_install: false,
                clicks: 2,
            };
            seat.closing_pressure(
                &rd,
                Access::None,
                None,
                &after,
                Receipts {
                    bank: 6,
                    tax: 0.,
                    success,
                    after_run,
                },
            )
        };
        // A single access that depletes the pool can wait for a wider
        // breach. Replacing the spend makes the attempt attractive again.
        assert_eq!(quote(5, 0, 0), 0.);
        assert!(quote(5, 0, 1) > 0.);
        assert!(quote(4, 2, 0) > 0.);
        assert_eq!(quote(4, 0, 2), 0.);
    }

    #[test]
    fn two_random_hq_accesses_can_land_on_known_misses() {
        // The only unknown card is selected with probability 2/3.
        // It is one of four unknown positions that could hold the prize.
        let blind = Pile::Hq { size: 3, held: 2 }.hit(4, 1, 2);
        let certain = Pile::Hq { size: 1, held: 0 }.hit(1, 1, 1);
        assert!((blind / certain - 1. / 6.).abs() < 1e-9);
    }
}
