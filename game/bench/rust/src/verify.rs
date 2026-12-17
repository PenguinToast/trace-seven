//! Differential replay of the referee's JSONL trace. The chosen index is
//! applied only after independently generating and comparing the entire menu.
//! On divergence, keep reading the trace for denominators, never resynchronize.
use crate::catalog::{Registration, Side, card};
use crate::deal::{CardId, Chance};
use crate::game::{Action, Game, Phase};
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
    checked_states: usize,
    checked_menus: usize,
    checked_samples: usize,
    mismatches: BTreeMap<String, usize>,
    first: BTreeMap<String, Value>,
    unsupported_reasons: BTreeMap<String, usize>,
    // Record one stop per unsupported game. The shortest actionable
    // reproducer is the seed and the last independently matched decision.
    stops: Vec<Value>,
    first_unsupported: Option<Value>,
}

impl Report {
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
        let passed = self.complete == self.games;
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

    fn board(&mut self, field: &str, oracle: &Value, g: &Game) {
        let view = field == "view";
        self.compare(&format!("{field}.turn"), &oracle["turn"], json!(g.turn));
        self.compare(
            &format!("{field}.active"),
            &oracle["active"],
            json!(g.active.name()),
        );
        if view {
            self.compare("view.side", &oracle["side"], json!(g.side.name()));
            let mut focus = Value::Null;
            let mut accessing = Value::Null;
            if g.phase == Phase::Replace {
                focus = g.servers.replacement_focus(g);
            }
            if g.phase == Phase::Program {
                focus = g.rig.program_focus();
            }
            if g.phase == Phase::Effect {
                focus = crate::effects::focus(g);
            }
            if let Some(r) = &g.run
                && let Some(id) = r.visible_access(g)
            {
                focus = json!({"id":print(id)});
                accessing = json!({"id":print(id),"from":r.server,"index":r.index,"total":r.total});
                if r.root
                    && let Some(slot) = r.slot
                {
                    let p = g.servers.get((r.server, false, slot)).unwrap();
                    focus = p.projection(r.server.starts_with("remote"), None);
                }
                if let Some(n) = crate::servers::requirement(g, id) {
                    focus["advancement"] = json!(n);
                }
                if r.stolen_focus.is_some() {
                    focus = json!({"id":print(g.identities[0])});
                }
            }
            if g.phase == Phase::Identity {
                let id = crate::identity::focus(g);
                focus = json!({"id": print(id)});
                if let Some(n) = crate::servers::requirement(g, id) {
                    focus["advancement"] = json!(n);
                }
                if g.identity.top.is_some() {
                    focus = crate::identity::top::focus(g);
                }
                if let Some(site) = g.identity.bangun {
                    focus = g
                        .servers
                        .get(site)
                        .unwrap()
                        .projection(true, Some(Side::Corp));
                }
            }
            if g.phase == Phase::Teia {
                focus = json!({"id":print(g.identities[0])});
            }
            if let Some(prompt) = g.servers.prompt {
                focus = prompt.focus(g);
            }
            if g.phase == Phase::IceRez {
                focus = crate::approach::rez_focus(g);
            }
            if g.phase == Phase::EncounterChoice {
                focus = crate::encounter::focus(g);
            }
            if g.phase == Phase::RigChoice {
                focus = crate::rig::focus(g);
            }
            if g.phase == Phase::Toll {
                let site = g.run.as_ref().unwrap().server;
                let p = g
                    .servers
                    .iter()
                    .find(|s| s.id == site)
                    .unwrap()
                    .root
                    .iter()
                    .find(|p| p.rezzed && print(p.id) == "manegarm_skunkworks")
                    .unwrap();
                focus = p.projection(site.starts_with("remote"), None);
            }
            if matches!(g.phase, Phase::Break | Phase::BreakerFunding) {
                focus = crate::breakers::focus(g);
            }
            if g.phase == Phase::Funding {
                focus = json!({"id":print(g.resolving.unwrap()),"counters":{"credit":g.run.as_ref().unwrap().credits}});
            }
            if g.phase == Phase::Agenda {
                focus = g.servers.agenda_focus();
                if let Some(r) = &g.run
                    && (r.server != "rd" || r.root)
                {
                    accessing = json!({"id":print(g.servers.agenda_id().unwrap()),"from":r.server,"index":r.index,"total":r.total});
                }
            }
            self.compare("view.focus", &oracle["focus"], focus);
            self.compare("view.accessing", &oracle["accessing"], accessing);
        } else {
            self.compare("state.serial", &oracle["serial"], json!(g.serial));
            self.compare("state.goal", &oracle["goal"], json!(g.goals[0]));
        }
        let mut servers = g.servers.projection(g, view.then_some(g.side));
        let mut rig = g.rig.projection();
        crate::breakers::projection(g, &mut rig);
        crate::rig::hosts::projection(g, &mut servers, &mut rig);
        crate::encounter::projection(g, &mut servers);
        self.compare(&format!("{field}.servers"), &oracle["servers"], servers);
        self.compare(&format!("{field}.rig"), &oracle["rig"], rig);
        let run = g.run.as_ref().map(|r| {
            let phase = if matches!(g.phase, Phase::EncounterChoice | Phase::Break)
                || g.phase == Phase::Finished && r.encounter.is_some()
            {
                "encounter-ice"
            } else if g.phase == Phase::IceRez || g.servers.rez_offer.is_some() {
                "approach-ice"
            } else if g.phase == Phase::BreakerFunding {
                crate::breakers::funding_phase(g).name()
            } else if let Some(prompt) = g.servers.prompt {
                if prompt.resume == Phase::Access {
                    "breach"
                } else {
                    prompt.resume.name()
                }
            } else if g.phase == Phase::Toll {
                "approach-server"
            } else if g.phase == Phase::Identity || g.identity.ob.is_some() {
                crate::identity::run_phase(g)
            } else if matches!(g.phase, Phase::RigChoice | Phase::Program) {
                crate::rig::choice_phase(g)
            } else if g.phase == Phase::Trigger {
                crate::rig::trigger_phase(g)
            } else if g.phase == Phase::Effect {
                crate::effects::run_phase(g)
            } else if matches!(
                g.phase,
                Phase::SelectAccess
                    | Phase::Access
                    | Phase::AccessChoice
                    | Phase::Finished
                    | Phase::Funding
                    | Phase::Agenda
            ) {
                "breach"
            } else {
                g.phase.name()
            };
            json!({"server":r.server,"phase":phase,"position":r.position,"credits":r.credits})
        });
        self.compare(&format!("{field}.run"), &oracle["run"], json!(run));
        for side in [Side::Corp, Side::Runner] {
            let i = side as usize;
            let name = side.name();
            let piles = g.piles(side);
            let mut check = |key: &str, native: Value| {
                self.compare(&format!("{field}.{name}.{key}"), &oracle[name][key], native)
            };
            check("identity", json!(print(g.identities[i])));
            check("credits", json!(g.credits[i]));
            check("clicks", json!(g.clicks[i]));
            check("points", json!(g.points[i]));
            check("goal", json!(g.goals[i]));
            check("handSize", json!(g.hand_limit(side)));
            check("tags", json!(if side.is_corp() { 0 } else { g.tags }));
            check("badPub", json!(if side.is_corp() { g.bad_pub } else { 0 }));
            check("scored", names(&g.scored[i]));
            let other = g
                .servers
                .removed
                .iter()
                .copied()
                .filter(|_| side.is_corp())
                .chain(g.delayed.lockdown)
                .chain(g.resolving)
                .chain(g.identity.ob.and_then(|o| o.held))
                .filter(|&id| card(id).side == side)
                .chain(g.revealed.filter(|_| !side.is_corp()))
                .chain(g.rig.other_program().filter(|_| !side.is_corp()))
                .map(|id| json!(print(id)))
                .collect();
            check("other", other);
            if !side.is_corp() {
                check("memory", json!(g.rig.memory()));
                check("maxMemory", json!(g.rig.max_memory()));
            }
            if view {
                check("deck", json!(piles.deck.len()));
                check(
                    "hand",
                    g.visible_hand(side)
                        .map(|id| json!(id.map(print)))
                        .collect(),
                );
                check(
                    "discard",
                    g.visible_discard(side)
                        .map(|id| json!(id.map(print)))
                        .collect(),
                );
            } else {
                check("core", json!(if side.is_corp() { 0 } else { g.core }));
                check("deck", names(&piles.deck));
                check("hand", names(&piles.hand));
                check("discard", names(&g.discard[i]));
            }
        }
    }

