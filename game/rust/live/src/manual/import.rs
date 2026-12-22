//! Strict conversion of authenticated schema-2 openings. A playback move
//! alone is insufficient. Before accepting each decision, independently
//! check the complete rules image, private and visible piles, chance counter
//! and the commitment to the outstanding menu. Unknown state fails closed.
use super::{Game, ManualMatch, Phase, Side, card};
use crate::{Checkpoint, Error, MatchHistory, Viewer};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trace7_archive::Position;
use trace7_entropy::{HANDLE, handles};

type Result<T> = std::result::Result<T, Error>;
const SIDES: [Side; 2] = [Side::Corp, Side::Runner];

fn require(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(Error::Unsupported) }
}

impl ManualMatch {
    /// Initial position, two mulligan decisions, two paid windows, three
    /// basic actions and their windows, and the first discard prompt.
    pub const MAX_IMPORT_STEPS: usize = 17;

    /// One state per verified ancestor, in branch order. Supply the original
    /// two registrations in Corp, Runner order and authenticate the ordinary
    /// human room (including its match id) before calling. Return no partial
    /// branch if *any* decision is outside the supported opening sequence.
    pub fn import(history: &MatchHistory, seed: &str, decks: &[u8], id: &str) -> Result<Vec<Self>> {
        require(!id.is_empty() && (1..=Self::MAX_IMPORT_STEPS).contains(&history.len()))?;
        let mut current = Self::from_decks(seed, decks).map_err(|_| Error::Unsupported)?;
        let [corp, runner]: [Value; 2] =
            serde_json::from_slice(decks).map_err(|_| Error::Invalid)?;
        let format = corp["format"].as_str().ok_or(Error::Invalid)?;
        require(runner["format"] == format)?;
        let lists: [BTreeMap<String, u32>; 2] =
            serde_json::from_value(json!([corp["cards"], runner["cards"]]))
                .map_err(|_| Error::Invalid)?;
        let mut proof = Opening::new(seed, &current.game);
        let mut branch = Vec::with_capacity(history.len());
        for (i, position) in history.positions().enumerate() {
            require(position.revision() == i as i32)?;
            let checkpoint = Checkpoint::load(position)?;
            let chance = checkpoint.resume_chance(seed, [&lists[0], &lists[1]])?;
            if i > 0 {
                let side = current.game.side;
                let viewer = if side == Side::Corp {
                    Viewer::Corp
                } else {
                    Viewer::Runner
                };
                let action = position.visible_move(viewer)?;
                let kind = match action["kind"].as_str() {
                    Some("pass") => "continue",
                    Some(k @ ("keep" | "mulligan" | "credit" | "draw" | "end-turn")) => k,
                    _ => return Err(Error::Unsupported),
                };
                require(action["actor"] == side.name())?;
                let mut candidates = current
                    .menu
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.kind == kind);
                let (index, _) = candidates.next().ok_or(Error::Unsupported)?;
                require(candidates.next().is_none())?;
                // Retain the already checked decision for rewind, never its
                // old wire key. The normal interpreter applies the next input.
                branch.push(Self {
                    game: current.game.clone(),
                    menu: current.menu.clone(),
                    revision: current.revision,
                });
                current
                    .apply(side, current.revision, index)
                    .map_err(|_| Error::Unsupported)?;
                proof.advance(side, kind, &current.game)?;
            }
            require(chance.counter() == current.game.deal.chance.counter())?;
            proof.verify(position, &current, format, id)?;
        }
        branch.push(current);
        Ok(branch)
    }
}

// UIDs advance independently from shuffle entropy. The TypeScript engine
// rotates a handle when a card leaves the deck or a hand is redrawn.
#[derive(Default)]
struct Copies {
    identity: usize,
    deck: usize,
    hand: Vec<usize>,
}

