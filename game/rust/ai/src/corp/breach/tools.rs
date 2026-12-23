//! Public next-turn balances and run initiators. A redirect cannot also
//! use an access program as the source of the run.
use super::*;
use trace7_rules::cards::{Central, Redirect, bonuses::Balance};

#[derive(Clone, Copy)]
pub(super) struct Entry<'a> {
    pub site: &'a Server,
    pub bonus: usize,
    pub clicks: usize,
    pub direct: bool,
    pub stealth: bool,
}

impl<'a> Entry<'a> {
    pub fn direct(site: &'a Server) -> Self {
        Self {
            site,
            bonus: 0,
            clicks: 1,
            direct: true,
            stealth: false,
        }
    }
}

#[derive(Default)]
pub(super) struct Tools {
    pub clicks: usize,
    pub power: usize,
    pub limit: usize,
    pub charge: bool,
    pub program: bool,
    rd_growth: usize,
    source_virus: usize,
    source_growth: usize,
    hq_growth: usize,
    hq_first: usize,
    base: [usize; 2],
}

impl Tools {
    pub fn new(x: &Seat<'_>) -> Self {
        let mut t = Self::default();
        let mut clicks = 4;
        let mut access_program = false;
        for p in x.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            t.program |= id.card().kind == Kind::Program;
            let Some(d) = definition(id) else { continue };
            for m in d.modifiers {
                match *m {
                    Modifier::FirstBreachHq(n) => t.hq_first += usize::from(n),
                    Modifier::RunnerClicks(n) => clicks += n,
                    _ => {}
                }
            }
            for e in effects(id, Event::RdBreach) {
                if let Effect::Runner(RunnerEffect::ExtraAccessForPower(n)) = e {
                    t.limit += usize::from(n);
                    t.power += p.counters.power as usize;
                    t.charge |= d.modifiers.contains(&Modifier::InstalledSpendReward);
                }
            }
            for event in [Event::HqAccessCount, Event::RdAccessCount] {
                if effects(id, event)
                    .any(|e| matches!(e, Effect::Runner(RunnerEffect::ExtraAccessPerVirus)))
                {
                    if event == Event::HqAccessCount {
                        t.hq_growth += 1;
                    } else {
                        t.rd_growth += 1;
                    }
                }
            }
            if d.abilities.iter().flat_map(|a|a.effects()).any(|e|
                 matches!(e,Effect::StartRun(r) if r.target==Target::Rd && r.extra_access==Access::Virus))
            {
                t.source_virus=t.source_virus.max(p.counters.virus as usize);
                access_program=true;
            }
        }
        t.source_growth = usize::from(access_program);
        t.rd_growth += t.source_growth;
        for (i, name) in ["hq", "rd"].into_iter().enumerate() {
            t.base[i] =
                (x.central_access_width(name, false) as usize).saturating_sub(t.power.min(t.limit));
        }
        t.clicks = clicks.max(1) as usize;
        t
    }
    pub fn grows(&self, site: &Server) -> bool {
        site.id == "hq" || site.id == "rd" && self.rd_growth > 0
    }
    pub fn width(&self, site: &Server, path: Entry<'_>, runs: usize, power: usize) -> usize {
        let base = match site.id.as_str() {
            "rd" if path.direct => self.base[1] + (runs - 1) * self.rd_growth,
            "rd" => self.base[1].saturating_sub(self.source_virus),
            "hq" => self.base[0],
            _ => return 1,
        };
        base + path.bonus + power.min(self.limit)
    }
    /// A run event and an installed run ability are alternative
    /// initiators. Only counters usable on any run carry into the event.
    pub fn event_width(
        &self,
        site: &Server,
        path: Entry<'_>,
        runs: usize,
        power: usize,
        extra: usize,
    ) -> usize {
        let depth = self.width(site, path, runs, power);
        if site.id == "rd" {
            depth.saturating_sub(self.source_virus + (runs - 1) * self.source_growth) + extra
        } else {
            depth + extra
        }
    }

    pub fn sample_hq(&self, size: usize, first: usize, runs: usize, power: usize) -> Vec<f64> {
        let repeat = self.base[0].saturating_sub(self.hq_first).max(1);
        let mut extra = power.saturating_sub(self.limit);
        unique_hq(
            size,
            first,
            (1..runs).map(|i| {
                let paid = extra.min(self.limit);
                extra -= paid;
                repeat + paid + i * self.hq_growth
            }),
        )
    }
}

impl Seat<'_> {
    /// Only spend an actual stealth account. A zero remaining balance can
    /// still finance a future visit if the printed refresh replenishes it.
    fn stealth_next_turn(&self) -> i64 {
        self.rig()
            .filter(|p| !p.suppressed && printed(*p).is_some_and(|f| f.has_subtype("stealth")))
            .map(|p| {
                rules(p).into_iter().flat_map(|d| d.modifiers).fold(
                    p.counters.credit,
                    |current, m| match m {
                        Modifier::AbilityCredits(n) => i64::from(*n),
                        _ => current,
                    },
                )
            })
            .sum()
    }
    pub(super) fn entries<'a>(&'a self, site: &'a Server) -> Vec<Entry<'a>> {
        let mut paths = vec![Entry::direct(site)];
        if !matches!(site.id.as_str(), "hq" | "rd") {
            return paths;
        }
        for p in self.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            if let Some(a) = self.alternate(id)
                && a.breach.id() == site.id
            {
                paths.push(Entry {
                    site: self.server(a.entry.id()),
                    bonus: a.bonus as usize,
                    clicks: a.clicks as usize,
                    direct: false,
                    stealth: false,
                });
            }
            if let Some(Redirect::Optional {
                from,
                stealth,
                choices,
                ..
            }) = definition(id).and_then(|d| d.run_notes.redirect)
                && *from == Central::Archives
                && *stealth > 0
                && self.stealth_next_turn() >= i64::from(*stealth)
                && choices.iter().any(|q| q.destination.id() == site.id)
            {
                paths.push(Entry {
                    site: self.server(from.id()),
                    bonus: 0,
                    clicks: 1,
                    direct: false,
                    stealth: true,
                });
            }
        }
        paths
    }
    pub(super) fn next_run_funds(&self, site: &Server) -> i64 {
        self.funds_after_setup(site, None)
    }
    pub(super) fn funds_after_setup(&self, site: &Server, retired: Option<&Seen>) -> i64 {
        let use_at = trace7_rules::cards::bonuses::Spend::Run {
            central: !remote(site),
            hq: site.id == "hq",
        };
        let mut funds = self.run_accounts(site, true);
        for p in self.rig().filter(|p| !p.suppressed) {
            let Some(rule) = rules(p).and_then(|d| d.bonuses.recurring) else {
                continue;
            };
            if let Balance::Fixed(n) = rule.amount
                && (rule.accepts)(use_at)
            {
                let balance = if retired.is_some_and(|old| old.uid == p.uid) {
                    0
                } else {
                    i64::from(n)
                };
                funds += balance - p.counters.credit;
            }
        }
        funds
    }
}
