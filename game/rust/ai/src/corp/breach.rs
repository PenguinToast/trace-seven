//! Immediate breach risk using only the Corp's hand and its accounted
//! deck list. Repeat-run events influence placement, not this sample.
use super::*;
mod cover;
mod denial;
mod dive;
pub(super) mod forecast;
mod split;
mod tools;
use crate::prizes::{combinations, prize};
use crate::runs::attacks;
use trace7_rules::cards::{Access, Event, RunnerEffect, Target, effects};

/// A proposed install moves exactly one physical card from HQ and pays
/// the surcharge once, even when attacks use multiple servers.
#[derive(Clone, Copy)]
struct Placement<'a> {
    site: &'a Server,
    ice: &'a Seen,
}

impl<'a> Placement<'a> {
    fn price(self) -> i64 {
        self.site.ice.len() as i64
    }

    fn change(self, site: &Server) -> defense::Layer<'a> {
        if self.site.id == site.id {
            defense::Layer::Outside(self.ice)
        } else {
            defense::Layer::Current
        }
    }
}

/// The odds of a steal and the points at stake are distinct. For example,
/// a pile already containing an agenda still gets riskier with each deposit.
#[derive(Clone, Copy)]
pub(super) struct Exposure {
    pub hit: f64,
    pub win: f64,
    pub points: f64,
}

impl Exposure {
    pub(super) fn random(size: usize, draws: usize, prizes: &[usize], needed: usize) -> Self {
        let (hit, win) = sample(size, draws, prizes, needed);
        // Every copy has the same marginal probability in a sample
        // without replacement, including copies worth zero points.
        let points =
            prizes.iter().sum::<usize>() as f64 * draws.min(size) as f64 / size.max(1) as f64;
        Self { hit, win, points }
    }

    fn probabilities(self) -> (f64, f64) {
        (self.hit, self.win)
    }
}

/// Return the chances of finding any agenda and of finding a winning
/// combination. Each physical copy occupies one position in the pile.
fn sample(size: usize, accesses: usize, prizes: &[usize], need: usize) -> (f64, f64) {
    let draws = accesses.min(size);
    if draws == 0 || prizes.is_empty() {
        return (0., 0.);
    }
    if draws == 1 {
        let wins = prizes.iter().filter(|&&p| p >= need).count();
        return (prizes.len() as f64 / size as f64, wins as f64 / size as f64);
    }
    let blanks = size - prizes.len();
    let total = combinations(size, draws);
    let hit = 1. - combinations(blanks, draws) / total;
    if prizes.iter().sum::<usize>() < need {
        return (hit, 0.);
    }

    // Count subsets by number of agendas and total points, folding
    // all winning totals into the final column. Fill gaps with blanks.
    let width = need + 1;
    let mut ways = vec![0.; (draws.min(prizes.len()) + 1) * width];
    ways[0] = 1.;
    for (i, points) in prizes.iter().enumerate() {
        for count in (1..=draws.min(i + 1)).rev() {
            for score in 0..=need {
                let prior = ways[(count - 1) * width + score];
                ways[count * width + (score + points).min(need)] += prior;
            }
        }
    }
    let wins = ways
        .chunks_exact(width)
        .enumerate()
        .map(|(k, row)| row[need] * combinations(blanks, draws - k))
        .sum::<f64>();
    (hit, wins / total)
}

