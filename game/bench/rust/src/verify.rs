//! Differential replay of the referee's JSONL trace. The chosen index is
//! applied only after independently generating and comparing the entire menu.
//! On divergence, keep reading the trace for denominators, never resynchronize.
use crate::catalog::{Registration, Side};
use crate::deal::Chance;
use crate::game::{Action, Game};
use crate::tensor::{
    ACTION, CORP_PROFILE, Encoder, HISTORY_PROFILE, LEGACY_PROFILE, LIVE_PROFILE, PROFILE,
    RunHistory, SUB_PROFILE, TEXT_PROFILE, registrations,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::BufRead;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    games: usize,
    complete: usize,
    unsupported: usize,
    mismatched: usize,
    truncated: usize,
    steps: usize,
    prefix_steps: usize,
    // Separate registration from plays, rezzes and activations. Count the
    // oracle denominator even beyond the end of the supported prefix.
    registered_games: BTreeMap<String, usize>,
    card_actions: BTreeMap<String, BTreeMap<&'static str, Activity>>,
    checked_states: usize,
    checked_menus: usize,
    checked_samples: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    listeners: Option<ListenerCoverage>,
    checked_tensors: usize,
    tensor_profiles: BTreeMap<&'static str, usize>,
    different_tensors: usize,
    tensor_differences: BTreeMap<String, usize>,
    first_tensor: BTreeMap<String, Value>,
    // At most one entry per game in each category. Distinguish repeated
    // seeds by trace number, including alternate choices on the same deal.
    tensor_failures: Vec<Failure>,
    rule_failures: Vec<Failure>,
    mismatches: BTreeMap<String, usize>,
    first: BTreeMap<String, Value>,
    unsupported_reasons: BTreeMap<String, usize>,
    // Record one stop per unsupported game. The shortest actionable
    // reproducer is the seed and the last independently matched decision.
    stops: Vec<Value>,
    first_unsupported: Option<Value>,
}

#[derive(Default, Serialize)]
struct ListenerCoverage {
    games: usize,
    rows: usize,
    checked: usize,
    windows: usize,
    matched: BTreeMap<String, usize>,
    fired: BTreeMap<String, usize>,
}

impl ListenerCoverage {
    // Validate every requested row, even after a native stop. Denominators
    // describe the oracle. Only a complete replay proves the same counts.
    fn record(&mut self, value: &Value) -> Result<(), &'static str> {
        self.rows += 1;
        let tape = value.as_array().ok_or("missing listener array")?;
        let mut group = None;
        for item in tape {
            let name = item.as_str().ok_or("invalid listener entry")?;
            if name == "match" {
                if group == Some(false) {
                    return Err("empty listener group");
                }
                group = Some(false);
                self.windows += 1;
                continue;
            }
            let (name, counter) = if let Some(key) = name.strip_prefix("fire:") {
                if group == Some(false) {
                    return Err("empty listener group");
                }
                group = None;
                (key, &mut self.fired)
            } else {
                if group.is_none() {
                    return Err("missing listener group");
                }
                group = Some(true);
                (name, &mut self.matched)
            };
            if !matches!(name.split_once(':'), Some((event, print))
                if crate::reactions::listener_event(event)
                    && !print.is_empty() && !print.contains(':'))
            {
                return Err("invalid listener key");
            }
            *counter.entry(name.to_owned()).or_default() += 1;
        }
        if group == Some(false) {
            return Err("empty listener group");
        }
        Ok(())
    }
}

#[derive(Default, Serialize)]
struct Activity {
    oracle: usize,
    matched: usize,
}

#[derive(Serialize)]
struct Failure {
    game: usize,
    seed: String,
    step: usize,
    field: String,
}

impl Report {
    fn record_lists(&mut self, header: &Value) {
        for seat in ["corp", "runner"] {
            let list = &header[seat];
            if let Some(id) = list["identity"].as_str() {
                *self.registered_games.entry(id.to_owned()).or_default() += 1;
            }
            if let Some(cards) = list["cards"].as_object() {
                for id in cards.keys() {
                    *self.registered_games.entry(id.clone()).or_default() += 1;
                }
            }
        }
    }

