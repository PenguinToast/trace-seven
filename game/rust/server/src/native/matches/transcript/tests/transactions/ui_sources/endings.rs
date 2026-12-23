//! End-of-game evidence and attribution after every intermediate choice
//! has passed through authenticated persistence and observer projection.
use super::*;

fn last(t: &Table, seat: &str, kind: &str) -> Value {
    events(t, seat, kind)
        .pop()
        .unwrap_or_else(|| panic!("missing {kind} for {seat}"))
}

fn counter(t: &Table, seat: &str, uid: &Value, amount: i64) -> Value {
    t.frames
        .iter()
        .rev()
        .find_map(|frame| {
            frame.view(seat)["boardReceipts"]
                .as_array()?
                .iter()
                .find(|row| {
                    row["kind"] == "counter" && row["uid"] == *uid && row["amount"] == amount
                })
                .cloned()
        })
        .unwrap_or_else(|| panic!("missing {amount} counter receipt for {seat}"))
}

#[test]
fn an_exhausted_draw_preserves_the_last_card_without_exposing_rd() {
    let t = table(
        "corp",
        json!({"deck":["hedge_fund","hedge_fund"]}),
        json!({}),
        json!([]),
    );
    let mut g = t.game.trusted_game().clone();
    g.draw(Corp, 1).unwrap();
    assert!(view::view(&g, Runner, &[])["failedDraw"].is_null());
    g.draw(Corp, 2).unwrap();
    let v = view::view(&g, Runner, &[]);
    assert_eq!(v["reason"], "R&D exhausted");
    assert_eq!(v["failedDraw"], 2);
    assert_eq!(v["corp"]["deck"], 1);
    assert!(v["corp"].get("deckOrder").is_none());
}

#[test]
fn lethal_score_reactions_report_the_resolving_copy_and_grip_at_the_hit() {
    for tagged in [true, false] {
        let mut root = vec![json!({"id":"orbital_superiority","counters":{"advancement":5}})];
        if !tagged {
            root.push(json!({"id":"djupstad_grid","rezzed":true}));
        }
        let mut t = table(
            "corp",
            json!({}),
            json!({"tags":if tagged {2}else{0},
            "hand": if tagged{vec!["diesel","cleaver"]}else{vec![]}}),
            json!([{"id":"remote1","root":root}]),
        );
        let agenda = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
        t.step(Action::Score(agenda));
        if !t.game.trusted_game().is_finished() {
            choose_card(&mut t, agenda);
        }
        let expected = if tagged {
            json!({"kind":"damage","source":"orbital_superiority","type":"meat","amount":4,"grip":2,"tags":2})
        } else {
            json!({"kind":"damage","source":"djupstad_grid","type":"core","amount":1,"grip":0,"tags":1})
        };
        for seat in AUDIENCES {
            let v = t.frames.last().unwrap().view(seat);
            assert_eq!(v["reason"], "Flatline", "{seat}");
            assert_eq!(v["flatline"], expected, "{seat}");
            assert_eq!(last(&t, seat, "damage")["source"], expected["source"]);
        }
    }
}

#[test]
fn interrupted_access_retains_the_advancement_formula_and_net_damage_after_prevention() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"hand":["sure_gamble","diesel"]}),
        json!([{"id":"remote1","root":[{"id":"urtica_cipher","counters":{"advancement":2}}]},
            {"id":"remote2","root":[{"id":"prana_condenser","rezzed":true}]}]),
    );
    t.step(Action::Run("remote1".into()));
    t.step(Action::Answer(true));
    let v = t.frames.last().unwrap().view("runner");
    assert_eq!(
        v["flatline"],
        json!({"kind":"damage","source":"urtica_cipher","type":"net","amount":3,"grip":2,"tags":0})
    );
    let hit = last(&t, "runner", "damage");
    assert_eq!(
        hit["formula"],
        json!({"base":2,"bonus":2,"reason":"advancement"})
    );
    assert_eq!(hit["amount"], 3);
    assert!(
        t.lines("runner")
            .iter()
            .any(|l| l.contains("3 net damage") && l.contains("Urtica Cipher"))
    );
}

#[test]
fn a_private_lethal_hit_links_to_the_public_loss_without_disclosing_the_operation() {
    let t = super::damage::hits(&["diesel"; 5], false, |g| {
        vec![(g.corp.hand[0].uid, DamageType::Net, 6)]
    });
    for seat in AUDIENCES {
        let v = t.frames.last().unwrap().view(seat);
        let hit = last(&t, seat, "damage");
        let known = matches!(seat, "corp" | "omni");
        assert_eq!(
            v["flatline"]["source"].as_str(),
            known.then_some("neurospike")
        );
        assert_eq!(hit["source"], v["flatline"]["source"]);
        assert!(hit["eventId"].is_string());
        let cause = json!({"kind":"event","event":hit["eventId"]});
        assert_eq!(v["resultCause"], cause);
        assert_eq!(
            v["logMessages"].as_array().unwrap().last().unwrap()["cause"],
            cause
        );
        if !known {
            assert!(
                !v["logMessages"]
                    .to_string()
                    .to_lowercase()
                    .contains("neurospike")
            );
            assert!(t.lines(seat).iter().all(|l| !l.contains("Neurospike")));
        }
    }
}

