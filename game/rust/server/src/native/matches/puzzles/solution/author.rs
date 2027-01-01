//! Stateless editor. Reopen the puzzle on every request and replay the
//! portable prefix. No saved match, solver progress or client projection
//! participates in verification. Opponent offers are private to the author.
use super::super::super::{perspective, solver_turn, timeline::PendingLog};
use super::super::{Condition, Script, lines};
use super::{BoardChoice, bundle};
use super::{ManualMatch, Plan, Result, Side, Step, Timing, board, bot, menu::Menu};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

mod archives;
#[cfg(test)]
pub(in super::super) mod encode;
mod preview;
const INVALID: &str = "Invalid puzzle";
const STALE: &str = "Choose a current board action.";

fn both(g: &ManualMatch) -> Result<Value> {
    let state = g.trusted_game();
    let (runner, aliases) =
        trace7_live::manual::view::seat_board(state, Side::Runner, None).into_parts();
    let mut board = perspective::project(&[board::view(g, Side::Corp), runner], "omni")?;
    // The author's focus must reference the physical card in their own
    // supplied position. Prove it is the same copy through the forward
    // projection, even with duplicate prints or an intervening prompt.
    if let Some(uid) = state.accessed_card() {
        let handle = state.uid(uid);
        if board["focus"]["uid"] == aliases.project(&handle) {
            board["focus"]["uid"] = handle.into();
        }
    }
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

// The author supplied the entire position. These keys detect stale choices
// between edits. They never confer authority to move a live game.
pub(super) fn offer_keys(
    g: &ManualMatch,
    side: Side,
) -> impl FnMut(&trace7_live::manual::Action) -> String + '_ {
    let mut position = Sha256::new()
        .chain_update(b"editor/offer/v1")
        .chain_update(g.revision().to_be_bytes())
        .chain_update(side.name().as_bytes());
    g.write_position(&mut position);
    let mut terms = Vec::new();
    move |offer| {
        g.write_offer(offer, &mut terms);
        let key = position.clone().chain_update(&terms).finalize();
        format!("{}.{}", g.revision(), URL_SAFE_NO_PAD.encode(key))
    }
}

pub(super) fn archives_quote(g: &ManualMatch, side: Side) -> String {
    let mut digest = Sha256::new().chain_update(b"editor/archives/v1");
    let mut keys = g
        .menu(side)
        .iter()
        .map(offer_keys(g, side))
        .collect::<Vec<_>>();
    keys.sort_unstable();
    for key in keys {
        digest.update(key.as_bytes())
    }
    URL_SAFE_NO_PAD.encode(digest.finalize())
}

/// A newly authored move is built only from a legal offer and its submitted
/// arguments. It must be accepted by the same interpreter as an older line.
fn recording(
    menu: &super::menu::Menu<'_>,
    key: &str,
    plan: &serde_json::Map<String, Value>,
) -> Option<Step> {
    let index = menu.key_index(key)?;
    if plan.contains_key("breakPlan") {
        let bundle::Selection::BreakPlan { ice, subs } = bundle::selected(menu, key, plan)? else {
            return None;
        };
        return menu.partial_break(index, &ice.resolve(menu)?, subs);
    }
    let mut step = menu.record(index)?;
    if plan.contains_key("fundingPlan") {
        let super::Command::Pay { remaining, .. } = &mut step.command else {
            return None;
        };
        *remaining = Some(super::payment::selected(menu, key, index, plan)?);
    } else if !plan.is_empty() {
        step.bundle = Some(bundle::selected(menu, key, plan)?);
        menu.bind_subject(&mut step, index)?;
    }
    Some(step)
}

fn seat(g: &ManualMatch, side: Side, timing: &Timing) -> Result<Value> {
    let mut v = trace7_live::manual::board(g, side);
    timing.expose(side, &mut v);
    let rows = v["actions"].as_array_mut().ok_or(INVALID)?;
    let menu = g.menu(side);
    if rows.len() != menu.len() {
        return Err(INVALID.into());
    }
    let mut key = offer_keys(g, side);
    for (a, offer) in rows.iter_mut().zip(menu) {
        a.as_object_mut().ok_or(INVALID)?.remove("passOnApproach");
        a["key"] = key(offer).into();
    }
    if side == Side::Runner && g.trusted_game().archives_order() {
        v["archivesQuote"] = archives_quote(g, side).into();
    }
    board::omit_nulls(&mut v);
    Ok(v)
}
fn state(menu: &Menu<'_>, solver: Side, index: Option<usize>) -> Value {
    let actor = &menu.seat;
    let mut summary = json!({
        "turn":solver_turn(i64::from(actor.turn), solver, actor.active),
        "active":actor.active,
        "corp":actor.corp.credits,
        "runner":actor.runner.credits,
        "card":menu.summary_card(index),
    });
    board::omit_nulls(&mut summary);
    summary
}

