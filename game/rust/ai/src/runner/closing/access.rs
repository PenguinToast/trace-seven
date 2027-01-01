//! Enumerate what the Runner could see during a breach. Source deck
//! positions and hand handles never form part of an observation. A
//! missing distribution is uncertainty, not evidence of a safe access.
use super::*;
const LIMIT: usize = 64;
const BLIND: usize = 3;
const EPS: f64 = 1e-12;
type Copies = (PrintId, usize);

#[derive(Default, Clone, Copy)]
pub(super) struct Reserve {
    ice: usize,
    upgrades: usize,
}

impl Reserve {
    pub(super) fn on(seat: &Seat<'_>, site: &Server) -> Self {
        let unknown = |p: &&Seen| p.print().is_none();
        let free = seat.hidden_prize_slot(site);
        Self {
            ice: site.ice.iter().filter(unknown).count(),
            upgrades: site
                .root_slots()
                .iter()
                .filter(unknown)
                .filter(|p| seat.memory.knowledge.known_root(&p.uid).is_none())
                .count()
                .saturating_sub(usize::from(free)),
        }
    }
    pub(super) fn count(self) -> usize {
        self.ice + self.upgrades
    }
    fn available(self, pile: &[Copies], id: PrintId) -> Option<f64> {
        let mut free = 1.;
        for (kind, held) in [(Kind::Ice, self.ice), (Kind::Upgrade, self.upgrades)] {
            if held == 0 {
                continue;
            }
            let total: usize = pile
                .iter()
                .filter(|(p, _)| p.card().kind == kind)
                .map(|(_, n)| n)
                .sum();
            let remaining = total.checked_sub(held)?;
            if id.card().kind == kind {
                free = remaining as f64 / total as f64;
            }
        }
        Some(free)
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub(super) struct Face {
    pub print: PrintId,
    pub advances: i64,
}

#[derive(Debug)]
pub(super) struct Row {
    pub probability: f64,
    pub cards: Vec<Face>,
}

#[derive(Default)]
struct Breach<'a> {
    // A public deck contains copies, never a hidden order.
    unseen: Vec<Copies>,
    held: Vec<Copies>,
    rd: &'a [Option<PrintId>],
    reserve: Reserve,
    remembered_root: Option<PrintId>,
    placement: Option<f64>,
    pile_odds: Option<f64>,
    // Prior for a hidden installation, which need not be a random draw.
    prior: &'a [(PrintId, f64)],
    path: Vec<Face>,
    rows: Vec<Row>,
}

// Condition the most plausible remote score on the hits and misses
// already sampled. Never remove another copy for a second remote.
pub(super) fn next_hit(
    placement: Option<f64>,
    odds: f64,
    [a, b]: [usize; 2],
    prizes: usize,
    misses: usize,
) -> Option<f64> {
    let hits = prizes as f64;
    let slots = (prizes + misses) as f64;
    let p = if let Some(placed) = placement {
        let yes = placed * hits / (prizes + a).max(1) as f64;
        let no = (1. - placed) * misses as f64 / (misses + b).max(1) as f64;
        (hits - yes / (yes + no)) / (slots - 1.)
    } else {
        hits / slots
    };
    (-EPS..=1. + EPS).contains(&p).then(|| {
        let p = p.clamp(0., 1.);
        p * crate::knowledge::likelihood(p, odds)
    })
}

impl Breach<'_> {
    fn collect(mut self, site: &Server, corp: &Player, width: usize) -> Option<Vec<Row>> {
        let mut unknown = None;
        for card in site.root_contents() {
            let advances = card.counters.advancement;
            if let Some(print) = card.id.or(card.seen_id) {
                self.path.push(Face { print, advances });
            } else if unknown.replace(advances).is_some() {
                return None;
            }
        }
        // Keep the single covered slot last, as in goals::settle.
        if let Some(print) = self.remembered_root {
            self.path.push(Face {
                print,
                advances: unknown.take()?,
            });
        }
        match (site.id.as_str(), unknown) {
            ("archives" | "hq" | "rd", Some(_)) => return None,
            ("archives", None) => {
                let mut hidden = 0;
                for card in &corp.discard {
                    if let Some(print) = card.id.or(card.seen_id) {
                        self.path.push(Face { print, advances: 0 });
                    } else {
                        hidden += 1;
                    }
                }
                if hidden > BLIND {
                    return None;
                }
                self.archives(hidden, 0)?;
            }
            (central @ ("hq" | "rd"), None) => {
                let hq = central == "hq";
                let size = if hq {
                    corp.hand_size
                } else {
                    usize::try_from(corp.deck).ok()?
                };
                let draws = width.min(size);
                let held = self.held.iter().map(|(_, n)| n).sum::<usize>();
                let blind = if hq {
                    size.checked_sub(held)?
                } else {
                    draws - self.rd.iter().take(draws).flatten().count()
                };
                if draws > LIMIT || (if hq { draws } else { blind }) > BLIND {
                    return None;
                }
                if draws > 0
                    && blind > 0
                    && self.counts()?.0 + held + self.rd.iter().flatten().count()
                        < usize::try_from(corp.deck).ok()? + corp.hand_size
                {
                    return None;
                }
                self.central(
                    0,
                    draws,
                    if hq { Some((size, blind)) } else { None },
                    [0, 0],
                    1.,
                )?;
            }
            (_, Some(advances)) => {
                if self
                    .path
                    .iter()
                    .any(|f| f.print.card().kind != Kind::Upgrade)
                {
                    return None;
                }
                self.reserve = Reserve::default();
                self.single(1., advances)?;
            }
            (_, None) => self.save(1.)?,
        }
        if self.rows.is_empty() {
            return None;
        }
        // Every Archives multiset is a distinct Corp reply.
        if site.id != "archives"
            && (self.rows.iter().map(|r| r.probability).sum::<f64>() - 1.).abs() > EPS
        {
            return None;
        }
        Some(self.rows)
    }

