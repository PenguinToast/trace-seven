//! Strict conversion of authenticated schema-2 openings. A playback move
//! alone is insufficient. Before accepting each decision, independently
//! check the complete rules image, private and visible piles, chance counter
//! and the commitment to the outstanding menu. Unknown state fails closed.
use super::ManualMatch;
use crate::{Checkpoint, Error, MatchHistory, Viewer};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trace7_archive::Position;
use trace7_rules::{Action, Game, Phase, Piece, Side, view};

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
        // The checked root below requires manual windows for both seats.
        current.set_priority([true; 2], false, false);
        #[derive(serde::Deserialize)]
        struct Registration {
            cards: BTreeMap<String, u32>,
        }
        let [corp, runner]: [Registration; 2] =
            serde_json::from_slice(decks).map_err(|_| Error::Invalid)?;
        require(current.game.formats[0] == current.game.formats[1])?;
        let mut proof = Opening::new(&current.game)?;
        let mut branch = Vec::with_capacity(history.len());
        for (i, position) in history.positions().enumerate() {
            require(position.revision() == i as i32 && position.parent() == i as i32 - 1)?;
            let checkpoint = Checkpoint::load(position)?;
            let chance = checkpoint.resume_chance(seed, [&corp.cards, &runner.cards])?;
            if i > 0 {
                let side = current.game.side;
                let viewer = if side == Side::Corp {
                    Viewer::Corp
                } else {
                    Viewer::Runner
                };
                let action = position.visible_move(viewer)?;
                require(action["actor"] == side.name())?;
                let chosen = match action["kind"].as_str() {
                    Some("pass") => Action::Continue,
                    Some("keep") => Action::Keep,
                    Some("mulligan") => Action::Mulligan,
                    Some("credit") => Action::Credit,
                    Some("draw") => Action::Draw,
                    Some("end-turn") => Action::EndTurn,
                    _ => return Err(Error::Unsupported),
                };
                let mut candidates = current
                    .menu
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| **a == chosen);
                let (index, _) = candidates.next().ok_or(Error::Unsupported)?;
                require(candidates.next().is_none())?;
                // Apply using the current engine. The old action key is never reused.
                let before = current.game.corp.hand.len();
                branch.push(current.clone());
                current
                    .apply(side, current.revision, index)
                    .map_err(|_| Error::Unsupported)?;
                proof.advance(side, chosen, before, &current.game)?;
            }
            require(chance.counter() == current.game.random_index)?;
            proof.verify(position, &current, id)?;
        }
        branch.push(current);
        Ok(branch)
    }
}

// These bookkeeping counters only exist in the TypeScript image. Reconstruct
// them from verified transitions. Piles and handles come from Game itself.
struct Opening {
    disclosure: usize,
    stack_changes: usize,
    reversible: bool,
    draws: u8,
    credits: u8,
    repeated: u8,
}

impl Opening {
    fn new(g: &Game) -> Result<Self> {
        require(g.corp.hand.len() == 5 && g.runner.hand.len() == 5)?;
        // Each shuffle and each card moving to hand is a disclosure.
        Ok(Self {
            disclosure: 12,
            stack_changes: 6,
            reversible: false,
            draws: 0,
            credits: 0,
            repeated: 0,
        })
    }