struct Opening {
    handles: String,
    copies: [Copies; 2],
    lengths: [usize; 2],
    next: usize,
    disclosure: usize,
    stack_changes: usize,
    reversible: bool,
    draws: u8,
    credits: u8,
    repeated: u8,
}

impl Opening {
    fn new(seed: &str, g: &Game) -> Self {
        let lengths = SIDES.map(|s| g.piles(s).deck.len() + g.piles(s).hand.len());
        let total = lengths[0] + lengths[1];
        // Two identities, original decks, two shuffles of each deck,
        // returned and redrawn hands, mandatory draw and three basic draws.
        let mut ids = vec![0; (3 * total + 36) * HANDLE];
        handles(seed.as_bytes(), 0, &mut ids);
        let mut proof = Self {
            handles: String::from_utf8(ids).expect("base64url handles"),
            lengths,
            copies: [
                Copies::default(),
                Copies {
                    identity: 1 + lengths[0],
                    ..Copies::default()
                },
            ],
            next: total + 2,
            disclosure: 0,
            stack_changes: 0,
            reversible: false,
            draws: 0,
            credits: 0,
            repeated: 0,
        };
        for side in SIDES {
            proof.deal(side);
        }
        proof
    }

    fn uid(&self, index: usize) -> &str {
        &self.handles[index * HANDLE..(index + 1) * HANDLE]
    }

    fn deal(&mut self, side: Side) {
        let p = &mut self.copies[side as usize];
        self.next += p.hand.len();
        p.deck = self.next + 5;
        self.next += self.lengths[side as usize];
        if side == Side::Runner {
            self.stack_changes += 6 + p.hand.len();
        }
        p.hand = (self.next..self.next + 5).collect();
        self.next += 5;
        self.disclosure += 6;
    }

    fn advance(&mut self, side: Side, kind: &str, g: &Game) -> Result<()> {
        let visible = self.disclosure;
        match kind {
            "mulligan" => self.deal(side),
            "credit" => {
                self.credits += 1;
                self.repeated = self.credits;
            }
            "draw" => {
                self.draws += 1;
                self.repeated = self.draws;
            }
            _ => {}
        }
        let corp = &mut self.copies[0];
        if g.deal.corp.hand.len() == corp.hand.len() + 1 {
            corp.hand.push(self.next);
            corp.deck += 1;
            self.next += 1;
            self.disclosure += 2;
        }
        self.reversible = visible == self.disclosure;
        require(self.draws + self.credits <= 3)
    }

    fn flags(&self, g: &Game) -> Value {
        if g.phase == Phase::Mulligan {
            return json!({});
        }
        let mut flags = json!({"lastSuccess":0,"lastHQ":0,"lastSteal":0,"lastTrash":0,
            "lastSuccess:hq":0,"lastSuccess:rd":0,"lastSuccess:archives":0,"actionPhase":0});
        if g.phase != Phase::Start {
            flags["actionPhase"] = u8::from(g.phase != Phase::Discard).into();
            flags["draw:corp"] = (1 + self.draws).into();
            flags["drawing"] = 1.into();
        }
        if self.draws + self.credits > 0 {
            flags["acted"] = 1.into();
            flags["actionRepeat"] = self.repeated.into();
            flags["actions"] = (self.draws + self.credits).into();
            flags["distinct"] = (u8::from(self.draws > 0) + u8::from(self.credits > 0)).into();
            flags["expend"] = 0.into();
            flags["resourceAction"] = 0.into();
            if self.draws > 0 {
                flags["basicDraw"] = self.draws.into();
                flags["action:draw"] = self.draws.into();
            }
            if self.credits > 0 {
                flags["action:credit"] = self.credits.into();
            }
        }
        flags
    }

