//! tests/server/frozenPositions.test.ts:105, isolated decisions and cold
//! match forks. The TypeScript oracle is pinned to the original settlement
//! digests in cases.json. Rust verifies the board, unique legal choices,
//! every sampled answer and the next question after a checkpoint round trip.
//! A cold path must also reach its next action phase or victory.
use super::{
    CASES, FIXTURES, Game, ManualMatch, Side, Value, history, id, json, reload, settle, view,
};
use std::collections::HashMap;
use trace7_archive::digest;

use trace7_rules::{Action, Phase, Piece};

type Aliases = HashMap<String, String>;

#[path = "committed.rs"]
mod committed;
#[path = "continuations.rs"]
mod continuations;
#[path = "funding.rs"]
mod funding;
#[path = "instructions.rs"]
mod instructions;
#[path = "interruptions.rs"]
mod interruptions;
#[path = "knowledge.rs"]
mod knowledge;
#[path = "replace.rs"]
mod replace;
#[path = "semantic.rs"]
mod semantic;
#[path = "snapshot.rs"]
mod snapshot;
#[path = "standalone.rs"]
mod standalone;
#[path = "synchronous.rs"]
mod synchronous;

fn material(g: &Game) -> Value {
    let pile = |zone: &[Piece]| {
        zone.iter()
            .map(|p| {
                let host = p.host.map(|u| g.piece(u).unwrap().id);
                if [p.advancement, p.credits, p.virus, p.agenda, p.power] == [0; 5]
                    && !p.rezzed
                    && host.is_none()
                {
                    json!(p.id)
                } else {
                    json!([
                        p.id,
                        p.rezzed,
                        p.advancement,
                        p.credits,
                        p.virus,
                        p.agenda,
                        p.power,
                        host
                    ])
                }
            })
            .collect::<Vec<_>>()
    };
    let mut state = json!({
        "active":g.active,"turn":g.turn,"serial":g.serial,"cursor":g.random_index,"winner":g.winner,
        "badPub":g.bad_pub,"tags":g.runner.tags,"core":g.runner.core,"rig":pile(&g.rig),
        "run":g.run.as_ref().filter(|r| !r.off_run()).map(|r|(&r.server,r.position,r.credits)),
        "servers":g.servers.iter().map(|s|(&s.id,pile(&s.ice),pile(&s.root))).collect::<Vec<_>>(),
    });
    for (seat, p) in [("runner", &g.runner), ("corp", &g.corp)] {
        state[seat] = json!([p.identity.id, p.credits, p.clicks, p.points]);
        state[format!("{seat}.deck")] = digest(&serde_json::to_vec(&pile(&p.deck)).unwrap()).into();
        for (k, ps) in [
            ("hand", &p.hand),
            ("discard", &p.discard),
            ("scored", &p.scored),
        ] {
            state[format!("{seat}.{k}")] = pile(ps).into();
        }
        let mut other = pile(&p.removed);
        other.extend(pile(&p.resolving));
        for held in g
            .hosted
            .iter()
            .filter(|c| c.id.card().side == p.identity.id.card().side)
        {
            other.extend(pile(std::slice::from_ref(held)));
        }
        state[format!("{seat}.other")] = other.into();
    }
    state
}

fn same(expected: &Value, actual: &Value, step: &str) {
    for (k, v) in expected.as_object().unwrap() {
        assert_eq!(v, &actual[k], "{step} {k}");
    }
}

