//! Immediate breach risk using only the Corp's hand and its accounted
//! deck list. Repeat-run events influence placement, not this sample.
use super::*;
use crate::prizes::{combinations, prize};
use trace7_rules::cards::{Access, Event, RunnerEffect, Target, effects};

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

fn attacks(target: Target, name: &str) -> bool {
    matches!(
        (target, name),
        (Target::Hq, "hq")
            | (Target::Rd, "rd")
            | (Target::Any | Target::Central | Target::HqOrRd, _)
    )
}

impl Seat<'_> {
    /// Only one card can start the run. Before it begins, price the
    /// strongest visible option. Once started use the public source,
    /// preserving its handle so a second copy contributes no counters.
    pub(super) fn installed_accesses(&self, name: &str) -> f64 {
        self.central_access_width(name, false) as f64
    }

    fn central_access_width(&self, name: &str, purged: bool) -> i64 {
        let (breach, count) = match name {
            "rd" => (Event::RdBreach, Event::RdAccessCount),
            "hq" => (Event::HqBreach, Event::HqAccessCount),
            _ => return 1,
        };
        if self.level != ARCHITECT {
            return 1;
        }
        let live = self.view.run.as_ref().filter(|r| r.server == name);
        let runner = &self.view.runner;
        let mut draws: i64 = 1;
        let mut best = 0;
        let mut multi = false;
        if let Some(id) = runner.active_identity {
            for m in definition(id).into_iter().flat_map(|d| d.modifiers) {
                if let Modifier::ExtraWithoutBreaking(n) = *m {
                    draws += i64::from(n);
                }
            }
        }
        let source_bonus = |e: &Effect, counters: i64| match e {
            Effect::StartRun(spec) if attacks(spec.target, name) => match spec.extra_access {
                Access::Virus => counters,
                Access::Extra(n) => i64::from(n),
                Access::UnusedMemory(n) => {
                    (runner.max_memory - runner.memory).clamp(0, i64::from(n))
                }
                _ => 0,
            },
            _ => 0,
        };
        if let Some(source) = live
            .and_then(|r| r.source)
            .filter(|s| s.card().kind == Kind::Event)
            .and_then(definition)
        {
            best = source
                .play
                .iter()
                .map(|e| source_bonus(e, 0))
                .max()
                .unwrap_or(0);
        }
        for card in self.rig().filter(|p| !p.suppressed) {
            let viruses = if purged { 0 } else { card.counters.virus };
            let Some(id) = card.id else { continue };
            let Some(def) = definition(id) else { continue };
            for &m in def.modifiers {
                draws += match m {
                    Modifier::FirstBreachHq(n)
                        if name == "hq"
                            && (live.is_none() || !card.used.first().copied().unwrap_or(false)) =>
                    {
                        i64::from(n)
                    }
                    Modifier::ExtraCentralWhenTagged(n) if runner.tags > 0 => i64::from(n),
                    Modifier::ExtraBreach(t, n) if attacks(t, name) => i64::from(n),
                    _ => 0,
                };
            }
            if live.is_none_or(|r| r.source_handle.as_ref() == Some(&card.uid)) {
                for e in def.abilities.iter().flat_map(|a| a.effects()) {
                    best = best.max(source_bonus(e, viruses));
                }
            }
            for e in effects(id, breach) {
                if let Effect::Runner(RunnerEffect::ExtraAccessForPower(n)) = e {
                    draws += card.counters.power.min(i64::from(n));
                }
            }
            if effects(id, count)
                .any(|e| matches!(e, Effect::Runner(RunnerEffect::ExtraAccessPerVirus)))
            {
                draws += viruses;
            }
            multi |= name == "rd"
                && effects(id, Event::RdMultiAccess)
                    .any(|e| matches!(e, Effect::Runner(RunnerEffect::ExtraMultiAccess)));
        }
        let total = draws + best;
        total + i64::from(total > 1 && multi)
    }

    /// Compare the breach before and after clearing viruses. Counters on
    /// a different program cannot extend this attack, and a short pile
    /// cannot yield more cards than it contains.
    pub(super) fn purge_multiaccess(&self) -> Option<i64> {
        use trace7_rules::cards::CorpEffect;
        let mut prevented = 0;
        let mut rd_win = false;
        for (name, size) in [("rd", self.view.corp.deck), ("hq", self.hand.len() as i64)] {
            let before = self.central_access_width(name, false).min(size);
            let denied = before - self.central_access_width(name, true);
            if denied < 3 {
                continue;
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
                continue;
            }
            let odds = if name == "rd" {
                self.rd_risk(before as usize)
            } else {
                Some(self.hq_risk(None, before as usize))
            };
            if odds.is_some_and(|(hit, _)| hit == 0.) {
                continue;
            }
            if name == "rd" && odds.is_some_and(|(_, win)| win > 0.) {
                let guard = self.coverage_after(site, self.credits, None);
                rd_win = !guard.stop && guard.tax <= self.view.runner.credits as f64;
            }
            prevented = prevented.max(denied);
        }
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
        if agendas as i64 >= self.view.corp.limit
            && agendas == self.hand.len()
            && tax >= 3.
            && !self
                .hand
                .iter()
                .filter_map(|p| p.id.and_then(|id| prize(id, false)))
                .any(|n| n < points)
        {
            let central = self.coverage_after(hq, funds, None);
            if !central.stop && central.tax <= tax {
                return true;
            }
        }
        if agendas < 2 || advances < 2 || tax < (r.credits + 1).max(3) as f64 {
            return false;
        }
        let (hit, _) = self.hq_risk(None, self.installed_accesses("hq") as usize);
        let extra = self
            .memory
            .knowledge
            .expected_extra_accesses(self.view, self.opponent, "hq");
        if hit + extra * agendas as f64 / (self.hand.len() as f64) < 0.5 {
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
                    .chain(&self.server(name).root)
                    .filter_map(|p| p.id.and_then(|id| prize(id, true)))
                    .sum::<usize>()
                    >= self.needed()
            }
        }
    }

    fn needed(&self) -> usize {
        (self.view.runner.goal - self.view.runner.points).max(1) as usize
    }

    pub(super) fn hq_risk(&self, removed: Option<&Seen>, draws: usize) -> (f64, f64) {
        let mut size = 0;
        let mut prizes = Vec::new();
        for card in self.hand {
            if !removed.is_some_and(|p| card.uid == p.uid) {
                size += 1;
                prizes.extend(card.id.and_then(|id| prize(id, false)));
            }
        }
        sample(size, draws, &prizes, self.needed())
    }

    pub(super) fn rd_risk(&self, draws: usize) -> Option<(f64, f64)> {
        let size = self.view.corp.deck.max(0) as usize;
        let draws = draws.min(size);
        let mut picks = 0;
        let mut points = 0;
        let mut hit = false;
        for id in self.memory.knowledge.prefix().take(draws) {
            picks += 1;
            if let Some(n) = prize(id, false) {
                points += n;
                hit = true;
            }
        }
        if points >= self.needed() || picks == draws {
            return Some((
                f64::from(u8::from(hit)),
                f64::from(u8::from(points >= self.needed())),
            ));
        }
        // A known card deeper than the access window is also unavailable
        // as a random draw. If the registered pool is inconsistent, abstain.
        let mut pool = self.remaining_corp_deck()?;
        let mut unseen = size;
        for id in self.memory.knowledge.prefix() {
            let count = pool.get_mut(&id)?;
            *count = count.checked_sub(1)?;
            unseen = unseen.checked_sub(1)?;
        }
        let mut prizes = Vec::new();
        for (id, copies) in pool {
            if let Some(points) = prize(id, false) {
                prizes.extend(std::iter::repeat_n(points, usize::from(copies)));
            }
        }
        let (random, win) = sample(unseen, draws - picks, &prizes, self.needed() - points);
        Some((if hit { 1. } else { random }, win))
    }
}