    fn record_choice(&mut self, choice: &Value) -> Option<(String, &'static str)> {
        let kind = match choice["kind"].as_str()? {
            "play" => "play",
            "rez" => "rez",
            "ability" | "runner-ability" | "dynamic-ability" => "ability",
            _ => return None,
        };
        let id = choice["id"].as_str()?.to_owned();
        self.card_actions
            .entry(id.clone())
            .or_default()
            .entry(kind)
            .or_default()
            .oracle += 1;
        Some((id, kind))
    }

    fn matched_transition(&mut self, choice: Option<(String, &'static str)>) {
        self.prefix_steps += 1;
        if let Some((id, kind)) = choice {
            self.card_actions
                .get_mut(&id)
                .unwrap()
                .get_mut(kind)
                .unwrap()
                .matched += 1;
        }
    }

    fn unsupported(&mut self, seed: &str, step: usize, reason: &str, action: &Value) {
        self.unsupported += 1;
        *self
            .unsupported_reasons
            .entry(reason.to_owned())
            .or_default() += 1;
        let stop = json!({"seed":seed,"step":step,"reason":reason,"action":action});
        self.first_unsupported.get_or_insert_with(|| stop.clone());
        self.stops.push(stop);
    }

    fn finish(self) -> Result<Value, String> {
        if self.games == 0 {
            return Err("No oracle games".into());
        }
        let passed = self.complete == self.games && self.different_tensors == 0;
        let coverage = if self.steps == 0 {
            0.0
        } else {
            self.prefix_steps as f64 / self.steps as f64
        };
        let mut result = json!(self);
        result["passed"] = json!(passed);
        result["coverage"] = json!(coverage);
        Ok(result)
    }
}

/// At most one example per field across the entire input. Check all aspects
/// of the first divergent frame, including the viewer and the referee.
struct Checks<'a> {
    report: &'a mut Report,
    seed: &'a str,
    step: usize,
    failed: bool,
}

impl Checks<'_> {
    fn compare(&mut self, field: &str, oracle: &Value, native: Value) {
        if *oracle == native {
            return;
        }
        if !self.failed {
            self.report.rule_failures.push(Failure {
                game: self.report.games - 1,
                seed: self.seed.to_owned(),
                step: self.step,
                field: field.to_owned(),
            });
        }
        self.failed = true;
        *self.report.mismatches.entry(field.into()).or_default() += 1;
        if !self.report.first.contains_key(field) {
            self.report.first.insert(
                field.into(),
                json!({
                    "seed":self.seed,"step":self.step,"oracle":oracle,"native":native
                }),
            );
        }
    }

    fn rejected(&mut self, reason: &str, action: &Value) {
        // The native engine just advertised this exact action. An invalid
        // payment or illegal choice is a rule error, even if apply returned Err.
        if reason.starts_with("Unsupported ") || reason.starts_with("Unimplemented ") {
            self.report
                .unsupported(self.seed, self.step, reason, action);
        } else {
            self.compare("apply", action, json!({"error":reason}));
            self.report.mismatched += 1;
        }
    }

    fn board(&mut self, field: &str, oracle: &Value, g: &Game) {
        let Value::Object(native) = crate::project::board(g, field == "view") else {
            unreachable!()
        };
        for (key, value) in native {
            if matches!(key.as_str(), "corp" | "runner") {
                let Value::Object(player) = value else {
                    unreachable!()
                };
                for (stat, v) in player {
                    self.compare(&format!("{field}.{key}.{stat}"), &oracle[&key][&stat], v);
                }
            } else {
                self.compare(&format!("{field}.{key}"), &oracle[&key], value);
            }
        }
    }

    fn menu(&mut self, oracle: &[Value], native: &[Action], game: &Game) {
        self.report.checked_menus += 1;
        self.compare("actions.length", &json!(oracle.len()), json!(native.len()));
        for (i, (expected, action)) in oracle.iter().zip(native).enumerate() {
            let actual = crate::project::action(game, action, native.len());
            for (key, value) in actual.as_object().unwrap() {
                if expected[key] != *value {
                    self.compare(
                        &format!("actions.{key}"),
                        &json!({"index":i,"action":expected}),
                        json!({"index":i,"action":actual}),
                    );
                }
            }
        }
    }
}