fn orders(game: &ManualMatch, aliases: &Aliases, expected: &Value) -> Vec<usize> {
    let g = game.trusted_game();
    let bind_values = expected
        .as_array()
        .is_some_and(|rows| rows.iter().any(|o| o.get("value").is_some()));
    let check_activations = expected.as_array().is_some_and(|rows| {
        rows.iter()
            .any(|option| option.get("dynamic").is_some() || option.get("creditCost").is_some())
    });
    let actual = game
        .menu(g.side)
        .iter()
        .map(|a| {
            let mut row = view::action(g, a);
            if let Some(amount) = row["amountOffer"].get("value") {
                row["amount"] = amount.clone();
            }
            row.as_object_mut().unwrap().retain(|k, _| {
                matches!(
                    k.as_str(),
                    "kind" | "id" | "mode" | "server" | "amount" | "answer" | "card" | "access"
                ) || (check_activations && matches!(k.as_str(), "dynamic" | "creditCost"))
            });
            if bind_values && row["kind"] == "choice" {
                let fields = row.as_object_mut().unwrap();
                fields.remove("answer");
                fields.remove("mode");
                if let Action::Select(uid) = a {
                    // Historical private grip pickers used a copy key for
                    // duplicate prints only. Resolve the key locally.
                    let duplicate = expected
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|o| o["id"] == row["id"] && o.get("value").is_some());
                    if duplicate {
                        row["value"] = json!(aliases[&g.uid(*uid)]);
                    }
                } else {
                    row["value"] = semantic::value(g, aliases, a);
                }
            }
            if let Action::Select(uid) = a
                && matches!(
                    g.prompt.as_ref().map(|prompt| prompt.effect),
                    Some(trace7_rules::Effect::ReplaceBreach(
                        trace7_rules::cards::selection::Instead::TrashTopRd(_)
                    ))
                )
                && row["kind"] == "select"
                && row.get("card").is_none()
                && let Some(piece) = g.corp.deck.iter().find(|p| p.uid == *uid)
                && expected
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|o| o.get("card").is_some() && o.get("id").is_none())
            {
                // The old R&D selector used the unknown physical handle.
                // Look up the print for the actor, but match each duplicate
                // by the original handle rather than the rendered title.
                assert_eq!(row["id"], piece.id.name());
                row.as_object_mut().unwrap().remove("id");
                row["card"] = json!(g.uid(*uid));
            }
            if let Some(card) = row["card"].as_str().and_then(|name| aliases.get(name)) {
                row["card"] = card.clone().into();
            }
            row
        })
        .collect::<Vec<_>>();
    if let Some(digest_names) = expected.get("names") {
        // Large card-name menus need only one canonical digest. Every
        // selected print must still map to exactly one native button.
        let mut names = actual
            .iter()
            .enumerate()
            .map(|(index, option)| {
                let name = option["id"].as_str().unwrap();
                assert_eq!(*option, json!({"kind":"choice","id":name}));
                (name, index)
            })
            .collect::<Vec<_>>();
        names.sort_unstable();
        assert!(names.windows(2).all(|pair| pair[0].0 != pair[1].0));
        let (ids, indices): (Vec<_>, Vec<_>) = names.into_iter().unzip();
        assert_eq!(digest_names, &digest(&serde_json::to_vec(&ids).unwrap()));
        return indices;
    }
    let mut indices = Vec::new();
    for option in expected.as_array().unwrap() {
        let hits = actual
            .iter()
            .enumerate()
            .filter_map(|(i, row)| (row == option).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(hits.len(), 1, "expected {option}, got {}", json!(actual));
        assert!(!indices.contains(&hits[0]));
        indices.push(hits[0]);
    }
    assert_eq!(
        indices.len(),
        actual.len(),
        "unexpected menu: {}",
        json!(actual)
    );
    indices
}

