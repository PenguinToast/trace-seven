//! A demonstration starts from the authored position with its own bot and
//! priority state. It cannot see live player choices, deck order or progress.
use super::super::{Timing, board, bot, playback};
mod author;
mod bundle;
mod locations;
mod payment;
use super::super::plan::{self, Choice as BoardChoice};
use locations::{location, slot_of};
mod controls;
use super::{ManualMatch, Plan, PrintId, Result, Side};
pub(in crate::native) use author::author_play;
use serde::Deserialize;
use serde_json::{Value, json};

const UNAVAILABLE: &str = "This puzzle has no demonstration.";

/// Only for resolving and recording portable actions. Use the normal
/// projection for every frame sent to a seat or to a replay viewer.
pub(super) fn with_modes(game: &ManualMatch, side: Side, mut view: Value) -> Value {
    if let Some(rows) = view["actions"].as_array_mut() {
        for (row, action) in rows.iter_mut().zip(game.menu(side)) {
            if row["kind"] == "choice"
                && row["mode"].is_null()
                && let Some(mode) = game.trusted_game().playback_mode(action)
            {
                row["mode"] = mode.into();
            }
        }
    }
    view
}

/// Puzzle references name a print and, only for duplicate copies, a one-based
/// location in the solver's board. Never look up a supplied live handle.
#[derive(serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Print {
    id: PrintId,
    uid: Option<String>,
}

impl Print {
    fn matches(&self, view: &Value, id: &Value, uid: &Value) -> bool {
        id == self.id.name()
            && self.uid.as_ref().is_none_or(|path| {
                location(view, path).is_some_and(|face| face["uid"] == *uid && face["id"] == *id)
            })
    }

    /// A funding account or a triggered subject carries only a handle. Resolve
    /// its visible face first. Portable paths disambiguate duplicate prints.
    fn visible(&self, view: &Value, uid: &Value) -> bool {
        slot_of(view, uid)
            .and_then(|slot| location(view, &slot))
            .is_some_and(|face| self.matches(view, &face["id"], uid))
    }

    fn action(&self, view: &Value, action: &Value) -> bool {
        self.matches(view, &action["id"], &action["card"])
    }
}

pub(super) fn current_ice(view: &Value) -> Option<&Value> {
    if view["run"]["temporaryIce"].is_object() {
        return Some(&view["run"]["temporaryIce"]);
    }
    let uid = view["run"]["ice"].as_str()?;
    view["servers"]
        .as_array()?
        .iter()
        .flat_map(|s| s["ice"].as_array().into_iter().flatten())
        .find(|ice| ice["uid"] == uid)
}

/// Historical puzzle authors could update timing while extending an older line.
/// Retain the marker on round-trip. Every move resolves under current rules.
fn resume_timing<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<u8>, D::Error> {
    match u8::deserialize(d)? {
        version @ 2..=trace7_live::manual::CURRENT_TIMING => Ok(Some(version)),
        _ => Err(serde::de::Error::custom("Invalid puzzle timing version")),
    }
}

#[derive(serde::Serialize, Deserialize)]
pub(super) struct Step {
    pub(super) actor: Side,
    #[serde(
        rename = "resumeTiming",
        default,
        deserialize_with = "resume_timing",
        skip_serializing_if = "Option::is_none"
    )]
    resume_timing: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bundle: Option<bundle::Selection>,
    credits: Option<i16>,
    clicks: Option<u8>,
    #[serde(flatten)]
    command: Command,
}

