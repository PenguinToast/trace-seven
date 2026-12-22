//! Scenario placement uses only registered copies. Pick the first matching
//! copy from the shuffled pile, preserving the relative order of every
//! other card. Opening placements do not fire install or access abilities.
use super::{Game, Kind, Piece, PrintId, Result, Server, Side};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Setup {
    corp: Placement,
    runner: Placement,
    rig: Vec<PrintId>,
    rig_power: BTreeMap<PrintId, i16>,
    servers: Vec<Site>,
    shuffle_roots: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Placement {
    hand: Vec<PrintId>,
    discard: Vec<PrintId>,
    credits: Option<i16>,
    ready_ice: Option<String>,
    ready_ice_index: Option<usize>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Site {
    id: String,
    ice: Vec<PrintId>,
    root: Vec<PrintId>,
}

fn take(deck: &mut Vec<Piece>, id: PrintId) -> Option<Piece> {
    deck.iter().position(|p| p.id == id).map(|i| deck.remove(i))
}

impl Setup {
    pub(crate) fn deal(mut self, g: &mut Game) -> Result<()> {
        if self.shuffle_roots {
            // The scenario draws each root from a shrinking pool before
            // either deck shuffle. Even the final draw advances the stream.
            let mut pool: Vec<_> = self
                .servers
                .iter_mut()
                .map(|s| std::mem::take(&mut s.root))
                .collect();
            for site in &mut self.servers {
                site.root = pool.remove(g.random(pool.len()));
            }
        }
        g.shuffle(Side::Corp);
        for site in self.servers {
            g.ensure_server(&site.id)?;
            let ready = self.corp.ready_ice.as_ref() == Some(&site.id);
            let server = g
                .servers
                .iter_mut()
                .find(|s| s.id == site.id)
                .ok_or("Missing scenario server")?;
            for id in site.ice {
                let Some(mut p) = take(&mut g.corp.deck, id) else {
                    continue;
                };
                if id.card().kind != Kind::Ice {
                    return Err("Expected ice");
                }
                p.rezzed = ready
                    && self
                        .corp
                        .ready_ice_index
                        .is_none_or(|i| i == server.ice.len());
                server.ice.push(p);
            }
            for id in site.root {
                if let Some(p) = take(&mut g.corp.deck, id) {
                    server.root.push(p);
                }
            }
        }
        self.corp.deal(g, Side::Corp)?;
        g.shuffle(Side::Runner);
        for id in self.rig {
            if let Some(mut p) = take(&mut g.runner.deck, id) {
                p.faceup = true;
                p.power = self.rig_power.get(&id).copied().unwrap_or_default();
                g.rig.push(p);
            }
        }
        self.runner.deal(g, Side::Runner)
    }
}
impl Placement {
    fn deal(self, g: &mut Game, side: Side) -> Result<()> {
        if let Some(credits) = self.credits {
            if credits < 0 {
                return Err("Invalid opening credits");
            }
            g.player_mut(side).credits = credits;
        }
        for id in self.discard {
            if let Some(mut p) = take(&mut g.player_mut(side).deck, id) {
                g.rotate(&mut p);
                p.faceup = side == Side::Runner;
                g.player_mut(side).discard.push(p);
            }
        }
        let deck = &mut g.player_mut(side).deck;
        let hand: Vec<_> = self
            .hand
            .into_iter()
            .filter_map(|id| take(deck, id))
            .collect();
        deck.splice(..0, hand);
        g.draw(side, 5)
    }
}

impl Game {
    pub(crate) fn ensure_server(&mut self, id: &str) -> Result<()> {
        if self.server(id).is_none() {
            let n = id
                .strip_prefix("remote")
                .and_then(|s| s.parse::<u16>().ok())
                .filter(|n| *n > 0 && format!("remote{n}") == id)
                .ok_or("Unknown scenario server")?;
            self.next_remote = self
                .next_remote
                .max(n.checked_add(1).ok_or("Too many servers")?);
            self.servers.push(Server::new(id.to_owned()));
        }
        Ok(())
    }
}