#[test]
fn a_restored_prevention_links_the_counter_to_the_ability_and_damage_to_the_play() {
    let mut t = table(
        "corp",
        json!({"hand":["neurospike"]}),
        json!({"hand":["diesel","cleaver"]}),
        json!([{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]},
            {"id":"remote2","root":[{"id":"prana_condenser","rezzed":true}]}]),
    );
    t.choose(|a| matches!(a, Action::Score(_)));
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(Action::Answer(true));
    for seat in AUDIENCES {
        let play = last(&t, seat, "play");
        let prevention = last(&t, seat, "prevent");
        let receipt = counter(&t, seat, &prevention["uid"], 1);
        assert_eq!(receipt["action"]["kind"], "ability");
        assert_eq!(receipt["action"]["id"], "prana_condenser");
        assert_eq!(receipt["action"]["uid"], prevention["uid"]);
        assert_eq!(prevention["action"], receipt["action"]);
        let hit = last(&t, seat, "damage");
        assert_eq!(hit["amount"], 1);
        assert!(hit.get("sourceUid").is_none());
        assert_eq!(play["action"]["kind"], "play");
        assert_eq!(play["action"]["id"], "neurospike");
        assert_eq!(play["action"]["uid"], play["uid"]);
        assert_eq!(hit["action"], play["action"]);
    }
}

#[test]
fn exhausting_a_shield_spends_then_trashes_then_prevents_in_one_activation() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"rig":[{"id":"airbladex_jsrf_ed","counters":{"power":1}}]}),
        json!([{"id":"rd","ice":[{"id":"tithe","rezzed":true}]}]),
    );
    let uid = t.game.trusted_game().handle(&t.game.trusted_game().rig[0]);
    t.step(Action::Run("rd".into()));
    t.step(Action::Prevent(1));
    for seat in AUDIENCES {
        let spent = counter(&t, seat, &json!(uid), -1);
        let trash = last(&t, seat, "trash");
        let prevent = last(&t, seat, "prevent");
        assert_eq!(trash["uid"], uid);
        assert_eq!(prevent["uid"], uid);
        let [spend, leave, shield] =
            [&spent, &trash, &prevent].map(|row| row["at"].as_u64().unwrap());
        assert!(spend < leave && leave < shield);
        assert_eq!(spent["action"]["kind"], "ability");
        assert_eq!(spent["action"]["id"], "airbladex_jsrf_ed");
        assert_eq!(spent["action"]["uid"], uid);
        assert_eq!(trash["action"], spent["action"]);
        assert_eq!(prevent["action"], spent["action"]);
        assert!(events(&t, seat, "damage").is_empty());
    }
}

#[test]
fn a_trash_cost_keeps_only_the_public_activation_and_never_an_hq_handle() {
    for expend in [false, true] {
        let name = if expend {
            "angelique_garza_correa"
        } else {
            "prana_condenser"
        };
        let mut servers = vec![
            json!({"id":"remote1","root":[{"id":"send_a_message","counters":{"advancement":5}}]}),
        ];
        if !expend {
            servers.push(
                json!({"id":"remote2","root":[{"id":name,"rezzed":true,"counters":{"power":2}}]}),
            );
        }
        let mut t = table(
            "corp",
            json!({"hand":if expend{vec![name,name]}else{vec![name]}}),
            json!({"hand":["diesel","diesel","diesel","diesel","diesel"]}),
            json!(servers),
        );
        let g = t.game.trusted_game();
        let source = if expend {
            &g.corp.hand[0]
        } else {
            &g.server("remote2").unwrap().root[0]
        };
        let uid = source.uid;
        let handle = g.handle(source);
        let other = g.handle(g.corp.hand.last().unwrap());
        t.choose(|a| matches!(a, Action::Score(_)));
        t.choose(|a| matches!(a,Action::Ability{uid:id,..} if *id==uid));
        assert!(
            t.game
                .trusted_game()
                .corp
                .discard
                .iter()
                .any(|p| p.uid == uid)
        );
        for seat in AUDIENCES {
            let hit = last(&t, seat, "damage");
            assert_eq!(hit["source"], name);
            assert!(hit.get("sourceUid").is_none());
            if expend {
                assert!(hit.get("action").is_none(), "{seat}: {hit}");
                assert_eq!(hit["cause"], json!({"kind":"card","id":name}));
            } else {
                let trash = last(&t, seat, "trash");
                assert_eq!(trash["uid"], handle);
                assert_eq!(hit["action"]["kind"], "ability");
                assert_eq!(hit["action"]["id"], name);
                assert_eq!(hit["action"]["uid"], handle);
                assert_eq!(hit["action"], trash["action"]);
            }
            if matches!(seat, "runner" | "public") {
                let data = t.frames.last().unwrap().view(seat).to_string();
                assert!(!data.contains(&json!(other).to_string()));
                if expend {
                    assert!(!data.contains(&json!(handle).to_string()));
                }
            }
        }
    }
}

