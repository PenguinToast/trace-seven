//! A demonstration starts from the authored position with its own bot and
//! priority state. It cannot see live player choices, deck order or progress.
use super::super::{Timing, board, bot, playback};
use super::{ManualMatch, Plan, Print, Result, Side};
use serde::Deserialize;
use serde_json::{Value, json};

const UNAVAILABLE: &str = "This puzzle has no demonstration.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    kind: String,
    actor: Side,
    card: Option<Print>,
    source: Option<Print>,
    breaker: Option<Print>,
    ice: Option<Print>,
    server: Option<String>,
    mode: Option<String>,
    answer: Option<bool>,
    credits: Option<i16>,
    clicks: Option<u8>,
    purpose: Option<String>,
    targets: Option<Vec<Target>>,
    subroutines: Option<Vec<usize>>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Target {
    Card(Print),
    Root {
        server: String,
        zone: String,
        position: usize,
    },
}

impl Target {
    fn matches(&self, v: &Value, action: &Value) -> bool {
        match self {
            Self::Card(card) => action["id"] == card.id.name(),
            Self::Root {
                server,
                zone,
                position,
            } => {
                let Some(index) = position.checked_sub(1) else {
                    return false;
                };
                zone == "root"
                    && !action["card"].is_null()
                    && v["servers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|s| s["id"] == *server && s["root"][index]["uid"] == action["card"])
            }
        }
    }
}
impl Step {
    fn matches(&self, v: &Value, a: &Value) -> bool {
        if v["side"] != self.actor.name()
            || self
                .credits
                .is_some_and(|n| a["creditCost"].as_i64().unwrap_or(0) != i64::from(n))
            || self
                .clicks
                .is_some_and(|n| a["clickCost"].as_u64().unwrap_or(0) != u64::from(n))
        {
            return false;
        }
        let card = self.card.as_ref().map(|p| p.id.name());
        let source = self.source.as_ref().map(|p| p.id.name());
        let server = self.server.as_deref();
        let focus = v["focus"]["id"].as_str();
        match self.kind.as_str() {
            "advance" | "score" | "rez" | "play" => {
                a["kind"] == self.kind && card == a["id"].as_str()
            }
            "install" => {
                (a["kind"] == "play" || a["kind"] == "select" && a["pickPurpose"] == "install")
                    && card == a["id"].as_str()
                    && server
                        == a["server"]
                            .as_str()
                            .or(a["fixedServer"].as_str())
                            .or(a["serverInstall"]["server"].as_str())
            }
            "end-turn" | "credit" | "draw" => a["kind"] == self.kind,
            "run" => {
                (a["kind"] == "run" && server == a["server"].as_str())
                    || (a["pickPurpose"] == "run" && server == a["mode"].as_str())
            }
            "pass" => a["kind"] == "continue",
            "approach" => a["kind"] == "continue" && server == v["run"]["server"].as_str(),
            "steal" | "trash" | "leave" => {
                a["access"] == self.kind
                    && source == a["accessSource"].as_str()
                    && card == v["access"]["id"].as_str().or(focus)
            }
            "choice" => {
                a["kind"] == "choice"
                    && source.is_none_or(|s| focus == Some(s) || a["id"] == s)
                    && self.mode.as_deref() == a["mode"].as_str()
                    && self.answer == a["answer"].as_bool()
            }
            "ability" => {
                a["kind"] == "ability"
                    && source == a["id"].as_str()
                    && self.mode.as_deref() == a["abilityMode"].as_str()
            }
            "select" => {
                matches!(a["kind"].as_str(), Some("select" | "choice"))
                    && self.purpose.as_ref().is_none_or(|p| {
                        a["pickPurpose"] == *p
                            || a["pickPurpose"].is_null() && source.is_some() && source == focus
                    })
                    && self
                        .targets
                        .as_deref()
                        .is_some_and(|targets| matches!(targets,[target] if target.matches(v,a)))
            }
            "break" => {
                if a["kind"] != "dynamic-ability"
                    || a["dynamic"] != "auto-pump-and-break"
                    || !self
                        .breaker
                        .as_ref()
                        .is_some_and(|p| a["id"] == p.id.name())
                {
                    return false;
                }
                let Some(ice) = v["servers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|s| s["ice"].as_array().into_iter().flatten())
                    .find(|c| c["uid"] == v["run"]["ice"])
                else {
                    return false;
                };
                self.ice.as_ref().is_some_and(|p| ice["id"] == p.id.name())
                    && self.subroutines.as_ref().is_some_and(|subs| {
                        ice["subs"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .enumerate()
                            .filter_map(|(i, r)| {
                                (r["broken"] != true && r["fired"] != true).then_some(i)
                            })
                            .eq(subs.iter().copied())
                    })
            }
            _ => false,
        }
    }
    fn resolve(&self, v: &Value) -> Option<usize> {
        let mut choices = v["actions"]
            .as_array()?
            .iter()
            .enumerate()
            .filter(|(_, a)| self.matches(v, a));
        let (i, _) = choices.next()?;
        choices.next().is_none().then_some(i)
    }
}

fn frame(
    game: &ManualMatch,
    side: Side,
    rev: i32,
    movement: Value,
    label: String,
) -> Result<playback::Position> {
    let mut view = board::view(game, side);
    if rev > 0 {
        view["log"] = json!([label]);
    }
    view["logCount"] = rev.into();
    Ok(playback::Position {
        rev,
        view: playback::compact(view)?,
        at: None,
        movement,
        label,
    })
}

pub(super) fn tape(def: &Value, side: Side, line: usize, request: &Value) -> Result<Value> {
    let mut game = ManualMatch::from_puzzle(def)?;
    let mut timing = Timing::puzzle(def)?;
    timing.configure(&mut game);
    timing.settle(&mut game)?;
    let mut plan = Plan::load(def)?;
    let mut lines = super::lines(def).enumerate();
    let selected = lines.clone().nth(line).ok_or(UNAVAILABLE)?;
    let (line, script) = if selected.1["defense"] == true {
        lines
            .find(|(_, p)| p["defense"] != true)
            .ok_or(UNAVAILABLE)?
    } else {
        selected
    };
    if let Some(plan) = &mut plan {
        plan.tie_break = line;
    }
    let moves = script["moves"].as_array().ok_or(UNAVAILABLE)?;
    let mut used = 0;
    let mut steps = vec![frame(
        &game,
        side,
        0,
        json!({"kind":"opening"}),
        "Starting position".into(),
    )?];
    // Limit the expanded board data while constructing the demonstration,
    // before the replay encoder begins allocating its own output.
    let mut scratch = Vec::new();
    let mut remaining = 16 * 1024 * 1024usize;
    loop {
        scratch.clear();
        let latest = steps.last().ok_or(UNAVAILABLE)?;
        serde_json::to_writer(&mut scratch, &latest.view).map_err(|_| UNAVAILABLE)?;
        remaining = remaining
            .checked_sub(scratch.len())
            .ok_or("This puzzle is too large. Shorten the solution, notes or card lists.")?;
        if game.trusted_game().winner.is_some() {
            break;
        }
        let actor = game.trusted_game().side;
        let view = game.acting_view(actor).ok_or(UNAVAILABLE)?;
        if steps.len() > moves.len() + 100 {
            return Err(UNAVAILABLE.into());
        }
        let rev = steps.len() as i32;
        let (i, movement, label) = if actor == side {
            let movement = moves.get(used).ok_or(UNAVAILABLE)?;
            let step = Step::deserialize(movement).map_err(|_| UNAVAILABLE)?;
            let i = step.resolve(&view).ok_or(UNAVAILABLE)?;
            used += 1;
            let label = board::caption(&view["actions"][i]);
            (i, movement.clone(), label)
        } else {
            let selected = plan
                .as_mut()
                .and_then(|p| p.reply(game.trusted_game(), game.menu(actor), rev));
            let i = match selected {
                Some(i) => i,
                None => bot::choose(&view, 2)?,
            };
            let label = if actor.is_corp() {
                "Corp decision"
            } else {
                "Runner decision"
            };
            (i, json!({"kind":"private","actor":actor}), label.into())
        };
        timing.configure(&mut game);
        game.apply(actor, game.revision(), i)
            .map_err(|_| UNAVAILABLE)?;
        timing.settle(&mut game)?;
        steps.push(frame(&game, side, rev, movement, label)?);
    }
    if game.trusted_game().winner != Some(side) || used != moves.len() {
        return Err(UNAVAILABLE.into());
    }
    let mut options = json!({"perspective":side});
    for field in ["compression", "formatVersion", "legacyMove"] {
        if let Some(v) = request.get(field) {
            options[field] = v.clone();
        }
    }
    playback::recorded(
        "replay",
        &options,
        &json!({"side":side,"branch":0,"winner":side}),
        steps,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completed_solutions_are_solver_only_and_cannot_advertise_an_invalid_line() {
        let mut cases = vec![
            "cover-charge",
            "change-of-address",
            "paid-overtime",
            "late-edition",
            "third-from-the-top",
            "stress-fracture",
            "fresh-coat",
            "seed-money",
            "after-hours",
        ];
        for book in [
            include_str!("../../../../../../puzzles/catalog.json"),
            include_str!("../../../../../../puzzles/expansion.json"),
        ] {
            for mut p in serde_json::from_str::<Vec<Value>>(book).unwrap() {
                let Some(i) = cases.iter().position(|key| p["id"] == *key) else {
                    continue;
                };
                let key = cases.remove(i);
                let side = Side::deserialize(&p["side"]).unwrap();
                let options = json!({"formatVersion":3,"perspective":"omni"});
                let reply = tape(&p, side, 0, &options).unwrap_or_else(|e| panic!("{key} {e}"));
                assert_eq!(reply["perspective"], p["side"]);
                let steps = reply["steps"].as_array().unwrap();
                assert!(steps.len() > p["moves"].as_array().unwrap().len());
                assert_eq!(steps[0]["move"]["kind"], "opening");
                for step in &steps[1..] {
                    let movement = &step["move"];
                    if movement["actor"] != side.name() {
                        assert_eq!(*movement, json!({"actor":side.other(),"kind":"private"}));
                    }
                }
                // An otherwise winning tape with an obsolete extra move
                // must not be presented as the current answer.
                p["moves"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"kind":"draw","actor":side}));
                assert!(tape(&p, side, 0, &options).is_err());
            }
        }
        assert!(cases.is_empty(), "missing fixtures {cases:?}");
    }
}
