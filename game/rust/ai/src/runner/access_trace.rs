//! A successful access restriction leaves the upgrade itself accessible.
//! Compare paying for the trace with removing that defense and coming
//! back, against the same set of possible agendas in either line.
use super::access::Funding;
use super::planning::Spend;
use super::*;

pub(crate) fn restriction(card: &Seen) -> Option<i64> {
    let d = rules(card)?;
    let trace = d.trace?;
    trace
        .success
        .iter()
        .any(|e| matches!(e, Effect::AccessOnlySource))
        .then_some(i64::from(trace.base))
}

/// A success reaction can move the prize before the first access.
pub(crate) fn escape(card: &Seen) -> Option<&'static trace7_rules::cards::selection::Target> {
    use trace7_rules::cards::{CorpEffect, Event, Selection, effects, selection::Destination};
    let d = rules(card)?;
    let t = d.target()?;
    (matches!(t.destination, Destination::ReturnToRd)
        && t.owner.is_some_and(|s| s.is_corp())
        && effects(card.print()?, Event::SuccessfulRun).any(|e| {
            matches!(
                e,
                Effect::Corp(CorpEffect::SelectCards(Selection::Installed { margin: 0 }))
            )
        }))
    .then_some(t)
}

/// Compare the best funded target in each outcome. Even a successful
/// restriction allows access to its own source. Both outcomes can earn
/// the same success or clean-breach benefits, priced outside this quote.
pub(super) struct AccessChoice {
    restricted: i64,
    open: i64,
}

#[derive(Default)]
pub(crate) struct GuardedIncome {
    pub payout: i64,
    pub removal: i64,
}

impl AccessChoice {
    pub(super) fn value(&self) -> i64 {
        self.open.max(self.restricted)
    }
    pub(crate) fn improves_access(&self) -> bool {
        self.open > self.restricted
    }
}