impl Seat<'_> {
    /// Visible cards for a Corp breach estimate. A random HQ draw
    /// samples the hand alone. All-access servers include installed
    /// children and, in Archives, cards from the discard pile too.
    /// R&D draws require a separate estimate from the unseen deck.
    pub(super) fn visible_access_pool<'a>(
        &'a self,
        site: &'a Server,
    ) -> impl Iterator<Item = &'a Seen> + Clone {
        let hand = site.id == "hq";
        let pile: &[Seen] = match site.id.as_str() {
            "hq" => self.hand,
            "archives" => &self.view.corp.discard,
            _ => &[],
        };
        pile.iter()
            .chain(site.root_contents().filter(move |_| !hand))
    }

    /// Only one card can start the run. Before it begins, price the
    /// strongest visible option. Once started use the public source,
    /// preserving its handle so a second copy contributes no counters.
    pub(super) fn installed_accesses(&self, name: &str) -> f64 {
        self.central_access_width(name, false) as f64
    }

    pub(super) fn central_access_width(&self, name: &str, purged: bool) -> i64 {
        if !matches!(name, "hq" | "rd") || self.level != ARCHITECT {
            return 1;
        }
        self.central_quota(name == "rd", purged)
            .width(self.initiator_bonus(name, purged))
    }

    pub(super) fn initiator_bonus(&self, name: &str, purged: bool) -> i64 {
        let live = self.view.run.as_ref().filter(|r| r.server == name);
        let mut best = 0;
        let success = self.arrival_succeeds(name);
        let source_bonus = |spec: &trace7_rules::cards::Run, counters: i64| {
            if !attacks(spec.target, name) {
                return 0;
            }
            spec.extra_access
                .on_arrival(success)
                .count(self.projected_memory().unused(), counters)
        };
        if let Some(run) = live
            .and_then(|r| r.source)
            .filter(|s| s.card().kind == Kind::Event)
            .and_then(|_| live?.instruction.as_ref())
        {
            best = source_bonus(run, 0);
        }
        for card in self.rig().filter(|p| !p.suppressed) {
            let Some(id) = card.id else { continue };
            let Some(def) = definition(id) else { continue };
            if let Some(current) = live {
                if current.source_handle.as_ref() == Some(&card.uid)
                    && let Some(run) = current.instruction.as_ref()
                {
                    let viruses = current
                        .virus_access
                        .filter(|_| !purged)
                        .map_or_else(|| self.counted_viruses(card, purged), |n| n as i64);
                    best = best.max(source_bonus(run, viruses));
                }
            } else {
                for (_, step) in def.run_abilities() {
                    best = best.max(source_bonus(step.run, self.counted_viruses(card, purged)));
                }
            }
        }
        best
    }

    /// Compare the breach before and after clearing viruses. Counters on
    /// a different program cannot extend this attack, and a short pile
    /// cannot yield more cards than it contains.
    pub(super) fn purge_access(&self, name: &str) -> Option<(i64, bool)> {
        use trace7_rules::cards::CorpEffect;
        let size = if name == "rd" {
            self.view.corp.deck
        } else {
            self.reply_hq_size(self.hand.len()) as i64
        };
        let before = self.central_access_width(name, false).min(size);
        let denied = before - self.central_access_width(name, true);
        if denied < 3 {
            return None;
        }
        let site = self.server(name);
        if site.ice.iter().any(|p| {
            !p.rezzed
                && !p.suppressed
                && defense::fee(p) <= self.credits
                && p.id.is_some_and(|id| {
                    effects(id, Event::RezzedAgainstThisServer)
                        .any(|e| matches!(e, Effect::Corp(CorpEffect::Purge)))
                })
        }) {
            return None;
        }
        let odds = if name == "rd" {
            self.rd_risk(before as usize)
        } else {
            Some(self.hq_risk(None, before as usize))
        };
        if odds.is_some_and(|(hit, _)| hit == 0.) {
            return None;
        }
        let guard = self.coverage_after(site, self.credits, None);
        if !self.can_enter(site, guard.mandatory_cost(), false) {
            return None;
        }
        let winning =
            odds.is_some_and(|(_, win)| win > 0.) && guard.tax <= self.view.runner.credits as f64;
        Some((denied, winning))
    }

    /// Open R&D can replace the entire lost stock in one reply. A tax
    /// can then be worth installing even if the first breach is wider:
    /// compare the growth denied over two replies with one reset. Do not
    /// take that trade when even one R&D card could end the game.
    pub(super) fn slows_regrowth(&self, site: &Server, wall: defense::Guard) -> bool {
        if site.id != "rd" || !self.rd_risk(1).is_some_and(|(_, win)| win == 0.) {
            return false;
        }
        let reset = self.central_access_width("rd", false) - self.central_access_width("rd", true);
        let visits = self.funded_breaches(
            site,
            self.coverage_after(site, self.credits, None)
                .mandatory_cost(),
        );
        let covered = self.funded_breaches(site, wall);
        if reset <= 0 || visits <= covered {
            return false;
        }
        let rig = tools::Tools::new(self);
        let width = |visits| rig.width(site, tools::Entry::direct(site), visits, rig.power);
        // The additional visit measures counters earned on the last
        // success, even when they cannot widen that same breach.
        let grown = width(visits + 1);
        let recovered = grown.saturating_sub(width(1));
        let delayed = grown.saturating_sub(width(covered + 1));
        recovered >= reset as usize
            && 2 * delayed >= reset as usize
            && self
                .rd_risk(width(covered.max(1)))
                .is_some_and(|(_, win)| win < 1.)
    }

    pub(super) fn purge_multiaccess(&self) -> Option<i64> {
        let (rd, rd_win) = self.purge_access("rd").unwrap_or_default();
        let (hq, _) = self.purge_access("hq").unwrap_or_default();
        let prevented = rd.max(hq);
        if prevented < 3 {
            return None;
        }
        let bill: i64 = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .flat_map(|id| effects(id, Event::Purged))
            .filter_map(|e| match e {
                Effect::TrashRandomHq { count, .. } => Some(i64::from(count)),
                _ => None,
            })
            .sum();
        let penalty =
            bill.min(self.hand.len() as i64) * if self.hand.iter().any(agenda) { 5 } else { 2 };
        Some(if rd_win && prevented >= 4 && penalty == 0 {
            125
        } else if 2 * prevented - penalty < 6 {
            0
        } else if prevented >= 4 {
            106
        } else {
            76
        })
    }

    /// Moving an agenda out of a crowded HQ can justify a narrow scoring
    /// window, provided the steal itself cannot win. Count prospective
    /// events only in the pressure estimate, never as guaranteed accesses.
    pub(super) fn relieves_hq(
        &self,
        candidate: Option<PrintId>,
        tax: f64,
        funds: i64,
        advances: i64,
    ) -> bool {
        let Some(id) = candidate else {
            return false;
        };
        let Some(points) = prize(id, false) else {
            return false;
        };
        if self.opponent.is_none()
            || points >= self.needed()
            || !self.hand.iter().any(|p| p.id == candidate)
        {
            return false;
        }
        let agendas = self.hand.iter().filter(agenda).count();
        let r = &self.view.runner;
        if agendas >= 3
            && self.credits >= 10
            && tax >= 4.
            && (advances == 0 || tax >= 6. || r.credits as f64 <= tax + 1.)
        {
            return true;
        }
        let Some(hq) = self.view.servers.iter().find(|site| site.id == "hq") else {
            return false;
        };
        if agendas as i64 >= self.view.corp.limit && agendas == self.hand.len() {
            // Every HQ access is a hit. Only expose the smallest prize
            // behind comparable protection. A one-use bypass already
            // spent reaching it cannot also justify a larger sacrifice.
            let central = self.coverage_after(hq, funds, None);
            return tax >= 3.
                && !central.stop
                && central.tax <= tax
                && !self
                    .hand
                    .iter()
                    .filter_map(|p| p.id.and_then(|id| prize(id, false)))
                    .any(|n| n < points);
        }
        if agendas < 2 || advances < 2 || tax < (r.credits + 1).max(3) as f64 {
            return false;
        }
        let (hit, _) = self.hq_risk(None, self.installed_accesses("hq") as usize);
        let extra = self
            .memory
            .knowledge
            .expected_extra_accesses(self.view, self.opponent, "hq");
        if hit + extra * agendas as f64 / (self.reply_hq_size(self.hand.len()) as f64) < 0.5 {
            return false;
        }
        let central = self.guard(hq, funds);
        !central.stop && central.tax < tax && central.tax <= (r.credits + 2) as f64
    }

    pub(super) fn urgent_central(&self, name: &str) -> bool {
        if !matches!(name, "hq" | "rd" | "archives") {
            return false;
        }
        let alternate = self.rig().filter(|p| !p.suppressed).any(|p| {
            matches!(
                (name, p.id.map(PrintId::name)),
                ("archives", Some("eru_ayase_pessoa")) | ("hq", Some("beatriz_friere_gonzalez"))
            )
        });
        if alternate {
            return true;
        }
        let draws = self.installed_accesses(name) as usize;
        match name {
            "hq" => self.hq_risk(None, draws).1 > 0.,
            "rd" => self.rd_risk(draws).is_some_and(|(_, win)| win > 0.),
            _ => {
                self.view
                    .corp
                    .discard
                    .iter()
                    .chain(self.server(name).root_contents())
                    .filter_map(|p| p.id.and_then(|id| prize(id, true)))
                    .sum::<usize>()
                    >= self.needed()
            }
        }
    }

    pub(super) fn needed(&self) -> usize {
        (self.view.runner.goal - self.view.runner.points).max(1) as usize
    }

    pub(super) fn hq_risk(&self, removed: Option<&Seen>, draws: usize) -> (f64, f64) {
        match removed {
            None => self.hq_risk_without(&[], draws),
            Some(p) => self.hq_risk_without(&[&p.uid], draws),
        }
        .probabilities()
    }

    pub(super) fn hq_risk_without(&self, removed: &[&str], draws: usize) -> Exposure {
        let mut size = 0;
        let mut prizes = Vec::new();
        for card in self.hand {
            if !removed.contains(&card.uid.as_str()) {
                size += 1;
                prizes.extend(card.id.and_then(|id| prize(id, false)));
            }
        }
        Exposure::random(self.reply_hq_size(size), draws, &prizes, self.needed())
    }

    pub(super) fn rd_risk(&self, draws: usize) -> Option<(f64, f64)> {
        self.rd_risk_for(draws, |_| true)
    }

    /// While running, an inaccessible agenda is a blank in the sample.
    /// Keep it in the denominator even when a click or payment is missing.
    pub(super) fn purchasable_breach(&self, site: &Server) -> Option<(f64, f64)> {
        // The run funds the steal even when the breach was redirected.
        let cash = self
            .runner_funds(self.server(&self.view.run.as_ref()?.server))
            .ordinary;
        self.purchasable_breach_at(site, cash, false)
    }

    pub(super) fn purchasable_breach_at(
        &self,
        site: &Server,
        cash: i64,
        purged: bool,
    ) -> Option<(f64, f64)> {
        let draws = self.central_access_width(&site.id, purged).max(0) as usize;
        let local = crate::prizes::SiteTax::active(site);
        let fees = self.taxes_with_local(local);
        let r = &self.view.runner;
        let payable = |id| {
            definition(id).is_none_or(|d| {
                let due = fees.steal_cost(0, Some(d));
                local.permits(self, id, site.id == "archives", Some(d))
                    && r.clicks >= due.clicks
                    && cash >= self.root_entry_fee(site) + due.credits
                    && r.hand_size as i64 >= fees.grip + self.entry_grip(site, d, self.credits, 0)
                    && self.steal_rig_shortfall(d) == 0
            })
        };
        self.breach_risk(site, draws, payable)
    }

    /// Only an ordinary breach of the attacked server threatens its agendas.
    pub(super) fn direct_theft(run: &trace7_rules::observation::Run) -> bool {
        !run.no_access
            && !run.no_steal
            && !run.source.and_then(definition).is_some_and(|d| {
                d.run_notes.redirect.is_some()
                    || d.run_notes.instead.is_some()
                    || d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::BreachInstead { .. }))
            })
    }

    /// The attack has already reached this instruction. Replaying the outer
    /// ice would price stops the Runner has passed. Staged picks still sit
    /// in HQ until commit, so count only the remaining offered copies.
    pub(super) fn protect_hq_pick(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::observation::Interaction;
        let run = self.view.run.as_ref()?;
        if !self.shared_hard_policy()
            || run.server != "hq"
            || run.temporary
            || !Self::direct_theft(run)
        {
            return None;
        }
        let site = self.server("hq");
        let needed = self.needed() as i64;
        let draws = self.central_access_width("hq", false).max(0) as usize;
        let penalty = self.steal_taxes(site).points;
        let points = |o: &Offer| {
            if o.unselect || !matches!(o.interaction, Some(Interaction::ShuffleFromHq)) || !legal(o)
            {
                return None;
            }
            let id = o.id?;
            let n = prize(id, false)? as i64 - penalty;
            (n > 0).then_some((id, n))
        };
        let (id, value) = points(a)?;
        if draws == 0 {
            return None;
        }
        if value >= needed {
            let (credits, clicks, cards) = self.future_steal(site, id)?;
            let runner = &self.view.runner;
            return (credits <= self.runner_funds(site).ordinary
                && clicks <= runner.clicks
                && cards <= runner.hand_size as i64)
                .then_some(180 + value);
        }
        if draws == 1 || self.steal_once(false) {
            return None;
        }
        // As in the breach planner, combine only free steals. Two prizes
        // may be individually affordable using the same last credit.
        let free = |id| {
            self.continued_stake(site, id)
                .is_some_and(|(cost, _)| cost == Default::default())
        };
        if !free(id) {
            return None;
        }
        let mut prizes: Vec<_> = self
            .view
            .offers
            .iter()
            .filter_map(points)
            .filter_map(|(id, n)| free(id).then_some(n))
            .collect();
        prizes.sort_unstable_by_key(|&n| std::cmp::Reverse(n));
        // Once the remaining accesses cannot win, preserve HQ cover.
        (prizes.into_iter().take(draws).sum::<i64>() >= needed).then_some(180 + value)
    }

    /// In Archives or a remote every card in the relevant pile or root
    /// is accessible. Their agendas cannot bleed into other servers.
    pub(super) fn breach_risk(
        &self,
        site: &Server,
        draws: usize,
        payable: impl Fn(PrintId) -> bool,
    ) -> Option<(f64, f64)> {
        match site.id.as_str() {
            "rd" => self.rd_risk_for(draws, payable),
            "hq" => {
                let prizes: Vec<_> = self
                    .hand
                    .iter()
                    .filter_map(|p| prize(p.id.filter(|&id| payable(id))?, false))
                    .collect();
                Some(sample(
                    self.reply_hq_size(self.hand.len()),
                    draws,
                    &prizes,
                    self.needed(),
                ))
            }
            _ => {
                let archives = site.id == "archives";
                let points = self
                    .visible_access_pool(site)
                    .filter_map(|p| prize(p.id.filter(|&id| payable(id))?, archives))
                    .sum::<usize>();
                Some((
                    f64::from(u8::from(points > 0)),
                    f64::from(u8::from(points >= self.needed())),
                ))
            }
        }
    }

    /// Recycled cards change membership and invalidate the remembered
    /// order. Keep spent cards and the score out of the unseen sample.
    pub(super) fn shuffled_risk(
        &self,
        payment: &recycle::Recycle<'_>,
        draws: usize,
    ) -> Option<(f64, f64)> {
        let mut pool = self.remaining_corp_deck()?;
        for card in payment.from_hand.iter().chain(&payment.from_archives) {
            *pool.entry(card.id?).or_default() += 1;
        }
        let size = (self.view.corp.deck + payment.total()) as usize;
        let mut prizes = Vec::new();
        for (id, copies) in pool {
            if let Some(n) = prize(id, false) {
                prizes.extend(std::iter::repeat_n(n, usize::from(copies)));
            }
        }
        Some(sample(size, draws, &prizes, self.needed()))
    }

    fn rd_risk_for(&self, draws: usize, payable: impl Fn(PrintId) -> bool) -> Option<(f64, f64)> {
        self.rd_risk_after(0, draws, payable)
    }

    // A planned draw moves only known cards. Those cards are still
    // excluded from the unknown sample below the access window.
    fn rd_risk_after(
        &self,
        skip: usize,
        draws: usize,
        payable: impl Fn(PrintId) -> bool,
    ) -> Option<(f64, f64)> {
        self.sample_rd(skip, draws, self.needed(), |id| {
            payable(id).then(|| prize(id, false)).flatten()
        })
        .map(Exposure::probabilities)
    }

    /// The same sample prices a breach of R&D and the risk of moving
    /// its top cards to Archives, where agenda values can differ.
    pub(super) fn sample_rd(
        &self,
        skip: usize,
        draws: usize,
        needed: usize,
        points_for: impl Fn(PrintId) -> Option<usize>,
    ) -> Option<Exposure> {
        let size = self.view.corp.deck.max(0) as usize;
        let draws = draws.min(size.checked_sub(skip)?);
        let mut picks = 0;
        let mut points = 0;
        let mut hit = false;
        for &id in self
            .memory
            .knowledge
            .depths()
            .iter()
            .skip(skip)
            .take(draws)
            .flatten()
        {
            picks += 1;
            if let Some(n) = points_for(id) {
                points += n;
                hit = true;
            }
        }
        if points >= needed || picks == draws {
            return Some(Exposure {
                hit: f64::from(u8::from(hit)),
                win: f64::from(u8::from(points >= needed)),
                points: points as f64,
            });
        }
        let (unseen, prizes) = self.unseen_prizes(points_for)?;
        let mut risk = Exposure::random(unseen, draws - picks, &prizes, needed - points);
        risk.points += points as f64;
        if hit {
            risk.hit = 1.;
        }
        Some(risk)
    }
    pub(super) fn unseen_prizes(
        &self,
        points_for: impl Fn(PrintId) -> Option<usize>,
    ) -> Option<(usize, Vec<usize>)> {
        let (unseen, pool) = self.unseen_pool()?;
        let mut prizes = Vec::new();
        for (id, copies) in pool {
            if let Some(points) = points_for(id) {
                prizes.extend(std::iter::repeat_n(points, usize::from(copies)));
            }
        }
        Some((unseen, prizes))
    }

    pub(super) fn unseen_pool(&self) -> Option<(usize, List)> {
        let size = self.view.corp.deck.max(0) as usize;
        // A known card deeper than the access window is also unavailable
        // as a random draw. If the registered pool is inconsistent, abstain.
        let mut pool = self.remaining_corp_deck()?;
        let mut unseen = size;
        for &id in self.memory.knowledge.depths().iter().flatten() {
            let count = pool.get_mut(&id)?;
            *count = count.checked_sub(1)?;
            unseen = unseen.checked_sub(1)?;
        }
        Some((unseen, pool))
    }
}