const BOARD_START: usize = 4 + 48;
const FACE: usize = 32;

// Historical oracle files declared tensors without a profile. This is a
// replay-only compatibility path. Live players always use the current wire.
fn tensor_profile(header: &Value) -> Result<Option<&'static str>, &'static str> {
    match (header.get("tensors"), header.get("tensorProfile")) {
        (None | Some(Value::Bool(false)), None) => Ok(None),
        (Some(Value::Bool(true)), None) => Ok(Some(LEGACY_PROFILE)),
        (Some(Value::Bool(true)), Some(profile)) if profile == PROFILE => Ok(Some(PROFILE)),
        (Some(Value::Bool(true)), Some(profile)) if profile == LIVE_PROFILE => {
            Ok(Some(LIVE_PROFILE))
        }
        (Some(Value::Bool(true)), Some(profile)) if profile == SUB_PROFILE => Ok(Some(SUB_PROFILE)),
        (Some(Value::Bool(true)), Some(profile)) if profile == TEXT_PROFILE => {
            Ok(Some(TEXT_PROFILE))
        }
        (Some(Value::Bool(true)), Some(profile)) if profile == CORP_PROFILE => {
            Ok(Some(CORP_PROFILE))
        }
        (Some(Value::Bool(true)), Some(profile)) if profile == HISTORY_PROFILE => {
            Ok(Some(HISTORY_PROFILE))
        }
        (Some(Value::Bool(true)), Some(profile)) if profile == LEGACY_PROFILE => {
            Ok(Some(LEGACY_PROFILE))
        }
        (Some(Value::Bool(true)), _) => Err("unknown tensor profile"),
        _ => Err("invalid tensors declaration"),
    }
}

// Validate every declared row, even after a rules stop. A trace that loses
// its suffix must not masquerade as a successful policy comparison.
fn tensor_words(
    row: &Value,
    declared: bool,
    options: usize,
) -> Result<Option<Vec<i16>>, &'static str> {
    match (declared, row.get("tensor")) {
        (false, None) => Ok(None),
        (false, Some(_)) => Err("tensor without game declaration"),
        (true, None) => Err("missing declared tensor"),
        (true, Some(raw)) => {
            let words =
                Vec::<i16>::deserialize(raw).map_err(|_| "expected an int16 tensor array")?;
            if words.len() < BOARD_START
                || words[0] <= 0
                || words[1] <= 0
                || words[1] as usize != options
            {
                return Err("invalid tensor dimensions or menu length");
            }
            let board = words[0] as usize;
            let end = BOARD_START + board * FACE + options * ACTION;
            if words.len() != end + board {
                return Err("incorrect tensor length");
            }
            if words[2..4] != [-1, 0] || words[end..].iter().any(|&w| w != -1) {
                return Err("unexpected labels in policy tensor");
            }
            Ok(Some(words))
        }
    }
}

#[derive(Default)]
struct TensorReplay {
    live_ice: bool,
    subroutines: bool,
    captions: bool,
    history: Option<RunHistory>,
    corp_text: bool,
    encoder: Encoder,
    lists: Vec<[i16; FACE]>,
    previous: [Option<[i16; ACTION]>; 2],
    native: Vec<i16>,
}

impl TensorReplay {
    fn check(
        &mut self,
        g: &Game,
        actions: &[Action],
        choice: usize,
        expected: &[i16],
        check: &mut Checks,
    ) -> Result<(), &'static str> {
        let seat = g.side as usize;
        self.native.clear();
        self.encoder.encode(
            g,
            &self.lists,
            actions,
            self.previous[seat],
            &mut self.native,
        );
        if self.subroutines {
            self.encoder
                .with_subroutines(g, actions, &mut self.native, self.captions)?;
        } else if self.live_ice {
            self.encoder.enrich(g, actions, &mut self.native)?;
        }
        if self.corp_text {
            self.encoder.corp_text(g, actions, &mut self.native)?;
        }
        if let Some(history) = &mut self.history {
            history.observe(g, &mut self.native)?;
        }
        // Like the policy wire, remember the native selection for this seat.
        // No expected words or referee fields enter the next observation.
        self.previous[seat] = Some(self.encoder.choices[choice]);
        check.tensor(expected, &self.native, g, actions);
        Ok(())
    }
}