fn check(record: &Value) {
    let index = record["index"].as_u64().unwrap() as usize;
    let case = &CASES[index];
    eprintln!(
        "frozen position {index} {} from {}",
        case["ids"][0], case["source"]
    );
    assert_eq!(case["ids"][0], record["owner"]);
    assert_eq!(case["expected"]["before"], record["before"]);

    let fixture = &FIXTURES[index];
    let seed = fixture["match"]["seed"].as_str().unwrap();
    let history = history(fixture["frames"].as_array().unwrap());
    let (mut g, aliases, names) = snapshot::read(index, fixture, history.head().unwrap());
    let mut before = material(&g);
    if let Some(encounter) = record
        .get("encounter")
        .or_else(|| record.get("standalone"))
        .or_else(|| record.get("route"))
    {
        before["run"] = encounter["run"].clone();
    }
    let mut rows = before.as_object().unwrap().iter().collect::<Vec<_>>();
    rows.sort_by_key(|row| row.0);
    assert_eq!(
        record["material"],
        digest(&serde_json::to_vec(&rows).unwrap()),
        "initial snapshot"
    );
    for (key, side, seat, player) in [
        ("points", Side::Corp, "corp", &mut g.corp),
        ("runnerPoints", Side::Runner, "runner", &mut g.runner),
    ] {
        let Some(points) = record.get(key) else {
            continue;
        };
        // Convert the unrefreshed cached score only after authenticating
        // the initial material, and check it against the TS scoring rules.
        player.points = player
            .scored
            .iter()
            .map(|p| p.score_points(side).unwrap())
            .sum();
        assert_eq!(points, player.points);
        before[seat][3] = points.clone();
    }
    let encounter_trigger = case["ids"][1] == "@trigger" && record.get("route").is_some();
    let mut game = if record.get("stage").is_some() {
        instructions::resume(g, seed, history.head().unwrap(), record)
    } else if let Some(encounter) = record.get("encounter") {
        interruptions::encounter(g, encounter, &aliases)
    } else if record.get("standalone").is_some() {
        standalone::fire(g, history.head().unwrap())
    } else if case["ids"][1] == "@encounter" {
        interruptions::encounter(g, &record["route"], &aliases)
    } else if encounter_trigger {
        continuations::encounter_trigger(g, record, &aliases)
    } else if record.get("route").is_some() {
        continuations::through_run(g, record, &aliases)
    } else if case["ids"][1] == "@play" && case["ids"][2] == "@trigger" {
        continuations::exposure(g, history.head().unwrap())
    } else if case["ids"][1] == "@rez" {
        continuations::rez(g, history.head().unwrap())
    } else if case["ids"][1] == "@turn-start" || case["ids"][1] == "@turn-end" {
        continuations::turn(g, history.head().unwrap())
    } else if case["ids"][1] == "@access-card" {
        continuations::access(g, history.head().unwrap())
    } else if case["ids"][1] == "@damage" {
        standalone::prevent(g, history.head().unwrap())
    } else if case["ids"] == json!([record["owner"], "@play"]) {
        reopen(g, record, history.head().unwrap())
    } else {
        interruptions::resume(g, history.head().unwrap())
    };
    if record["manual"] == true {
        // Match the isolated generator's first yield, before any forced
        // selection. Verify this policy survives the opening checkpoint.
        game.set_priority([true; 2], false, false);
    }
    same(&before, &material(game.trusted_game()), "before");
    assert_eq!(record["actor"], json!(game.trusted_game().side));
    let key = format!("play-{index}");
    let (cold, parent) = reload(&game, seed, &key, 0, None);
    let menu = orders(&cold, &aliases, &record["actions"]);
    let answer_sets = &case["expected"]["answers"];
    if let Some(answers) = record["answers"].as_array() {
        assert_eq!(answers.len(), answer_sets.as_object().unwrap().len());
        let mut seen = std::collections::HashSet::new();
        for fork in answers {
            let rank = fork["rank"].to_string();
            assert!(seen.insert(rank.clone()));
            assert_eq!(fork["receipt"], answer_sets[rank]);
            let child = branch(cold.clone(), &menu, fork);
            if let Some(stop) = fork.get("stop") {
                let mut outcomes = child
                    .trusted_game()
                    .activity()
                    .events
                    .iter()
                    .filter_map(|e| {
                        if let trace7_rules::Occurrence::RunEnded {
                            successful,
                            stopped,
                            ice_ahead,
                            ..
                        } = &e.fact
                        {
                            assert!(!successful);
                            let (server, cause) = stopped.as_ref().expect("reported stop");
                            Some(json!([server, cause.name(), ice_ahead]))
                        } else {
                            None
                        }
                    });
                assert_eq!(stop, &outcomes.next().unwrap_or(Value::Null));
                assert!(outcomes.next().is_none(), "duplicate termination");
            }
            let (restored, _) = reload(&child, seed, &key, 1, Some(&parent));
            if let Some(fact) = fork.get("fact") {
                let uid = names
                    .iter()
                    .position(|name| name == &record["stage"]["source"])
                    .unwrap() as u32;
                checkpoint_fact(restored.trusted_game(), &names, uid, fact);
            }
            verify_answer(
                &restored,
                &before,
                fork,
                &names,
                record.get("standalone").is_some() || encounter_trigger,
            );
        }
    } else {
        let paths = record["paths"].as_array().unwrap();
        assert_eq!(paths.len(), answer_sets.as_array().unwrap().len());
        for (n, path) in paths.iter().enumerate() {
            let mut game = cold.clone();
            let mut parent = parent.clone();
            let mut options = menu.clone();
            let mut expected = before.clone();
            assert_eq!(
                path.as_array().unwrap().len(),
                answer_sets[n].as_array().unwrap().len()
            );
            for (j, fork) in path.as_array().unwrap().iter().enumerate() {
                assert_eq!(fork["token"], fixture["paths"][n][j]);
                assert_eq!(fork["receipt"], answer_sets[n][j]);
                let prior = game.trusted_game().run.as_ref();
                let forced = prior.filter(|r| r.forced_encounter()).and_then(|r| r.ice);
                let child = branch(game, &options, fork);
                let (restored, frame) = reload(&child, seed, &key, j as u32 + 1, Some(&parent));
                // A temporary encounter can span a trace. The breach resumes
                // with its original access copy and no dangling ice reference.
                if let Some(ice) = forced
                    && let Some(r) = restored.trusted_game().run.as_ref()
                    && !r.forced_encounter()
                    && restored.trusted_game().piece(ice).is_none()
                {
                    assert_ne!(r.last_encountered, Some(ice));
                    assert_ne!(r.ice, Some(ice));
                }
                options = verify_answer(&restored, &expected, fork, &names, false);
                expected = material(restored.trusted_game());
                parent = frame;
                game = restored;
            }
            assert!(matches!(
                game.trusted_game().phase,
                Phase::Action | Phase::Finished
            ));
        }
    }
}