/// Across separate breaches HQ can show the same cards again. Within
/// each breach a fresh sample excludes cards just accessed in that breach.
fn hq_samples(size: usize, first: usize, repeat: usize, runs: usize) -> Vec<f64> {
    let mut mass = vec![0.; size + 1];
    mass[first.min(size)] = 1.;
    for _ in 1..runs {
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
        if wall.stop {
            return 0;
        }
        let (gate, clicks) = wall.gate.unwrap_or_default();
        let bad_pub = self.view.corp.bad_pub;
        let shared = self.run_funding(site) - bad_pub;
        let mut best = 0;
        for (spent, tax) in wall.passages() {
            let per_run = 1 + spent;
            let max = if site.id == "rd" { 1 } else { 4 / per_run };
            'attempt: for runs in (best + 1..=max).rev() {
                let spare = 4 - runs * per_run;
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
                    let money = self.contest_bank(spare - gates * clicks) + shared;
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
        let runs = self.funded_breaches(site, wall);
        if runs == 0 {
            return Some((0., 0.));
        }
        let width = self.installed_accesses(&site.id) as usize;
        if site.id == "rd" {
            // An ordinary repeat R&D breach starts at the same top card.
            return self.rd_risk(width);
        }
        let size = self
            .hand
            .len()
            .saturating_sub(usize::from(removed.is_some()));
        let once: usize = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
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
                let (hit, win) = self.hq_risk(removed, seen);
                odds.0 += p * hit;
                odds.1 += p * win;
            }
        }
        Some(odds)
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