impl Checks<'_> {
    fn tensor(&mut self, expected: &[i16], actual: &[i16], g: &Game, menu: &[Action]) {
        self.report.checked_tensors += 1;
        if expected == actual {
            return;
        }
        // A policy mismatch must not truncate rule coverage or resynchronize
        // the native history. Count differing prompts separately from words.
        self.report.different_tensors += 1;
        let mut note = |field: String,
                        oracle: i16,
                        native: i16,
                        slot: Option<usize>,
                        zone: Option<i16>,
                        action: Option<&str>| {
            *self
                .report
                .tensor_differences
                .entry(field.clone())
                .or_default() += 1;
            if self
                .report
                .tensor_failures
                .last()
                .is_none_or(|previous| previous.game != self.report.games - 1)
            {
                self.report.tensor_failures.push(Failure {
                    game: self.report.games - 1,
                    seed: self.seed.to_owned(),
                    step: self.step,
                    field: field.clone(),
                });
            }
            if self.report.first_tensor.len() < 32 && !self.report.first_tensor.contains_key(&field)
            {
                self.report.first_tensor.insert(field, json!({
                    "seed":self.seed, "step":self.step, "side":g.side.name(), "phase":g.phase.name(),
                    "slot":slot, "zone":zone, "action":action, "oracle":oracle, "native":native
                }));
            }
        };
        for (i, name) in [
            "dimension.board",
            "dimension.actions",
            "header.choice",
            "header.result",
        ]
        .iter()
        .enumerate()
        {
            if expected[i] != actual[i] {
                note((*name).into(), expected[i], actual[i], None, None, None);
            }
        }
        for j in 4..BOARD_START {
            if expected[j] != actual[j] {
                note(
                    format!("state.{}", j - 4),
                    expected[j],
                    actual[j],
                    None,
                    None,
                    None,
                );
            }
        }
        // Split each side at its own offsets so a missing board row cannot
        // shift the entire action menu into the discrepancy report.
        let parts = |words: &[i16]| {
            let board = BOARD_START + words[0] as usize * FACE;
            (board, board + words[1] as usize * ACTION)
        };
        let (a, end_a) = parts(expected);
        let (b, end_b) = parts(actual);
        for j in BOARD_START..a.min(b) {
            if expected[j] != actual[j] {
                let slot = (j - BOARD_START) / FACE;
                let zone = expected[BOARD_START + slot * FACE + 1];
                note(
                    format!("board.{zone}.{}", (j - BOARD_START) % FACE),
                    expected[j],
                    actual[j],
                    Some(slot),
                    Some(zone),
                    None,
                );
            }
        }
        for (j, (&oracle, &native)) in expected[a..end_a].iter().zip(&actual[b..end_b]).enumerate()
        {
            if oracle != native {
                let slot = j / ACTION;
                note(
                    format!("action.{}", j % ACTION),
                    oracle,
                    native,
                    Some(slot),
                    None,
                    Some(menu[slot].kind),
                );
            }
        }
        for (slot, (&oracle, &native)) in expected[end_a..].iter().zip(&actual[end_b..]).enumerate()
        {
            if oracle != native {
                note("label".into(), oracle, native, Some(slot), None, None);
            }
        }
    }
}

