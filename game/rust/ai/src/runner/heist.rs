//! The Runner gets public installed system texts and the part of the
//! dossier already learned. Price run-start and breach rewards separately.
use super::*;
mod jobs;
use trace7_rules::{
    cards::heist::Boon,
    observation::{HeistJob, HeistPlan},
};

#[derive(Default)]
pub(super) struct RaidRun {
    pub temporary: i64,
    pub income: i64,
    pub value: i64,
}

impl Seat<'_> {
    pub(crate) fn finale(&self) -> bool {
        self.level == ARCHITECT
            && self
                .view
                .heist
                .as_ref()
                .is_some_and(|raid| raid.job == HeistJob::Hq)
    }

    /// Central steal taxes and other passive threats make this server
    /// worth revisiting. A lethal payout takes priority over setup.
    pub(crate) fn raid_threat(&self, asset: &Seen) -> Option<i64> {
        if !self.finale() || asset.suppressed {
            return None;
        }
        let id = asset
            .print()
            .or_else(|| self.memory.knowledge.known_root(&asset.uid))?;
        definition(id)?.ai.iter().find_map(|hint| match hint {
            Hint::StartDamagePerAdvancement(n)
                if asset.counters.advancement * i64::from(*n) >= self.hand.len() as i64 =>
            {
                Some(230)
            }
            Hint::GlobalThreat | Hint::StartDamagePerAdvancement(_) => Some(130),
            _ => None,
        })
    }

    pub(super) fn paywall(&self) -> bool {
        self.finale() && self.view.heist.as_ref().and_then(|r| r.plan) == Some(HeistPlan::Paywall)
    }

    pub(super) fn reserve_for_steal(&self) -> bool {
        self.paywall()
            && !near_win(&self.view.corp, 1)
            && !self.memory.knowledge.tag_plan(self.opponent)
            && self.rig().all(|f| {
                !printed(f).is_some_and(|p| p.kind == Kind::Resource)
                    || Self::interference_payoff(f)
            })
    }

    fn interference_payoff(f: &Seen) -> bool {
        rules(f).is_some_and(|d| {
            d.triggers
                .iter()
                .any(|t| t.on == trace7_rules::Event::FirstInterference)
        })
    }

    /// A nearly spent campaign denies less. A first interference may
    /// also charge the Runner's rig before the end of the action phase.
    pub(super) fn raid_denial(&self, asset: &Seen, funded: bool) -> i64 {
        let mut reward = if funded { 48 } else { 15 };
        if self.view.corp.credits >= 8 {
            reward -= 30;
        }
        if (1..=3).contains(&asset.counters.credit) {
            reward -= 20;
        }
        if !self.memory.runs.successful() && self.rig().any(Self::interference_payoff) {
            reward += 20;
        }
        reward
    }

    /// Collection triggers precede responses to the trash. A draw from
    /// this timing cannot cover an earlier hit from ice or an ambush.
    pub(crate) fn risky_raid_trash(&self) -> bool {
        let Some(raid) = self.view.heist.as_ref().filter(|_| self.finale()) else {
            return false;
        };
        let damage = self.installed_trash_damage();
        let drawn: usize = raid
            .boons
            .iter()
            .filter_map(|b| match b {
                Boon::Collect { cards } => Some(*cards as usize),
                _ => None,
            })
            .sum();
        damage > self.hand.len() + drawn.min(self.view.runner.deck as usize)
    }

    pub(super) fn installed_trash_damage(&self) -> usize {
        use trace7_rules::cards::{Event, effects};
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|f| f.rezzed && !f.suppressed && !f.used.first().is_some_and(|used| *used))
            .filter_map(|f| f.id)
            .flat_map(|id| effects(id, Event::FirstInstalledCorpTrash))
            .filter_map(|fx| match fx {
                Effect::Damage(_, n) => Some(n as usize),
                _ => None,
            })
            .sum()
    }

    /// When a known plan threatens core damage, surviving the immediate
    /// hit is insufficient if the resulting maximum hand size is negative.
    pub(super) fn raid_core_risk(&self, site: &Server, grip: i64) -> bool {
        if !self.finale()
            || self.view.corp.credits < 3
            || self.view.heist.as_ref().and_then(|r| r.plan) != Some(HeistPlan::Overwrite)
        {
            return false;
        }
        site.root
            .iter()
            .filter(|p| p.print().is_none() && self.memory.knowledge.known_root(&p.uid).is_none())
            .any(|p| p.counters.advancement > grip.min(self.view.runner.limit))
    }

    pub(super) fn raid_run(
        &self,
        site: &Server,
        via: Option<PrintId>,
        access: Access,
        cash: i64,
        clicks: i64,
    ) -> RaidRun {
        let mut r = RaidRun::default();
        let Some(raid) = self.view.heist.as_ref().filter(|_| self.finale()) else {
            return r;
        };
        let central = matches!(site.id.as_str(), "hq" | "rd" | "archives");
        let event = via.is_some_and(|id| id.card().kind == Kind::Event);
        let replaces = via
            .and_then(definition)
            .is_some_and(|d| d.run_notes.instead.is_some());
        for &boon in &raid.boons {
            match boon {
                Boon::LowPool { maximum, credits } if cash <= i64::from(maximum) => {
                    r.temporary += i64::from(credits);
                }
                Boon::ProtectedRemote { maximum } if !central => {
                    r.temporary += i64::from(maximum).min(site.ice.len() as i64);
                }
                // Money gained on playing the event can fund the approach.
                Boon::RunEvent(n) if event => r.temporary += i64::from(n),
                Boon::FailedProbe { .. }
                    if raid.probe_installed
                        && self.view.corp.credits >= 3
                        && site.ice.iter().any(|p| !p.rezzed) =>
                {
                    r.value += 200
                }
                _ if replaces => (),
                Boon::FirstBreach {
                    server,
                    credits,
                    accesses,
                    ..
                } if site.id == server => {
                    r.income += i64::from(credits);
                    if server == "archives" {
                        r.value += if site.ice.is_empty() { 650 } else { 300 };
                    } else {
                        let size = if server == "rd" {
                            self.view.corp.deck
                        } else {
                            self.view.corp.hand_size as i64
                        };
                        let width = self.access_width(server == "rd", access, via);
                        if accesses > 0 && size > width {
                            r.value += 200;
                        }
                        if self.credits < 7 {
                            r.value += 200;
                        }
                    }
                }
                Boon::DifferentServers(n) => match &raid.express_server {
                    Some(first) if first != &site.id => {
                        r.income += i64::from(n);
                        r.value += if self.credits < 8 { 600 } else { 200 };
                    }
                    None if clicks > 0 => r.value += 350,
                    _ => (),
                },
                Boon::RepeatCentral { credits, .. }
                    if raid.repeat_targets.contains(&site.id.as_str()) =>
                {
                    r.income += i64::from(credits);
                    if if site.id == "rd" {
                        self.view.corp.deck > 1
                    } else {
                        self.view.corp.hand_size > 1
                    } {
                        r.value += 450;
                    }
                }
                _ => (),
            }
        }
        r
    }

    /// When the next Corp turn can threaten the whole grip, reserve
    /// enough clicks to refill and do not spend the last cover card.
    pub(super) fn raid_preparation(&self) -> Option<usize> {
        let raid = self.view.heist.as_ref()?;
        if !self.finale() || self.view.phase != "action" || self.view.run.is_some() {
            return None;
        }
        // A checked asset stays face down. Reserve the last click for
        // the return run and base the price on that copy's known print.
        for site in &self.view.servers {
            let [asset] = site.root.as_slice() else {
                continue;
            };
            if !site.ice.is_empty() || self.raid_threat(asset).is_none() {
                continue;
            }
            let Some(id) = self.memory.knowledge.known_root(&asset.uid) else {
                continue;
            };
            let Some(price) = id.card().trash else {
                continue;
            };
            let short =
                i64::from(price) - self.credits - self.trash_credits(id) - self.view.corp.bad_pub;
            if short > 0
                && short < self.clicks
                && self
                    .view
                    .offers
                    .iter()
                    .any(|a| a.kind == "run" && a.server.as_deref() == Some(&site.id))
            {
                return self
                    .view
                    .offers
                    .iter()
                    .position(|a| a.kind == "credit" && !a.early_answer && !a.secondary);
            }
        }
        let need = match raid.plan {
            Some(HeistPlan::Blackout) => 4,
            Some(HeistPlan::Demolition) => 2,
            _ => return None,
        }
        .min(self.view.runner.limit);
        let missing = need - self.hand.len() as i64;
        if missing <= 0 || self.view.runner.deck <= 0 || self.clicks > missing {
            return None;
        }
        let offers = &self.view.offers;
        offers
            .iter()
            .position(|a| {
                !a.early_answer
                    && !a.secondary
                    && !a.play_warning
                    && economy::Income::from_offer(a).is_some_and(|e| e.draw > 1)
            })
            .or_else(|| {
                offers
                    .iter()
                    .position(|a| a.kind == "draw" && !a.early_answer)
            })
    }
}
