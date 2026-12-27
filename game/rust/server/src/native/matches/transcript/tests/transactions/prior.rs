//! Release 183 games. Resume a native frame before every decision, check
//! the complete board and the causal history, then play the chosen offer.
use super::*;
mod journal;
#[path = "../../../../../../../live/tests/recovery/play_line.rs"]
mod play_line;
use play_line::{choose, opening_game, smart_opening};

fn fields(row: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|&k| row.get(k).cloned().map(|v| (k.to_owned(), v)))
            .collect(),
    )
}

fn normalize(value: &mut Value) {
    match value {
        Value::Object(o) => {
            o.retain(|key, _| {
                !matches!(
                    key.as_str(),
                    "label"
                        | "labelMessage"
                        | "summary"
                        | "summaryMessage"
                        | "warning"
                        | "warningMessage"
                        | "installedThisTurn"
                        | "rowId"
                        | "playedRunEvent"
                )
            });
            for child in o.values_mut() {
                normalize(child);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(normalize),
        _ => {}
    }
}

/// The reference includes all private pile positions in addition to open
/// cards, subroutine results and all offers, including unselected targets.
fn semantic_digest(game: &ManualMatch) -> String {
    let g = game.trusted_game();
    let corp = game.view(Corp).unwrap();
    let runner = game.view(Runner).unwrap();
    let actor = if g.side == Corp { &corp } else { &runner };
    let people = [(&g.corp, &corp["corp"]), (&g.runner, &runner["runner"])].map(|(p, v)| {
        let mut full = v.clone();
        full["deckOrder"] = json!(p.deck.iter().map(|c| c.id.name()).collect::<Vec<_>>());
        full
    });
    let mut board = fields(
        actor,
        &[
            "turn",
            "active",
            "decision",
            "phase",
            "window",
            "run",
            "runSource",
            "archivesRevealed",
            "effectChoices",
            "focus",
        ],
    );
    for (v, keys) in [
        (&corp, &["servers", "rig"][..]),
        (&runner, &["accessing", "priorAccess", "heist"][..]),
    ] {
        for key in keys {
            if let Some(data) = v.get(*key) {
                board[*key] = data.clone();
            }
        }
    }
    // prior.mjs hashes the omniscient focus. The Runner gets only an
    // access-local alias. Bind that focus to the actual accessed copy
    // for this digest alone, even when another copy has the same print.
    if g.side == Runner
        && let Some(card) = trace7_rules::run::viewed_access(g, Runner)
        && g.corp
            .hand
            .iter()
            .chain(&g.corp.deck)
            .any(|p| p.uid == card.uid)
        && board["focus"]["id"] == card.id.name()
    {
        let uid = g.handle(card);
        assert!(!runner.to_string().contains(&uid));
        let alias = board["focus"]["uid"].as_str().unwrap();
        if alias != "access" {
            let slot = alias
                .strip_prefix("seen-")
                .unwrap()
                .parse::<usize>()
                .unwrap();
            let seen = &runner["corp"]["hand"][slot];
            assert_eq!(seen["uid"], alias);
            assert_eq!(seen["id"], card.id.name());
        }
        board["focus"]["uid"] = uid.into();
    }
    let early = actor["earlyChoice"]["state"] == "open" && g.phase_name() == "start-window";
    if early {
        board["phase"] = "start-window".into();
        board.as_object_mut().unwrap().remove("focus");
    }
    let cascades = actor["cascades"].as_array().map(|seq| {
        seq.iter()
            .map(|row| fields(row, &["seq", "ice", "rows", "complete"]))
            .collect::<Vec<_>>()
    });
    let actions = game
        .menu(g.side)
        .iter()
        .map(|a| view::action(g, a))
        .filter(|a| {
            // New paid windows expose additional legal pumps and the
            // authored start question before both players have passed.
            !(matches!(board["phase"].as_str(), Some("action" | "movement"))
                && a["dynamic"] == "pump"
                || early && a["earlyAnswer"] == true)
        })
        .map(|mut a| {
            // Release 183 committed the endpoints. Compare every new
            // intermediate quote with what that client displayed before
            // comparing the original, unchanged menu digest.
            if let Some(review) = a.get_mut("serverInstall")
                && review["zone"] == "ice"
                && let Some(full) = review["cost"].as_i64()
            {
                let site = g.server(review["server"].as_str().unwrap()).unwrap();
                let layers = site.ice.len();
                let empty = review["emptyCost"].as_i64();
                let expected = (0..=layers)
                    .map(|n| {
                        let price = (full - n as i64).max(empty.unwrap_or(0));
                        if n == layers {
                            empty.unwrap_or(price)
                        } else {
                            price
                        }
                    })
                    .collect::<Vec<_>>();
                assert_eq!(review["costsByRemoval"], json!(expected));
                review.as_object_mut().unwrap().remove("costsByRemoval");
            }
            fields(
                &a,
                &[
                    "kind",
                    "server",
                    "id",
                    "mode",
                    "answer",
                    "access",
                    "card",
                    "pickPurpose",
                    "target",
                    "abilityMode",
                    "creditCost",
                    "clickCost",
                    "sub",
                    "dynamic",
                    "breakCount",
                    "serverInstall",
                    "programInstall",
                    "programTargets",
                    "runTargets",
                    "poolAfter",
                    "breakQuote",
                    "discardCount",
                ],
            )
        })
        .collect::<Vec<_>>();
    let mut facts = json!([people[0], people[1], board, cascades, actions]);
    normalize(&mut facts);
    facts.sort_all_objects();
    trace7_archive::digest(&serde_json::to_vec(&facts).unwrap())
}

fn card(name: &str) -> Value {
    view::printed_title(trace7_rules::id(name).unwrap())
}

fn joined(message: Value, source: &str) -> Value {
    json!({"key":"@join","args":{"0":message,"1":card(source),"separator":" · "}})
}

fn switchboards(msg: &Value) -> usize {
    if msg["key"] == "@card" && msg["args"]["0"] == "Switchboard" {
        assert_eq!(
            msg["args"],
            json!({"0":"Switchboard","id":"heist_agenda_switchboard"})
        );
        return 1;
    }
    msg["args"]
        .as_object()
        .into_iter()
        .flat_map(|a| a.values())
        .map(switchboards)
        .sum()
}

// Compare structured presentation separately from the semantic digest.
// Each receipt is observed once, at the step where its event resolves.
fn receipts(seed: &str, step: usize, omni: &Value) {
    let lines = omni["logMessages"].as_array().into_iter().flatten();
    let messages = lines.map(|line| &line["message"]).collect::<Vec<_>>();
    let observations = messages
        .iter()
        .map(|message| switchboards(message))
        .sum::<usize>();
    assert_eq!(
        observations,
        usize::from(matches!((seed, step), ("oracle-4", 7 | 19 | 20))),
        "{seed}/{step}: {messages:?}"
    );
    let (source, caption) = match (seed, step) {
        ("oracle-2", 35) | ("oracle-1", 38) => {
            let print = if seed == "oracle-2" {
                "marjanah"
            } else {
                "mayfly"
            };
            (
                "mutual_favor",
                json!({"key":"Runner reveals {card}","args":{"card":card(print)}}),
            )
        }
        ("oracle-2", 50) | ("oracle-1", 71) => {
            let print = if seed == "oracle-2" {
                "diviner"
            } else {
                "ping"
            };
            (
                "send_a_message",
                json!({"key":"Corp rezzes {card} for {credits}","args":{"card":card(print),"credits":{"key":"{n} credits","args":{"n":0}}}}),
            )
        }
        ("oracle-4", 164) => (
            "docklands_pass",
            json!({"key":"Runner gains {n} extra access","args":{"n":1}}),
        ),
        _ => return,
    };
    let expected = joined(caption, source);
    let mut matching = omni["logMessages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["message"] == expected);
    let receipt = matching
        .next()
        .unwrap_or_else(|| panic!("{seed}/{step}: {messages:?}"));
    assert!(
        matching.next().is_none(),
        "{seed}/{step}: duplicate caption"
    );
    assert_eq!(receipt["cause"]["kind"], "card");
    assert_eq!(receipt["cause"]["id"], source);
    let event_kind = match source {
        "mutual_favor" => "reveal",
        "send_a_message" => "effect",
        _ => return, // The allowance has a separate caption and no board event.
    };
    let event = omni["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == event_kind && e["cause"]["id"] == source)
        .unwrap();
    assert_eq!(receipt["cause"], event["cause"]);
    assert_eq!(receipt["action"], event["action"]);
}

fn check(index: usize) {
    static HISTORIES: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../live/tests/recovery/prior.json");
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    });
    let sample = &HISTORIES[index];
    let seed = sample["match"]["seed"].as_str().unwrap();
    let mut t = Table::new(smart_opening(opening_game(sample, sample)));
    let mut parent = None;
    let mut actor = Corp;
    let mut kind = "opening";
    let mut slots = Slots::capture(&t.game);
    let mut count = 0;
    let mut event_count = 0;
    let mut journal = journal::Journal::default();
    for (step, line) in sample["lines"].as_array().unwrap().iter().enumerate() {
        let context = format!("{seed}/{step}");
        let formats = t.game.trusted_game().formats.clone();
        let at = Binding {
            key: &[97; 32],
            id: seed,
            seed,
            formats: formats.each_ref().map(String::as_str),
            step: step as u32,
        };
        journal.record(&t.game);
        parent = Some(t.checkpoint(at, parent.as_ref(), &slots, actor, kind));
        let g = t.game.trusted_game();
        assert_eq!(g.winner, None, "{context}");
        assert_eq!(g.side.name(), line[0], "{context}");
        for (i, p) in [&g.corp, &g.runner].into_iter().enumerate() {
            assert_eq!(
                json!([
                    p.credits,
                    p.clicks,
                    p.points,
                    p.hand.len(),
                    p.deck.len(),
                    p.discard.len()
                ]),
                line[i + 1],
                "{context}"
            );
        }
        let omni = t.frames.last().unwrap().view("omni");
        receipts(seed, step, &omni);
        assert_eq!(
            line[4],
            semantic_digest(&t.game),
            "{context}: physical state and menu"
        );
        assert_eq!(
            line[5],
            journal.capture(&omni, &line[4]),
            "{context}: historical event graph"
        );
        count += omni["logMessages"].as_array().map_or(0, Vec::len);
        event_count += omni["events"].as_array().unwrap().len();
        assert_eq!(omni["logCount"], count, "{context}");
        assert_eq!(omni["eventCount"], event_count, "{context}");
        if (seed, step) == ("oracle-1", 70) {
            // A stolen agenda can interrupt access while the Corp chooses
            // an ICE to rez. The Runner still has one meaningful access,
            // with the other four cards deferred until the final pass.
            assert_eq!(g.side, Corp);
            assert_eq!(
                t.game.view(Runner).unwrap()["accessing"],
                json!({"id":"send_a_message","from":"archives","index":1,"total":1})
            );
        }
        kind = line[3]["kind"].as_str().unwrap();
        actor = g.side;
        slots = Slots::capture(&t.game);
        choose(&mut t.game, &line[3], &context);
    }
    let g = t.game.trusted_game();
    assert_eq!(sample["invocations"], journal.groups());
    assert_eq!(g.winner.unwrap().name(), sample["winner"]);
    assert_eq!(g.reason.as_deref().unwrap(), sample["condition"]);
}

#[test]
fn starter_flatline() {
    check(0)
}
#[test]
fn mirror_flatline() {
    check(1)
}
#[test]
fn built_to_last_score() {
    check(2)
}
#[test]
fn warehouse_bonus() {
    check(3)
}