    fn verify(
        &self,
        position: &Position,
        current: &ManualMatch,
        format: &str,
        scope: &str,
    ) -> Result<()> {
        let g = &current.game;
        require(g.active == Side::Corp && g.turn <= 1 && g.winner.is_none())?;
        let image = position.engine().ok_or(Error::Unsupported)?.to_json();
        let root = &image["root"];
        let spectators = root["transcript"].get("spectator").is_some();
        let mut transcript = json!({"corp":0,"runner":0,"omni":0});
        if spectators {
            transcript["spectator"] = 0.into();
        }
        let mut expected = json!({
            "trashSerial":0,"randomIndex":g.deal.chance.counter(),"uidIndex":self.next,
            "generation":current.revision,"disclosure":self.disclosure,"stackInfo":{"changes":self.stack_changes},
            "manualFunding":{"corp":false,"runner":false},"manualWindows":{"corp":true,"runner":true},
            "holds":{"corp":false,"runner":false},"policies":{"corp":{},"runner":{}},"responsePass":false,
            "installs":{"lastRemote":0,"pending":[]},"delayed":[],"reversible":self.reversible,
            "goal":g.goals[0],"active":"corp","turn":g.turn,"serial":g.serial,"rig":[],
            "payments":{"events":[],"emptied":[]},"transcript":transcript,"firstEncounters":[],"actionIndex":0,
            "cardPoolVersion":10,"publicFormat":format,"timingVersion":11,
            "wire":{"version":"h1","scope":scope,"branch":0},"flags":self.flags(g),
            "servers":[{"id":"hq","root":[],"ice":[]},{"id":"rd","root":[],"ice":[]},{"id":"archives","root":[],"ice":[]}],
            "cascades":{"serial":0,"open":[],"closed":[]}
        });
        let omni = position.trusted_omni()?;
        let boards = [
            position.project(Viewer::Corp)?,
            position.project(Viewer::Runner)?,
        ];
        let mut pieces = json!({});
        for side in SIDES {
            let i = side as usize;
            let s = side.name();
            let copies = &self.copies[i];
            let piles = g.piles(side);
            require(
                piles.hand.len() == copies.hand.len()
                    && piles.deck.len() + piles.hand.len() == self.lengths[i],
            )?;
            let mut add = |id, handle, zone: &str| {
                pieces[self.uid(handle)] = json!({"id":card(id).id,"owner":s,"zone":zone,"rezzed":false,
                    "faceup":false,"installed":-1,"counters":{},"marks":{}});
            };
            add(g.identities[i], copies.identity, "identity");
            for (&id, &handle) in piles.hand.iter().zip(&copies.hand) {
                add(id, handle, "hand");
            }
            for (n, &id) in piles.deck.iter().enumerate() {
                add(id, copies.deck + n, "deck");
            }
            let deck: Vec<_> = (0..piles.deck.len())
                .map(|n| self.uid(copies.deck + n))
                .collect();
            expected[s] = json!({"identity":self.uid(copies.identity),"deck":deck,"hand":"board",
                "scored":"board","discard":"board","other":[],"core":0,"extraPoints":0});
            let ids: Vec<_> = piles.deck.iter().map(|&id| card(id).id.as_str()).collect();
            require(omni[s]["deckOrder"] == json!(ids))?;
            for (seat, board) in boards.iter().enumerate().chain([(2, &omni)]) {
                let player = &board[s];
                require(
                    board["turn"] == g.turn
                        && board["active"] == "corp"
                        && board["decision"] == g.side.name()
                        && board["phase"] == g.phase.name()
                        && player["identity"]["id"] == card(g.identities[i]).id
                        && player["identity"]["uid"] == self.uid(copies.identity)
                        && player["credits"] == g.credits[i]
                        && player["clicks"] == g.clicks[i]
                        && player["points"] == 0
                        && player["goal"] == g.goals[i]
                        && player["deck"] == piles.deck.len()
                        && player["handSize"] == g.hand_limit(side)
                        && player["discard"] == json!([])
                        && player["scored"] == json!([])
                        && player["other"] == json!([]),
                )?;
                if side == Side::Corp {
                    require(player["badPub"] == 0)?;
                } else {
                    require(
                        player["tags"] == 0 && player["memory"] == 0 && player["maxMemory"] == 4,
                    )?;
                }
                let hand = player["hand"].as_array().ok_or(Error::Invalid)?;
                require(hand.len() == piles.hand.len())?;
                for (j, face) in hand.iter().enumerate() {
                    if seat == i || seat == 2 {
                        require(
                            face["id"] == card(piles.hand[j]).id
                                && face["uid"] == self.uid(copies.hand[j]),
                        )?;
                    } else {
                        require(face.get("id").is_none() && face.get("seenId").is_none())?;
                    }
                }
            }
        }
        require(
            *root == expected
                && image["pieces"] == pieces
                && image["resolution"] == resolution(g)?
                && image.as_object().is_some_and(|o| o.len() == 5),
        )?;
        require(position.matches_offer(&self.offer(current)?))
    }

