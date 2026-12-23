//! Stateless editor. Reopen the puzzle on every request and replay the
//! portable prefix. No saved match, solver progress or client projection
//! participates in verification. Opponent offers are private to the author.
use super::super::super::{perspective, puzzle_turn, timeline::PendingLog};
use super::super::{Script, lines};
use super::{BoardChoice, bundle};
use super::{ManualMatch, Plan, Result, Side, Step, Timing, board, bot, current_ice};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub(super) mod encode;
const INVALID: &str = "Invalid puzzle";
const STALE: &str = "Choose a current board action.";

fn both(g: &ManualMatch) -> Result<Value> {
    let mut board = perspective::project(
        &[board::view(g, Side::Corp), board::view(g, Side::Runner)],
        "omni",
    )?;
    // Only the private editor may inspect the supplied initial order.
    // The ordinary replay projection deliberately rejects deck orders.
    for seat in [Side::Corp, Side::Runner] {
        board[seat.name()]["deckOrder"] = json!(
            g.trusted_game()
                .player(seat)
                .deck
                .iter()
                .map(|p| p.id)
                .collect::<Vec<_>>()
        );
    }
    Ok(board)
}

// The author supplied the entire position. Keys detect stale choices
// between edits, they never confer authority to move a live game.
fn seat(g: &ManualMatch, side: Side, timing: &Timing) -> Result<Value> {
    let mut v = trace7_live::manual::board(g, side);
    timing.expose(side, &mut v);
    let mut hash = Sha256::new();
    hash.update(g.revision().to_be_bytes());
    hash.update(serde_json::to_vec(&v).map_err(|_| INVALID)?);
    let address = URL_SAFE_NO_PAD.encode(hash.finalize());
    for (i, a) in v["actions"]
        .as_array_mut()
        .ok_or(INVALID)?
        .iter_mut()
        .enumerate()
    {
        a.as_object_mut().ok_or(INVALID)?.remove("passOnApproach");
        a["key"] = format!("{i}.{address}").into();
    }
    board::omit_nulls(&mut v);
    Ok(v)
}
fn state(v: &Value, side: Side, action: Option<&Value>) -> Result<Value> {
    let mut s = json!({"turn":puzzle_turn(v,side.name())?,"active":v["active"],"corp":v["corp"]["credits"],
        "runner":v["runner"]["credits"],"card":action.and_then(|a| a.get("id")).or_else(||v["focus"].get("id")).or_else(||current_ice(v)?.get("id"))});
    board::omit_nulls(&mut s);
    Ok(s)
}
fn caption(a: &Value) -> Value {
    a.get("labelMessage")
        .cloned()
        .unwrap_or_else(|| json!({"key":board::caption(a)}))
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Edit,
    Preview,
    Record,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    key: String,
    #[serde(default)]
    plan: serde_json::Map<String, Value>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    mode: Mode,
    #[serde(default)]
    line: usize,
    stop: Option<usize>,
    #[serde(default)]
    capture: bool,
    action: Option<Action>,
    #[serde(default)]
    include_log: bool,
}

struct Editor {
    game: ManualMatch,
    timing: Timing,
    side: Side,
    plan: Plan,
    moves: Vec<Value>,
    states: Vec<Value>,
    steps: Vec<Value>,
    offer: Option<Value>,
    logs: [Vec<Value>; 2],
    revision: i32,
}
impl Editor {
    fn open(def: &Value, selected: &Value, side: Side) -> Result<Self> {
        let mut game = ManualMatch::from_puzzle(def)?;
        let mut timing = Timing::puzzle(def)?;
        timing.configure(&mut game);
        timing.settle(&mut game)?;
        let mut script = Script::deserialize(selected).map_err(|_| INVALID)?;
        script.defense = false;
        script.prefer_when = None;
        let plan = Plan {
            scripts: vec![script],
            tie_break: 0,
            history: vec![],
            visits: vec![],
        };
        Ok(Self {
            game,
            timing,
            side,
            plan,
            moves: selected["moves"].as_array().ok_or(INVALID)?.clone(),
            states: vec![],
            steps: vec![],
            offer: None,
            logs: Default::default(),
            revision: 0,
        })
    }

