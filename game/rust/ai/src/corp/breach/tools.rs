//! Public next-turn balances and run initiators. A redirect cannot also
//! use an access program as the source of the run.
use super::*;
use trace7_rules::cards::{Central, Redirect};

#[derive(Clone, Copy)]
pub(super) struct Entry<'a> {
    pub site: &'a Server,
    pub bonus: usize,
    pub clicks: usize,
    pub direct: bool,
    pub stealth: bool,
}

impl<'a> Entry<'a> {
    /// Optional redirection starts with a basic run on the origin. A
    /// click ability can also lead to another server but is not basic.
    pub(super) fn basic(self) -> bool {
        self.direct || self.stealth
    }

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
    pub after_hq: i64,
    hq_first: usize,
    base: [crate::runs::CentralQuota; 2],
}

impl Tools {
    pub fn new(x: &Seat<'_>) -> Self {
        Self::project(x, false)
    }

    /// A single purge changes the starting stock. Later successful
    /// runs can still grow it, and protected counters survive.
    pub(super) fn project(x: &Seat<'_>, purged: bool) -> Self {
        let mut t = Self::default();
        let mut clicks = 4;
        let mut access_program = false;
        for p in x.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            t.program |= id.card().kind == Kind::Program;
            let Some(d) = definition(id) else { continue };
            for m in d.modifiers {
                match *m {
                    Modifier::RunnerClicks(n) => clicks += n,
                    _ => {}
                }
            }
            t.after_hq += crate::runner::rd_charge(id, p.counters.power);
            let limit = crate::runner::access_limit(id, true);
            // Only counters usable on either pile belong to the shared
            // stock. Leave R&D-only tools on their own pile.
            if limit > 0 && limit == crate::runner::access_limit(id, false) {
                t.limit += limit as usize;
                t.power += p.counters.power as usize;
                t.charge |= d.modifiers.contains(&Modifier::InstalledSpendReward);
            }
            for event in [Event::HqAccessCount, Event::RdAccessCount] {
                if crate::runner::grows_access(id, event) {
                    if event == Event::HqAccessCount {
                        t.hq_growth += 1;
                    } else {
                        t.rd_growth += 1;
                    }
                }
            }
            if d.run_abilities().any(|(_, step)| {
                step.run.target == Target::Rd && step.run.extra_access == Access::Virus
            }) {
                t.source_virus = t.source_virus.max(x.counted_viruses(p, purged) as usize);
                access_program = true;
            }
        }
        if x.arrival_succeeds("rd") {
            t.source_growth = usize::from(access_program);
            t.rd_growth += t.source_growth;
        } else {
            t.rd_growth = 0;
        }
        if !x.arrival_succeeds("hq") {
            t.hq_growth = 0;
            t.after_hq = 0;
        }
        for (i, name) in ["hq", "rd"].into_iter().enumerate() {
            let mut q = x.central_quota(i == 1, purged);
            q.cards += x.initiator_bonus(name, purged) - t.power.min(t.limit) as i64;
            t.base[i] = q;
        }
        t.hq_first =
            (x.breach_bonus("hq", true) - x.breach_bonus("hq", false) + t.base[0].once) as usize;
        t.clicks = clicks.max(1) as usize;
        t
    }
    pub fn grows(&self, site: &Server) -> bool {
        site.id == "hq" || site.id == "rd" && self.rd_growth > 0
    }
    pub fn width(&self, site: &Server, path: Entry<'_>, runs: usize, power: usize) -> usize {
        self.pile_width(site, path, runs, power, None, false)
    }

    pub(super) fn pile_width(
        &self,
        site: &Server,
        path: Entry<'_>,
        runs: usize,
        power: usize,
        event: Option<usize>,
        prior_pile: bool,
    ) -> usize {
        let rd = match site.id.as_str() {
            "rd" => true,
            "hq" => false,
            _ => return 1,
        };
        let mut extra = (path.bonus + power.min(self.limit) + event.unwrap_or_default()) as i64;
        let quota = &self.base[usize::from(rd)];
        let mut growth = 0;
        if rd {
            // This helper prices two distinct piles. Only HQ can
            // precede R&D when a first central breach was taken.
            if prior_pile {
                extra += self.after_hq;
            }
            if path.direct {
                growth = ((runs - 1) * self.rd_growth) as i64;
            }
            if !path.direct || event.is_some() {
                extra -= self.source_virus as i64;
                if path.direct {
                    growth -= ((runs - 1) * self.source_growth) as i64;
                }
            }
        }
        // Repeating R&D reaches the deeper of the first and last
        // breaches. A one-use grant cannot also widen the later one.
        extra += if prior_pile {
            growth - quota.once
        } else {
            (growth - quota.once).max(0)
        };
        quota.width(extra).max(1) as usize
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
        self.pile_width(site, path, runs, power, Some(extra), false)
    }

    pub fn sample_hq(&self, size: usize, first: usize, runs: usize, power: usize) -> Vec<f64> {
        let repeat = (self.base[0].cards as usize)
            .saturating_sub(self.hq_first)
            .max(1);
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
                && p.redirect_funding.after_refresh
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
        self.accounts_after(site, None, retired, true).ordinary
    }
}