// The fixture was captured after paying for the play. Undo exactly that
// payment, then let the ordinary play command populate the native task stack.
// This is only valid for a source whose first question leaves the same state.
fn reopen(mut g: Game, record: &Value, pos: &trace7_archive::Position) -> ManualMatch {
    let source = id(record["owner"].as_str().unwrap().split('/').next().unwrap()).unwrap();
    let side = source.card().side;
    let cp = trace7_live::Checkpoint::load(pos).unwrap();
    let played = cp.runtime.resolution.active.first().unwrap();
    let uid = continuations::physical_copy(&cp, played.progress.get("p").unwrap());
    assert_eq!(g.piece(uid).unwrap().id, source);
    // A play cost can remove the physical source before its first prompt.
    // Put that copy alone back through ordinary play to regenerate the cost.
    let p = g.player_mut(side);
    if let Some(i) = p.removed.iter().position(|card| card.uid == uid) {
        assert!(record.get("completed").is_none());
        p.resolving.push(p.removed.remove(i));
    }
    let pos = p
        .resolving
        .iter()
        .position(|p| p.uid == uid)
        .expect("missing source");
    // An isolated answer can complete its printed instruction while the
    // enclosing play is still resolving. Stage the remaining instructions
    // on that exact copy. Do not replay payment or finish the outer play.
    if let Some(at) = record["completed"].as_u64() {
        let uid = g.player(side).resolving[pos].uid;
        let def = trace7_rules::definition(source).unwrap();
        let effects = &def.play[at as usize..];
        assert!(!effects.is_empty());
        g.effects(side, uid, effects).unwrap();
        g.phase = Phase::Response;
        g.passed = true;
        let mut game = ManualMatch::opened(g);
        let action = game
            .menu(side)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        game.apply(side, game.revision(), action).unwrap();
        game.set_priority([false; 2], false, false);
        game.set_smart(true, [true; 2]);
        return game;
    }
    replay_play(g, side, pos)
}

fn replay_play(mut g: Game, side: Side, pos: usize) -> ManualMatch {
    let mut card = g.player_mut(side).resolving.remove(pos);
    let source = card.id;
    card.faceup = false;
    card.credits = 0;
    let uid = card.uid;
    let cost = if side == Side::Runner {
        g.runner_hand_cost(source)
    } else {
        g.operation_cost(source)
    };
    let clicks = g.play_clicks(source);
    let p = g.player_mut(side);
    p.hand.push(card);
    p.clicks += clicks;
    p.credits += cost;
    g.manual_windows = [true; 2];
    let mut game = ManualMatch::opened(g);
    let play = game
        .menu(side)
        .iter()
        .position(|a| a == &Action::Play { uid, cost })
        .expect("unavailable play");
    game.apply(side, game.revision(), play).unwrap();
    game.set_priority([false; 2], false, false);
    game.set_smart(true, [true; 2]);
    game
}