struct Replay {
    game: Game,
    pending_choice: Option<(String, &'static str)>,
    actions: Vec<Action>,
    tensors: Option<TensorReplay>,
    // Independently replay the known random calls for the supported rules.
    // Rejections consume extra words, so also compare the engine counter.
    stream: Chance,
    domains: Vec<usize>,
}

impl Replay {
    fn new(seed: &str, header: &Value, profile: Option<&str>) -> Result<Self, String> {
        let deck = |side: Side| {
            let list =
                Registration::deserialize(&header[side.name()]).map_err(|e| e.to_string())?;
            list.expand(side)
        };
        let corp = deck(Side::Corp)?;
        let runner = deck(Side::Runner)?;
        let mut game = Game::new(seed, &corp, &runner)?;
        game.samples = Some(Vec::new());
        #[cfg(feature = "listener-audit")]
        if header["listeners"] == true {
            game.listener_tape = Some(Vec::new());
        }
        Ok(Self {
            game,
            actions: Vec::new(),
            pending_choice: None,
            stream: Chance::new(seed),
            domains: (2..=corp.copies.len())
                .rev()
                .chain((2..=runner.copies.len()).rev())
                .collect(),
            tensors: profile.map(|profile| TensorReplay {
                live_ice: matches!(
                    profile,
                    LIVE_PROFILE | SUB_PROFILE | TEXT_PROFILE | HISTORY_PROFILE | CORP_PROFILE
                ),
                subroutines: matches!(
                    profile,
                    SUB_PROFILE | TEXT_PROFILE | HISTORY_PROFILE | CORP_PROFILE
                ),
                captions: matches!(profile, TEXT_PROFILE | HISTORY_PROFILE | CORP_PROFILE),
                history: matches!(profile, HISTORY_PROFILE | CORP_PROFILE)
                    .then(RunHistory::default),
                corp_text: profile == CORP_PROFILE,
                encoder: Encoder::for_replay(profile),
                lists: registrations(&[corp, runner]),
                ..TensorReplay::default()
            }),
        })
    }

    fn check(&mut self, row: &Value, check: &mut Checks, menu: Option<&[Value]>) {
        #[cfg(feature = "listener-audit")]
        if let Some(tape) = &mut self.game.listener_tape {
            check.report.listeners.as_mut().unwrap().checked += 1;
            check.compare("listeners", &row["listeners"], json!(tape));
            tape.clear();
        }
        let g = &self.game;
        check.report.checked_states += 1;
        check.report.checked_samples += self.domains.len();
        let tape: Value = self
            .domains
            .drain(..)
            .map(|n| json!([n, self.stream.random(n)]))
            .collect();
        check.compare("chance", &row["chance"], tape);
        check.compare(
            "state.randomIndex",
            &row["state"]["randomIndex"],
            json!(g.deal.chance.counter()),
        );
        check.compare(
            "chance.counter",
            &row["state"]["randomIndex"],
            json!(self.stream.counter()),
        );
        check.board("state", &row["state"], g);
        check.compare("winner", &row["winner"], json!(g.winner.map(Side::name)));
        if menu.is_some() {
            check.compare("side", &row["side"], json!(g.side.name()));
            check.compare("phase", &row["phase"], json!(g.phase.name()));
            check.compare("window", &row["window"], json!(g.phase.window()));
            check.board("view", &row["view"], g);
        } else {
            if row.get("winCondition").is_some() {
                check.compare("winCondition", &row["winCondition"], json!(g.reason));
            }
            let reason = g.reason.map(|s| match s {
                "exhaustion" => "R&D exhausted",
                "points" => "Agenda points",
                "flatline" => "Flatline",
                "superdeep_borehole" => "Superdeep Borehole",
                "jeitinho" => "Three assassination agendas",
                other => other,
            });
            check.compare("reason", &row["reason"], json!(reason));
        }
        if !check.failed && check.step > 0 {
            // Count a transition only after observing its successor state.
            check.report.matched_transition(self.pending_choice.take());
        }
        if let Some(menu) = menu.filter(|_| g.winner.is_none()) {
            g.actions(&mut self.actions);
            check.menu(menu, &self.actions, g);
        }
    }

    fn apply(&mut self, choice: usize) -> Result<(), &'static str> {
        let action = self.actions[choice];
        if action.kind == "mulligan" {
            let piles = self.game.piles(self.game.side);
            self.domains
                .extend((2..=piles.deck.len() + piles.hand.len()).rev());
        }
        self.game.apply(action)?;
        self.domains.append(self.game.samples.as_mut().unwrap());
        Ok(())
    }
}