pub(super) fn local_bonus(site: &Server) -> i64 {
    site.root
        .iter()
        .filter(|p| p.rezzed && !p.suppressed)
        .filter_map(rules)
        .flat_map(|d| d.modifiers)
        .filter_map(|m| match *m {
            Modifier::TraceStrengthHere(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

impl Seat<'_> {
    /// Extra reactions still matter even if the successful trace would
    /// remove no useful access. Check the same three scopes as resolution.
    fn trace_reactions(&self, site: &Server) -> bool {
        use trace7_rules::Event;
        let observes = |p: &Seen, event| {
            !p.suppressed && rules(p).is_some_and(|d| d.triggers.iter().any(|t| t.on == event))
        };
        self.view.servers.iter().any(|s| {
            s.root.iter().any(|p| {
                p.rezzed
                    && (observes(p, Event::SuccessfulTrace)
                        || s.id == site.id && observes(p, Event::SuccessfulTraceHere))
            })
        }) || self
            .rig()
            .any(|p| observes(p, Event::SuccessfulTraceDuringRun))
    }

    /// Only this source may restrict access, with no independent benefit
    /// from winning the trace. Shared by both seats and by route pricing.
    fn access_only_guard<'a>(&self, site: &'a Server) -> Option<(&'a Seen, i64)> {
        if !site.id.starts_with("remote")
            || self.view.heist.is_some()
            || self.view.mission.is_some()
        {
            return None;
        }
        let (source, base) = guard(site)?;
        (rules(source)?.trace?.only_stake(Effect::AccessOnlySource) && !self.trace_reactions(site))
            .then_some((source, base))
    }

    /// This comparison is exact about which known cards remain reachable.
    /// Leave central samples, hidden cards and agenda prices to their own
    /// forecasts. The launch price is an optimistic tie against a zero bid.
    /// At the actual prompt the visible terms replace that estimate.
    pub(super) fn known_access_choice(
        &self,
        site: &Server,
        funds: Funding,
        live_bid: Option<i64>,
    ) -> Option<AccessChoice> {
        let (source, base) = self.access_only_guard(site)?;
        if live_bid.is_some() && self.view.focus.as_ref()?.uid != source.uid {
            return None;
        }
        let spend = match live_bid {
            Some(bid) => {
                // Pay from the run purse before trace-only accounts.
                let purse = self.view.run.as_ref()?.credits;
                bid - self.trace_accounts().min((bid - purse).max(0))
            }
            None => {
                (self.trace_floor(base + local_bonus(site)) - self.corp_trace_accounts()).max(0)
            }
        };
        let temporary = spend.min(funds.temporary);
        let paid = spend - temporary;
        let after = Funding {
            cash: funds.cash - paid,
            temporary: funds.temporary - temporary,
            ..funds
        };
        let quote = |card: &Seen, bank: Funding| {
            let entered = self.enter_root(site, bank)?;
            let cost = self.root_investment(card, entered)?;
            Some(
                self.removal_reward(card) - cost - 58 * (funds.cash - entered.cash)
                    + 800
                        * i64::from(
                            self.winning_access_trigger(card) || self.protects_scoring_lock(card),
                        ),
            )
        };
        let restricted = quote(source, funds).unwrap_or(0).max(0);
        let mut open = 0;
        for p in site.root.iter().filter(|p| p.uid != source.uid) {
            let remembered;
            let card = if p.print().is_some() {
                p
            } else {
                remembered = Seen {
                    seen_id: Some(self.memory.knowledge.known_root(&p.uid)?),
                    ..p.clone()
                };
                &remembered
            };
            if !matches!(card.print()?.card().kind, Kind::Asset | Kind::Upgrade) {
                return None;
            }
            if after.cash >= 0
                && let Some(value) = quote(card, after)
            {
                open = open.max(value);
            }
        }
        Some(AccessChoice { restricted, open })
    }

    /// What a successful defense can save and how much the Runner
    /// needs *after* tying. Only price a single exposed income source.
    /// Unknown cards, agendas and mixed rooms keep their own forecasts.
    fn guarded_income(&self, site: &Server, source: &Seen) -> Option<GuardedIncome> {
        let mut others = site.root.iter().filter(|p| p.uid != source.uid);
        let Some(target) = others.next() else {
            return Some(GuardedIncome::default());
        };
        if others.next().is_some() {
            return None;
        }
        Some(GuardedIncome {
            payout: self.remaining_bank_value(target)?,
            removal: self.root_entry_fee(site) + self.removal_cash(target)?,
        })
    }

    /// Cash required beyond restricted accounts for one known target.
    pub(crate) fn removal_cash(&self, target: &Seen) -> Option<i64> {
        let id = target.print()?;
        let mut price = (self.trash_price(target, id, true)? - self.trash_credits(id, true)).max(0);
        // A visible tool or host can replace the basic trash payment.
        // Quote the cheapest threat, without guessing whether it is used.
        if self.rig().any(|p| {
            !p.suppressed
                && p.access_tool_grip
                    .is_some_and(|n| n as usize <= self.view.runner.hand_size)
        }) {
            price = 0;
        } else if let Some(cost) = self.host_investment_fee(
            id,
            Funding {
                cash: price,
                ..Default::default()
            },
        ) {
            price = cost;
        }
        Some(price)
    }

    pub(crate) fn trace_income_at_risk(&self, site: &Server) -> Option<GuardedIncome> {
        let (source, _) = self.access_only_guard(site)?;
        (self.view.focus.as_ref()?.uid == source.uid).then(|| self.guarded_income(site, source))?
    }

    /// If the only other installation is a known income source, removing
    /// this guard cannot deny more money than a return breach would net.
    /// A possible later scoring use competes with that payout. Both draw
    /// on the same next visit, so never add the two valuations together.
    pub(crate) fn access_guard_saving(&self, card: &Seen) -> Option<f64> {
        if self.corp() {
            return None;
        }
        let site = self
            .view
            .servers
            .iter()
            .find(|s| s.id.starts_with("remote") && s.root.iter().any(|p| p.uid == card.uid))?;
        let (source, base) = self.access_only_guard(site)?;
        if source.uid != card.uid {
            return None;
        }
        // If the Runner waits, another copy of the same defense costs
        // at most the cheaper of a tie and removing it before returning.
        let fee = self.removal_cash(source)?;
        let net = self.trace_floor(base + local_bonus(site));
        let tie = (net + self.view.corp.credits).max(0);
        let trip = self
            .return_crossing(site)
            .map(|q| q.clicks + q.cards + (q.credits - self.view.corp.bad_pub).max(0));
        let saved = tie.min(trip.map_or(tie, |cost| fee + cost));
        let income = self.guarded_income(site, source)?;
        let now = (income.payout - income.removal - trip.unwrap_or(0))
            .min(saved)
            .max(0);
        let future = self.next_agenda_chance().map_or_else(
            || trip.unwrap_or(0).min(saved) as f64,
            |chance| chance * saved as f64,
        );
        Some(future.max(now as f64))
    }

    /// Upper bound on the chance of using the room for a new prize.
    /// The Corp can choose a different room or hold the agenda instead.
    fn next_agenda_chance(&self) -> Option<f64> {
        let k = &self.memory.knowledge;
        let c = &self.view.corp;
        if c.deck <= 0 {
            return Some(0.);
        }
        if k.known_after_draw()
            .any(|id| id.card().kind == Kind::Agenda)
        {
            return Some(1.);
        }
        let draws =
            c.hand_size.saturating_sub(k.known_hq().count()) + usize::from(k.top().is_none());
        if draws == 0 {
            return Some(0.);
        }
        let list = self.opponent?;
        let (mut size, mut other) = (0, 0);
        for &id in list.keys() {
            let n = k.unlocated(list, id)?;
            size += n;
            if id.card().kind != Kind::Agenda {
                other += n;
            }
        }
        (size >= draws).then(|| 1. - prizes::all_miss(size, other, draws))
    }

    pub(crate) fn additional_trace_access(&self, site: &Server, bid: i64) -> Option<bool> {
        let run = self.view.run.as_ref()?;
        let funds = Funding {
            cash: self.credits,
            temporary: run.credits + self.runner_accounts(site).ordinary,
            cards: self.hand.len() as i64,
            ..Default::default()
        };
        self.known_access_choice(site, funds, Some(bid))
            .map(|c| c.improves_access())
    }
}

struct Prize {
    spend: Spend,
    copies: u16,
    decisive: bool,
}

fn weight(prizes: &[Prize], bank: i64, clicks: i64, grip: i64) -> u32 {
    prizes
        .iter()
        .filter(|p| p.spend.credits <= bank && p.spend.clicks <= clicks && p.spend.cards <= grip)
        .map(|p| u32::from(p.copies))
        .sum()
}

pub(super) fn guard(site: &Server) -> Option<(&Seen, i64)> {
    if boundary::denies_success(site) {
        return None;
    }
    let mut found = site
        .root
        .iter()
        .filter(|p| p.rezzed && !p.suppressed)
        .filter_map(|p| Some((p, restriction(p)?)));
    let only = found.next()?;
    found.next().is_none().then_some(only)
}

impl Seat<'_> {
    /// Project the root after success only when one withdrawal can
    /// remove the entire agenda opportunity. Extra faceup upgrades
    /// remain accessible, including other copies of the same defense.
    pub(super) fn after_withdrawal(&self, site: &Server) -> Option<Server> {
        if self.level != ARCHITECT
            || site.root.len() < 2
            || !site.id.starts_with("remote")
            || self.view.mission.is_some()
            || self.view.heist.is_some()
        {
            return None;
        }
        let mut hidden = site.root.iter().enumerate().filter(|(_, p)| !p.rezzed);
        let (index, face) = hidden.next()?;
        if hidden.next().is_some() {
            return None;
        }
        let known = face
            .print()
            .or_else(|| self.memory.knowledge.known_root(&face.uid));
        let mut guards = site
            .root
            .iter()
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(escape);
        let protected = guards.any(|effect| {
            let eligible = |id: PrintId| {
                let mut p = face.clone();
                p.id = Some(id);
                self.ice_candidate(&p).is_some_and(|mut c| {
                    c.attacked = true;
                    (effect.eligible)(c)
                })
            };
            if let Some(id) = known {
                return id.card().kind == Kind::Agenda && eligible(id);
            }
            let Some(list) = self.opponent else {
                // With no list a covered prize is uncertain, but the
                // rezzed defense and its ability to remove it are public.
                return self.unknown_prize(face);
            };
            let mut agendas = list
                .keys()
                .copied()
                .filter(|id| id.card().kind == Kind::Agenda)
                .peekable();
            agendas.peek().is_some() && agendas.all(eligible)
        });
        if !protected || !self.arrival_succeeds(&site.id) {
            return None;
        }
        let mut remaining = site.clone();
        remaining.root.remove(index);
        Some(remaining)
    }

    fn defended_prizes(&self, site: &Server) -> Option<Vec<Prize>> {
        let list = self.opponent?;
        let mut slots = site.root.iter().filter(|p| !p.rezzed);
        let target = slots.next()?;
        if slots.next().is_some() {
            return None;
        }
        let k = &self.memory.knowledge;
        let known = target.print().or_else(|| k.known_root(&target.uid));
        let tax = prizes::SiteTax::active(site);
        let mut candidates = Vec::new();
        for &id in list.keys() {
            if id.card().kind != Kind::Agenda || known.is_some_and(|p| p != id) {
                continue;
            }
            let copies = if known.is_some() {
                1
            } else {
                k.copies(Some(list), id)
            };
            if copies == 0 {
                continue;
            }
            if let Some(price) =
                self.quote_agenda(site, prize::Agenda::installed(id, target), tax, false)
            {
                let v = self.view;
                let spend = price.total();
                let decisive = near_win(&v.runner, price.points)
                    || i64::from(id.card().points.unwrap_or_default())
                        >= v.corp.goal - v.corp.points;
                candidates.push(Prize {
                    spend,
                    copies,
                    decisive,
                });
            }
        }
        (!candidates.is_empty()).then_some(candidates)
    }

    pub(crate) fn prefer_removal_to_trace(&self, site: &Server, after_bid: i64) -> bool {
        if self.level != ARCHITECT
            || self.clicks == 0
            || self.view.run.as_ref().is_none_or(|r| r.no_spend)
        {
            return false;
        }
        let Some((source, _)) = guard(site) else {
            return false;
        };
        let Some(prizes) = self.defended_prizes(site) else {
            return false;
        };
        let grip = self.hand.len() as i64;
        let current = weight(&prizes, after_bid, self.clicks, grip);
        if current
            >= weight(
                &prizes,
                self.credits + self.view.run.as_ref().map_or(0, |r| r.credits),
                self.clicks,
                grip,
            )
        {
            return false;
        }
        let Some(retained) = self.purchase(
            source,
            true,
            false,
            Funding {
                cash: self.credits,
                temporary: self.view.run.as_ref().map_or(0, |r| r.credits),
                cards: grip,
                ..Default::default()
            },
        ) else {
            return false;
        };
        let Some(route) = self.return_crossing(site) else {
            return false;
        };
        let cash = retained.cash + self.successful_run_income(&site.id) + self.view.corp.bad_pub
            - route.credits;
        weight(
            &prizes,
            cash,
            self.clicks - route.clicks,
            retained.cards - route.cards,
        ) > current
    }

    /// Compare both lines from the same initial purse. Collecting a
    /// credit between visits is fine only when the first trip can already
    /// pay for both the ice and removing the access restriction.
    fn access_reach(&self, plan: &AccessPlan<'_>, extra: i64) -> u32 {
        let trip = plan.cross;
        if self.credits + extra < trip.credits {
            return 0;
        }
        let after = self.clicks - extra - trip.clicks;
        let grip = self.hand.len() as i64 - trip.cards;
        let income = self.successful_run_income(plan.server);
        let bank = self.credits + extra - trip.credits + income;
        let Some((guard, base)) = plan.restriction else {
            return weight(&plan.prizes, bank, after, grip);
        };
        let boost = self.view.corp.credits + self.corp_trace_accounts();
        let trace = (base + boost - self.view.runner.link - self.trace_accounts()).max(0);
        let direct = weight(&plan.prizes, bank - trace, after, grip);
        let Some(retained) = self.purchase(
            guard,
            true,
            false,
            Funding {
                cash: bank,
                cards: grip,
                ..Default::default()
            },
        ) else {
            return direct;
        };
        let spare = after - trip.clicks;
        (0..=spare)
            .filter(|n| retained.cash + n >= trip.credits)
            .map(|n| {
                weight(
                    &plan.prizes,
                    retained.cash + n + income - trip.credits,
                    spare - n,
                    retained.cards - trip.cards,
                )
            })
            .max()
            .unwrap_or(0)
            .max(direct)
    }

    pub(super) fn restricted_remote(&self) -> Option<usize> {
        self.opponent?;
        let credit = self
            .view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Credit)?;
        let mut blocked = Vec::new();
        let mut best = None;
        for (i, a) in self.view.offers.iter().enumerate() {
            if a.kind != OfferKind::Run || a.early_answer {
                continue;
            }
            let Some(name) = a.server.as_deref() else {
                continue;
            };
            if matches!(name, "hq" | "rd" | "archives") {
                continue;
            }
            let site = self.server(name);
            let restriction = guard(site);
            if restriction.is_none() && !self.memory.runs.reached_server(name) {
                continue;
            }
            if !site
                .root
                .iter()
                .any(|p| !p.rezzed && p.counters.advancement > 0)
            {
                continue;
            }
            // Beating an access trace cannot restore a card already
            // withdrawn on success. Let the ordinary run quote value
            // any remaining targets and the cost of delaying a score.
            if self.after_withdrawal(site).is_some() {
                continue;
            }
            let Some(prizes) = self.defended_prizes(site) else {
                continue;
            };
            let decisive = prizes.iter().any(|p| p.decisive);
            // A previous successful run need not have removed a guard.
            // Retry unguarded remotes only when the public inventory rules
            // out a bluff and the target is still unavailable to inspection.
            if restriction.is_none() && self.remote_forecast(site).is_none_or(|f| f.agenda < 1.) {
                continue;
            }
            let Some(cross) = self.repeat_cost(site, i) else {
                if restriction.is_some() {
                    blocked.push(i);
                }
                continue;
            };
            let count = prizes.iter().map(|p| u32::from(p.copies)).sum::<u32>();
            let trip = AccessPlan {
                server: name,
                restriction,
                cross,
                prizes,
            };
            let mut viable = false;
            for extra in 0..=self.clicks - cross.clicks {
                let reachable = self.access_reach(&trip, extra);
                if reachable == 0 {
                    continue;
                }
                viable = true;
                if !decisive {
                    break;
                }
                let chance = f64::from(reachable) / f64::from(count);
                if best.is_none_or(|(previous, n, _)| {
                    chance > previous || (chance == previous && extra < n)
                }) {
                    best = Some((chance, extra, if extra > 0 { credit } else { i }));
                }
                if reachable == count {
                    break;
                }
            }
            if !viable && restriction.is_some() {
                blocked.push(i);
            }
        }
        if let Some((_, _, choice)) = best {
            return Some(choice);
        }
        if blocked.is_empty() {
            return None;
        }
        // Do not suppress a different profitable click when one server is
        // unaffordable. Compare the other legal actions normally.
        self.view
            .offers
            .iter()
            .enumerate()
            .rev()
            .filter(|(i, _)| !blocked.contains(i))
            .max_by_key(|(_, a)| self.menu_score(a))
            .map(|(i, _)| i)
    }
}

struct AccessPlan<'a> {
    server: &'a str,
    restriction: Option<(&'a Seen, i64)>,
    cross: Spend,
    prizes: Vec<Prize>,
}

impl Seat<'_> {
    /// Redirecting only the breach does not fire success triggers in
    /// the other root. Redirecting success does, even past all its ice.
    pub(super) fn alternate_trace(&self, path: crate::runs::Alternate, corp: i64) -> i64 {
        if path.success != path.breach {
            return 0;
        }
        let site = self.server(path.success.id());
        guard(site).map_or(0, |(_, base)| {
            (base + corp + self.corp_trace_accounts()
                - self.view.runner.link
                - self.trace_accounts())
            .max(0)
        })
    }

    pub(super) fn alternate_access_chance(
        &self,
        path: crate::runs::Alternate,
        attack: contest::Attack<'_>,
    ) -> Option<f64> {
        let income =
            self.successful_run_income(path.success.id()) + routes::success_income(Some(path.via));
        self.breach_forecast(self.server(path.entry.id()), attack, 8, |after| {
            f64::from(u8::from(
                after.credits + income >= self.alternate_trace(path, after.corp_credits),
            ))
        })
        .map(|(_, chance)| chance)
    }
}
