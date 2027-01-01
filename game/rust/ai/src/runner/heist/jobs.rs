//! Prep jobs have an announced route, separate from the optional system.
//! An installed prize must be claimed before the final required breach.
//! Neither the loadout nor the unrevealed assignment is available here.
use super::*;
use crate::runner::raid_choices::{class, relay_pair};
use trace7_rules::{
    cards::Run,
    heist::Status,
    observation::{HeistContact as Contact, HeistIce as Ice, HeistJob as Job, Raid},
};

impl Seat<'_> {
    pub(in crate::runner) fn equipped_for(&self, need: Ice) -> bool {
        self.rig().any(|p| !p.suppressed && class(p) == Some(need))
    }

    fn prize_value(&self, h: &Raid, site: &Server) -> Option<i64> {
        let target = h.system_target.as_ref()?;
        let dropped = target.status == Status::Archives;
        let lane = match target.status {
            Status::Installed => target.lane,
            Status::Archives => "archives",
            _ => return None,
        };
        if self.level != ARCHITECT
            || site.id != lane
            || self.memory.runs.reached_server(lane)
            || (self.view.runner.tags > 0 && self.hand.len() < 3)
        {
            return None;
        }
        if h.job == Job::Relay
            && (h.progress > 0 || self.view.turn == self.bonus_deadline(h) && self.clicks <= 2)
        {
            return None;
        }
        let hidden = site.ice.iter().any(|i| i.id.is_none());
        match h.contract {
            Some(Contact::Dockworker) => {
                return (self.view.turn <= 1
                    && self.credits >= 7
                    && h.ice.is_none_or(|guard| self.equipped_for(guard)))
                .then_some(3000);
            }
            Some(Contact::Technician) if hidden && !self.equipped_for(Ice::Barrier) => return None,
            Some(Contact::Courier) if hidden => {
                let rd = if self.warehouse_guard(h) == Ice::Barrier {
                    Ice::CodeGate
                } else {
                    Ice::Barrier
                };
                if !self.equipped_for(rd) {
                    return None;
                }
            }
            _ => {}
        }
        let urgent = site
            .root_contents()
            .any(|p| p.id == Some(target.id) && p.counters.advancement >= 2);
        let last = h.job == Job::Lab && h.progress > 0 && h.targets.is_empty();
        Some(if dropped || urgent || last {
            2600
        } else {
            2100
        })
    }

    pub(in crate::runner) fn job_reward(&self, site: &Server, launch: Option<&Run>) -> Option<i64> {
        let h = self.view.heist.as_ref()?;
        if h.job == Job::Hq {
            return None;
        }
        let lane = site.id.as_str();
        let prize = self.prize_value(h, site);
        if !h.targets.contains(&site.id) {
            if prize.is_some() {
                return prize;
            }
            let economy = launch.is_some_and(|p| p.gain_after > 0 || p.gain_after_per_passed > 0);
            return if economy && matches!(lane, "hq" | "rd" | "archives") {
                None
            } else {
                Some(0)
            };
        }
        Some(match h.job {
            Job::Exchange => {
                let empty = if lane == "hq" {
                    self.view.corp.hand_size == 0
                } else {
                    self.view.corp.deck == 0
                };
                if empty && site.root_slots().is_empty() {
                    0
                } else if launch.is_some_and(|p| p.extra_access != Access::None) {
                    1900
                } else {
                    1700
                }
            }
            Job::Sluice if h.progress == 0 => prize.unwrap_or(1700),
            Job::Vault => prize.unwrap_or(1700),
            Job::Switchyard if lane == "rd" => 1900,
            Job::Relay if !h.pushing => {
                let ready = if let Some(guard) = h.ice {
                    self.equipped_for(relay_pair(guard)[usize::from(lane == "rd")])
                } else {
                    (lane == "rd") == self.equipped_for(Ice::CodeGate)
                };
                if h.progress > 0 || ready { 2400 } else { 1600 }
            }
            Job::Evidence if h.pushing => 2200,
            Job::Evidence if lane == "archives" => {
                if self.view.corp.discard.iter().any(agenda) {
                    1800
                } else {
                    0
                }
            }
            Job::Evidence if lane == "remote1" && self.view.turn == 1 => 2000,
            Job::Evidence if matches!(lane, "hq" | "rd") => {
                let need = if lane == "hq" {
                    Ice::Barrier
                } else {
                    Ice::CodeGate
                };
                if site.ice.is_empty()
                    || self.equipped_for(need)
                    || self.view.turn == 1 && h.progress > 0
                {
                    2200
                } else {
                    1300
                }
            }
            Job::Evidence => {
                if site.root_slots().is_empty() {
                    0
                } else {
                    1600
                }
            }
            _ if h.pushing => 2000,
            _ => 1700,
        })
    }
}