    // Mirror engine/choices.ts semanticId and wireTerms only for the subset
    // above. No live wire capability, label or display order participates.
    fn offer(&self, current: &ManualMatch) -> Result<Vec<u8>> {
        let g = &current.game;
        let side = g.side;
        let window = matches!(g.phase, Phase::Start | Phase::Response).then(|| g.phase.name());
        let mut choices = Vec::with_capacity(current.menu.len());
        for a in &current.menu {
            require(matches!(
                a.kind,
                "keep"
                    | "mulligan"
                    | "credit"
                    | "draw"
                    | "continue"
                    | "end-turn"
                    | "play"
                    | "purge"
                    | "select"
            ))?;
            let uid = a
                .hand
                .map(|index| {
                    self.copies[side as usize]
                        .hand
                        .get(index)
                        .map(|&i| self.uid(i))
                        .ok_or(Error::Invalid)
                })
                .transpose()?;
            let id = a.id.map(|id| card(id).id.as_str());
            let semantic = json!([
                side.name(),
                g.phase.name(),
                window,
                null,
                a.kind,
                uid,
                id,
                null,
                a.server,
                null,
                null
            ])
            .to_string();
            let mut terms = [const { Value::Null }; 21];
            terms[0] = json!(a.credit_cost);
            terms[1] = json!(a.click_cost);
            if matches!(a.kind, "end-turn" | "select") {
                let count = g.piles(side).hand.len().saturating_sub(g.hand_limit(side));
                if count > 0 {
                    terms[3] = count.into();
                }
            }
            choices.push(json!([semantic, a.kind, terms, null, null]).to_string());
        }
        choices.sort_unstable();
        require(!choices.is_empty() && !choices.windows(2).any(|pair| pair[0] == pair[1]))?;
        serde_json::to_vec(&json!([
            "rules/1",
            side.name(),
            choices,
            null,
            null,
            null,
            null,
            null,
            null,
            null
        ]))
        .map_err(|_| Error::Invalid)
    }
}

fn resolution(g: &Game) -> Result<Value> {
    let side = g.side.name();
    Ok(match g.phase {
        Phase::Mulligan => json!({"choice":{"choose":"mulligan"},"selection":{"side":side}}),
        Phase::Action => json!({"choice":{"choose":"action"}}),
        Phase::Discard => {
            json!({"choice":{"choose":"discard-to-hand-size"},"selection":{"discards":[]}})
        }
        Phase::Start | Phase::Response => {
            let active = if g.phase == Phase::Start {
                json!({"mechanic":"turn-start","progress":{"side":"corp","timing":"start-window"}})
            } else {
                json!({"mechanic":"action-phase","progress":{"combined":false,"timing":"response"}})
            };
            json!({"choice":{"choose":"paid-ability"},"active":[active],"selection":{
                "allPumps":true,"state":{"g":{"$game":1},"passes":u8::from(g.passed),
                "requested":false,"runnerPassed":false,"side":side,"untouched":true,"window":g.phase.name()}
            }})
        }
        _ => return Err(Error::Unsupported),
    })
}