    fn apply(
        &mut self,
        actor: Side,
        choice: BoardChoice,
        v: &Value,
        request: &Input,
    ) -> Result<()> {
        let i = choice.index;
        self.revision += 1;
        if self.revision > 400 {
            return Err(INVALID.into());
        }
        let log = request
            .include_log
            .then(|| PendingLog::begin(&mut self.game, actor, i))
            .transpose()?;
        self.timing.configure(&mut self.game);
        choice.apply(&mut self.game, actor, &v["actions"][i])?;
        self.timing.settle(&mut self.game)?;
        if let Some(log) = log {
            log.finish(&self.game, &mut self.logs);
        }
        Ok(())
    }

    fn reply(&mut self, request: &Input, appended: bool) -> Result<()> {
        while self.game.trusted_game().winner.is_none()
            && self.game.trusted_game().side != self.side
        {
            let g = self.game.trusted_game();
            let actor = g.side;
            let v = super::with_modes(&self.game, actor, seat(&self.game, actor, &self.timing)?);
            let at = self.plan.moment(&v, self.side)?;
            let revision = self.revision + 1;
            let picked = if self.plan.scripts[0].replies.is_empty() {
                self.plan.visit(g, &v, at.clone(), revision, true)
            } else {
                self.plan.reply(g, self.game.menu(actor), revision)
            };
            let rule = self.plan.used(revision);
            let i = match picked {
                Some(i) => i,
                None => bot::choose(&v, 2)?,
            };
            let actions = v["actions"].as_array().ok_or(INVALID)?;
            let a = actions.get(i).ok_or(INVALID)?;
            let selection = actions.iter().any(|a| {
                [
                    "discardCount",
                    "serverInstall",
                    "programInstall",
                    "breakQuote",
                    "runTargets",
                    "iceHosts",
                    "rigHosts",
                    "gripPump",
                ]
                .iter()
                .any(|k| a.get(k).is_some())
            });
            if rule.is_some() || actions.len() > 1 || selection {
                let mut step = json!({"after":self.states.len(),"at":at.display(),"rule":rule,"caption":caption(a),
                    "state":state(&v,self.side,Some(a))?});
                board::omit_nulls(&mut step);
                let inspect = request.action.is_none()
                    && !request.capture
                    && request.stop == Some(self.steps.len());
                let pause = request.capture
                    && rule.is_none()
                    && (if request.action.is_some() {
                        appended
                    } else {
                        self.steps.len() >= request.stop.unwrap_or(0)
                    });
                if self.states.len() == self.moves.len() && (inspect || pause) {
                    let options = actions
                        .iter()
                        .enumerate()
                        .filter_map(|(j, o)| {
                            Some(json!({"key":o["key"],
                        "move":encode::record(&v,j)?,"caption":caption(o)}))
                        })
                        .collect::<Vec<_>>();
                    self.offer = Some(
                        json!({"step":step,"board":both(&self.game)?,"selected":a["key"],"options":options}),
                    );
                    break;
                }
                self.steps.push(step);
            }
            self.apply(actor, i.into(), &v, request)?;
        }
        Ok(())
    }

    fn control(&mut self, v: &Value, m: &Step) -> Result<bool> {
        if !super::controls::apply(m, &mut self.timing, &mut self.game)? {
            return Ok(false);
        }
        self.revision += 1;
        if self.revision > 400 {
            return Err(INVALID.into());
        }
        self.states.push(state(v, self.side, None)?);
        Ok(true)
    }

