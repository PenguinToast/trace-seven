//! Physical play destinations and private selections across authenticated restores.
use super::*;
use crate::native::matches::selective::restore;
use trace7_rules::{Phase, cards::selection::ProgramArea};

const READERS: [&str; 4] = ["corp", "runner", "public", "omni"];

fn position(side: &str, corp: Value, runner: Value, servers: Value, rig: Value) -> Table {
    let mut data = json!({"id":"quoted","turns":4,"target":{"kind":"points"},"side":side,"clicks":if side=="runner"{4}else{3},
        "corp":{"identity":SYNDICATE,"credits":10,"deck":["hedge_fund","hedge_fund","hedge_fund","hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":10,"deck":["sure_gamble","sure_gamble","sure_gamble"]},"servers":servers,"rig":rig});
    for (name, patch) in [("corp", corp), ("runner", runner)] {
        data[name]
            .as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
    }
    Table::position(data)
}

fn events(t: &Table, seat: &str, kind: &str) -> Vec<Value> {
    history(t, seat, "events")
        .into_iter()
        .filter(|e| e["kind"] == kind)
        .collect()
}

fn movements(t: &Table, seat: &str) -> Vec<String> {
    history(t, seat, "events")
        .iter()
        .filter_map(|e| e["kind"].as_str())
        .filter(|&k| k != "effect")
        .map(String::from)
        .collect()
}

fn activate(t: &mut Table) {
    t.choose(|a| matches!(a, Action::Ability { .. }));
}

fn select(t: &mut Table, uid: trace7_rules::Uid) {
    t.choose(|a| matches!(a,Action::Select(p)|Action::Runner(Choice::Pick(p)) if *p==uid));
}

#[test]
fn petty_cash_resolves_the_played_copy_into_archives_or_removal() {
    for zone in ["hand", "discard"] {
        let in_hq = zone == "hand";
        let corp = if in_hq {
            json!({"hand":["petty_cash","petty_cash"]})
        } else {
            json!({"hand":["petty_cash"],"discard":[{"id":"petty_cash","faceup":true}]})
        };
        let mut t = position("corp", corp, json!({}), json!([]), json!([]));
        let g = t.game.trusted_game();
        let held = g.handle(&g.corp.hand[0]);
        let raw = if in_hq {
            g.corp.hand[1].uid
        } else {
            g.corp.discard[0].uid
        };
        let (credits, clicks) = (g.corp.credits, g.corp.clicks);
        t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==raw));
        let g = t.game.trusted_game();
        let played = g.uid(raw);
        for seat in ["corp", "runner"] {
            let v = t.frames.last().unwrap().view(seat);
            assert_eq!(v["corp"]["credits"], credits + 2);
            assert_eq!(v["corp"]["clicks"], clicks - u8::from(in_hq));
            assert_eq!(movements(&t, seat), ["play", "resolve"]);
            let play = &events(&t, seat, "play")[0];
            let end = &events(&t, seat, "resolve")[0];
            let gain = events(&t, seat, "effect")
                .into_iter()
                .find(|e| e["type"] == "gain")
                .unwrap();
            assert_eq!(gain["action"], play["action"]);
            assert_eq!(play["zone"], zone);
            assert_eq!(play["uid"], played);
            assert_eq!(end["uid"], play["uid"]);
            assert_eq!(
                end["destination"],
                if in_hq { "discard" } else { "removed" }
            );
            assert_eq!(
                end["cause"],
                json!({"kind":"card","id":"petty_cash","uid":played,"playEvent":play["eventId"]})
            );
            assert_eq!(
                t.lines(seat),
                if in_hq {
                    vec!["Corp plays Petty Cash", "Corp gains 5 credits · Petty Cash"]
                } else {
                    vec![
                        "Corp spends 1 click · Petty Cash",
                        "Corp plays Petty Cash",
                        "Corp gains 5 credits · Petty Cash",
                        "Corp gains 1 click · Petty Cash",
                    ]
                }
            );
            if in_hq {
                assert_eq!(
                    v["corp"]["discard"].as_array().unwrap().last().unwrap()["uid"],
                    played
                );
            } else {
                assert_eq!(
                    v["corp"]["other"].as_array().unwrap().last().unwrap()["otherZone"],
                    "removed"
                );
            }
            if seat == "runner" {
                assert!(!v.to_string().contains(&held));
            }
        }
    }
}

