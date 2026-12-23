//! A complete placement for analysis against two registered decks. The
//! position starts at a normal paid window with no puzzle objective or
//! script. Issuance, placement, scoring and future play use the live rules.
use super::*;

pub struct Position {
    pub active: Side,
    pub turn: u32,
    pub clicks: u8,
    pub corp: Piles,
    pub runner: Piles,
    pub rig: Vec<PrintId>,
    pub servers: Vec<Server>,
}

pub struct Piles {
    pub credits: i16,
    pub hand: Vec<PrintId>,
    pub deck: Vec<PrintId>,
    /// Physical cards and whether each is faceup in discard.
    pub discard: Vec<(PrintId, bool)>,
    pub scored: Vec<PrintId>,
}

pub struct Server {
    pub id: String,
    pub root: Vec<Installed>,
    pub ice: Vec<Installed>,
}

pub struct Installed {
    pub id: PrintId,
    pub rezzed: bool,
    pub advancement: i16,
}

impl Installed {
    fn slot(self) -> Slot {
        Slot::Copy(Placement {
            id: self.id,
            rezzed: Some(self.rezzed),
            faceup: None,
            installed: None,
            counters: Some(Counters {
                advancement: Balance::estimate(self.advancement),
                ..Default::default()
            }),
            marks: BTreeMap::new(),
            hosted: Vec::new(),
        })
    }
}

impl From<Server> for Site {
    fn from(site: Server) -> Self {
        Self {
            id: site.id,
            root: site.root.into_iter().map(Installed::slot).collect(),
            ice: site.ice.into_iter().map(Installed::slot).collect(),
        }
    }
}

fn prints(ids: Vec<PrintId>) -> Vec<Slot> {
    ids.into_iter().map(Slot::Print).collect()
}

impl Piles {
    fn seat(self, identity: PrintId) -> Seat {
        Seat {
            identity: Slot::Print(identity),
            credits: self.credits,
            hand: prints(self.hand),
            deck: prints(self.deck),
            discard: self
                .discard
                .into_iter()
                .map(|(id, up)| {
                    if up {
                        Slot::Print(id)
                    } else {
                        Slot::Copy(Placement {
                            id,
                            rezzed: None,
                            faceup: Some(false),
                            installed: None,
                            counters: None,
                            marks: BTreeMap::new(),
                            hosted: Vec::new(),
                        })
                    }
                })
                .collect(),
            scored: prints(self.scored),
            tags: 0,
            other: Vec::new(),
        }
    }
}

impl Position {
    pub fn open(self, seed: &str, decks: [Deck; 2]) -> Result<Game> {
        let mut g = Game::inventory(seed, decks, 0)?;
        g.announced = true;
        g.pool_scope().map_err(|_| "Invalid analysis format")?;
        g.side = self.active;
        g.active = self.active;
        g.turn = self.turn;
        g.serial = self
            .turn
            .checked_mul(2)
            .filter(|&s| s > 0)
            .ok_or("Invalid analysis turn")?
            - u32::from(self.active == Side::Corp);
        g.phase = Phase::Response;
        let installed = g.serial.saturating_sub(2);
        Board {
            corp: self.corp.seat(g.corp.identity.id),
            runner: self.runner.seat(g.runner.identity.id),
            rig: prints(self.rig),
            servers: self.servers.into_iter().map(Site::from).collect(),
        }
        .place(&mut g, self.clicks, installed)?;
        if [Side::Corp, Side::Runner]
            .into_iter()
            .any(|s| g.has_winning_score(s))
        {
            return Err("The analysis position already has a winner");
        }
        Ok(g)
    }
}