    fn play(&mut self, req: &Input) -> Result<()> {
        if self.game.trusted_game().winner.is_some() {
            return Err("The opening position is already over.".into());
        }
        self.reply(req, false)?;
        while self.states.len() < self.moves.len() {
            let v = super::with_modes(
                &self.game,
                self.side,
                seat(&self.game, self.side, &self.timing)?,
            );
            let m = Step::deserialize(&self.moves[self.states.len()]).map_err(|_| INVALID)?;
            if self.control(&v, &m)? {
                continue;
            }
            let choice = m.selection(&self.game, &v).map_err(|_| STALE)?;
            let before = state(&v, self.side, Some(&v["actions"][choice.index]))?;
            self.apply(self.side, choice, &v, req)?;
            self.states.push(before);
            self.reply(req, false)?;
        }
        if let Some(action) = &req.action {
            if self.moves.len() >= 300 {
                return Err("A solution can have up to 300 decisions.".into());
            }
            if self.game.trusted_game().winner.is_some() {
                return Err("The game is already over.".into());
            }
            let v = super::with_modes(
                &self.game,
                self.side,
                seat(&self.game, self.side, &self.timing)?,
            );
            if let Some(record) = super::controls::record(&self.timing, self.side, &action.key) {
                if !action.plan.is_empty() {
                    return Err(INVALID.into());
                }
                let m = Step::deserialize(&record).map_err(|_| INVALID)?;
                if !self.control(&v, &m)? {
                    return Err(STALE.into());
                }
                self.moves.push(record);
                return Ok(());
            }
            let index = v["actions"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .position(|a| a["key"] == action.key)
                .ok_or(STALE)?;
            let mut record = encode::record(&v, index).ok_or("That action is unavailable")?;
            if !action.plan.is_empty() {
                record["bundle"] = bundle::record(&v, index, &action.plan).ok_or(INVALID)?;
            }
            let step = Step::deserialize(&record).map_err(|_| INVALID)?;
            let choice = step.selection(&self.game, &v)?;
            let before = state(&v, self.side, Some(&v["actions"][index]))?;
            self.apply(self.side, choice, &v, req)?;
            self.moves.push(record);
            self.states.push(before);
            self.reply(req, true)?;
        }
        Ok(())
    }
}

pub(in crate::native) fn author_play(request: &Value, mut def: Value) -> Result<Value> {
    let input = Input::deserialize(request).map_err(|_| INVALID)?;
    if input.stop.is_some_and(|n| n > 400)
        || input.line >= 8
        || (input.line > 0 && request.get("moves").is_some())
        || input
            .action
            .as_ref()
            .is_some_and(|_| input.mode != Mode::Record)
    {
        return Err(INVALID.into());
    }
    let side = Side::deserialize(&def["side"]).map_err(|_| INVALID)?;
    let selected = lines(&def).nth(input.line).ok_or(INVALID)?;
    let defense = selected["defense"] == true;
    let mut editor = Editor::open(&def, selected, side)?;
    let mut error = None;
    let mut verified = false;
    if input.mode == Mode::Record {
        if let Err(e) = editor.play(&input) {
            error = Some(e);
        } else if editor.offer.is_none() {
            if editor.game.trusted_game().winner == Some(side) || defense {
                if input.line == 0 {
                    def["moves"] = json!(editor.moves);
                } else {
                    def["alternatives"][input.line - 1]["moves"] = json!(editor.moves);
                }
                verified = editor.plan.reached(0) && super::verify(&def, side, input.line).is_ok();
                if !verified {
                    error = Some("Check the conditions and replay this line.".into());
                }
            } else if editor.game.trusted_game().winner.is_some() {
                error = Some("Goal missed".into());
            }
        }
    }
    let viewer = if editor.offer.is_some() {
        editor.game.trusted_game().side
    } else {
        side
    };
    let view = if input.mode == Mode::Edit {
        both(&editor.game)?
    } else {
        seat(&editor.game, viewer, &editor.timing)?
    };
    let mut out = json!({"view":view,"moves":editor.moves,"validCount":editor.states.len(),"verified":verified,
        "solutionVersion":def["solutionVersion"],"error":error.map(|e|json!({"key":e}))});
    if input.include_log && input.mode == Mode::Record {
        out["log"] = json!(editor.logs[viewer as usize]);
    }
    if !editor.states.is_empty() {
        out["states"] = json!(editor.states);
    }
    if !editor.steps.is_empty() || editor.offer.is_some() {
        out["steps"] = json!(editor.steps);
        out["offer"] = json!(editor.offer);
    }
    board::omit_nulls(&mut out);
    Ok(out)
}