    fn menu(&mut self, oracle: &[Value], native: &[Action], game: &Game) {
        self.report.checked_menus += 1;
        self.compare("actions.length", &json!(oracle.len()), json!(native.len()));
        for (i, (expected, action)) in oracle.iter().zip(native).enumerate() {
            let remaining = match action.kind {
                "select" if game.phase == Phase::Discard => {
                    native.len().saturating_sub(game.hand_limit(game.side))
                }
                // engine/actions suppresses the preview until all pending
                // actionEnd effects have run, even if none will actually fire.
                "end-turn"
                    if print(game.identities[0]) == "nebula_talent_management_making_stars"
                        || game.servers.skip_discard_turn == Some(game.serial)
                        || game.scored[0].iter().any(|&id| print(id) == "witch_hunt") =>
                {
                    0
                }
                "end-turn" => game
                    .hand(game.side)
                    .len()
                    .saturating_sub(game.hand_limit(game.side)),
                _ => 0,
            };
            let path = action
                .hand
                .map(|h| format!("{}.hand.{h}", game.side.name()))
                .or_else(|| action.rig.map(|i| crate::rig::hosts::path(game, i)))
                .or_else(|| action.other.map(|i| format!("runner.other.{i}")))
                .or_else(|| action.archives.map(|i| format!("corp.discard.{i}")))
                .or_else(|| action.heap.map(|i| format!("runner.discard.{i}")))
                .or_else(|| action.runner_score.map(|i| format!("runner.scored.{i}")))
                .or_else(|| {
                    game.identities
                        .iter()
                        .position(|&id| Some(id) == action.id)
                        .map(|seat| {
                            if seat == 0 {
                                "corp.identity".into()
                            } else {
                                "runner.identity".into()
                            }
                        })
                })
                .or_else(|| {
                    action
                        .site
                        .map(|(s, ice, i)| format!("{s}.{}.{i}", if ice { "ice" } else { "root" }))
                });
            let install = action.purpose == Some("install");
            let install_cost = if install
                && action.kind == "select"
                && !matches!(game.phase, Phase::Effect | Phase::RigChoice)
            {
                (action.credit_cost == Some(0)
                    || action.fixed_server.is_some()
                    || action
                        .id
                        .is_some_and(|id| card(id).kind != crate::catalog::Kind::Ice))
                .then_some(0)
            } else {
                action.credit_cost.filter(|_| install)
            };
            let actual = json!({
                "kind":action.kind,"id":action.id.map(print),"hand":action.hand,
                "card":path,"abilityIndex":action.ability_index,
                "abilityMode":action.ability_mode,
                "server":action.server,"creditCost":action.credit_cost.filter(|_| !install),"clickCost":action.click_cost,
                "installCost":install_cost,"fixedServer":action.fixed_server,
                "discardCount":(remaining>0).then_some(remaining),
                "access":action.access,
                "accessCard":action.access_rig.map(|i| crate::rig::hosts::path(game, i)),
                "accessSource":action.access_rig.map(|i| print(game.rig.pieces[i].id)),
                "dynamic":action.dynamic,
                "subIndex":action.sub_index,"breakCount":action.break_count,"boostCredits":action.boost_credits,
                "deckPosition":action.deck_position,
                "answer":action.answer,
                "trigger":action.trigger,
                "mode":action.contribution.map_or_else(||json!(action.mode),|n|json!(n)),
                "pickPurpose":if action.archives.is_some() && action.purpose.is_none() && action.dynamic!=Some("discard-action"){Some("access")}else if game.phase==Phase::Discard {Some("discard")}else{action.purpose}
            });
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

fn print(id: CardId) -> &'static str {
    &card(id).id
}

fn names(ids: &[CardId]) -> Value {
    ids.iter().map(|&id| json!(print(id))).collect()
}

struct Replay {
    game: Game,
    actions: Vec<Action>,
    // Independently replay the known random calls for the supported rules.
    // Rejections consume extra words, so also compare the engine counter.
    stream: Chance,
    domains: Vec<usize>,
}

impl Replay {
    fn new(seed: &str, header: &Value) -> Result<Self, String> {
        let deck = |side: Side| {
            let list =
                Registration::deserialize(&header[side.name()]).map_err(|e| e.to_string())?;
            list.expand(side)
        };
        let corp = deck(Side::Corp)?;
        let runner = deck(Side::Runner)?;
        let mut game = Game::new(seed, &corp, &runner)?;
        game.samples = Some(Vec::new());
        Ok(Self {
            game,
            actions: Vec::new(),
            stream: Chance::new(seed),
            domains: (2..=corp.copies.len())
                .rev()
                .chain((2..=runner.copies.len()).rev())
                .collect(),
        })
    }

    fn check(&mut self, row: &Value, check: &mut Checks, menu: Option<&[Value]>) {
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
                other => other,
            });
            check.compare("reason", &row["reason"], json!(reason));
        }
        if !check.failed && check.step > 0 {
            // Count a transition only after observing its successor state.
            check.report.prefix_steps += 1;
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
            if active.is_some() || row["version"] != 1 {
                return Err(error("missing end or unsupported header version"));
            }
            let seed = row["seed"].as_str().ok_or_else(|| error("missing seed"))?;
            report.games += 1;
            let replay = match Replay::new(seed, &row) {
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
                if let Some(game) = replay {
                    game.check(&row, &mut check, Some(menu));
                    if check.failed {
                        check.report.mismatched += 1;
                        *replay = None;
                    } else if let Err(reason) = game.apply(choice) {
                        check.report.unsupported(seed, *step, reason, &menu[choice]);
                        *replay = None;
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