// Only interpret fields belonging to the recorded command. In particular,
// an amount, mode or subroutine index cannot silently turn into a pass.
#[derive(serde::Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Command {
    Advance {
        card: Print,
    },
    Score {
        card: Print,
    },
    Rez {
        card: Print,
    },
    Play {
        card: Print,
    },
    Install {
        card: Print,
        server: Option<String>,
    },
    EndTurn {},
    Pause {
        when: controls::Pause,
        enabled: bool,
    },
    Timing {
        window: String,
        policy: String,
    },
    CancelOrder {},
    Purge {},
    RemoveTag {},
    JackOut {},
    Expend {
        card: Print,
    },
    Bid {
        contest: String,
        source: Option<Print>,
    },
    Pay {
        account: String,
        source: Option<Print>,
        #[serde(skip_serializing_if = "Option::is_none")]
        remaining: Option<Vec<payment::Share>>,
    },
    Credit {},
    Draw {},
    Run {
        server: String,
    },
    Pass {},
    Approach {
        server: String,
        ice: Option<Print>,
    },
    Steal {
        card: Print,
    },
    Trash {
        card: Print,
        source: Option<Print>,
    },
    Leave {
        card: Print,
    },
    Choice {
        source: Option<Print>,
        purpose: Option<String>,
        mode: Option<String>,
        amount: Option<u16>,
        server: Option<String>,
        answer: Option<bool>,
    },
    Ability {
        source: Print,
        target: Option<Print>,
        mode: Option<String>,
        index: Option<usize>,
    },
    Select {
        source: Option<Print>,
        purpose: Option<String>,
        targets: [Target; 1],
    },
    Subtypes {
        source: Option<Print>,
        types: Vec<String>,
    },
    Subroutine {
        ice: Print,
        index: usize,
        effect: String,
    },
    Break {
        ice: Print,
        breaker: Print,
        subroutines: Vec<usize>,
        #[serde(rename = "breakCounter", skip_serializing_if = "Option::is_none")]
        break_counter: Option<CounterCost>,
        #[serde(rename = "counterBoost", skip_serializing_if = "Option::is_none")]
        counter_boost: Option<CounterCost>,
    },
}

#[derive(serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CounterCost {
    #[serde(rename = "type")]
    kind: PumpCounter,
    count: std::num::NonZeroU16,
}

#[derive(serde::Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PumpCounter {
    Power,
    Virus,
}

#[derive(serde::Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Target {
    Card(Print),
    Slot {
        server: String,
        zone: String,
        position: usize,
    },
}

impl Target {
    fn matches(&self, v: &Value, action: &Value) -> bool {
        match self {
            Self::Card(card) => card.action(v, action),
            Self::Slot {
                server,
                zone,
                position,
            } => {
                let Some(index) = position.checked_sub(1) else {
                    return false;
                };
                matches!(zone.as_str(), "root" | "ice")
                    && action["card"].is_string()
                    && v["servers"].as_array().is_some_and(|sites| {
                        sites
                            .iter()
                            .any(|s| s["id"] == *server && s[zone][index]["uid"] == action["card"])
                    })
            }
        }
    }
}

fn approaching(v: &Value) -> Option<&Value> {
    let position = usize::try_from(v["run"]["position"].as_u64()?)
        .ok()?
        .checked_sub(2)?;
    v["servers"]
        .as_array()?
        .iter()
        .find(|s| s["id"] == v["run"]["server"])?["ice"]
        .get(position)
}