    fn save(&mut self, probability: f64) -> Option<()> {
        if self.rows.len() == LIMIT || !probability.is_finite() || probability <= 0. {
            return None;
        }
        self.rows.push(Row {
            probability,
            cards: self.path.clone(),
        });
        Some(())
    }

    fn counts(&self) -> Option<(usize, usize)> {
        let mut total = 0;
        let mut agendas = 0;
        for &(p, n) in &self.unseen {
            total += n;
            if p.card().kind == Kind::Agenda {
                agendas += n;
            }
        }
        Some((total.checked_sub(self.reserve.count())?, agendas))
    }

    fn single(&mut self, mass: f64, advances: i64) -> Option<()> {
        let mut hit = 0.;
        for &(print, p) in self.prior {
            if p == 0. {
                continue;
            }
            if !self
                .unseen
                .iter()
                .any(|&(id, n)| id == print && n > 0 && id.card().kind == Kind::Agenda)
            {
                return None;
            }
            hit += p;
            self.path.push(Face { print, advances });
            self.save(p)?;
            self.path.pop();
        }
        if hit > mass + EPS {
            return None;
        }
        if hit >= mass {
            return Some(());
        }
        let (total, prizes) = self.counts()?;
        let misses = total.checked_sub(prizes)?;
        if misses == 0 {
            return None;
        }
        for i in 0..self.unseen.len() {
            let (print, n) = self.unseen[i];
            if n == 0 || print.card().kind == Kind::Agenda {
                continue;
            }
            let free = self.reserve.available(&self.unseen, print)?;
            if free == 0. {
                continue;
            }
            self.path.push(Face { print, advances });
            self.save((mass - hit) * n as f64 * free / misses as f64)?;
            self.path.pop();
        }
        Some(())
    }

    fn archives(&mut self, left: usize, from: usize) -> Option<()> {
        if left == 0 {
            return self.save(1.);
        }
        if left > self.counts()?.0 {
            return None;
        }
        for i in from..self.unseen.len() {
            let (print, n) = self.unseen[i];
            if n == 0 || self.reserve.available(&self.unseen, print)? == 0. {
                continue;
            }
            self.unseen[i].1 -= 1;
            self.path.push(Face { print, advances: 0 });
            self.archives(left - 1, i)?;
            self.path.pop();
            self.unseen[i].1 += 1;
        }
        Some(())
    }

    fn central(
        &mut self,
        i: usize,
        draws: usize,
        hq: Option<(usize, usize)>,
        sampled: [usize; 2],
        mut mass: f64,
    ) -> Option<()> {
        if i == draws {
            return self.save(mass);
        }
        if let Some((size, blind)) = hq {
            for j in 0..self.held.len() {
                let (print, n) = self.held[j];
                if n == 0 {
                    continue;
                }
                self.held[j].1 -= 1;
                self.path.push(Face { print, advances: 0 });
                self.central(
                    i + 1,
                    draws,
                    hq,
                    sampled,
                    mass * n as f64 / (size - i) as f64,
                )?;
                self.path.pop();
                self.held[j].1 += 1;
            }
            mass *= (blind - sampled[0] - sampled[1]) as f64 / (size - i) as f64;
            if mass == 0. {
                return Some(());
            }
        } else if let Some(&Some(print)) = self.rd.get(i) {
            self.path.push(Face { print, advances: 0 });
            self.central(i + 1, draws, hq, sampled, mass)?;
            self.path.pop();
            return Some(());
        }
        let (total, prizes) = self.counts()?;
        let misses = total.checked_sub(prizes)?;
        let p = next_hit(
            self.placement,
            self.pile_odds.unwrap_or(1.),
            sampled,
            prizes,
            misses,
        )?;
        for j in 0..self.unseen.len() {
            let (print, n) = self.unseen[j];
            if n == 0 {
                continue;
            }
            let group = usize::from(print.card().kind != Kind::Agenda);
            let (chance, pool) = [(p, prizes), (1. - p, misses)][group];
            if chance == 0. {
                continue;
            }
            let free = self.reserve.available(&self.unseen, print)?;
            if free == 0. {
                continue;
            }
            let mut used = sampled;
            used[group] += 1;
            self.unseen[j].1 -= 1;
            self.path.push(Face { print, advances: 0 });
            self.central(
                i + 1,
                draws,
                hq,
                used,
                mass * chance * n as f64 * free / pool as f64,
            )?;
            self.path.pop();
            self.unseen[j].1 += 1;
        }
        Some(())
    }
}