/// One active game at a time. A truncated trace with a matching final state
/// contributes prefix coverage but cannot count as a complete game.
pub fn verify<R: BufRead>(input: R) -> Result<Value, String> {
    let mut report = Report::default();
    let mut active: Option<(String, usize, Option<Replay>)> = None;
    let mut tensors = false;
    let mut listeners = false;
    for (index, line) in input.lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let error = |msg: &str| format!("Oracle line {}: {msg}", index + 1);
        let row: Value = serde_json::from_str(line).map_err(|e| error(&e.to_string()))?;
        let kind = row["type"]
            .as_str()
            .ok_or_else(|| error("missing record type"))?;
        if kind == "game" {
            listeners = row["version"] == 2;
            if active.is_some()
                || (!listeners && row["version"] != 1)
                || (listeners && row["listeners"] != true)
                || (!listeners && row.get("listeners").is_some())
            {
                return Err(error("missing end or unsupported header version"));
            }
            if listeners {
                if !cfg!(feature = "listener-audit") {
                    return Err(error("version 2 requires cargo feature listener-audit"));
                }
                report.listeners.get_or_insert_default().games += 1;
            }
            let seed = row["seed"].as_str().ok_or_else(|| error("missing seed"))?;
            let profile = tensor_profile(&row).map_err(error)?;
            tensors = profile.is_some();
            if let Some(name) = profile {
                *report.tensor_profiles.entry(name).or_default() += 1;
            }
            report.games += 1;
            report.record_lists(&row);
            let replay = match Replay::new(seed, &row, profile) {
                Ok(replay) => Some(replay),
                Err(reason) => {
                    report.unsupported(seed, 0, &reason, &Value::Null);
                    None
                }
            };
            active = Some((seed.to_owned(), 0, replay));
            continue;
        }
        let (seed, step, replay) = active
            .as_mut()
            .ok_or_else(|| error("missing game header"))?;
        if row["step"] != *step || !row["state"].is_object() || !row["chance"].is_array() {
            return Err(error("noncontiguous step or missing state/chance"));
        }
        if listeners {
            report
                .listeners
                .as_mut()
                .unwrap()
                .record(&row["listeners"])
                .map_err(error)?;
        } else if row.get("listeners").is_some() {
            return Err(error("undeclared listeners"));
        }
        let mut check = Checks {
            report: &mut report,
            seed,
            step: *step,
            failed: false,
        };
        match kind {
            "step" => {
                let menu = row["actions"]
                    .as_array()
                    .ok_or_else(|| error("missing menu"))?;
                let choice = row["choice"]
                    .as_u64()
                    .filter(|&i| i < menu.len() as u64)
                    .ok_or_else(|| error("illegal oracle choice"))?
                    as usize;
                check.report.steps += 1;
                let activity = check.report.record_choice(&menu[choice]);
                let expected = tensor_words(&row, tensors, menu.len()).map_err(error)?;
                if let Some(game) = replay {
                    game.check(&row, &mut check, Some(menu));
                    if check.failed {
                        check.report.mismatched += 1;
                        *replay = None;
                    } else {
                        if let (Some(t), Some(words)) = (&mut game.tensors, expected) {
                            t.check(&game.game, &game.actions, choice, &words, &mut check)
                                .map_err(error)?;
                        }
                        game.pending_choice = activity;
                        if let Err(reason) = game.apply(choice) {
                            check.rejected(reason, &menu[choice]);
                            *replay = None;
                        }
                    }
                }
                *step += 1;
            }
            "end" => {
                let truncated = row["truncated"]
                    .as_bool()
                    .ok_or_else(|| error("missing truncation status"))?;
                if truncated != row["winner"].is_null()
                    || !row.as_object().unwrap().contains_key("reason")
                {
                    return Err(error("inconsistent terminal status"));
                }
                if let Some(game) = replay {
                    game.check(&row, &mut check, None);
                    if check.failed {
                        check.report.mismatched += 1
                    } else if truncated {
                        check.report.truncated += 1
                    } else {
                        check.report.complete += 1
                    }
                }
                active = None;
            }
            _ => return Err(error("unexpected record type")),
        }
    }
    if active.is_some() {
        return Err("Oracle ended without an end record".into());
    }
    report.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listener_groups_can_fire_after_a_choice_but_must_be_declared_and_nonempty() {
        let mut counts = ListenerCoverage::default();
        counts
            .record(&json!(["match", "rez:echo", "rez:echo"]))
            .unwrap();
        counts.record(&json!([])).unwrap();
        counts.record(&json!(["fire:rez:echo"])).unwrap();
        assert_eq!(counts.rows, 3);
        assert_eq!(counts.windows, 1);
        assert_eq!(counts.matched["rez:echo"], 2);
        assert_eq!(counts.fired["rez:echo"], 1);
        for invalid in [
            json!(null),
            json!(["match"]),
            json!(["rez:echo"]),
            json!(["match", "fire:rez:echo"]),
            json!(["fire:rez:"]),
            json!(["match", "rez:echo", null]),
        ] {
            assert!(ListenerCoverage::default().record(&invalid).is_err());
        }
        let header = r#"{"type":"game","version":2,"listeners":true,"seed":"bad"}"#;
        let end = r#"{"type":"end","step":0,"state":{},"chance":[],"winner":null,"truncated":true,"reason":null}"#;
        let error = verify(format!("{header}\n{end}").as_bytes()).unwrap_err();
        assert!(error.contains(if cfg!(feature = "listener-audit") {
            "missing listener array"
        } else {
            "requires cargo feature"
        }));
        let v1 = header.replace("version\":2", "version\":1");
        assert!(
            verify(v1.as_bytes())
                .unwrap_err()
                .contains("unsupported header")
        );
    }

    #[test]
    fn registered_copies_and_unreached_actions_do_not_inflate_print_coverage() {
        let mut report = Report::default();
        report.record_lists(&json!({"runner":{"identity":"r","cards":{"same":3}}}));
        let play = json!({"kind":"play","id":"same"});
        let first = report.record_choice(&play);
        report.matched_transition(first);
        // The next play stops. The remaining actions still count toward the denominator.
        report.record_choice(&play);
        report.record_choice(&play);
        report.record_choice(&json!({"kind":"runner-ability","id":"same"}));
        assert!(
            report
                .record_choice(&json!({"kind":"select","id":"same"}))
                .is_none()
        );
        assert_eq!(report.registered_games["same"], 1);
        assert_eq!(report.registered_games["r"], 1);
        assert_eq!(report.card_actions["same"]["play"].oracle, 3);
        assert_eq!(report.card_actions["same"]["play"].matched, 1);
        assert_eq!(report.card_actions["same"]["ability"].matched, 0);
    }

    #[test]
    fn only_known_or_historical_tensor_headers_can_start_a_replay() {
        assert_eq!(tensor_profile(&json!({})), Ok(None));
        assert_eq!(
            tensor_profile(&json!({"tensors":true})),
            Ok(Some(LEGACY_PROFILE))
        );
        assert_eq!(
            tensor_profile(&json!({"tensors":true,"tensorProfile":PROFILE})),
            Ok(Some(PROFILE))
        );
        assert_eq!(
            tensor_profile(&json!({"tensors":true,"tensorProfile":"manual-compact-6"})),
            Ok(Some(HISTORY_PROFILE))
        );
        assert!(
            tensor_profile(&json!({"tensors":true,"tensorProfile":"manual-compact-9"})).is_err()
        );
        assert!(tensor_profile(&json!({"tensorProfile":PROFILE})).is_err());
    }

    fn compact(board: i16) -> Vec<i16> {
        let mut t = vec![0; BOARD_START + board as usize * FACE + ACTION];
        t[..4].copy_from_slice(&[board, 1, -1, 0]);
        t[BOARD_START + 1] = 13;
        t.resize(t.len() + board as usize, -1);
        t
    }

    #[test]
    fn declared_rows_reject_non_int16_values_wrong_dimensions_and_labels() {
        let t = compact(1);
        let row = json!({"tensor":t});
        assert_eq!(tensor_words(&row, true, 1).unwrap(), Some(t.clone()));
        assert!(tensor_words(&row, true, 2).is_err());
        assert!(tensor_words(&row, false, 1).is_err());
        assert_eq!(tensor_words(&json!({}), false, 1).unwrap(), None);
        for bad in [json!(0.5), json!(-32769), json!(32768), Value::Null] {
            let mut malformed = row.clone();
            malformed["tensor"][4] = bad;
            assert!(tensor_words(&malformed, true, 1).is_err());
        }
        let mut malformed = row.clone();
        malformed["tensor"][t.len() - 1] = json!(1);
        assert!(tensor_words(&malformed, true, 1).is_err());
        assert!(tensor_words(&json!({"tensor":&t[..t.len()-1]}), true, 1).is_err());
    }

    #[test]
    fn missing_rows_are_rejected_even_after_an_unsupported_registration() {
        let input = concat!(
            r#"{"type":"game","seed":"bad","version":1,"tensors":true}"#,
            "\n",
            r#"{"type":"step","step":0,"state":{},"chance":[],"actions":[{}],"choice":0}"#
        );
        assert_eq!(
            verify(input.as_bytes()).unwrap_err(),
            "Oracle line 2: missing declared tensor"
        );
    }

    #[test]
    fn internal_rejection_is_a_mismatch_even_when_the_menu_matched() {
        let mut report = Report::default();
        let action = json!({"kind":"choice"});
        for (i, reason) in [
            "Unsupported breaker",
            "Invalid contribution",
            "Missing payment",
            "Unimplemented Runner install",
        ]
        .iter()
        .enumerate()
        {
            report.games += 1;
            let mut check = Checks {
                report: &mut report,
                seed: "same",
                step: i,
                failed: false,
            };
            check.rejected(reason, &action);
        }
        let result = report.finish().unwrap();
        assert_eq!(result["passed"], false);
        assert_eq!(result["unsupported"], 2);
        assert_eq!(result["mismatched"], 2);
        assert_eq!(
            result["ruleFailures"],
            json!([
                {"seed":"same","game":1,"step":1,"field":"apply"},
                {"seed":"same","game":2,"step":2,"field":"apply"}
            ])
        );
    }

    #[test]
    fn tensor_mismatch_fails_the_gate_without_truncating_rules_or_shifting_actions() {
        let g = crate::menu::test_game(Side::Runner, &[], 4, 5);
        let menu = [Action {
            kind: "credit",
            ..Default::default()
        }];
        let mut report = Report {
            games: 1,
            complete: 1,
            steps: 3,
            prefix_steps: 3,
            ..Default::default()
        };
        let mut check = Checks {
            report: &mut report,
            seed: "test",
            step: 0,
            failed: false,
        };
        let expected = compact(1);
        let mut native = compact(2);
        native[5] = 42;
        native[BOARD_START + 3] = 1;
        native[BOARD_START + 2 * FACE + 4] = 2;
        check.tensor(&expected, &native, &g, &menu);
        check.step += 1;
        check.tensor(&expected, &native, &g, &menu);
        check.tensor(&expected, &expected, &g, &menu);
        assert!(!check.failed);
        let result = report.finish().unwrap();
        assert_eq!(result["checkedTensors"], 3);
        assert_eq!(result["differentTensors"], 2);
        assert_eq!(
            result["tensorFailures"],
            json!([
                {"game":0, "seed":"test", "step":0, "field":"dimension.board"}
            ])
        );
        assert_eq!(result["mismatched"], 0);
        assert_eq!(result["coverage"], 1.0);
        assert_eq!(result["passed"], false);
        assert_eq!(
            result["tensorDifferences"],
            json!({"dimension.board":2,"state.1":2,"board.13.3":2,"action.4":2})
        );
        assert_eq!(result["firstTensor"]["state.1"]["step"], 0);
        assert_eq!(result["firstTensor"]["board.13.3"]["slot"], 0);
        assert_eq!(result["firstTensor"]["action.4"]["action"], "credit");
    }
}