impl Command {
    fn matches(&self, v: &Value, a: &Value) -> bool {
        use Command::*;
        let focus = &v["focus"];
        let focused = |p: &Print| p.matches(v, &focus["id"], &focus["uid"]);
        let access = |p: &Print| {
            if v["access"]["id"].is_string() {
                p.matches(v, &v["access"]["id"], &v["access"]["uid"])
            } else {
                focused(p)
            }
        };
        match self {
            Advance { card } => a["kind"] == "advance" && card.action(v, a),
            Score { card } => a["kind"] == "score" && card.action(v, a),
            Rez { card } => a["kind"] == "rez" && card.action(v, a),
            Play { card } => a["kind"] == "play" && card.action(v, a),
            Install { card, server } => {
                // An effect may select the copy first and offer only
                // destinations. Playback records the focused copy in that
                // case. Never match a server alone or ignore a quoted UID.
                let target = if a["id"].is_string() || a["card"].is_string() {
                    (a["kind"] == "play" || a["pickPurpose"] == "install") && card.action(v, a)
                } else {
                    a["kind"] == "choice"
                        && a["pickPurpose"] == "install"
                        && a["server"].is_string()
                        && focused(card)
                };
                target
                    && server.as_deref()
                        == a["server"]
                            .as_str()
                            .or(a["fixedServer"].as_str())
                            .or(a["serverInstall"]["server"].as_str())
            }
            Pause { .. } | Timing { .. } | CancelOrder {} => false,
            EndTurn {} => a["kind"] == "end-turn",
            JackOut {} => a["kind"] == "jack-out",
            RemoveTag {} => a["kind"] == "remove-tag",
            Purge {} => a["kind"] == "purge",
            Expend { card } => a["kind"] == "expend" && card.action(v, a),
            Bid { contest, source } => {
                a["kind"] == "choice"
                    && a["mode"].is_number()
                    && source.as_ref().is_none_or(focused)
                    && match contest.as_str() {
                        "psi" => !v["psiBid"].is_null(),
                        "trace" => !v["traceBid"].is_null(),
                        _ => false,
                    }
            }
            Pay {
                account, source, ..
            } => {
                a["kind"] == "choice"
                    && a["mode"].is_number()
                    && payment::unassigned(v)
                        .next()
                        .is_some_and(|s| payment::matches(v, s, account, source.as_ref()))
            }
            Credit {} => a["kind"] == "credit",
            Draw {} => a["kind"] == "draw",
            Run { server } => {
                (a["kind"] == "run" && a["server"] == *server)
                    || (a["pickPurpose"] == "run" && a["mode"] == *server)
            }
            Pass {} => a["kind"] == "continue",
            Approach { server, ice } => {
                a["kind"] == "continue"
                    && v["run"]["server"] == *server
                    && v["phase"] == "movement"
                    && v["window"].is_null()
                    && ice.as_ref().is_none_or(|p| {
                        approaching(v).is_some_and(|q| p.matches(v, &q["id"], &q["uid"]))
                    })
            }
            Steal { card } => a["access"] == "steal" && access(card),
            Leave { card } => a["access"] == "leave" && access(card),
            Trash { card, source } => {
                if a["kind"] == "trash-resource" {
                    return source.is_none() && card.action(v, a);
                }
                a["access"] == "trash"
                    && access(card)
                    && match source {
                        None => a["accessSource"].is_null(),
                        Some(s) => s.matches(v, &a["accessSource"], &a["accessUid"]),
                    }
            }
            Choice {
                source,
                purpose,
                mode,
                amount,
                server,
                answer,
            } => {
                a["kind"] == "choice"
                    && source.as_ref().is_none_or(|s| {
                        if mode.as_deref() == Some("skip-faceup") {
                            s.matches(v, &a["accessSource"], &Value::Null)
                        } else {
                            focused(s)
                        }
                    })
                    && purpose.as_deref() == a["pickPurpose"].as_str()
                    && *answer == a["answer"].as_bool()
                    && match (amount, server, mode) {
                        // The portable format normalizes decimal option keys
                        // to numbers (engine/playbackMove.ts, playedMove).
                        (Some(n), None, None) => {
                            a["mode"] == *n
                                || a["mode"].as_str().is_some_and(|s| {
                                    (1..=6).contains(&s.len())
                                        && s.bytes().all(|b| b.is_ascii_digit())
                                        && s.parse::<u16>() == Ok(*n)
                                })
                        }
                        (None, Some(site), None) => {
                            a["mode"] == *site || a["server"] == *site
                                // The portable central access choice records the attacked
                                // server, even when the actual breach was redirected.
                                || (purpose.as_deref() == Some("access")
                                    && a["mode"].is_null() && a["server"].is_null()
                                    && a["card"].is_null() && a["id"].is_null()
                                    && a["cardPick"] != true
                                    && v["run"]["server"] == *site)
                        }
                        (None, None, Some(id)) => a["mode"] == *id,
                        (None, None, None) => a["mode"].is_null() && a["subIndex"].is_null(),
                        _ => false,
                    }
            }
            Ability {
                source,
                target,
                mode,
                index,
            } => {
                let offered = a["abilityMode"]
                    .as_str()
                    .or_else(|| (a["dynamic"] == "pump").then_some("pump"))
                    .or_else(|| a["breakCount"].is_number().then_some("break"));
                let subject = a.get("target").or_else(|| a.get("triggerSubject"));
                if let Some(p) = target {
                    let Some(uid) = subject else { return false };
                    if !p.visible(v, uid) {
                        return false;
                    }
                } else if subject.is_some() {
                    return false;
                }
                matches!(
                    a["kind"].as_str(),
                    Some("ability" | "runner-ability" | "dynamic-ability")
                ) && a["dynamic"] != "auto-pump-and-break"
                    && source.action(v, a)
                    && mode.as_deref() == offered
                    && *index == a["abilityIndex"].as_u64().map(|n| n as usize)
            }
            Select {
                source,
                purpose,
                targets: [target],
            } => {
                matches!(a["kind"].as_str(), Some("select" | "choice"))
                    && source.as_ref().is_none_or(focused)
                    && purpose.as_deref() == a["pickPurpose"].as_str()
                    && target.matches(v, a)
            }
            Subtypes { source, types } => {
                let message = &a["message"];
                source.as_ref().is_none_or(focused)
                    && !types.is_empty()
                    && match message["kind"].as_str() {
                        Some("iceType") => types.len() == 1 && message["type"] == types[0],
                        Some("iceTypes") => message["types"]
                            .as_array()
                            .is_some_and(|v| v.iter().eq(types)),
                        _ => false,
                    }
            }
            Subroutine { ice, index, effect } => {
                // Some effects fire a printed subroutine outside an encounter.
                // The legal offer then belongs to the focused ice. A nested
                // encounter can still have a different current ice.
                if effect == "fire"
                    && a["pickPurpose"] == "fireSub"
                    && v["focus"]["id"]
                        .as_str()
                        .and_then(|s| trace7_live::manual::id(s).ok())
                        .is_some_and(|id| id.card().kind == trace7_live::manual::Kind::Ice)
                {
                    return a["kind"] == "choice"
                        && focused(ice)
                        && a.get("subIndex").unwrap_or(&a["mode"]) == index;
                }
                let Some(live) = current_ice(v) else {
                    return false;
                };
                let row = &live["subs"][*index];
                a["kind"] == "choice"
                    && match effect.as_str() {
                        "break" => a["subIndex"] == *index && a["pickPurpose"] != "fireSub",
                        "fire" => {
                            a["pickPurpose"] == "fireSub"
                                && a.get("subIndex").unwrap_or(&a["mode"]) == index
                        }
                        _ => false,
                    }
                    && ice.matches(v, &live["id"], &live["uid"])
                    && row["broken"] == false
                    && row["fired"] == false
            }
            Break {
                ice,
                breaker,
                subroutines,
                break_counter,
                counter_boost,
            } => {
                let Some(live) = current_ice(v) else {
                    return false;
                };
                a["kind"] == "dynamic-ability"
                    && a["dynamic"] == "auto-pump-and-break"
                    && a["breakCounter"] == json!(break_counter)
                    && a["counterBoost"] == json!(counter_boost)
                    && breaker.action(v, a)
                    && ice.matches(v, &live["id"], &live["uid"])
                    && !subroutines.is_empty()
                    && live["subs"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                        .filter_map(|(i, row)| {
                            (row["broken"] != true && row["fired"] != true).then_some(i)
                        })
                        .eq(subroutines.iter().copied())
            }
        }
    }
}

impl Step {
    pub(super) fn resolve(&self, v: &Value) -> Option<usize> {
        if self.bundle.is_some()
            || matches!(
                self.command,
                Command::Pay {
                    remaining: Some(_),
                    ..
                }
            )
        {
            return None;
        }
        self.index(v)
    }

