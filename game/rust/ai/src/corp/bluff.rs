//! The Corp can disguise a short agenda among newly installed assets.
//! Decide the slot once from private HQ ordering, before the hand changes.
use super::*;
use trace7_rules::observation::{Counters, RunEvent};

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Bluff {
    pub(super) turn: Option<u32>,
    pub(super) slot: usize,
    disguised: bool,
    pub(super) failed: bool,
}

impl Bluff {
    pub(super) fn slot(&self) -> usize {
        self.slot
    }

    pub(crate) fn observe(&mut self, v: &Observation) {
        if !v.side.is_corp() || self.turn == Some(v.turn) {
            return;
        }
        if self.disguised && !v.servers.iter().any(|s| s.root.iter().any(agenda)) {
            self.failed = true;
        }
        self.disguised = false;
        let hq = &v.hand;
        let letters: usize = hq
            .iter()
            .flat_map(|p| p.id)
            .flat_map(|id| id.name().bytes())
            .map(usize::from)
            .sum();
        self.slot =
            (v.turn as usize + letters + hq.iter().position(agenda).unwrap_or_default()) % 3;
        self.turn = Some(v.turn);
    }

    pub(crate) fn remember(&mut self, offer: &Offer, own: Option<&List>) {
        if offer.kind == "score" {
            self.disguised = false;
        } else if offer.kind == "play"
            && offer.server.as_deref() == Some("new")
            && agenda(offer)
            && own.is_some_and(swarm)
        {
            self.disguised = true;
        }
    }
}

fn swarm(list: &List) -> bool {
    let (mut size, mut assets, mut ice) = (0, 0, 0);
    for (id, &n) in list {
        let n = i64::from(n);
        size += n;
        match id.card().kind {
            Kind::Asset => assets += n,
            Kind::Ice => ice += n,
            _ => {}
        }
    }
    assets * 100 >= 28 * size.max(1) && assets >= ice
}

fn fresh_remote(site: &Server) -> bool {
    remote(site)
        && site.ice.is_empty()
        && matches!(site.root.as_slice(),[p] if p.installed_this_turn&&!p.rezzed&&p.counters==Counters::default())
}

impl Seat<'_> {
    /// Value the next concealed install only if enough distinct legal assets
    /// remain to finish the disguise. Never offer a game-winning steal.
    pub(super) fn disguise(&self) -> Option<usize> {
        let prior = &self.memory.bluff;
        let offers = &self.view.offers;
        if self.level != ARCHITECT
            || prior.failed
            || !self.own.is_some_and(swarm)
            || self.clicks < 1
        {
            return None;
        }
        let new_root = |offer: &&Offer| {
            legal(offer) && offer.kind == "play" && offer.server.as_deref() == Some("new")
        };
        let assets = offers
            .iter()
            .filter(new_root)
            .filter(|a| printed(*a).is_some_and(|f| f.kind == Kind::Asset));
        if prior.disguised {
            return assets
                .into_iter()
                .next()
                .map(|a| offers.iter().position(|p| p == a).unwrap());
        }
        let facedown = self.view.servers.iter().filter(|s| fresh_remote(s)).count();
        if facedown + (self.clicks as usize - 1).min(assets.clone().count()) < 2 {
            return None;
        }
        let r = &self.view.runner;
        let saw_checks=self.view.run_events.iter().filter(|e|matches!(e, RunEvent::Outcome{server,success:true,..} if server.starts_with("remote"))).take(2).count()>=2;
        if saw_checks
            && r.hand_size >= 2
            && r.tags == 0
            && !self
                .view
                .corp
                .scored
                .iter()
                .any(|p| p.id.is_some_and(|id| id.name() == "false_lead"))
        {
            return None;
        }
        let actionable = self
            .hand
            .iter()
            .chain(self.view.servers.iter().flat_map(|s| s.root.iter()));
        if actionable
            .into_iter()
            .any(|p| p.id.is_some_and(|id| id.name() == "the_holo_man"))
        {
            return None;
        }
        let max = 3 + self.delayed_advances();
        let goal = offers.iter().filter(new_root).find(|a| {
            agenda(*a)
                && printed(*a).is_some_and(|f| {
                    i64::from(f.advancement.unwrap_or(5)) <= max
                        && !near_win(r, i64::from(f.points.unwrap_or_default()))
                })
        })?;
        let next = if facedown >= prior.slot() {
            goal
        } else {
            assets.into_iter().next()?
        };
        offers.iter().position(|p| p == next)
    }
}
