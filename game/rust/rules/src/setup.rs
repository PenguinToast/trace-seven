//! Scenario placement uses only registered copies. Pick the first matching
//! copy from the shuffled pile, preserving the relative order of every
//! other card. Opening placements do not fire install or access abilities.
use super::{Game, Kind, Piece, PrintId, Result, Server, Side};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// An exercise can prescribe a layout without changing the game's regular
/// win condition. Installing a mission and placing its inventory are separate.
pub struct Scenario {
    pub mission: Option<crate::mission::Mission>,
    pub placement: Setup,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Setup {
    pub corp: Placement,
    pub runner: Placement,
    pub rig: Vec<PrintId>,
    pub rig_power: BTreeMap<PrintId, i16>,
    pub servers: Vec<Site>,
    pub shuffle_roots: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Placement {
    pub hand: Vec<PrintId>,
    pub discard: Vec<PrintId>,
    pub credits: Option<i16>,
    pub ready_ice: Option<String>,
    pub ready_ice_index: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Site {
    pub id: String,
    pub ice: Vec<PrintId>,
    pub root: Vec<PrintId>,
}

fn take(deck: &mut Vec<Piece>, id: PrintId) -> Option<Piece> {
    deck.iter().position(|p| p.id == id).map(|i| deck.remove(i))
}

/// Only retain the unprocessed seat's instructions across an interrupted
/// opening. Placed copies and both deck orders already live in Game.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Preset {
    Corp {
        placement: Placement,
        servers: Vec<Site>,
    },
    Runner {
        placement: Placement,
        rig: Vec<PrintId>,
        rig_power: BTreeMap<PrintId, i16>,
    },
}

impl Setup {
    fn presets(mut self, g: &mut Game) -> [Preset; 2] {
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
        [
            Preset::Corp {
                placement: self.corp,
                servers: self.servers,
            },
            Preset::Runner {
                placement: self.runner,
                rig: self.rig,
                rig_power: self.rig_power,
            },
        ]
    }

    pub(crate) fn enqueue(self, g: &mut Game) {
        for seat in self.presets(g).into_iter().rev() {
            g.queue
                .push(crate::effects::Task::OpeningPreset(Box::new(seat)));
        }
    }
}

impl Preset {
    pub(crate) fn prepare(self, g: &mut Game) -> Result<Side> {
        match self {
            Self::Corp { placement, servers } => {
                g.shuffle_deck(Side::Corp);
                for site in servers {
                    g.ensure_server(&site.id)?;
                    let ready = placement.ready_ice.as_ref() == Some(&site.id);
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
                            && placement
                                .ready_ice_index
                                .is_none_or(|i| i == server.ice.len());
                        server.ice.push(p);
                    }
                    for id in site.root {
                        if let Some(p) = take(&mut g.corp.deck, id) {
                            server.store_installation(p);
                        }
                    }
                }
                placement.prepare(g, Side::Corp)?;
                Ok(Side::Corp)
            }
            Self::Runner {
                placement,
                rig,
                rig_power,
            } => {
                g.shuffle_deck(Side::Runner);
                for id in rig {
                    if let Some(mut p) = take(&mut g.runner.deck, id) {
                        p.faceup = true;
                        p.power = rig_power.get(&id).copied().unwrap_or_default();
                        g.rig.push(p);
                    }
                }
                placement.prepare(g, Side::Runner)?;
                Ok(Side::Runner)
            }
        }
    }
}

impl Placement {
    fn prepare(self, g: &mut Game, side: Side) -> Result<()> {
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
        Ok(())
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

// Scenario cards are issued after both hands, outside the shuffled decks.
// The UID is the physical copy and its handle uses the same private sequence
// as shuffles, draws and ordinary hidden-zone transitions.
impl Game {
    pub(crate) fn is_prep_raid(&self) -> bool {
        self.heist
            .as_ref()
            .is_some_and(|raid| raid.attempt().route.job != trace7_heist::Job::Hq)
    }

    pub fn opening_size(&self, seat: Side) -> usize {
        5 + crate::bonus::printed(&self.player(seat).identity).opening_hand
    }

    pub fn kept_opening(&self, seat: Side) -> usize {
        if seat == Side::Runner && self.heist.is_some() {
            // Edition 23 always pins the lead and the first sideboard slot.
            self.player(seat).hand.len().min(2)
        } else {
            0
        }
    }

    pub fn from_heist(
        seed: &str,
        attempt: trace7_heist::Attempt,
        deal: trace7_heist::setup::Deal,
    ) -> Result<Self> {
        Self::from_heist_at(seed, attempt, deal, crate::CURRENT_CARD_POOL)
    }

    pub fn from_heist_at(
        seed: &str,
        attempt: trace7_heist::Attempt,
        deal: trace7_heist::setup::Deal,
        version: u8,
    ) -> Result<Self> {
        use trace7_heist::setup::Deal;
        let Deal {
            corp,
            runner,
            setup,
        } = deal;
        let deck = |identity: PrintId, counts: BTreeMap<PrintId, u8>| super::Deck {
            identity,
            format: "open".into(),
            copies: counts
                .into_iter()
                .flat_map(|(id, n)| std::iter::repeat_n(id, usize::from(n)))
                .collect(),
        };
        let mut g = Self::inventory(
            seed,
            [
                deck(corp.identity, corp.cards),
                deck(runner.identity, runner.cards),
            ],
            5,
        )?;
        g.pool_version = version;
        g.pool_scope().map_err(|_| "Invalid public card pool")?;
        g.begin_recording();
        g.start_rule(crate::Rule::Setup);
        let first_uid = u32::try_from(g.next_handle).map_err(|_| "Too many pieces")?;
        if !setup.runner.keep_preset {
            return Err("Missing raid loadout");
        }
        let board = Setup {
            runner: Placement {
                hand: setup.runner.hand.to_vec(),
                credits: Some(setup.runner.credits),
                ..Placement::default()
            },
            corp: Placement {
                credits: Some(setup.corp.credits),
                ready_ice: setup.corp.ready_ice.map(str::to_owned),
                ready_ice_index: setup.corp.ready_ice_index,
                ..Placement::default()
            },
            rig: setup.rig,
            rig_power: setup
                .rig_power
                .into_iter()
                .map(|(id, n)| (id, i16::from(n)))
                .collect(),
            servers: setup
                .servers
                .into_iter()
                .map(|s| Site {
                    id: s.id.into(),
                    ice: s.ice,
                    root: s.root.unwrap_or_default(),
                })
                .collect(),
            shuffle_roots: false,
        };
        g.heist = Some(crate::heist::Raid::new(attempt, setup.heist_intel));
        // Fixed Heist loadouts place their systems after both opening
        // hands, before the raid-specific mulligan rules take over.
        for preset in board.presets(&mut g) {
            let side = preset.prepare(&mut g)?;
            g.draw(side, g.opening_size(side))?;
        }
        let mut issued = std::collections::BTreeSet::new();
        for (uid, card) in (first_uid..).zip(setup.system_cards) {
            let id = card.id;
            if id.card().set != "heist" || !issued.insert(id) || crate::definition(id).is_none() {
                return Err("Invalid system card");
            }
            let mut piece = Piece::issued(uid, id);
            piece.handle = g.next_handle;
            g.next_handle += 1;
            match (id.card().kind, card.lane) {
                (Kind::Hardware, "rig") => {
                    piece.faceup = true;
                    g.rig.push(piece);
                }
                (Kind::Upgrade | Kind::Agenda, lane) => {
                    let site = g
                        .servers
                        .iter_mut()
                        .find(|s| s.id == lane)
                        .ok_or("Missing system server")?;
                    if id.card().kind == Kind::Agenda {
                        if super::run::central(lane)
                            || site.root_slots().any(|p| p.id.card().kind != Kind::Upgrade)
                        {
                            return Err("Invalid system location");
                        }
                        piece.faceup = true;
                    } else {
                        piece.rezzed = true;
                    }
                    site.store_installation(piece);
                }
                _ => return Err("Invalid system location"),
            }
        }
        g.begin_raid()?;
        if g.is_prep_raid() {
            g.active = Side::Runner;
            g.side = Side::Runner;
            g.turn = 1;
            g.serial = 1;
        }
        Ok(g)
    }
}