/// Replay an independently signed second path from the same deal. Table
/// also discards the in-memory game at every checkpoint on both paths.
#[test]
fn a_private_rd_question_persists_without_exposing_the_seed_or_authorizing_a_stale_answer() {
    use crate::native::{
        KEY,
        matches::{Match, board::SignedMenu, test_seats},
    };
    KEY.get_or_init(|| [42; 32]);
    const SEED: &str = "private-rd-recovery";
    let mut m: Match = serde_json::from_value(json!({
        "id":"quoted","title":"Test","seed":SEED,"at":10,
        "revision":0,"branch":0,"head":0,"score":{},"seats":test_seats()
    }))
    .unwrap();
    let opening = || {
        let mut t = Table::new(fixed_game(SEED, "starter"));
        t.smart();
        t
    };
    let mut a = opening();
    let mut b = opening();
    let first = SignedMenu::new(&m, &a.game, Corp).key(0);
    assert!(
        SignedMenu::new(&m, &a.game, Runner)
            .authorize(&first)
            .is_err()
    );
    let play = |a: &mut Table, b: &mut Table, m: &mut Match, action: Action| {
        let g = a.game.trusted_game();
        let actor = g.side;
        let i = a
            .game
            .menu(actor)
            .iter()
            .position(|x| *x == action)
            .unwrap_or_else(|| panic!("{action:?} in {:?}", a.game.menu(actor)));
        let signature = SignedMenu::new(m, &a.game, actor).key(i);
        assert!(
            SignedMenu::new(m, &a.game, actor.other())
                .authorize(&signature)
                .is_err()
        );
        let key = SignedMenu::new(m, &b.game, actor)
            .authorize(&signature)
            .unwrap();
        assert_eq!(action, b.game.menu(actor)[key]);
        let previous = g.disclosure();
        for t in [&mut *a, &mut *b] {
            let at = Binding {
                seed: SEED,
                formats: ["starter"; 2],
                ..binding(&t.game)
            };
            t.apply_in(action.clone(), at);
        }
        assert_eq!(a.last(), b.last());
        for side in [Corp, Runner] {
            assert_eq!(a.game.menu(side), b.game.menu(side));
        }
        if matches!(action, Action::Draw | Action::Credit) {
            assert_eq!(
                a.game.trusted_game().reversible_since(previous),
                action == Action::Credit
            );
        }
        m.head += 1;
        m.revision += 1;
        assert!(
            SignedMenu::new(m, &a.game, actor)
                .authorize(&signature)
                .is_err()
        );
    };
    for action in [Action::Keep, Action::Keep] {
        play(&mut a, &mut b, &mut m, action);
    }
    assert!(
        SignedMenu::new(&m, &a.game, Corp)
            .authorize(&first)
            .is_err()
    );
    for action in [
        Action::Credit,
        Action::Draw,
        Action::Credit,
        Action::EndTurn,
    ] {
        play(&mut a, &mut b, &mut m, action);
    }
    for _ in 0..8 {
        if a.game.trusted_game().side == Runner {
            break;
        }
        let action = a.game.menu(Corp).first().unwrap().clone();
        assert!(matches!(
            action,
            Action::Discard(_) | Action::Select(_) | Action::Continue
        ));
        play(&mut a, &mut b, &mut m, action);
    }
    play(&mut a, &mut b, &mut m, Action::Run("rd".into()));
    let before = a.last().each_ref().map(|v| v["logCount"].as_u64().unwrap());
    play(&mut a, &mut b, &mut m, Action::Continue);
    let [corp, runner] = a.last();
    let count = |v: &Value| v["events"].as_array().unwrap().len();
    assert_eq!(count(runner), count(corp) + 1);
    assert_eq!(
        runner["logCount"].as_u64().unwrap() - before[1],
        corp["logCount"].as_u64().unwrap() - before[0] + 1
    );
    assert_eq!(runner["phase"], "access");
    assert!(runner["focus"]["id"].is_string());
    assert!(corp.get("focus").is_none());
    assert!(
        runner["corp"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .all(|q| q.get("id").is_none())
    );
    assert!(runner["corp"].get("deckOrder").is_none());
    assert!(events(&a, "corp", "access").is_empty());
    for view in [corp, runner] {
        assert!(!view.to_string().contains(SEED));
    }
    let mut omni = a.frames.last().unwrap().view("omni");
    perspective::reveal_decks(&a.game, &mut omni);
    assert_eq!(omni["corp"]["deckOrder"][0], runner["focus"]["id"]);
    let answer = a.game.menu(Runner)[0].clone();
    play(&mut a, &mut b, &mut m, answer);
}