fn branch(mut child: ManualMatch, menu: &[usize], fork: &Value) -> ManualMatch {
    child.begin_recording();
    let actor = child.trusted_game().side;
    let chosen = menu[fork["pick"].as_u64().unwrap() as usize];
    child.apply(actor, child.revision(), chosen).unwrap();
    if !fork["next"].is_null() {
        settle(&mut child);
    }
    child
}

/// Additional consequences not visible in the pile and balance digest.
fn checkpoint_fact(g: &Game, names: &[String], source: u32, fact: &Value) {
    use trace7_rules::{cards::ice::RowLabel, run::live_subroutines};
    let source = g.piece(source).unwrap();
    let run = || g.run.as_ref().expect("run in progress");
    for (key, expected) in fact.as_object().unwrap() {
        let actual = match key.as_str() {
            "used" => json!(source.used == Some(g.serial)),
            "painted" => {
                let state=json!(&g.runner_state);
                json!(state["painted"].as_array().unwrap().iter().map(|row|{
                    let name=&names[row[0].as_u64().unwrap() as usize];
                    let subtype=match row[1].as_str().unwrap(){
                        "Barrier"=>"barrier","Sentry"=>"sentry","CodeGate"=>"code gate",_=>panic!("unexpected paint subtype")
                    };
                    json!([name,subtype])
                }).collect::<Vec<_>>())
            }
            "strengths" => {
                let state=json!(run());
                json!(state["breaks"]["bonuses"].as_array().unwrap().iter().map(|row|{
                    json!([names[row[0].as_u64().unwrap() as usize],row[1]])
                }).collect::<Vec<_>>())
            }
            "prohibited" => {
                let saved=json!(g);
                json!(saved["blocked_breaks"].as_array().expect("restricted class").iter().map(|class| match class.as_str().unwrap(){
                    "Barrier"=>"barrier","Sentry"=>"sentry","CodeGate"=>"code gate",_=>panic!("invalid blocked subtype")
                }).collect::<Vec<_>>())
            }
            "designated"=>json!(g.runner_state.chosen_breach.iter().filter(|(uid,_,serial)|*uid==source.uid && *serial==g.serial).map(|(_,server,_)|server).collect::<Vec<_>>()),
            "rd_position" => {
                let target = names.iter().position(|uid| uid == expected[0].as_str().unwrap()).unwrap();
                let index = g.corp.deck.iter().position(|p| p.uid == target as u32).unwrap();
                json!([names[target], index])
            }
            "run_targets" => {
                let state = json!(g.runner_state);
                let assigned = state["run_targets"].as_array().into_iter().flatten()
                    .filter(|pair| pair[0] == source.uid).map(|pair| &pair[1]).collect::<Vec<_>>();
                json!(assigned)
            }
            "defenders"=>json!(g.servers.iter().map(|site|(&site.id, site.ice.iter().map(|p|&names[p.uid as usize]).collect::<Vec<_>>())).collect::<Vec<_>>()),
            "prevented" => json!(run())["encounter_prevented"].clone(),
            "recurring" => json!(g.runner.identity.credits),
            "handPenalty" => json!(g.runner_state)["next_turn_hand_penalty"].clone(),
            "prediction" => {
                let saved = json!(run());
                if let Some(list) = saved["predictions"].as_array() {
                    assert_eq!(list.len(),1);
                    assert_eq!(list[0][0],source.uid);
                    list[0][1].clone()
                } else { json!(-1) }
            }
            "ice" => json!(g.server(&run().server).unwrap().ice.iter().map(|p|&names[p.uid as usize]).collect::<Vec<_>>()),
            "borrowed" => json!(live_subroutines(g,source).filter(|r| matches!(r.label,RowLabel::Borrowed(_))).count()),
            "types" => {
                let types=expected.as_array().unwrap();
                assert!(!types.is_empty());
                for t in types { assert!(g.ice_has_type(source,t.as_str().unwrap())); }
                continue;
            }
            "grants" => json!(g.servers.iter().flat_map(|s|&s.ice).flat_map(|ice| {
                live_subroutines(g,ice).filter(|row| matches!(row.label,RowLabel::GrantedBy(id,_) if id==source.id))
                    .map(|_| &names[ice.uid as usize])
            }).collect::<Vec<_>>()),
            _ => panic!("unknown checkpoint fact {key}"),
        };
        assert_eq!(expected, &actual, "{key} for {}", source.id.name());
    }
}