    fn advance(&mut self, side: Side, action: Action, before: usize, g: &Game) -> Result<()> {
        let visible = self.disclosure;
        match action {
            Action::Mulligan => {
                self.disclosure += 6;
                if side == Side::Runner {
                    // Return five cards to the stack, shuffle, then redraw.
                    self.stack_changes += 11;
                }
            }
            Action::Credit => {
                self.credits += 1;
                self.repeated = self.credits;
            }
            Action::Draw => {
                self.draws += 1;
                self.repeated = self.draws;
            }
            Action::Continue | Action::Keep | Action::EndTurn => {}
            _ => return Err(Error::Unsupported),
        }
        match g.corp.hand.len().checked_sub(before) {
            Some(0) => {}
            Some(1) => self.disclosure += 2, // Mandatory draw or basic draw
            _ => return Err(Error::Unsupported),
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

    fn verify(&self, position: &Position, current: &ManualMatch, scope: &str) -> Result<()> {
        let g = &current.game;
        require(
            g.active == Side::Corp
                && g.turn <= 1
                && g.winner.is_none()
                && !g.combined()
                && g.generation == current.revision
                && g.bad_pub == 0
                && g.scored_points == 0
                && !g.received_tag
                && !g.scoring_blocked
                && g.runner_pending.is_none()
                && g.replacement.is_none()
                && g.revealed.is_empty()
                && g.looks.iter().all(Vec::is_empty)
                && g.rig.is_empty()
                && g.next_remote == 1
                && g.selected.is_empty()
                && g.run.is_none()
                && g.prompt.is_none()
                && g.servers
                    .iter()
                    .map(|s| s.id.as_str())
                    .eq(["hq", "rd", "archives"])
                && g.installed().next().is_none(),
        )?;
        let image = position.engine().ok_or(Error::Unsupported)?.to_json();
        let root = &image["root"];
        let spectators = root["transcript"].get("spectator").is_some();
        let mut transcript = json!({"corp":0,"runner":0,"omni":0});
        if spectators {
            transcript["spectator"] = 0.into();
        }
        let mut expected = json!({
            "trashSerial":0,"randomIndex":g.random_index,"uidIndex":g.next_handle(),
            "generation":current.revision,"disclosure":self.disclosure,"stackInfo":{"changes":self.stack_changes},
            "manualFunding":{"corp":false,"runner":false},"manualWindows":{"corp":true,"runner":true},
            "holds":{"corp":false,"runner":false},"policies":{"corp":{},"runner":{}},"responsePass":false,
            "installs":{"lastRemote":0,"pending":[]},"delayed":[],"reversible":self.reversible,
            "goal":g.goal,"active":"corp","turn":g.turn,"serial":g.serial,"rig":[],
            "payments":{"events":[],"emptied":[]},"transcript":transcript,"firstEncounters":[],"actionIndex":0,
            "cardPoolVersion":g.pool_version,"publicFormat":g.formats[0],"timingVersion":11,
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
            let state = g.player(side);
            require(
                state.discard.is_empty()
                    && state.scored.is_empty()
                    && state.removed.is_empty()
                    && state.tags == 0
                    && state.core == 0
                    && state.points == 0,
            )?;
            let mut add = |piece: &Piece, zone: &str| -> Result<String> {
                require(
                    !piece.rezzed
                        && piece.faceup == (zone == "identity")
                        && piece.host.is_none()
                        && piece.advancement == 0
                        && piece.credits == 0
                        && piece.power == 0
                        && piece.virus == 0
                        && piece.used.is_none()
                        && piece.installed == 0,
                )?;
                let handle = g.handle(piece);
                require(pieces.get(&handle).is_none())?;
                pieces[&handle] = json!({"id":piece.id,"owner":s,"zone":zone,"rezzed":false,
                    "faceup":false,"installed":-1,"counters":{},"marks":{}});
                Ok(handle)
            };
            let identity = add(&state.identity, "identity")?;
            let handles: Vec<_> = state
                .hand
                .iter()
                .map(|p| add(p, "hand"))
                .collect::<Result<_>>()?;
            let deck: Vec<_> = state
                .deck
                .iter()
                .map(|p| add(p, "deck"))
                .collect::<Result<_>>()?;
            expected[s] = json!({"identity":identity,"deck":deck,"hand":"board",
                "scored":"board","discard":"board","other":[],"core":0,"extraPoints":0});
            let ids: Vec<_> = state.deck.iter().map(|p| p.id).collect();
            require(omni[s]["deckOrder"] == json!(ids))?;
            for (seat, board) in boards.iter().enumerate().chain([(2, &omni)]) {
                let player = &board[s];
                require(
                    board["turn"] == g.turn
                        && board["active"] == "corp"
                        && board["decision"] == g.side.name()
                        && board["phase"] == g.phase.name()
                        && player["identity"]["id"] == state.identity.id.name()
                        && player["identity"]["uid"] == identity
                        && player["credits"] == state.credits
                        && player["clicks"] == state.clicks
                        && player["points"] == 0
                        && player["goal"] == g.goal
                        && player["deck"] == state.deck.len()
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
                require(hand.len() == state.hand.len())?;
                for (j, face) in hand.iter().enumerate() {
                    if seat == i || seat == 2 {
                        require(
                            face["id"] == state.hand[j].id.name() && face["uid"] == handles[j],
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
        require(position.matches_offer(&Self::offer(current)?))
    }

    // Mirror engine/choices.ts semanticId and wireTerms only for the subset
    // above. No live wire capability, label or display order participates.
    fn offer(current: &ManualMatch) -> Result<Vec<u8>> {
        let g = &current.game;
        let side = g.side;
        let mut choices = Vec::with_capacity(current.menu.len());
        for a in &current.menu {
            require(matches!(
                a,
                Action::Keep
                    | Action::Mulligan
                    | Action::Credit
                    | Action::Draw
                    | Action::Continue
                    | Action::EndTurn
                    | Action::Play { .. }
                    | Action::Install { .. }
                    | Action::Purge
                    | Action::Discard(_)
            ))?;
            let row = view::action(g, a);
            let kind = row["kind"].as_str().ok_or(Error::Invalid)?;
            // No installed cards, replacements, run quotes or extra costs
            // are modeled in this opening. Never omit such a term silently.
            require(
                [
                    "serverInstall",
                    "replaces",
                    "runTargets",
                    "iceHosts",
                    "programInstall",
                    "programTargets",
                    "rigHosts",
                    "installCost",
                    "fixedServer",
                    "trashFromHQ",
                    "subIndex",
                    "breakCount",
                    "counterBoost",
                    "breakCounter",
                    "breakQuote",
                    "gripPump",
                    "gripBreak",
                    "paidSub",
                ]
                .iter()
                .all(|k| row.get(*k).is_none()),
            )?;
            let semantic = json!([
                side.name(),
                g.phase_name(),
                g.window(),
                null,
                kind,
                row["card"],
                row["id"],
                row["target"],
                row["server"],
                row["dynamic"],
                null
            ])
            .to_string();
            let mut terms = [const { Value::Null }; 21];
            terms[0] = match row.get("creditCost") {
                Some(Value::Null) => return Err(Error::Unsupported),
                _ => row["creditCost"].clone(),
            };
            terms[1] = row["clickCost"].clone();
            terms[3] = row["discardCount"].clone();
            choices.push(
                json!([
                    semantic,
                    kind,
                    terms,
                    row["keepTurnPass"],
                    row["passOnApproach"]
                ])
                .to_string(),
            );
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
