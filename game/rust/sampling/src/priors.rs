//! Public opponent registrations for hypothetical worlds. Never consult
//! the private deal, a Runner's chosen signature or the actual sideboard.
use std::collections::BTreeMap;
use trace7_ai::List;
use trace7_catalog::{PrintId, Side};
use trace7_heist::{Job, loadout::PublicGear, opponent::headquarters_candidates};
use trace7_rules::observation::{Card, Observation};

pub fn visible_gear(v: &Observation) -> Vec<PrintId> {
    v.runner
        .identity
        .and_then(|id| PublicGear::observe(id, v.rig.iter().filter_map(|c| c.id)))
        .map_or_else(Vec::new, |g| g.cards().to_vec())
}

/// Each card occupies one slot in its original registration, even when
/// stolen or hosted. Equipment from the Heist systems pool is not a draw.
#[derive(Default)]
struct PublicCards {
    counts: List,
    slots: usize,
}
impl PublicCards {
    fn add(&mut self, card: &Card) {
        if let Some(id) = card.id.or(card.seen_id) {
            if id.card().set == "heist" {
                return;
            }
            *self.counts.entry(id).or_default() += 1;
        }
        self.slots += 1;
    }

    fn observe(v: &Observation) -> Option<Self> {
        let side = v.side.other();
        let player = if side == Side::Runner {
            &v.runner
        } else {
            &v.corp
        };
        let mut result = Self {
            slots: usize::try_from(player.deck).ok()?
                + player.hand_size.checked_sub(player.visible_hand.len())?,
            ..Self::default()
        };
        for p in player
            .visible_hand
            .iter()
            .chain(&player.discard)
            .chain(&player.other)
        {
            result.add(p);
        }
        for p in v.runner.scored.iter().chain(&v.corp.scored) {
            if p.id?.card().side == side {
                result.add(p);
            }
        }
        let installed = || v.servers.iter().flat_map(|s| s.ice.iter().chain(&s.root));
        match side {
            Side::Corp => {
                for p in installed() {
                    result.add(p);
                }
            }
            Side::Runner => {
                for p in &v.rig {
                    result.add(p);
                }
                for host in installed().chain(&v.rig) {
                    if !host.stored.is_empty() {
                        return None;
                    }
                    for p in &host.hosted {
                        if !p.hosted.is_empty() || p.id?.card().side != Side::Runner {
                            return None;
                        }
                        result.add(p);
                    }
                }
            }
        }
        Some(result)
    }
    fn permits<N: Copy + Into<usize>>(&self, pool: &BTreeMap<PrintId, N>) -> bool {
        self.counts.iter().all(|(id, &n)| {
            pool.get(id)
                .is_some_and(|&copies| copies.into() >= usize::from(n))
        }) && pool.values().map(|&n| n.into()).sum::<usize>() == self.slots
    }
}

/// Return full registrations, leaving the sampler to reserve physical
/// copies for the known cards and distribute the rest over hidden slots.
pub fn hypotheses(v: &Observation, security: Option<u8>, gear: &[PrintId]) -> Vec<List> {
    hypotheses_with_ice(v, security, gear, None)
}

/// A prior scouting report belongs to the Runner and must never enter
/// the Corp sampling path, even in commander encounters.
pub fn hypotheses_with_ice(
    v: &Observation,
    security: Option<u8>,
    gear: &[PrintId],
    ice: Option<trace7_heist::Ice>,
) -> Vec<List> {
    let Some(cards) = PublicCards::observe(v) else {
        return vec![];
    };
    let Some(identity) = (if v.side == Side::Corp {
        v.runner.identity
    } else {
        v.corp.identity
    }) else {
        return vec![];
    };
    let Some(h) = &v.heist else {
        let mut registrations = crate::decks::sparring(identity);
        registrations.retain(|r| cards.permits(r));
        return registrations;
    };
    if h.job != Job::Hq
        || h.edition != trace7_heist::EDITION
        || security.is_some_and(|n| !(1..=4).contains(&n))
    {
        return vec![];
    }
    let accept = |pool: BTreeMap<PrintId, u8>| {
        cards
            .permits(&pool)
            .then(|| pool.into_iter().map(|(id, n)| (id, u16::from(n))).collect())
    };
    match v.side {
        Side::Runner => headquarters_candidates(identity, h.plan, ice.or(h.ice))
            .into_iter()
            .filter_map(|p| accept(p.corp.cards))
            .collect(),
        Side::Corp => {
            let Some(public) = PublicGear::observe(identity, gear.iter().copied()) else {
                return vec![];
            };
            public.candidate_lists().filter_map(accept).collect()
        }
    }
}

#[cfg(test)]
pub(crate) mod fixture;

#[cfg(test)]
mod tests;