impl Seat<'_> {
    /// A known safe top card and an otherwise dangerous deck are compatible.
    /// Reject a potential hit only if every feasible observation omits it.
    pub(in crate::runner) fn reachable_on_breach(
        &self,
        server: &str,
        threat: PrintId,
    ) -> Option<bool> {
        let memory = &self.memory.knowledge;
        if (server == "hq" && memory.known_hq().next().is_none())
            || (server == "rd" && memory.depths().is_empty())
        {
            return None;
        }
        let rows = self.possible_accesses(server)?;
        Some(
            rows.into_iter()
                .any(|r| r.cards.iter().any(|f| f.print == threat)),
        )
    }

    pub(super) fn possible_accesses(&self, server: &str) -> Option<Vec<Row>> {
        let width = self.access_width(server == "rd", Access::None, None).max(1) as usize;
        self.access_samples(server, width)
    }

    pub(super) fn access_samples(&self, server: &str, width: usize) -> Option<Vec<Row>> {
        let site = self.view.servers.iter().find(|s| s.id == server)?;
        self.samples_for_site(site, width)
    }

    // A run forecast can change the root before the breach. Sample
    // that root while accounting for known copies on the real board.
    pub(super) fn samples_for_site(&self, site: &Server, width: usize) -> Option<Vec<Row>> {
        let list = self.opponent?;
        let v = self.view;
        let server = site.id.as_str();
        let memory = &self.memory.knowledge;
        let mut breach = Breach {
            rd: memory.depths(),
            ..Default::default()
        };
        let mut held = BTreeMap::new();
        for p in memory.known_hq() {
            *held.entry(p).or_insert(0usize) += 1;
        }
        for &id in list.keys() {
            let n = memory.copies(Some(list), id) as usize;
            let seen = held.get(&id).copied().unwrap_or_default()
                + breach.rd.iter().flatten().filter(|p| **p == id).count();
            let left = n.checked_sub(seen)?;
            if left > 0 {
                breach.unseen.push((id, left));
            }
        }
        breach.held = held.into_iter().collect();
        for s in &v.servers {
            // Reservations below represent one free content slot, upgrades
            // and unrestricted ice. A hidden child can be restricted to
            // a subtype or share a host with more than one content card.
            // Leave these estimates to the host-aware simulation.
            if s.root_contents().any(|p| {
                p.hosted_side.is_some()
                    && p.print().is_none()
                    && memory.known_root(&p.uid).is_none()
            }) {
                return None;
            }
            // A remembered guard is no longer a blind reservation,
            // but its particular copy still cannot appear in the pile.
            for id in s
                .ice
                .iter()
                .filter(|p| p.id.is_none())
                .filter_map(|p| p.seen_id)
            {
                let (_, n) = breach.unseen.iter_mut().find(|(p, _)| *p == id)?;
                *n = n.checked_sub(1)?;
            }
            let reserve = Reserve::on(self, s);
            breach.reserve.ice += reserve.ice;
            breach.reserve.upgrades += reserve.upgrades;
            if self.hidden_prize_slot(s)
                && let Some(probability) = self.remote_forecast(s).map(|f| f.agenda)
            {
                breach.placement = Some(breach.placement.unwrap_or_default().max(probability));
            }
        }
        let (slots, agendas) = breach.counts()?;
        if matches!(server, "rd" | "hq") {
            let (hq, rd) = memory.central_odds(
                v,
                list,
                slots.saturating_sub(usize::from(breach.placement.is_some())),
                agendas as f64 - breach.placement.unwrap_or_default(),
            );
            breach.pile_odds = Some(if server == "hq" { hq } else { rd });
        }
        let mut prior = vec![];
        if self.hidden_prize_slot(site) && agendas > 0 {
            if let Some(odds) = self.remote_forecast(site).map(|f| f.agenda) {
                for &(id, n) in &breach.unseen {
                    if id.card().kind == Kind::Agenda {
                        prior.push((id, odds * n as f64 / agendas as f64));
                    }
                }
            }
        }
        breach.prior = &prior;
        // The enumerator handles at most one covered root. A remembered
        // title is already outside the pool. If only its type is known,
        // sample upgrades so the breach still includes their effects.
        if let Some(p) = site.root_contents().find(|p| p.print().is_none())
            && !self.unknown_prize(p)
        {
            breach.remembered_root = memory.known_root(&p.uid);
            if breach.remembered_root.is_none() {
                breach
                    .unseen
                    .retain(|(id, _)| id.card().kind == Kind::Upgrade);
            }
        }
        breach.collect(site, &v.corp, width)
    }
}

#[cfg(test)]
mod tests;