/// Across separate breaches HQ can show the same cards again. Within
/// each breach a fresh sample excludes cards just accessed in that breach.
fn hq_samples(size: usize, first: usize, repeat: usize, runs: usize) -> Vec<f64> {
    unique_hq(size, first, (1..runs).map(|_| repeat))
}

fn unique_hq(size: usize, first: usize, further: impl Iterator<Item = usize>) -> Vec<f64> {
    let mut mass = vec![0.; size + 1];
    mass[first.min(size)] = 1.;
    for repeat in further {
        for j in 0..repeat.min(size) {
            for seen in (j..size).rev() {
                let new = mass[seen] * (size - seen) as f64 / (size - j) as f64;
                mass[seen] -= new;
                mass[seen + 1] += new;
            }
        }
    }
    mass
}

impl Seat<'_> {
    /// Count ordinary breaches available to the visible rig next turn.
    /// Spend hosted money once and refresh bad publicity on each run.
    fn funded_breaches(&self, site: &Server, wall: defense::Guard) -> usize {
        self.breaches_after_install(site, wall, None)
    }

    /// A Runner draining HQ can accept optional hits instead of buying
    /// every break. Only count repeat trips the visible rig can sustain.
    pub(super) fn can_drain_savings(&self, bank: i64) -> bool {
        let loss = self.success_drain("hq", bank);
        if loss == 0 || !self.arrival_succeeds("hq") {
            return false;
        }
        let runs = 1 + (bank - 1) / loss;
        if runs > self.runner_turn_clicks() {
            return false;
        }
        let hq = self.server("hq");
        let wall = self.guard(hq, bank).mandatory_cost();
        !wall.purged
            && (runs == 1 || !wall.single_use)
            && runs * (wall.grip + wall.mandatory_damage()) <= self.view.runner.hand_size as i64
            && self.funded_breaches(hq, wall) >= runs as usize
    }

    fn breaches_after_install(
        &self,
        site: &Server,
        wall: defense::Guard,
        tool: Option<i64>,
    ) -> usize {
        self.paid_breaches(site, wall, tool, 0)
    }

    /// A debit takes the ordinary pool now. Hosted balances, turn income
    /// and click-funded recovery can still finance the next attack.
    pub(super) fn debit_value(&self, loss: i64, gain: i64, fee: i64) -> i64 {
        if loss <= 0 {
            return 0;
        }
        let bank = self.credits + gain - fee;
        let mut effect = 0;
        for site in &self.view.servers {
            let staged = site.root_contents().any(agenda);
            if !staged && !matches!(site.id.as_str(), "hq" | "rd") {
                continue;
            }
            let before = self.funded_breaches(site, self.guard(site, self.credits));
            let after = self.paid_breaches(site, self.guard(site, bank), None, loss);
            if before != after {
                let closes = before == 0 || after == 0;
                let change = if closes && staged {
                    42
                } else if closes {
                    20
                } else {
                    5
                };
                effect += if before > after { change } else { -change };
            }
        }
        let wait = (0..=4)
            .find(|n| self.contest_bank(*n) - loss >= self.view.runner.credits)
            .unwrap_or(4);
        (26 + 7 * loss.min(6) + 10 * wait + 12 * (gain - fee) + effect.clamp(-50, 50)).max(0)
    }

    fn paid_breaches(
        &self,
        site: &Server,
        wall: defense::Guard,
        tool: Option<i64>,
        debit: i64,
    ) -> usize {
        let available = 4 - i64::from(tool.is_some());
        if wall.stop {
            return 0;
        }
        let (gate, clicks) = wall.gate.unwrap_or_default();
        let bad_pub = self.view.corp.bad_pub;
        let shared = self.run_funding(site) - bad_pub;
        let mut best = 0;
        for (spent, tax) in wall.passages() {
            let per_run = 1 + spent;
            let max = available / per_run;
            'attempt: for runs in (best + 1..=max).rev() {
                let entry = wall.entry.visits(runs, true, true);
                let spare = available - runs * per_run - entry.clicks;
                if spare < 0 {
                    continue;
                }
                let options = if clicks > 0 {
                    runs.min(spare / clicks)
                } else {
                    0
                };
                let clicked = (tax - bad_pub as f64).max(0.);
                let paid = (tax + gate as f64 - bad_pub as f64).max(0.);
                for gates in 0..=options {
                    let bank = self.contest_bank(spare - gates * clicks)
                        - entry.credits
                        - tool.unwrap_or_default()
                        - debit;
                    if bank < 0 {
                        continue;
                    }
                    let money = bank + shared;
                    if money as f64 >= gates as f64 * clicked + (runs - gates) as f64 * paid {
                        best = runs;
                        break 'attempt;
                    }
                }
            }
        }
        best as usize
    }

    pub(super) fn central_odds(
        &self,
        site: &Server,
        wall: defense::Guard,
        removed: Option<&Seen>,
    ) -> Option<(f64, f64)> {
        if self.opponent.is_some()
            && self.view.active.is_corp()
            && matches!(site.id.as_str(), "hq" | "rd")
        {
            return self
                .central_turn_exposure(site, wall, removed)
                .map(|line| (line.hit, line.win));
        }
        let runs = self.funded_breaches(site, wall);
        if runs == 0 {
            return Some((0., 0.));
        }
        let width = self.installed_accesses(&site.id) as usize;
        if site.id == "rd" {
            // Ordinary runs see the same top card. Count growth only on the
            // route that can actually use each previous run's new counters.
            let depth = if runs > 1 {
                self.rig()
                    .filter(|p| !p.suppressed)
                    .filter_map(|p| p.id)
                    .filter_map(|id| {
                        let d = definition(id)?;
                        d.run_abilities()
                            .any(|(_, step)| {
                                step.run.target == Target::Rd
                                    && step.run.extra_access == Access::Virus
                            })
                            .then_some(id)
                    })
                    .flat_map(|id| effects(id, Event::SuccessfulRdEnded))
                    .filter_map(|e| match e {
                        Effect::OptionalVirus(n) => Some(usize::from(n)),
                        _ => None,
                    })
                    .max()
                    .unwrap_or_default()
            } else {
                0
            };
            return self.rd_risk(width + (runs - 1) * depth);
        }
        Some(self.hq_odds(runs, removed, None))
    }

    /// The Runner sees HQ after the Corp's mandatory discard. A spare
    /// non-agenda already leaving this hand cannot dilute that breach.
    /// Bank-based limits and imminent agenda discards require a different
    /// forecast. A live access always uses the actual visible hand size.
    pub(super) fn reply_hq_size(&self, proposed: usize) -> usize {
        let limit = self.view.corp.limit.max(0) as usize;
        if proposed <= limit
            || !self.compare_corp_plans()
            || self.opponent.is_none()
            || self.bank_hq()
            || self.hand.iter().filter(agenda).count() >= limit
        {
            return proposed;
        }
        limit
    }

    /// Share the access stock and without-replacement calculation
    /// with the central breach forecast.
    pub(super) fn hq_share(&self, size: usize, count: usize) -> f64 {
        let size = self.reply_hq_size(size);
        let tools = tools::Tools::new(self);
        let site = self.server("hq");
        let visits = tools.clicks.min(count);
        let first = tools.width(site, tools::Entry::direct(site), 1, tools.power);
        tools
            .sample_hq(size, first, visits, tools.power)
            .into_iter()
            .enumerate()
            .map(|(k, p)| p * k as f64 / size as f64)
            .sum()
    }

    fn hq_odds(&self, runs: usize, removed: Option<&Seen>, drawn: Option<usize>) -> (f64, f64) {
        let width = self.installed_accesses("hq") as usize;
        let size = self
            .hand
            .len()
            .saturating_sub(usize::from(removed.is_some()))
            + usize::from(drawn.is_some());
        let size = self.reply_hq_size(size);
        let mut prizes: Vec<_> = self
            .hand
            .iter()
            .filter(|p| !removed.is_some_and(|r| r.uid == p.uid))
            .filter_map(|p| prize(p.id?, false))
            .collect();
        if let Some(points) = drawn.filter(|n| *n > 0) {
            prizes.push(points);
        }
        let once: usize = self
            .rig()
            .filter_map(|p| p.live_text())
            .flat_map(|d| d.modifiers)
            .filter_map(|m| match m {
                Modifier::FirstBreachHq(n) => Some(usize::from(*n)),
                _ => None,
            })
            .sum();
        let repeat = width.saturating_sub(once).max(1);
        let mut odds = (0., 0.);
        for (seen, p) in hq_samples(size, width, repeat, runs)
            .into_iter()
            .enumerate()
        {
            if p > 0. {
                let (hit, win) = sample(size, seen, &prizes, self.needed());
                odds.0 += p * hit;
                odds.1 += p * win;
            }
        }
        odds
    }

    pub(super) fn central_relief(&self, site: &Server, ice: &Seen, cash: i64) -> Option<f64> {
        let before = self.central_odds(site, self.guard(site, cash), None)?;
        if before.0 == 0. {
            return Some(0.);
        }
        let after = self.coverage_after(site, cash - site.ice.len() as i64, Some(ice));
        let after = self.central_odds(site, after, Some(ice))?;
        let reduction = before.0 - after.0 + 2. * (before.1 - after.1);
        Some(if reduction < 0.1 {
            0.
        } else {
            (5. + 9. * reduction).min(10.5)
        })
    }
}

#[cfg(test)]
mod sightings;
