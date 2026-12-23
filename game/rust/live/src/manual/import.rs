//! Strict conversion of authenticated schema-2 openings. A playback move
//! alone is insufficient. Before accepting each decision, independently
//! check the complete rules image, private and visible piles, chance counter
//! and the commitment to the outstanding menu. Unknown state fails closed.
use super::{ManualMatch, Pair};
use crate::{Checkpoint, Error, MatchHistory, Viewer};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trace7_archive::Position;
use trace7_rules::{Action, Game, Phase, Piece, Side};
use trace7_view::view;

type Result<T> = std::result::Result<T, Error>;
const SIDES: [Side; 2] = [Side::Corp, Side::Runner];

fn require(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(Error::Unsupported) }
}

/// Older rooms predate both pins and scoped wire handles. Never downgrade a
/// partially missing header, or let a later frame change the opening's scope.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RoomPool {
    Original,
    Pinned(u8),
}

impl RoomPool {
    fn read(root: &Value, published: Option<u8>) -> Result<Self> {
        let root = root.as_object().ok_or(Error::Invalid)?;
        match (root.get("cardPoolVersion"), root.get("wire")) {
            (None, None) if published.is_none() => Ok(Self::Original),
            (Some(pin), Some(_)) => {
                let version = pin
                    .as_u64()
                    .and_then(|n| u8::try_from(n).ok())
                    .ok_or(Error::Invalid)?;
                require(
                    (1..=super::CURRENT_CARD_POOL).contains(&version)
                        && published.is_none_or(|active| active == version),
                )?;
                Ok(Self::Pinned(version))
            }
            _ => Err(Error::Unsupported),
        }
    }

    fn open(self, seed: &str, decks: &[u8]) -> Result<ManualMatch> {
        let pair = Pair::parse(decks).map_err(|_| Error::Unsupported)?;
        match self {
            Self::Pinned(super::CURRENT_CARD_POOL) => ManualMatch::from_room(seed, pair),
            Self::Pinned(version) => ManualMatch::from_room_at(seed, pair, version),
            Self::Original => {
                ManualMatch::from_room_at(seed, pair, trace7_rules::LAST_UNVERSIONED_POOL)
            }
        }
        .map_err(|_| Error::Unsupported)
    }
}

impl ManualMatch {
    /// Initial position, two mulligan decisions, two paid windows, three
    /// basic actions and their windows, and the first discard prompt.
    pub const MAX_IMPORT_STEPS: usize = 17;