    fn index(&self, v: &Value) -> Option<usize> {
        if v["side"] != self.actor.name() {
            return None;
        }
        let mut choices = v["actions"]
            .as_array()?
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                if matches!(self.command, Command::Bid { .. } | Command::Pay { .. }) {
                    return self.credits.is_some_and(|n| n >= 0 && a["mode"] == n)
                        && self.clicks.is_none()
                        && self.command.matches(v, a);
                }
                self.credits.is_none_or(|n| {
                    a["creditCost"]
                        .as_i64()
                        .or(a["installCost"].as_i64())
                        .unwrap_or(0)
                        == i64::from(n)
                }) && self
                    .clicks
                    .is_none_or(|n| a["clickCost"].as_u64().unwrap_or(0) == u64::from(n))
                    && self.command.matches(v, a)
            });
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
    replay(def, side, line, Some(request))
}

/// Private publication and editor checks must follow the specified defense
/// to its stopping point. Public demonstrations always show a winning line.
pub(super) fn verify(def: &Value, side: Side, line: usize) -> Result<()> {
    replay(def, side, line, None).map(|_| ())
}

fn replay(def: &Value, side: Side, line: usize, playback: Option<&Value>) -> Result<Value> {
    let request = playback.unwrap_or(&Value::Null);
    let mut game = ManualMatch::from_recorded_puzzle(def)?;
    let mut timing = Timing::puzzle(def)?;
    timing.configure(&mut game);
    timing.settle(&mut game)?;
    let mut plan = Plan::load(def)?;
    let mut memory = trace7_ai::Memory::default();
    let mut lines = super::lines(def).enumerate();
    let selected = lines.clone().nth(line).ok_or(UNAVAILABLE)?;
    let defense = selected.1["defense"] == true && playback.is_none();
    let (line, script) = if selected.1["defense"] == true && !defense {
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
    let mut options = json!({"perspective":side});
    for field in ["compression", "formatVersion", "legacyMove"] {
        if let Some(v) = request.get(field) {
            options[field] = v.clone();
        }
    }
    let brief = json!({"side":side,"branch":0,"winner":side});
    let mut stream = playback::Stream::new("replay", &options, &brief)?;
    let mut rev = 0;
    let mut latest = frame(
        &game,
        side,
        0,
        json!({"kind":"opening"}),
        "Starting position".into(),
    )?;
    // Puzzle demonstrations have a stricter limit than full games.
    let mut scratch = Vec::new();
    let mut remaining = 16 * 1024 * 1024usize;
    loop {
        scratch.clear();
        serde_json::to_writer(&mut scratch, &latest.view).map_err(|_| UNAVAILABLE)?;
        remaining = remaining
            .checked_sub(scratch.len())
            .ok_or("This puzzle is too large. Shorten the solution, notes or card lists.")?;
        if playback.is_some() {
            stream.position(latest)?;
        }
        if game.trusted_game().winner.is_some() {
            break;
        }
        let actor = game.trusted_game().side;
        if defense && actor == side && used == moves.len() {
            break;
        }
        let view = with_modes(&game, actor, game.acting_view(actor).ok_or(UNAVAILABLE)?);
        rev += 1;
        if rev as usize > moves.len() + 100 {
            return Err(UNAVAILABLE.into());
        }
        let (choice, movement, label) = if actor == side {
            let movement = moves.get(used).ok_or(UNAVAILABLE)?;
            let step = Step::deserialize(movement).map_err(|_| UNAVAILABLE)?;
            used += 1;
            if controls::apply(&step, &mut timing, &mut game)? {
                latest = frame(
                    &game,
                    side,
                    rev,
                    movement.clone(),
                    "Timing preference".into(),
                )?;
                continue;
            }
            let choice = step.selection(&game, &view)?;
            let label = board::caption(&view["actions"][choice.index]);
            (choice, movement.clone(), label)
        } else {
            let selected = match plan.as_mut() {
                Some(p) => p.choose(&game, &view, rev)?,
                None => None,
            };
            let choice = bot::puzzle_decision(&game, &mut memory, selected)?;
            let label = if actor.is_corp() {
                "Corp decision"
            } else {
                "Runner decision"
            };
            (
                choice,
                json!({"kind":"private","actor":actor}),
                label.into(),
            )
        };
        timing.configure(&mut game);
        choice.apply(&mut game, actor).map_err(|_| UNAVAILABLE)?;
        timing.settle(&mut game)?;
        latest = frame(&game, side, rev, movement, label)?;
    }
    if (game.trusted_game().winner == Some(side)) == defense
        || used != moves.len()
        || plan.as_ref().is_some_and(|p| !p.reached(line))
    {
        return Err(UNAVAILABLE.into());
    }
    if playback.is_none() {
        return Ok(Value::Null);
    }
    stream.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirected_breach_uses_the_run_server_and_never_selects_a_root_by_accident() {
        let step = json!({"actor":"runner","kind":"choice","purpose":"access","server":"archives"});
        let mut board = json!({"side":"runner","run":{"server":"archives"},"actions":[
            {"kind":"choice","pickPurpose":"access","id":"flagship","card":"root","cardPick":true},
            {"kind":"choice","pickPurpose":"access"},
        ]});
        let step = Step::deserialize(&step).unwrap();
        assert_eq!(step.resolve(&board), Some(1));
        board["run"]["server"] = "rd".into();
        assert_eq!(step.resolve(&board), None);
        board["run"]["server"] = "archives".into();
        board["actions"].as_array_mut().unwrap().pop();
        assert_eq!(step.resolve(&board), None);
    }

    #[test]
    fn duplicate_choices_require_a_visible_position_on_the_acting_board() {
        let v = json!({
            "side":"runner",
            "runner":{"hand":[{"uid":"one","id":"botulus"},{"uid":"two","id":"botulus"}]},
            "corp":{"hand":[{"uid":"one"}]},
            "actions":[
                {"kind":"play","id":"botulus","card":"two","creditCost":1},
                {"kind":"play","id":"botulus","card":"one","creditCost":1}
            ]
        });
        let mut install =
            json!({"actor":"runner","kind":"install","card":{"id":"botulus"},"credits":1});
        let resolve = |m: &Value| Step::deserialize(m).unwrap().resolve(&v);
        assert_eq!(resolve(&install), None);
        for invalid in [
            "one",
            "grip.0",
            "grip.3",
            "hq.1",
            "stack.1",
            "grip.1.hosted.1",
        ] {
            install["card"]["uid"] = invalid.into();
            assert_eq!(resolve(&install), None);
        }
        install["card"]["uid"] = "grip.1".into();
        assert_eq!(resolve(&install), Some(1));
        install["credits"] = 0.into();
        assert_eq!(resolve(&install), None);
        install["amount"] = 1.into();
        assert!(Step::deserialize(&install).is_err());
    }

    #[test]
    fn completed_solutions_are_solver_only_and_cannot_advertise_an_invalid_line() {
        let mut invalid = Vec::new();
        for book in [
            include_str!("../../../../../../puzzles/catalog.json"),
            include_str!("../../../../../../puzzles/expansion.json"),
        ] {
            for mut p in serde_json::from_str::<Vec<Value>>(book).unwrap() {
                let key = p["id"].as_str().unwrap();
                let side = Side::deserialize(&p["side"]).unwrap();
                let options = json!({"formatVersion":3,"perspective":"omni"});
                // An alternate line can include a defense. A public tape
                // substitutes a winning line in that case, so verify each
                // script directly before testing the public demonstration.
                for (line, script) in super::super::lines(&p).enumerate() {
                    if (line > 0 || script["defense"] == true)
                        && let Err(error) = super::verify(&p, side, line)
                    {
                        invalid.push(format!("{key} line {line} {error}"));
                    }
                }
                let reply = match tape(&p, side, 0, &options) {
                    Ok(reply) => reply,
                    Err(e) => {
                        invalid.push(format!("{key} {e}"));
                        continue;
                    }
                };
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
        assert!(invalid.is_empty(), "failed solutions {invalid:?}");
    }
}