fn verify_answer(
    child: &ManualMatch,
    before: &Value,
    fork: &Value,
    names: &[String],
    standalone: bool,
) -> Vec<usize> {
    let mut expected = before.clone();
    expected
        .as_object_mut()
        .unwrap()
        .extend(fork["delta"].as_object().unwrap().clone());
    let end = child.trusted_game();
    let aliases = &snapshot::current_aliases(end, names);
    same(&expected, &material(end), "after");
    if let Some(forfeited) = fork.get("forfeited") {
        let removed = end
            .corp
            .removed
            .iter()
            .map(|p| &aliases[&end.handle(p)])
            .collect::<Vec<_>>();
        assert_eq!(*forfeited, json!(removed));
    }
    if let Some(mark) = fork["mark"].as_str() {
        let target = end
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .chain(&end.rig)
            .find(|p| aliases.get(&end.handle(p)).map(String::as_str) == fork["target"].as_str())
            .expect("marked copy");
        let saved = serde_json::to_value(&end.runner_state).unwrap();
        match mark {
            "turn_strength" => assert_eq!(saved[mark], json!([[target.uid, 2]])),
            "extra_rez" => assert_eq!(saved[mark], json!([[target.uid, end.serial, 2]])),
            "designated" => assert_eq!(
                end.runner_state.designated,
                [(target.uid, fork["server"].as_str().unwrap().into())]
            ),
            "disabled" => {
                for program in &end.rig {
                    assert_eq!(
                        end.program_restriction(program).is_some(),
                        program.uid == target.uid
                    );
                }
            }
            "rez_observers" => {
                let source = end
                    .runner
                    .discard
                    .iter()
                    .find(|p| {
                        aliases.get(&end.handle(p)).map(String::as_str) == fork["source"].as_str()
                    })
                    .expect("delayed source");
                assert_eq!(saved[mark], json!([[source.uid, target.uid]]));
            }
            _ => assert_eq!(saved[mark], json!([target.uid])),
        }
    }
    if let Some(info) = fork.get("information") {
        assert_eq!(&knowledge::information(end, aliases), info, "knowledge");
    }
    if let Some(next) = fork["next"].as_array() {
        assert_eq!(json!([end.side, end.phase_name()]), json!(&next[..2]));
        if next[2].is_null() {
            Vec::new()
        } else {
            orders(child, aliases, &next[2])
        }
    } else if let Some(target) = fork["redirect"].as_str() {
        // A redirect continues with the outer ice. No encounter status
        // from the old visit may carry over.
        let r = end.run.as_ref().unwrap();
        assert_eq!(end.phase, Phase::Run);
        assert_eq!(r.phase, trace7_rules::run::Window::ApproachIce);
        assert!(r.subs.is_empty());
        let ice = end.piece(r.ice.unwrap()).unwrap();
        assert_eq!(aliases[&end.handle(ice)], target);
        Vec::new()
    } else {
        assert!(
            matches!(
                end.phase,
                Phase::Action | Phase::Response | Phase::End | Phase::Finished
            ) || (standalone
                && end.phase == Phase::Run
                && end
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == trace7_rules::run::Window::EncounterIce)),
            "unsettled {:?} {:?}",
            end.phase,
            end.run.as_ref().map(|r| r.phase)
        );
        Vec::new()
    }
}

fn verify_group(data: &str, expected: usize) {
    let records: Vec<Value> = serde_json::from_str(data).unwrap();
    assert_eq!(records.len(), expected);
    let mut seen = std::collections::HashSet::new();
    for record in records {
        assert!(seen.insert(record["index"].as_u64().unwrap()));
        check(&record);
    }
}

#[test]
fn isolated_plays() {
    verify_group(include_str!("isolated.json"), 101);
}
#[test]
fn cold_plays() {
    verify_group(include_str!("plays.json"), 26);
}

#[test]
fn interrupted_choices() {
    verify_group(include_str!("additional.json"), 126);
}

#[test]
fn encounter_forks() {
    verify_group(include_str!("encounters.json"), 41);
}

#[test]
fn standalone_instructions() {
    verify_group(include_str!("standalone.json"), 53);
}