    /// One state per verified ancestor, in branch order. Supply the original
    /// two registrations in Corp, Runner order and authenticate the ordinary
    /// human room (including its match id) before calling. Return no partial
    /// branch if *any* decision is outside the supported opening sequence.
    pub fn import(
        history: &MatchHistory,
        seed: &str,
        decks: &[u8],
        id: &str,
        published: Option<u8>,
    ) -> Result<Vec<Self>> {
        require(!id.is_empty() && (1..=Self::MAX_IMPORT_STEPS).contains(&history.len()))?;
        let root = history
            .positions()
            .next()
            .and_then(|p| p.engine())
            .and_then(|image| image.get("root"))
            .ok_or(Error::Unsupported)?;
        let pool = RoomPool::read(&root.to_json(), published)?;
        let mut current = pool.open(seed, decks)?;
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
            proof.verify(position, &current, id, pool)?;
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

    fn verify(
        &self,
        position: &Position,
        current: &ManualMatch,
        scope: &str,
        pool: RoomPool,
    ) -> Result<()> {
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
                && !g.scoring_blocked()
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
            "cardPoolVersion":g.pool_version,"publicFormat":g.formats[0],"timingVersion":trace7_rules::CURRENT_TIMING,
            "wire":{"version":"h1","scope":scope,"branch":0},"flags":self.flags(g),
            "servers":[{"id":"hq","root":[],"ice":[]},{"id":"rd","root":[],"ice":[]},{"id":"archives","root":[],"ice":[]}],
            "cascades":{"serial":0,"open":[],"closed":[]}
        });
        if pool == RoomPool::Original {
            let object = expected.as_object_mut().unwrap();
            object.remove("cardPoolVersion");
            object.remove("wire");
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "checkpoint")]
    /// tests/server/cardPoolRewind.test.ts:10. A restored branch must not
    /// take its public pool from the version of the process writing it.
    #[test]
    fn a_cold_rewind_and_the_replacement_credit_keep_the_unpinned_rooms_pool() {
        use crate::manual::Binding;
        let decks: Value =
            serde_json::from_str(include_str!("../../../../data/decks.json")).unwrap();
        let bytes =
            serde_json::to_vec(&[&decks["starter-corp"], &decks["starter-runner"]]).unwrap();
        let binding = |step| Binding {
            key: &[17; 32],
            id: "frozen",
            seed: "old-pool",
            formats: ["starter"; 2],
            step,
        };
        let mut game = RoomPool::read(&json!({}), None)
            .unwrap()
            .open("old-pool", &bytes)
            .unwrap();
        let mut frames = Vec::new();
        for _ in 0..12 {
            let side = game.trusted_game().side;
            let options = game.menu(side);
            let index = options
                .iter()
                .position(|a| matches!(a, Action::Keep | Action::Credit | Action::Continue))
                .unwrap();
            let credit = matches!(options[index], Action::Credit);
            let (bytes, frame) = binding(frames.len() as u32)
                .save_step(&game, &(), frames.last().map(|(_, frame)| frame))
                .unwrap();
            frames.push((bytes, frame));
            game.apply(side, game.revision(), index).unwrap();
            if credit {
                break;
            }
        }
        let (parent_bytes, parent) = frames.pop().unwrap();
        let step = frames.len() as u32;
        let (old, _) = binding(step + 1)
            .save_step(&game, &(), Some(&parent))
            .unwrap();
        let original = binding(step + 1).open_step(&old, Some(&parent)).unwrap();
        assert_eq!(original.parent(), Some(step));
        let cold = binding(step)
            .open_step(&parent_bytes, frames.last().map(|(_, frame)| frame))
            .unwrap();
        let (mut resumed, ()): (_, ()) = binding(step).resume_step(&cold).unwrap();
        assert_eq!(resumed.trusted_game().pool_version, 1);
        assert_eq!(resumed.trusted_game().corp.credits, 5);
        let credit = resumed
            .menu(Side::Corp)
            .iter()
            .position(|a| *a == Action::Credit)
            .unwrap();
        resumed
            .apply(Side::Corp, resumed.revision(), credit)
            .unwrap();
        let writer = binding(step + 2);
        let (branch, _) = writer.save_step(&resumed, &(), Some(&cold)).unwrap();
        let fork = writer.open_step(&branch, Some(&cold)).unwrap();
        assert_eq!(fork.parent(), Some(step));
        let (restarted, ()): (_, ()) = writer.resume_step(&fork).unwrap();
        assert_eq!(restarted.trusted_game().pool_version, 1);
        assert_eq!(restarted.trusted_game().corp.credits, 6);
    }

    /// tests/server/cardPoolRewind.test.ts:10. Only the original unpinned
    /// writer omits both the pool and public wire scope.
    #[test]
    fn an_unpinned_room_starts_in_the_original_pool_before_its_first_decision() {
        let decks: Value =
            serde_json::from_str(include_str!("../../../../data/decks.json")).unwrap();
        let bytes =
            serde_json::to_vec(&[&decks["starter-corp"], &decks["starter-runner"]]).unwrap();
        let legacy = RoomPool::read(&json!({}), None).unwrap();
        let game = legacy.open("old-pool", &bytes).unwrap();
        let scope = game.trusted_game().pool_scope().unwrap();
        assert_eq!(scope.version(), 1);
        assert_eq!(scope.format(), Some("starter"));
        assert!(!game.menu(Side::Corp).is_empty());

        let pinned =
            json!({"cardPoolVersion": 2, "wire": {"version":"h1","scope":"table","branch":0}});
        assert_eq!(
            RoomPool::read(&pinned, Some(2)).unwrap(),
            RoomPool::Pinned(2)
        );
        assert!(RoomPool::read(&pinned, Some(1)).is_err());
        assert!(RoomPool::read(&json!({}), Some(2)).is_err());
        assert!(RoomPool::read(&json!({"wire":{}}), None).is_err());
        assert!(RoomPool::read(&json!({"cardPoolVersion":2}), None).is_err());
        assert!(RoomPool::read(&json!({"wire":{}, "cardPoolVersion":0}), None).is_err());
    }
}
