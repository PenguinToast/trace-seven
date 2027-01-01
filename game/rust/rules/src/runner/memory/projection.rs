//! Memory on a proposed public rig. The card being offered occupies
//! memory before activation. A later strength check also sees its grants.
use super::{Ledger, Penalty, charged};
use crate::{
    Game, PrintId,
    observation::{Card, Observation},
};
use trace7_cards::bonuses::Facts;

#[derive(Clone, Copy, Debug, Default, PartialEq, Hash)]
pub struct Supply {
    bonus: i16,
    link: i16,
    pools: Ledger,
    loss: Penalty,
}

impl Supply {
    /// The identity, current and other non-rig sources stay on the table.
    /// A provider retiring with a host must disappear from this calculation,
    /// so installed contributions are added only from the proposed rig.
    pub(crate) fn outside(g: &Game) -> Self {
        use std::iter::empty;
        Self {
            bonus: g
                .runner_sources_in(g.runner.hand.len(), empty())
                .map(|(_, grants)| grants.memory)
                .sum::<i16>(),
            link: super::super::link_in(g, empty()),
            pools: Ledger::provided(g, empty()),
            loss: g.runner_state.turn_effects.memory_loss.unwrap_or_default(),
        }
    }
}

/// A restricted slot counts toward unused MU even when it cannot
/// accommodate the next program. Programs cannot grant their own entry.
#[derive(Clone, Copy, Debug)]
pub struct Allocation {
    pools: Ledger,
    link: i16,
    free: i16,
    unused: i16,
}

impl Allocation {
    pub fn unused(self) -> i64 {
        i64::from(self.unused)
    }

    pub fn free(self) -> i64 {
        i64::from(self.free)
    }

    fn install(&mut self, id: PrintId, text: Option<&trace7_cards::Definition>, power: i16) {
        let size = charged(id, text, power, || Some(self.link));
        self.unused -= size;
        self.free -= self.pools.charge(id, size);
    }

    pub fn accepting(mut self, id: PrintId) -> Self {
        self.install(id, crate::definition(id), 0);
        self
    }
}

impl Observation {
    /// Only the public prints and counters of installed cards participate.
    /// Held cards never enter this iterator, including for their owner.
    pub fn allocate_memory<'a>(
        &self,
        grip: i16,
        rig: impl Iterator<Item = &'a Card> + Clone,
    ) -> Allocation {
        let runner = &self.runner;
        let mut caps = runner.memory_supply;
        let mut hosted_waivers = false;
        for p in rig.clone() {
            let Some(d) = p.live_text() else {
                continue;
            };
            let grants = crate::bonus::attributes(
                d,
                Facts {
                    grip: grip.max(0),
                    power: p.counters.power as i16,
                    credits: runner.credits as i16,
                },
                runner.points as i16,
            );
            caps.bonus += grants.memory;
            caps.link += grants.link;
            for &m in d.modifiers {
                caps.pools.add(m);
            }
            hosted_waivers |= !p.hosted.is_empty() && waives(p);
        }
        let pools = caps.pools.reduced(caps.loss);
        let free = super::ordinary_capacity(caps.bonus, caps.loss.ordinary(caps.pools));
        let mut allocation = Allocation {
            pools,
            free,
            link: caps.link,
            unused: free + pools.capacity(),
        };
        for p in rig.clone() {
            let Some(id) = p.id else { continue };
            if hosted_waivers
                && rig.clone().any(|host| {
                    !host.suppressed
                        && waives(host)
                        && host.hosted.iter().any(|child| {
                            std::ptr::eq(child, p) || !p.uid.is_empty() && child.uid == p.uid
                        })
                })
            {
                continue;
            }
            allocation.install(id, p.live_text(), p.counters.power as i16);
        }
        allocation
    }

    pub fn unused_memory(&self) -> i64 {
        self.allocate_memory(self.runner.hand_size as i16, self.faceup_rig(None))
            .unused()
    }
}

fn waives(host: &Card) -> bool {
    host.id
        .and_then(crate::definition)
        .and_then(|d| d.program_host)
        .is_some_and(|h| h.waive_memory)
}