#[test]
fn continuation_points() {
    verify_group(include_str!("continuations.json"), 56);
}

#[test]
fn paid_continuations() {
    verify_group(include_str!("decisions.json"), 8);
}

// tests/server/frozenPositions.test.ts:105. Current timing keeps the
// original actions but adds the expiring Cleaver pump at an open stop.
#[test]
fn movement_after_paid_runs() {
    verify_group(include_str!("movement.json"), 7);
}

#[test]
fn semantic_choices() {
    verify_group(include_str!("semantic.json"), 40);
}

#[test]
fn required_follow_up_targets() {
    verify_group(include_str!("pending.json"), 2);
}

#[test]
fn nested_exposure_and_encounter() {
    verify_group(include_str!("triggered.json"), 2);
}

#[test]
fn interrupted_rez_payments() {
    verify_group(include_str!("rez-payments.json"), 10);
}

#[test]
fn pending_printed_instructions() {
    verify_group(include_str!("staged.json"), 122);
}

#[test]
fn physical_copy_references() {
    verify_group(include_str!("physical.json"), 17);
}

#[test]
fn chosen_servers_and_temporary_modifiers() {
    verify_group(include_str!("designations.json"), 5);
}

#[test]
fn breach_reactions_and_nested_choices() {
    verify_group(include_str!("responses.json"), 41);
}

#[test]
fn nested_route_selections() {
    verify_group(include_str!("nested.json"), 20);
}

#[test]
fn paid_or_stopped_by_ice() {
    verify_group(include_str!("stops.json"), 13);
}

#[test]
fn previously_paid_traces_and_psi() {
    verify_group(include_str!("contests.json"), 22);
}

#[test]
fn resolving_play_owner() {
    verify_group(include_str!("closing.json"), 8);
}

#[test]
fn source_and_subject() {
    verify_group(include_str!("subjects.json"), 19);
}

#[test]
fn encounter_flags_and_borrowed_rows() {
    verify_group(include_str!("run-facts.json"), 6);
}

#[test]
fn successive_choices() {
    verify_group(include_str!("successive.json"), 21);
}

#[test]
fn restore_parent_run_after_interrupt() {
    verify_group(include_str!("in-run.json"), 33);
}

#[test]
fn resume_committed_play_and_turn_tasks() {
    verify_group(include_str!("suspended.json"), 18);
}

#[test]
fn pinned_naming_and_physical_target_recovery() {
    verify_group(include_str!("pinned.json"), 12);
}

#[test]
fn score_area_swaps_forfeits_and_triggered_choices() {
    verify_group(include_str!("scored.json"), 17);
}

#[test]
fn finish_the_active_play_after_a_nested_ability_or_destination() {
    verify_group(include_str!("unwinding.json"), 23);
}

#[test]
fn resume_access_reactions_and_parent_windows() {
    verify_group(include_str!("replies.json"), 25);
}

#[test]
fn distinguish_paid_break_and_pump() {
    verify_group(include_str!("activations.json"), 5);
}

#[test]
fn recover_prepaid_quotas_and_ice_destinations() {
    verify_group(include_str!("charges.json"), 10);
}

#[test]
fn resume_prevention_during_damage_access_and_tag_attempts() {
    verify_group(include_str!("protection.json"), 11);
}

#[test]
fn continue_saved_simultaneous_reactions() {
    verify_group(include_str!("simultaneous.json"), 20);
}

#[test]
fn resume_paid_runs_at_redirection_replacement_and_follow_up() {
    verify_group(include_str!("run-questions.json"), 19);
}

#[test]
fn continue_after_the_saved_target_bid_or_purchase() {
    verify_group(include_str!("routed.json"), 22);
}

#[test]
fn declarations_current_bids_and_required_archives_targets() {
    verify_group(include_str!("declarations.json"), 13);
}

#[test]
fn retain_encounter_triggers_bids_and_breaker_offers() {
    verify_group(include_str!("resumed-encounters.json"), 5);
}

#[test]
fn restore_the_public_server_and_type_before_target_selection() {
    verify_group(include_str!("bound-choices.json"), 3);
}

#[test]
fn funding_account_splits_after_access_activation_and_install() {
    verify_group(include_str!("funding.json"), 9);
}