fn spin(discard: Value) -> Table {
    position(
        "corp",
        json!({"discard":discard}),
        json!({}),
        json!([{"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]}]),
        json!([]),
    )
}

#[test]
fn removing_the_recycler_precedes_the_private_choice_and_is_silent() {
    let mut t = spin(json!([{"id":"bellona","faceup":false}]));
    let g = t.game.trusted_game();
    let piece = g.handle(&g.server("remote1").unwrap().root[0]);
    let secret = g.corp.discard[0].uid;
    activate(&mut t);
    let v = &t.last()[1];
    let e = &events(&t, "runner", "remove")[0];
    assert_eq!(e["uid"], piece);
    assert_eq!(e["from"], "remote1");
    assert_eq!(v["corp"]["other"][0]["otherZone"], "removed");
    assert!(t.lines("runner").is_empty());
    assert_eq!(movements(&t, "runner"), ["remove"]);
    let again = t.game.view(Runner).unwrap();
    assert!(again["events"].as_array().is_none_or(Vec::is_empty));
    select(&mut t, secret);
    assert!(!t.last()[1].to_string().contains("bellona"));
    assert_eq!(movements(&t, "runner"), ["remove", "shuffle"]);
}

#[test]
fn a_single_shuffle_announces_the_size_but_never_the_private_selection() {
    for count in [0_usize, 2] {
        let mut t = spin(json!([{"id":"sprint","faceup":true},{"id":"bellona","faceup":false}]));
        let g = t.game.trusted_game();
        let piece = g.handle(&g.server("remote1").unwrap().root[0]);
        let (up, down) = (g.corp.discard[0].uid, g.corp.discard[1].uid);
        let deck = g.corp.deck.len();
        activate(&mut t);
        let removed = &events(&t, "runner", "remove")[0];
        assert_eq!(removed["uid"], piece);
        let action = &removed["action"];
        assert_eq!(action["kind"], "ability");
        assert_eq!(action["uid"], piece);
        if count > 0 {
            select(&mut t, up);
            assert!(events(&t, "runner", "shuffle").is_empty());
            select(&mut t, down);
        } else {
            t.choose(|a| matches!(a, Action::Answer(false)));
        }
        for viewer in READERS {
            let v = t.frames.last().unwrap().view(viewer);
            assert_eq!(v["corp"]["deck"], deck + count);
            assert_eq!(v["corp"]["discard"].as_array().unwrap().len(), 2 - count);
            let shuffles = events(&t, viewer, "shuffle");
            let [e] = shuffles.as_slice() else {
                panic!("{viewer} {shuffles:?}")
            };
            assert_eq!(e["side"], "corp");
            assert_eq!(e["source"], "spin_doctor");
            assert_eq!(e["at"], v["logCount"]);
            assert_eq!(&e["action"], action);
            assert_eq!(
                e["cause"],
                json!({"kind":"card","id":"spin_doctor","uid":piece})
            );
            assert_eq!(e["from"].as_str(), (count != 0).then_some("discard"));
            assert_eq!(e["count"].as_u64(), (count != 0).then_some(count as u64));
            for key in ["uid", "id", "uids", "handUid"] {
                assert!(e.get(key).is_none(), "{e}")
            }
            if matches!(viewer, "runner" | "public") {
                assert!(!v.to_string().contains("bellona"));
            }
        }
    }
}

#[test]
fn recovering_the_chosen_facedown_twin_does_not_depend_on_archive_size() {
    let mut t = position(
        "corp",
        json!({"hand":["corporate_hospitality","bellona"],
        "discard":[{"id":"bellona","faceup":false},{"id":"tithe","faceup":false}]}),
        json!({}),
        json!([]),
        json!([]),
    );
    let g = t.game.trusted_game();
    let twin = g.corp.hand[1].uid;
    let secret = g.corp.discard[0].uid;
    t.choose(|a| matches!(a, Action::Play { .. }));
    let old = t.game.trusted_game().uid(secret);
    let before = READERS.map(|s| t.frames.last().unwrap().view(s));
    select(&mut t, secret);
    let g = t.game.trusted_game();
    assert!(
        [twin, secret]
            .iter()
            .all(|uid| g.corp.hand.iter().any(|p| p.uid == *uid))
    );
    let new = g.uid(secret);
    assert_ne!(old, new);
    for (viewer, prior) in READERS.into_iter().zip(before) {
        let v = t.frames.last().unwrap().view(viewer);
        assert_eq!(
            v["corp"]["discard"].as_array().unwrap().len(),
            prior["corp"]["discard"].as_array().unwrap().len()
        );
        let events = v["events"].as_array().unwrap();
        assert_eq!(
            events
                .iter()
                .map(|e| e["kind"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["recover", "resolve"]
        );
        let e = &events[0];
        assert_eq!(e["source"], "corporate_hospitality");
        assert_eq!(
            e["handUid"].as_str(),
            matches!(viewer, "corp" | "omni").then_some(new.as_str())
        );
        assert!(!v["events"].to_string().contains(&old));
    }
}

#[test]
fn deep_dive_keeps_the_play_resolving_while_eight_cards_are_aside() {
    let t = position(
        "runner",
        json!({"deck":["hedge_fund","petty_cash","palisade","hedge_fund","ice_wall","hedge_fund","petty_cash","ice_wall","nico_campaign"]}),
        json!({"hand":["deep_dive"]}),
        json!([]),
        json!([]),
    );
    let mut g = t.game.trusted_game().clone();
    g.this_turn.successful = ["hq".into(), "rd".into(), "archives".into()].into();
    g.this_turn.ran = g.this_turn.successful.clone();
    let uid = g.runner.hand[0].uid;
    let mut t = Table::new(ManualMatch::opened(g));
    t.choose(|a| matches!(a, Action::Play { .. }));
    let mut saw = false;
    for _ in 0..24 {
        let g = t.game.trusted_game();
        if g.runner.resolving.is_empty() {
            break;
        }
        let v = &t.last()[1];
        assert_eq!(v["runner"]["other"][0]["otherZone"], "resolving");
        if let Some(aside) = v["corp"]["other"].as_array().filter(|a| a.len() == 8) {
            saw = true;
            assert!(aside.iter().all(|e| e["otherZone"] == "aside"));
            let e = movements(&t, "runner");
            assert!(e.iter().any(|k| k == "aside"));
            assert!(!e.iter().any(|k| matches!(k.as_str(), "resolve" | "remove")));
        }
        let menu = t.game.menu(g.side);
        for choice in menu {
            match choice {
                Action::Select(_) => {
                    assert_eq!(g.selected_price(choice).1, g.aside_second().then_some(1))
                }
                Action::Answer(false) if g.aside_second() => {
                    assert_eq!(g.selected_price(choice), (None, None))
                }
                _ => (),
            }
        }
        let a = [
            Action::Continue,
            Action::Answer(false),
            Action::Encounter(RunChoice::Leave),
            Action::Runner(Choice::Pass),
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .unwrap_or_else(|| menu[0].clone());
        t.apply(a);
    }
    assert!(saw);
    let v = &t.last()[1];
    assert!(v["corp"]["other"].as_array().is_none_or(Vec::is_empty));
    let resolved = events(&t, "runner", "resolve");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["uid"], t.game.trusted_game().uid(uid));
    assert_eq!(resolved[0]["destination"], "discard");
}

#[test]
fn a_lockdown_expires_before_the_corp_turn_and_private_mandatory_draw() {
    let mut t = position(
        "corp",
        json!({"hand":["sync_rerouting"]}),
        json!({}),
        json!([]),
        json!([]),
    );
    let uid = t.game.trusted_game().corp.hand[0].uid;
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(Action::Credit);
    t.step(Action::Credit);
    t.step(Action::EndTurn);
    for _ in 0..4 {
        t.step(Action::Credit);
    }
    let before = &t.last()[1];
    assert_eq!(before["corp"]["other"][0]["otherZone"], "resolving");
    assert!(events(&t, "runner", "resolve").is_empty());
    t.step(Action::EndTurn);
    for _ in 0..12 {
        let g = t.game.trusted_game();
        if g.phase == Phase::Action && g.active == Corp {
            break;
        }
        t.apply(Action::Continue);
    }
    let e = history(&t, "runner", "events");
    let i = e.iter().position(|x| x["kind"] == "resolve").unwrap();
    assert_eq!(e[i]["uid"], t.game.trusted_game().uid(uid));
    assert_eq!(e[i]["destination"], "discard");
    assert_eq!(e[i + 1]["kind"], "turn");
    assert_eq!(e[i + 1]["side"], "corp");
    assert_eq!(e[i + 2]["kind"], "draw");
    assert!(e[i + 2].get("uids").is_none());
}

#[test]
fn mulligan_and_empty_stack_search_have_distinct_shuffle_facts() {
    let seed = "opening-hands";
    let mut t = Table::new(fixed_game(seed, "starter"));
    for _ in 0..2 {
        t.apply_in(
            Action::Mulligan,
            Binding {
                seed,
                formats: ["starter"; 2],
                ..binding(&t.game)
            },
        );
    }
    assert_eq!(events(&t, "corp", "mulligan").len(), 2);
    assert!(events(&t, "corp", "shuffle").is_empty());
    let mut t = position(
        "runner",
        json!({}),
        json!({"hand":["mutual_favor"]}),
        json!([]),
        json!([]),
    );
    let deck = t.game.trusted_game().runner.deck.len();
    t.choose(|a| matches!(a, Action::Play { .. }));
    if events(&t, "corp", "shuffle").is_empty() {
        t.choose(|a| matches!(a, Action::Runner(Choice::Pass) | Action::Answer(false)));
    }
    assert_eq!(t.last()[0]["runner"]["deck"], deck);
    let shuffles = events(&t, "corp", "shuffle");
    let [shuffle] = shuffles.as_slice() else {
        panic!("{shuffles:?}")
    };
    assert_eq!(shuffle["source"], "mutual_favor");
    assert!(shuffle.get("from").is_none() && shuffle.get("count").is_none());
}

fn test_run(repeat: bool) -> Table {
    let (rig, programs) = if repeat {
        (json!(["same_old_thing"]), json!(["corroder", "mimic"]))
    } else {
        (json!([]), json!(["mimic"]))
    };
    let mut t = position(
        "runner",
        json!({}),
        json!({"hand":["test_run"],"discard":programs}),
        json!([]),
        rig,
    );
    if !repeat {
        let mut g = t.game.trusted_game().clone();
        g.pool_version = 5;
        t = Table::new(ManualMatch::opened(g));
    }
    let g = t.game.trusted_game();
    let event = g.runner.hand[0].uid;
    let first = g.runner.discard[0].uid;
    let heap = Action::Runner(Choice::Area(ProgramArea::Heap));
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(heap.clone());
    if repeat
        || t.game
            .menu(Runner)
            .contains(&Action::Runner(Choice::Pick(first)))
    {
        select(&mut t, first);
    }
    if repeat {
        let last = t
            .game
            .trusted_game()
            .runner
            .discard
            .iter()
            .find(|p| p.id.name() == "mimic")
            .unwrap()
            .uid;
        activate(&mut t);
        if t.game
            .menu(Runner)
            .contains(&Action::Runner(Choice::Pick(event)))
            || t.game.menu(Runner).contains(&Action::Select(event))
        {
            select(&mut t, event);
        }
        t.step(heap);
        if t.game
            .menu(Runner)
            .contains(&Action::Runner(Choice::Pick(last)))
        {
            select(&mut t, last);
        }
    }
    t
}

fn end_loans(t: &mut Table) {
    t.step(Action::EndTurn);
    for _ in 0..12 {
        let g = t.game.trusted_game();
        if g.rig.is_empty() || !t.game.menu(g.side).contains(&Action::Continue) {
            break;
        }
        t.apply(Action::Continue);
    }
}

#[test]
fn test_run_replayed_from_the_heap_remembers_both_programs_by_identity() {
    let mut original = None;
    for first in [0_usize, 1] {
        let mut t = test_run(true);
        t.step(Action::Credit);
        end_loans(&mut t);
        let plays = events(&t, "runner", "play");
        assert_eq!(plays.len(), 2);
        let card = &plays[0]["uid"];
        assert_eq!(card, &plays[1]["uid"]);
        let offers = t.game.view(Runner).unwrap()["actions"].clone();
        let all = offers.as_array().unwrap();
        assert_eq!(all.len(), 2, "{all:?}");
        for (a, name) in all.iter().zip(["Corroder", "Mimic"]) {
            assert_eq!(&a["card"], card);
            assert!(a["triggerMessage"].to_string().contains(name), "{a}");
        }
        if let Some(old) = original {
            assert_eq!(offers, old)
        }
        original = Some(offers.clone());
        if first == 1 {
            t.game = restore(&t.game)
        }
        assert_eq!(t.game.view(Runner).unwrap()["actions"], offers);
        t.apply(t.game.menu(Runner)[first].clone());
        let g = t.game.trusted_game();
        let top: Vec<_> = g.runner.deck.iter().take(2).map(|p| p.id.name()).collect();
        assert_eq!(
            top,
            if first == 0 {
                ["mimic", "corroder"]
            } else {
                ["corroder", "mimic"]
            }
        );
        assert!(g.rig.is_empty());
    }
}

#[test]
fn pool_five_program_loan_still_returns_after_reconnecting() {
    let mut t = test_run(false);
    let g = t.game.trusted_game();
    assert_eq!(g.pool_version, 5);
    assert_eq!(
        g.runner_state.return_programs,
        [(g.runner.discard[0].uid, g.rig[0].uid)]
    );
    t.game = restore(&t.game);
    for _ in 0..3 {
        t.step(Action::Credit);
    }
    end_loans(&mut t);
    let g = t.game.trusted_game();
    assert_eq!(
        g.runner.deck[0].id.name(),
        "mimic",
        "{:?} {:?} {:?}",
        g.phase,
        g.runner_state.return_programs,
        t.game.menu(g.side)
    );
    assert!(g.rig.is_empty());
}

#[test]
fn two_install_rewards_keep_distinct_plays_after_private_rotation_and_resume() {
    let mut choices = None;
    for first in [0_usize, 1] {
        let mut t = position(
            "runner",
            json!({}),
            json!({"hand":["in_the_groove","cleaver"]}),
            json!([]),
            json!([]),
        );
        let event = t.game.trusted_game().runner.hand[0].uid;
        t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==event));
        let public = t.game.trusted_game().uid(event);
        // As in the engine fixture, play the very same card twice. A card
        // identity is private to the Runner during the intervening draw.
        t.step(Action::Draw);
        let mut g = t.game.trusted_game().clone();
        g.this_turn.acted = false;
        g.generation = 0;
        let card = g.runner.discard.pop().unwrap();
        assert_eq!(card.uid, event);
        g.runner.hand.push(card);
        t.game = ManualMatch::opened(g);
        t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==event));
        let mut g = t.game.trusted_game().clone();
        let mut card = g.runner.discard.pop().unwrap();
        g.rotate(&mut card);
        let private = g.handle(&card);
        assert_ne!(private, public);
        g.runner.hand.push(card);
        g.generation = 0;
        t.game = ManualMatch::opened(g);
        if first == 1 {
            t.game = restore(&t.game)
        }
        t.choose(|a| matches!(a, Action::Install { .. }));
        let options = t.game.view(Runner).unwrap()["actions"].clone();
        let all = options.as_array().unwrap();
        assert_eq!(all.len(), 2, "{all:?}");
        for (i, a) in all.iter().enumerate() {
            assert_eq!(a["trigger"], "install");
            assert_eq!(a["card"], public);
            assert_eq!(a["labelMessage"]["args"]["1"]["args"]["0"], i + 1, "{a}");
        }
        assert!(!options.to_string().contains(&private));
        let menu = t.game.menu(Runner).to_vec();
        if let Some(expected) = choices {
            assert_eq!(menu, expected)
        }
        assert_ne!(menu[0], menu[1]);
        choices = Some(menu.clone());
        t.apply(menu[first].clone());
        for mode in [
            trace7_rules::runner::Mode::Draw,
            trace7_rules::runner::Mode::Gain,
        ] {
            t.step(Action::Runner(Choice::Mode(mode)));
        }
        for seat in READERS {
            let mut plays = events(&t, seat, "play");
            assert_eq!(plays.len(), 2);
            assert!(
                plays
                    .iter()
                    .all(|e| e["uid"] == public && e["action"]["uid"] == public)
            );
            assert_ne!(plays[0]["action"]["key"], plays[1]["action"]["key"]);
            if first == 1 {
                plays.reverse()
            }
            let messages = history(&t, seat, "logMessages");
            for (message, play) in messages[messages.len() - 2..].iter().zip(plays) {
                assert_eq!(message["action"], play["action"]);
                assert_eq!(
                    message["cause"],
                    json!({"kind":"card","id":"in_the_groove","uid":public,"playEvent":play["eventId"]})
                );
            }
            if matches!(seat, "corp" | "public") {
                assert!(
                    !t.frames
                        .last()
                        .unwrap()
                        .view(seat)
                        .to_string()
                        .contains(&private)
                );
            }
        }
    }
}