fn solver_state(menu: &Menu<'_>, step: &Step, choice: &BoardChoice) -> Result<Value> {
    let mut summary = state(menu, menu.seat.side, Some(choice.index(menu.game)?));
    if let Some(message) = preview::caption(menu, step, choice) {
        summary["caption"] = message;
    }
    Ok(summary)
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

impl Action {
    fn control(&self, timing: &Timing, actor: Side) -> Result<Option<Step>> {
        let Some(record) = super::controls::record(timing, actor, &self.key)? else {
            return Ok(None);
        };
        if !self.plan.is_empty() {
            return Err(INVALID.into());
        }
        Ok(Some(record))
    }

    // An author can only record a choice that the script interpreter
    // resolves back to the same offered action in this position.
    fn selection(&self, menu: &Menu<'_>) -> Result<(Step, BoardChoice)> {
        let index = menu.key_index(&self.key).ok_or(STALE)?;
        let step = recording(menu, &self.key, &self.plan).ok_or(INVALID)?;
        let choice = step.offered(menu)?;
        if !menu.represents(&step, choice.index(menu.game)?, index) {
            return Err(STALE.into());
        }
        Ok((step, choice))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    mode: Mode,
    #[serde(default)]
    line: usize,
    cursor: Option<usize>,
    stop: Option<usize>,
    #[serde(default)]
    capture: bool,
    action: Option<Action>,
    // Preview the choice at this opponent stop. Never append it to the
    // solver's line or commit it before the author confirms the reply.
    reply: Option<Action>,
    condition: Option<Condition>,
    #[serde(default)]
    include_log: bool,
}

struct Editor {
    game: ManualMatch,
    timing: Timing,
    side: Side,
    plan: Plan,
    memory: trace7_ai::Memory,
    moves: Vec<Value>,
    states: Vec<Value>,
    steps: Vec<Value>,
    offer: Option<Value>,
    logs: [Vec<Value>; 2],
    last_log: [usize; 2],
    revision: i32,
    #[cfg(test)]
    trace: Option<Vec<Value>>,
}
impl Editor {
    fn open(def: &Value, selected: &Value, side: Side) -> Result<Self> {
        let mut game = ManualMatch::from_recorded_puzzle(def)?;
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
        let logs = [Side::Corp, Side::Runner].map(|viewer| super::opening_messages(&game, viewer));
        Ok(Self {
            game,
            timing,
            side,
            plan,
            memory: trace7_ai::Memory::default(),
            moves: super::legacy::moves(def, selected["moves"].as_array().ok_or(INVALID)?)
                .into_owned(),
            states: vec![],
            steps: vec![],
            offer: None,
            logs,
            last_log: [0; 2],
            revision: 0,
            #[cfg(test)]
            trace: None,
        })
    }

    fn apply(&mut self, actor: Side, choice: BoardChoice) -> Result<()> {
        self.revision += 1;
        if self.revision > 400 {
            return Err(INVALID.into());
        }
        let log = PendingLog::begin(&mut self.game, actor, &choice)?;
        choice.apply_scripted(&mut self.game, actor, &mut self.timing)?;
        self.last_log = self.logs.each_ref().map(Vec::len);
        log.finish(&self.game, &mut self.logs);
        Ok(())
    }

    fn reply(&mut self, request: &Input, appended: bool) -> Result<()> {
        while !self.game.trusted_game().is_finished() && self.game.trusted_game().side != self.side
        {
            let g = self.game.trusted_game();
            let actor = g.side;
            let menu = Menu::new(&self.game, actor).ok_or(INVALID)?;
            let at = self.plan.moment(&menu, self.side)?;
            let revision = self.revision + 1;
            let picked = if self.plan.scripts[0].replies.is_empty() {
                self.plan.visit(&menu, at.clone(), revision, true)
            } else {
                self.plan
                    .reply(g, self.game.menu(actor), revision)
                    .map(|i| {
                        BoardChoice::single(&self.game, actor, i).map(super::super::Reply::Move)
                    })
                    .transpose()?
            };
            let rule = self.plan.used(revision);
            let picked = match picked {
                Some(super::super::Reply::Control(control)) => {
                    if revision > 400 {
                        return Err(INVALID.into());
                    }
                    self.steps.push(
                        json!({"after":self.states.len(),"at":at.display(),"rule":rule,
                        "caption":{"key":"Timing preference"},"state":state(&menu,self.side,None)}),
                    );
                    self.revision = revision;
                    control.apply(&mut self.game, &mut self.timing)?;
                    continue;
                }
                Some(super::super::Reply::Move(choice)) => Some(choice),
                None => None,
            };
            let choice = bot::puzzle_decision(&self.game, &mut self.memory, picked)?;
            if rule.is_some() || menu.seat.offers.len() > 1 || menu.requires_plan() {
                let actions = self.game.menu(actor);
                let selected = choice.action();
                let index = choice.index(&self.game)?;
                let label = |offer| caption(&trace7_live::manual::view::action(g, offer));
                let recorded = rule
                    .and_then(|i| self.plan.scripts[0].decisions.get(i))
                    .and_then(|d| d.action.as_ref());
                let message = recorded
                    .and_then(|m| preview::caption(&menu, m, &choice))
                    .unwrap_or_else(|| label(selected));
                let mut step = json!({"after":self.states.len(),"at":at.display(),"rule":rule,"caption":message,
                    "state":state(&menu,self.side,Some(index))});
                if rule
                    .and_then(|i| self.plan.scripts[0].decisions.get(i))
                    .is_some_and(|d| !d.matches_condition(g))
                {
                    step["mismatch"] = true.into();
                }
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
                    let keys = menu.offer_keys();
                    let options = actions
                        .iter()
                        .enumerate()
                        .filter_map(|(j, o)| {
                            // An existing reply may select rows, a host or a
                            // split that the first button alone cannot express.
                            if o == selected
                                && let Some(recorded) = recorded
                            {
                                return Some(json!({"key":keys[j],"move":recorded,"caption":step["caption"]}));
                            }
                            Some(json!({"key":keys[j],"move":menu.record(j)?,"caption":label(o)}))
                        })
                        .collect::<Vec<_>>();
                    let mut offer = json!({"step":step,"board":both(&self.game)?,"selected":keys[index],"options":options});
                    if let Some(action) = &request.reply {
                        offer["preview"] = preview::reply(&menu, &self.timing, action)?;
                    }
                    if let Some(condition) = &request.condition {
                        offer["evaluation"] = json!(condition.preview(g));
                    }
                    self.offer = Some(offer);
                    break;
                }
                self.steps.push(step);
            }
            self.apply(actor, choice)?;
        }
        Ok(())
    }

    fn control(&mut self, m: &Step) -> Result<bool> {
        let Some(control) = m.control(&self.game)? else {
            return Ok(false);
        };
        let menu = Menu::new(&self.game, self.side).ok_or(INVALID)?;
        let before = state(&menu, self.side, None);
        control.apply(&mut self.game, &mut self.timing)?;
        self.revision += 1;
        if self.revision > 400 {
            return Err(INVALID.into());
        }
        self.states.push(before);
        Ok(true)
    }

    fn play(&mut self, req: &Input) -> Result<()> {
        if self.game.trusted_game().is_finished() {
            return Err("The opening position is already over.".into());
        }
        self.reply(req, false)?;
        while self.states.len() < self.moves.len() {
            let m = Step::deserialize(&self.moves[self.states.len()]).map_err(|_| INVALID)?;
            if self.control(&m)? {
                #[cfg(test)]
                if let Some(trace) = &mut self.trace {
                    trace.push(json!({"step": m}));
                }
                continue;
            }
            let menu = Menu::new(&self.game, self.side).ok_or(INVALID)?;
            let choice = m.offered(&menu).map_err(|_| STALE)?;
            #[cfg(test)]
            if let Some(trace) = &mut self.trace {
                let keys = menu.offer_keys();
                let parts = match &m.bundle {
                    Some(
                        bundle::Selection::OrderKeys(group) | bundle::Selection::PickKeys(group),
                    ) => group
                        .iter()
                        .map(|step| Some(&keys[menu.index(step)?]))
                        .collect::<Option<Vec<_>>>()
                        .ok_or(STALE)?,
                    _ => vec![],
                };
                trace.push(json!({
                    "view":seat(&self.game, self.side, &self.timing)?,
                    "step":m, "key":keys[choice.index(&self.game)?], "parts":parts,
                    "selective":choice.break_subs().is_some(),
                }));
            }
            let before = solver_state(&menu, &m, &choice)?;
            let pair = super::legacy::Pair::offered(
                &self.game,
                &m,
                choice.index(&self.game)?,
                self.moves.get(self.states.len() + 1),
            );
            self.apply(self.side, choice)?;
            if pair.is_some_and(|p| p.completed(&self.game)) {
                // Keep source line numbers stable for editing and undo.
                self.states.push(before.clone());
            }
            self.states.push(before);
            self.reply(req, false)?;
        }
        if let Some(action) = &req.action {
            if self.moves.len() >= 300 {
                return Err("A solution can have up to 300 decisions.".into());
            }
            if self.game.trusted_game().is_finished() {
                return Err("The game is already over.".into());
            }
            if let Some(m) = action.control(&self.timing, self.side)? {
                if !self.control(&m)? {
                    return Err(STALE.into());
                }
                self.moves.push(json!(m));
                return Ok(());
            }
            let menu = Menu::new(&self.game, self.side).ok_or(INVALID)?;
            let (step, choice) = action.selection(&menu)?;
            let record = json!(step);
            if action.plan.contains_key("archives") {
                return self.record_archives(choice, req);
            }
            let before = solver_state(&menu, &step, &choice)?;
            self.apply(self.side, choice)?;
            self.moves.push(record);
            self.states.push(before);
            self.reply(req, true)?;
        }
        Ok(())
    }
}

pub(in crate::native) fn author_play(request: &Value, def: Value) -> Result<Value> {
    play(request, def, None)
}

/// Exercise the actual interpreter on the private authored line, before
/// any socket connection. Rebind the resulting public buttons on the live
/// solver's board. No author-only fields are ever needed on that socket.
#[cfg(test)]
pub(in crate::native) fn diagnostic_line(def: &Value, line: usize) -> Result<Vec<Value>> {
    let side = Side::deserialize(&def["side"]).map_err(|_| INVALID)?;
    let selected = lines(def).nth(line).ok_or(INVALID)?;
    let mut editor = Editor::open(def, selected, side)?;
    editor.trace = Some(Vec::new());
    editor
        .play(&Input::deserialize(&json!({"mode":"record", "line":line})).map_err(|_| INVALID)?)?;
    Ok(editor.trace.unwrap())
}

/// Diagnostics use actual recordable commands, including disambiguated
/// copies. No second translation from presentation fields is involved.
pub(in crate::native) fn diagnostic_options(
    def: &Value,
    line: usize,
) -> Result<(Value, Vec<Value>)> {
    let mut options = Vec::new();
    let result = play(
        &json!({"mode":"record","line":line}),
        def.clone(),
        Some(&mut options),
    )?;
    Ok((result, options))
}

fn play(request: &Value, mut def: Value, diagnostic: Option<&mut Vec<Value>>) -> Result<Value> {
    let input = Input::deserialize(request).map_err(|_| INVALID)?;
    if input.stop.is_some_and(|n| n > 400)
        || input.line >= 8
        || input.condition.as_ref().is_some_and(|c| !c.valid())
        || (input.reply.is_some() || input.condition.is_some())
            && (input.mode != Mode::Record
                || input.stop.is_none()
                || input.capture
                || input.action.is_some())
        || (input.line > 0 && request.get("moves").is_some())
        || input
            .action
            .as_ref()
            .is_some_and(|_| input.mode != Mode::Record)
    {
        return Err(INVALID.into());
    }
    let side = Side::deserialize(&def["side"]).map_err(|_| INVALID)?;
    // Choose the timing before replaying. Appending to an older line must
    // not reinterpret explicit passes already present on any branch.
    if input.mode == Mode::Record && def["solutionVersion"].is_null() {
        crate::native::puzzles::start_recording(&mut def);
    }
    let selected = lines(&def).nth(input.line).ok_or(INVALID)?;
    let defense = selected["defense"] == true;
    let mut editor = Editor::open(&def, selected, side)?;
    // The complete recording owns timing and card-pool identity. Seek in
    // the editor's working copy only, after translating historical steps.
    if let Some(cursor) = input.cursor {
        if input.mode != Mode::Record
            || request.get("moves").is_some()
            || cursor > editor.moves.len()
        {
            return Err(INVALID.into());
        }
        editor.moves.truncate(cursor);
    }
    let mut error = None;
    let mut verified = false;
    if input.mode == Mode::Record {
        if let Err(e) = editor.play(&input) {
            error = Some(e);
        } else if (input.reply.is_some() || input.condition.is_some()) && editor.offer.is_none() {
            return Err(STALE.into());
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
            } else if editor.game.trusted_game().is_finished() {
                error = Some("Goal missed".into());
            }
        }
    }
    let viewer = if editor.offer.is_some() {
        editor.game.trusted_game().side
    } else {
        side
    };
    if let Some(options) = diagnostic
        && let Some(menu) = super::menu::Menu::new(&editor.game, viewer)
    {
        options.extend(
            (0..menu.seat.offers.len())
                .filter_map(|i| menu.record(i))
                .map(|m| json!(m)),
        );
    }
    let mut view = if input.mode == Mode::Edit {
        both(&editor.game)?
    } else {
        seat(&editor.game, viewer, &editor.timing)?
    };
    if input.mode == Mode::Record {
        let i = viewer as usize;
        super::log_tail(
            &mut view,
            &editor.logs[i][editor.last_log[i]..],
            editor.logs[i].len(),
        );
    }
    let mut out = json!({"view":view,"moves":editor.moves,"validCount":editor.states.len(),"verified":verified,
        "solutionVersion":def["solutionVersion"],"error":error.map(|e|json!({"key":e}))});
    if let Some(cursor) = input.cursor {
        out["cursor"] = json!(cursor);
    }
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

#[cfg(test)]
mod tests {
    mod archives;
    mod decisions;
    mod drafts;
    mod ice;
    mod typed;
    use super::*;
    use trace7_live::manual::{CURRENT_CARD_POOL, CURRENT_TIMING};

    #[test]
    fn solver_playback_and_editor_use_the_same_anonymous_access_as_the_policy() {
        for server in ["hq", "rd"] {
            let game = board::central_access(server);
            let side = Side::Runner;

            let raw = game
                .trusted_game()
                .uid(game.trusted_game().accessed_card().unwrap());
            let observed = game.observation(side).unwrap().focus.unwrap();
            let preview = seat(&game, side, &Timing::manual()).unwrap();
            let demo = super::super::frame(
                &game,
                side,
                1,
                json!({"kind":"pass"}),
                String::new(),
                &[],
                0,
            )
            .unwrap();
            assert!(preview["actions"][0]["key"].is_string());
            for view in [&preview, demo.view.as_value()] {
                assert!(!view.to_string().contains(&raw));
                let hand = &view["corp"]["hand"];
                if server == "hq" {
                    assert_eq!(hand[0]["uid"], observed.uid);
                    assert_eq!(hand[0]["id"], "bellona");
                    assert_eq!(hand[1], json!({"uid":"hidden-1"}));
                    assert_eq!(hand[2], json!({"uid":"hidden-2"}));
                }
            }
            assert_eq!(preview["focus"]["uid"], observed.uid);
            // The author's unrestricted editor still owns the full position.
            let editor = both(&game).unwrap();
            let owner = board::view(&game, Side::Corp);
            assert_eq!(editor["corp"]["hand"], owner["corp"]["hand"]);
            assert_eq!(editor["focus"]["uid"], raw);
        }
    }

    fn opponent_opening() -> Value {
        json!({
            "id":"draft-opponent", "side":"corp", "active":"runner", "clicks":1, "turns":1,
            "solutionPool":CURRENT_CARD_POOL, "solutionVersion":CURRENT_TIMING,
            "target":{"kind":"score","server":"remote1","card":"offworld_office"},
            "corp":{"identity":"haas_bioroid_precision_design", "credits":5,
                "hand":["hedge_fund"], "deck":["hedge_fund","maskirovka","offworld_office","hedge_fund"]},
            "runner":{"identity":"barry_baz_wong_tri_maf_veteran", "credits":5,
                "hand":vec!["sure_gamble";7], "deck":["unity","endurance","fermenter"]},
            "servers":[{"id":"hq","ice":["kessleroid"]},{"id":"remote1","ice":["maskirovka"],
                "root":[{"id":"offworld_office","counters":{"advancement":3}}]}],
            "moves":[]
        })
    }

    fn after_runner_credit(mut def: Value) -> Value {
        let capture = json!({"mode":"record","capture":true});
        let opening = author_play(&capture, def.clone()).unwrap();
        let at = &opening["offer"]["step"]["at"];
        assert!(at.is_object(), "{:?}", opening["error"]);
        def["decisions"] = json!([{"at":at,"move":{"actor":"runner","kind":"credit"}}]);
        def
    }

    // Exercise the actual private endpoint with the same prefix and stop as
    // the editor. A proposal must not execute or change the active offer.
    fn preview(def: &Value, board: &Value, key: &Value, plan: Value) -> Value {
        let request = json!({
            "mode":"record", "stop":board["steps"].as_array().unwrap().len(),
            "reply":{"key":key,"plan":plan}
        });
        let result = author_play(&request, def.clone()).unwrap();
        assert_eq!(result["error"], Value::Null);
        assert_eq!(result["moves"], board["moves"]);
        assert_eq!(result["view"], board["view"]);
        assert_eq!(result["offer"]["step"], board["offer"]["step"]);
        result["offer"]["preview"].clone()
    }

    #[test]
    fn reply_condition_preview_reports_every_node_at_the_requested_stop() {
        let mut def = opponent_opening();
        def["rig"] = json!(["off_campus_apartment",{"id":"madani","hosted":["cleaver"]}]);
        let board = author_play(&json!({"mode":"record","capture":true}), def.clone()).unwrap();
        let stop = board["steps"].as_array().unwrap().len();
        let rule = json!({"any":[
            {"zone":"rig","hosts":[{"position":1}],"counter":"virus","equals":0},
            {"all":[
                {"zone":"rig","hosts":[{"id":"madani"}],"counter":"virus","equals":0},
                {"zone":"rig","hosts":[{"id":"madani"}],"card":"cleaver","equals":1},
                {"resource":"credits","side":"runner","atLeast":5}
            ]}
        ]});
        let request = json!({"mode":"record","stop":stop,"condition":rule});
        let mut result = author_play(&request, def.clone()).unwrap();
        assert_eq!(
            result["offer"]
                .as_object_mut()
                .unwrap()
                .remove("evaluation"),
            Some(json!({
                "matches":true,"children":[
                    {"matches":true,"value":0},
                    {"matches":false,"children":[
                        {"matches":false},
                        {"matches":true,"value":1},
                        {"matches":true,"value":5}
                    ]}
                ]
            }))
        );
        assert_eq!(result, board);
        for invalid in [
            json!({"mode":"preview","stop":stop,"condition":rule}),
            json!({"mode":"record","capture":true,"condition":rule}),
            json!({"mode":"record","stop":stop,"condition":{"all":[]}}),
            json!({"mode":"record","stop":stop,"condition":rule,"action":{"key":"funding"}}),
        ] {
            assert!(author_play(&invalid, def.clone()).is_err());
        }
    }

    #[test]
    fn a_reply_preference_only_takes_effect_after_confirmation() {
        let mut def = opponent_opening();
        let capture = json!({"mode":"record","capture":true});
        let board = author_play(&capture, def.clone()).unwrap();
        let proposal = preview(&def, &board, &json!("funding"), json!({}));
        assert_eq!(
            proposal["move"],
            json!({"actor":"runner","kind":"pause","when":"funding","enabled":true})
        );
        def["decisions"] = json!([{"at":board["offer"]["step"]["at"],"move":proposal["move"]}]);
        let reopened = author_play(&capture, def.clone()).unwrap();
        assert_eq!(reopened["view"]["manualFunding"], true);
        assert_eq!(reopened["steps"].as_array().unwrap().len(), 1);
        for invalid in [
            json!({"mode":"record","reply":{"key":"funding"}}),
            json!({"mode":"record","stop":1,"reply":{"key":"funding"},"action":{"key":"funding"}}),
            json!({"mode":"preview","stop":1,"reply":{"key":"funding"}}),
        ] {
            assert!(author_play(&invalid, def.clone()).is_err());
        }
    }

    #[test]
    fn opponent_discards_the_recorded_copies_only_while_the_hand_limit_matches() {
        let mut def = after_runner_credit(opponent_opening());
        let capture = json!({"mode":"record","capture":true});
        let recorded = author_play(&capture, def.clone()).unwrap();
        let view = &recorded["view"];
        let end = |v: &Value| {
            v["actions"]
                .as_array()
                .unwrap()
                .iter()
                .position(|a| a["kind"] == "end-turn")
                .unwrap()
        };
        let i = end(view);
        let hand = &view["runner"]["hand"];
        let discards = json!([hand[0]["uid"], hand[1]["uid"]]);
        let mut action = encode::record(view, i).unwrap();
        action["bundle"] =
            bundle::record(view, i, json!({"discards":discards}).as_object().unwrap()).unwrap();
        let selected = typed::capture(&def, view, i, &json!({"discards":discards})).unwrap();
        assert_eq!(selected["bundle"], action["bundle"]);
        let proposal = preview(
            &def,
            &recorded,
            &view["actions"][i]["key"],
            json!({"discards":discards}),
        );
        assert_eq!(proposal["move"], selected);
        assert!(proposal["caption"].to_string().contains("Discard {0}"));
        assert_eq!(selected["bundle"]["discards"][0]["slot"], "grip.1");
        assert_eq!(selected["bundle"]["discards"][1]["slot"], "grip.2");
        def["decisions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"at":recorded["offer"]["step"]["at"],"move":proposal["move"]}));

        let reviewed = author_play(&json!({"mode":"record"}), def.clone()).unwrap();
        let discarded = reviewed["view"]["runner"]["discard"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| &p["uid"])
            .collect::<Vec<_>>();
        assert_eq!(json!(discarded), discards);

        def["runner"]["hand"].as_array_mut().unwrap().pop();
        let changed = author_play(&capture, def).unwrap();
        let step = &changed["offer"]["step"];
        assert!(step.is_object() && step.get("rule").is_none());
        let v = &changed["view"];
        assert_eq!(v["actions"][end(v)]["discardCount"], 1);
        assert_eq!(v["runner"]["discard"], json!([]));
    }

    #[test]
    fn opponent_drops_a_stale_program_review_even_when_the_install_is_still_legal() {
        let mut def = opponent_opening();
        def["runner"]["hand"] = json!(["cleaver"]);
        def["rig"] = json!(["buzzsaw"]);
        let capture = json!({"mode":"record","capture":true});
        let opening = author_play(&capture, def.clone()).unwrap();
        let offer = &opening["offer"];
        let mut install = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["move"]["kind"] == "install")
            .unwrap()["move"]
            .clone();
        install["bundle"] = json!({"reviewPrograms":true});
        def["decisions"] = json!([{"at":offer["step"]["at"],"move":install}]);
        let reviewed = author_play(&capture, def.clone()).unwrap();
        assert_eq!(reviewed["steps"][0]["rule"], 0);
        assert!(reviewed["view"]["programInstall"].is_object());

        def["rig"] = json!([]);
        let stale = author_play(&capture, def).unwrap();
        assert!(stale["error"].is_null());
        assert_eq!(stale["offer"]["step"]["at"], offer["step"]["at"]);
        assert!(stale["offer"]["step"].get("rule").is_none());
        assert_eq!(stale["view"]["runner"]["credits"], 5);
        assert_eq!(stale["view"]["runner"]["clicks"], 1);
        assert!(
            stale["view"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["kind"] == "play"
                    && a["id"] == "cleaver"
                    && a["programInstall"].is_null())
        );
    }

    #[test]
    fn opponent_drops_a_server_install_when_the_quoted_minimum_increases() {
        let mut def = opponent_opening();
        def["side"] = "runner".into();
        def["active"] = "corp".into();
        def["target"]["kind"] = "steal".into();
        def["corp"]["credits"] = 1.into();
        def["corp"]["hand"] = json!(["ice_wall"]);
        def["servers"][0]["ice"] = json!(["kessleroid", "maskirovka"]);
        let capture = json!({"mode":"record","capture":true});
        let opening = author_play(&capture, def.clone()).unwrap();
        let install = |v: &Value| {
            v["actions"]
                .as_array()
                .unwrap()
                .iter()
                .position(|a| a["serverInstall"]["server"] == "hq")
                .unwrap()
        };
        let view = &opening["view"];
        let i = install(view);
        let hq = view["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "hq")
            .unwrap();
        assert_eq!(view["actions"][i]["serverInstall"]["minimum"], 1);
        let mut action = encode::record(view, i).unwrap();
        let removals = json!({"trashInstalled":[hq["ice"][0]["uid"]]});
        action["bundle"] = bundle::record(view, i, removals.as_object().unwrap()).unwrap();
        let proposal = preview(&def, &opening, &view["actions"][i]["key"], removals);
        assert_eq!(proposal["move"]["bundle"], action["bundle"]);
        assert_eq!(proposal["move"]["credits"], 2);
        let price = proposal["caption"]["args"]
            .as_object()
            .unwrap()
            .values()
            .find(|m| m["key"] == "{0}₡")
            .unwrap();
        assert_eq!(price["args"]["0"], 1);
        def["decisions"] = json!([{"at":opening["offer"]["step"]["at"],"move":proposal["move"]}]);
        let applied = author_play(&capture, def.clone()).unwrap();
        assert_eq!(applied["steps"][0]["rule"], 0);
        assert_eq!(applied["view"]["corp"]["credits"], 0);
        assert_eq!(
            applied["view"]["corp"]["discard"].as_array().unwrap().len(),
            1
        );

        def["corp"]["credits"] = 0.into();
        let stale = author_play(&capture, def).unwrap();
        assert!(stale["error"].is_null());
        assert_eq!(stale["offer"]["step"]["at"], opening["offer"]["step"]["at"]);
        assert!(stale["offer"]["step"].get("rule").is_none());
        let v = &stale["view"];
        assert_eq!(v["actions"][install(v)]["serverInstall"]["minimum"], 2);
        assert_eq!(v["corp"]["clicks"], 1);
        assert_eq!(v["corp"]["discard"], json!([]));
    }

    #[test]
    fn opponent_payment_preserves_zero_allocations_and_rejects_an_incomplete_total() {
        let mut def = opponent_opening();
        def["clicks"] = 2.into();
        def["runner"]["hand"] = json!(["the_twinning"]);
        def["rig"] = json!([{"id":"paladin_poemu","counters":{"credit":3}}]);
        let mut def = after_runner_credit(def);
        def["solutionVersion"] = 7.into();
        let capture = json!({"mode":"record","capture":true});
        let install = author_play(&capture, def.clone()).unwrap();
        let offer = &install["offer"];
        let play = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["move"]["kind"] == "install")
            .unwrap();
        let mut command = play["move"].clone();
        for version in [0, 1, CURRENT_TIMING + 1] {
            command["resumeTiming"] = version.into();
            assert!(Step::deserialize(&command).is_err());
        }
        command["resumeTiming"] = CURRENT_TIMING.into();
        def["decisions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"at":offer["step"]["at"],"move":command}));
        let payment = author_play(&capture, def.clone()).unwrap();
        let view = &payment["view"];
        assert!(view["funding"].is_object(), "{:?}", payment["error"]);
        let zero = view["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|a| a["mode"] == 0)
            .unwrap();
        let mut pay = encode::record(view, zero).unwrap();
        let choices = json!({"fundingPlan":[{"source":view["funding"]["sources"][0]["uid"],"amount":0},
            {"source":"pool","amount":3}]});
        pay["remaining"] =
            super::super::payment::record(view, zero, choices.as_object().unwrap()).unwrap();
        let selected = typed::capture(&def, view, zero, &choices).unwrap();
        assert_eq!(selected["remaining"], pay["remaining"]);
        assert_eq!(selected["credits"], 0);
        assert_eq!(selected["source"]["uid"], "rig.1");
        let mut stale = choices.clone();
        stale["fundingPlan"][0]["amount"] = 1.into();
        assert!(typed::capture(&def, view, zero, &stale).is_none());
        let mut repeated = choices.clone();
        repeated["fundingPlan"][1]["source"] = repeated["fundingPlan"][0]["source"].clone();
        assert!(typed::capture(&def, view, zero, &repeated).is_none());
        for amount in [2, 4] {
            let mut wrong_total = choices.clone();
            wrong_total["fundingPlan"][1]["amount"] = amount.into();
            assert!(typed::capture(&def, view, zero, &wrong_total).is_none());
        }
        def["decisions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"at":payment["offer"]["step"]["at"],"move":pay}));
        let mut saved = json!(Plan::load(&def).unwrap().unwrap());
        let replies = saved["scripts"][0]["decisions"].as_array_mut().unwrap();
        for reply in replies.iter_mut() {
            let movement = &mut reply["move"];
            for value in movement.as_object_mut().unwrap().values_mut() {
                board::omit_nulls(value);
            }
            board::omit_nulls(movement);
        }
        assert_eq!(
            replies[0]["move"],
            json!({"actor":"runner","kind":"credit"})
        );
        assert_eq!(replies[1]["move"], command);
        assert_eq!(replies[2]["move"], pay);
        let reviewed = author_play(&json!({"mode":"record"}), def.clone()).unwrap();
        assert_eq!(reviewed["view"]["runner"]["credits"], 3);
        assert_eq!(reviewed["steps"][2]["rule"], 2);

        let mut solved = def.clone();
        let mut result = reviewed;
        for kind in ["continue", "advance", "score"] {
            let action = result["view"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["kind"] == kind)
                .unwrap_or_else(|| panic!("missing {kind}"));
            result = author_play(
                &json!({"mode":"record","action":{"key":action["key"]}}),
                solved.clone(),
            )
            .unwrap();
            solved["moves"] = result["moves"].clone();
        }
        assert_eq!(result["verified"], true, "{:?}", result["error"]);
        assert_eq!(result["view"]["winner"], "corp");
        super::super::tape(&solved, Side::Corp, 0, &json!({})).unwrap();

        def["decisions"][2]["move"]["remaining"][0]["credits"] = 2.into();
        let stale = author_play(&capture, def).unwrap();
        assert!(stale["offer"]["step"].get("rule").is_none());
        assert_eq!(stale["view"]["funding"], view["funding"]);
        assert_eq!(stale["view"]["runner"]["credits"], 6);
    }

    #[test]
    fn recorded_turn_starts_keep_their_metadata_and_offer_current_previews() {
        let opening = serde_json::from_str::<Vec<Value>>(include_str!(
            "../../../../../../../puzzles/expansion.json"
        ))
        .unwrap()
        .into_iter()
        .find(|p| p["id"] == "eviction-notice")
        .unwrap();
        for (source, old) in [("clearinghouse", 2), ("la_costa_grid", 4)] {
            for version in [old, CURRENT_TIMING] {
                let mut def = opening.clone();
                def["solutionVersion"] = version.into();
                let mut site = def["servers"][0].clone();
                if source == "clearinghouse" {
                    site["root"][0]["counters"] = json!({"advancement":5});
                    def["moves"] = json!([opening["moves"][0], opening["moves"][2]]);
                } else {
                    site["root"] = json!([
                        {"id":"offworld_office","counters":{"advancement":3}},
                        {"id":source,"rezzed":true}
                    ]);
                    def["target"] = json!({"kind":"score"});
                    def["moves"] = json!([
                        {"kind":"credit","actor":"corp"},{"kind":"end-turn","actor":"corp"}
                    ]);
                }
                def["servers"] = json!([site]);
                let result = author_play(&json!({"mode":"record"}), def).unwrap();
                assert!(result["error"].is_null(), "{}", result["error"]);
                assert_eq!(result["validCount"], 2);
                assert_eq!(result["solutionVersion"], version);
                assert_eq!(result["view"]["window"], "start-window", "{source}");
                assert_eq!(result["view"]["earlyChoice"]["id"], source);
            }
        }
    }

    #[test]
    fn a_recorded_pelangi_subtype_resolves_by_name_after_a_menu_reorder() {
        for chosen in ["next", "sentry"] {
            let mut v = json!({
                "side":"runner", "focus":{"id":"pelangi"},
                "actions":[
                    {"kind":"choice", "message":{"kind":"iceType","type":"barrier"}},
                    {"kind":"choice", "message":{"kind":"iceType","type":chosen}}
                ]
            });
            let movement = encode::record(&v, 1).unwrap();
            assert_eq!(movement["types"], json!([chosen]));
            let step = Step::deserialize(&movement).unwrap();
            v["actions"].as_array_mut().unwrap().reverse();
            assert_eq!(step.resolve(&v), Some(0));
            v["actions"][0]["message"]["type"] = json!("code gate");
            assert_eq!(step.resolve(&v), None);
        }
    }

    #[test]
    fn editor_and_demonstration_pin_names_but_apply_the_current_scoring_rules() {
        for (pins, pool) in [
            (json!({}), 1),
            (json!({"solutionPool":4,"solutionVersion":8}), 4),
            (json!({"solutionVersion":10}), 1),
            (json!({"solutionPool":8}), 8),
            (
                json!({"solutionPool":CURRENT_CARD_POOL,"solutionVersion":CURRENT_TIMING}),
                CURRENT_CARD_POOL,
            ),
        ] {
            let mut def = json!({
                "id":"recording","side":"runner","target":{"kind":"points"},"clicks":2,
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":3},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":4,
                    "scored":[{"id":"project_beale","counters":{"agenda":1}}]},
                "moves":[{"actor":"runner","kind":"credit"}]
            });
            def.as_object_mut()
                .unwrap()
                .extend(pins.as_object().unwrap().clone());
            let editor = Editor::open(&def, &def, Side::Runner).unwrap();
            let recorded = ManualMatch::from_recorded_puzzle(&def).unwrap();
            let fresh = ManualMatch::from_puzzle(&def).unwrap();
            for game in [&editor.game, &recorded] {
                let g = game.trusted_game();
                assert_eq!(g.pool_version, pool);
                assert_eq!(g.runner.points, 2);
                assert_eq!(g.ice_subtypes().contains(&"psi"), pool >= 5);
            }
            let g = fresh.trusted_game();
            assert_eq!(g.pool_version, CURRENT_CARD_POOL);
            assert_eq!(g.runner.points, 2);
            assert!(g.ice_subtypes().contains(&"psi"));
            for key in ["solutionPool", "solutionVersion"] {
                let mut unsupported = def.clone();
                unsupported[key] = json!(255);
                assert!(ManualMatch::from_recorded_puzzle(&unsupported).is_err());
            }
        }
    }
}
