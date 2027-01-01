//! The continuation is the saved instruction plus its accumulated progress.
//! Table commits, reopens, and checks both seat transcripts at every answer.
use super::*;
use super::{
    interactions::through,
    rulings::{choose, choose_card},
};
use crate::native::matches::selective::restore;
use trace7_rules::{Deck, Game, Phase, id, run::Window};

pub(super) fn ice_layout(ice: &str, rig: Value, extra: Value) -> Value {
    json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":3,
            "hand":extra,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":2,
            "hand":["diesel","sure_gamble","sure_gamble","diesel","diesel"]},
        "rig":rig,"servers":[{"id":"hq","ice":[{"id":ice,"rezzed":true}]}]
    })
}

fn at_ice(ice: &str, rig: Value, extra: Value) -> Table {
    let mut t = Table::position(ice_layout(ice, rig, extra));
    t.step(Action::Run("hq".into()));
    t
}

fn reopen(t: &Table) -> ManualMatch {
    let g = t.game.trusted_game();
    let game = restore(&t.game);
    assert_eq!(game.menu(g.side), t.game.menu(g.side));
    for side in [Corp, Runner] {
        assert_eq!(board::view(&game, side), board::view(&t.game, side));
    }
    game
}

fn hits(t: &Table, seat: &str, kind: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|f| {
            f.view(seat)["events"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .filter(|e| e["kind"] == kind)
        .collect()
}

#[test]
fn saved_arrow_continues_at_the_original_trash_or_install_without_firing_again() {
    for (print, index) in [("tyr", 1), ("tributary", 0)] {
        let mut t = at_ice(print, json!(["cleaver"]), json!(["palisade"]));
        let g = t.game.trusted_game();
        let source = g.server("hq").unwrap().ice[0].uid;
        let program = g.rig[0].uid;
        let ice = g.corp.hand[0].uid;
        // Tributary can offer a move when the run starts. Decline that
        // before waiting for the distinct draw question from its first row.
        if index == 0 && t.game.menu(Corp).contains(&Action::Answer(false)) {
            t.apply(Action::Answer(false));
        }
        use trace7_rules::run::cascade::Status;
        through(&mut t, |g| {
            g.cascades()
                .last()
                .is_some_and(|c| c.ice.uid == source && c.rows[index].status == Status::Resolving)
        });
        let g = t.game.trusted_game();
        assert_eq!(g.run.as_ref().unwrap().ice, Some(source));
        let firing = g.cascades().last().unwrap();
        assert_eq!(firing.ice.uid, source);
        let before = g.corp.credits;
        let hand = g.corp.hand.len();
        let receipt = firing.rows[index].receipt.expect("a fired instruction");
        assert_eq!(firing.rows[index].status, Status::Resolving);
        t.game = reopen(&t);
        if index == 1 {
            t.apply(Action::Select(program));
            let g = t.game.trusted_game();
            assert_eq!(g.corp.credits, before + 3);
            assert_eq!(
                g.runner.discard.iter().filter(|p| p.uid == program).count(),
                1
            );
        } else {
            t.apply(Action::Answer(false));
            assert_eq!(t.game.trusted_game().corp.hand.len(), hand);
            choose_card(&mut t, ice);
            choose(&mut t, |a| a["server"] == "rd" || a["mode"] == "rd");
            assert!(
                t.game
                    .trusted_game()
                    .server("rd")
                    .unwrap()
                    .ice
                    .iter()
                    .any(|p| p.uid == ice)
            );
        }
        let line = &t.game.trusted_game().cascades().last().unwrap().rows[index];
        assert_eq!(line.status, Status::Fired);
        assert_eq!(line.receipt, Some(receipt));
        assert_eq!(
            t.game.trusted_game().corp.hand.len(),
            hand - usize::from(index == 0)
        );
    }
}

#[test]
fn a_trashed_rezzed_source_keeps_its_pending_install_on_both_cold_forks() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["ice_wall"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"hand":["diesel"]},
        "servers":[{"id":"remote1","root":[{"id":"vaporframe_fabricator","rezzed":true}]}]
    }));
    let g = t.game.trusted_game();
    let source = g.server("remote1").unwrap().root[0].uid;
    let ice = g.corp.hand[0].uid;
    t.step(Action::Run("remote1".into()));
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::Trash(_))));
    assert!(
        t.game
            .trusted_game()
            .corp
            .discard
            .iter()
            .any(|p| p.uid == source)
    );
    for _ in 0..2 {
        let mut fork = Table::new(reopen(&t));
        choose_card(&mut fork, ice);
        choose(&mut fork, |a| a["server"] == "hq" || a["mode"] == "hq");
        let g = fork.game.trusted_game();
        assert_eq!(
            g.server("hq")
                .unwrap()
                .ice
                .iter()
                .map(|p| p.uid)
                .collect::<Vec<_>>(),
            [ice]
        );
        assert_eq!(g.corp.discard.iter().filter(|p| p.uid == source).count(), 1);
    }
}

#[test]
fn private_psi_branches_share_a_runner_view_and_finish_the_run_once() {
    let mut t = at_ice("konjin", json!([]), json!(["hedge_fund"]));
    through(&mut t, |g| g.actions().contains(&Action::Bid(1)));
    let mut other = None;
    for corp in [0, 1] {
        let mut fork = Table::new(reopen(&t));
        let g = fork.game.trusted_game();
        let copy = g.uid(g.server("hq").unwrap().ice[0].uid);
        fork.apply(Action::Bid(corp));
        let sealed = &fork.last()[1];
        assert_eq!(fork.game.trusted_game().side, Runner);
        assert!(hits(&fork, "runner", "psi").is_empty());
        assert!(!sealed.to_string().contains("corpBid"));
        if let Some(prev) = &other {
            assert_eq!(sealed, prev);
        }
        other = Some(sealed.clone());
        fork.apply(Action::Bid(2));
        for seat in ["corp", "runner"] {
            let events = hits(&fork, seat, "psi");
            assert_eq!(events.len(), 1);
            let bid = &events[0];
            assert_eq!(bid["id"], "konjin");
            assert_eq!(bid["uid"], copy);
            assert_eq!(bid["corp"], corp);
            assert_eq!(bid["runner"], 2);
            assert_eq!(bid["action"]["kind"], "ability");
            assert!(bid["eventId"].is_string());
            let caption = &fork.last()[if seat == "corp" { 0 } else { 1 }];
            let log = caption["logMessages"].as_array().unwrap();
            let offset = caption["logCount"].as_u64().unwrap() - bid["at"].as_u64().unwrap();
            let cause = &log[log.len() - offset as usize - 1]["cause"];
            assert_eq!(cause["id"], "konjin");
            assert_eq!(cause["uid"], copy);
        }
        fork.step(Action::Encounter(RunChoice::JackOut));
        through(&mut fork, |g| g.run.is_none());
        let g = fork.game.trusted_game();
        assert_eq!(
            (g.corp.credits, g.runner.credits, g.runner.clicks),
            (3 - corp, 0, 3)
        );
        assert_eq!(hits(&fork, "runner", "psi").len(), 1);
    }
}

#[test]
fn a_nested_encounter_returns_to_the_original_copy_with_one_reveal() {
    for runner in [1, 2] {
        let mut t = Table::position(json!({
            "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":20,"hand":["diesel","sure_gamble","diesel","sure_gamble","diesel"]},
            "servers":[{"id":"rd","ice":["konjin"]},{"id":"hq","ice":["doomscroll"]}]
        }));
        let g = t.game.trusted_game();
        let source = g.server("rd").unwrap().ice[0].uid;
        let nested = g.server("hq").unwrap().ice[0].uid;
        t.step(Action::Run("rd".into()));
        for (side, n) in [(Corp, 1), (Runner, runner)] {
            through(&mut t, |g| g.actions().contains(&Action::Bid(n)));
            let g = t.game.trusted_game();
            assert_eq!(g.side, side);
            assert_eq!(g.run.as_ref().unwrap().ice, Some(source));
            assert_eq!((g.corp.credits, g.runner.credits), (20, 20));
            assert!(hits(&t, "runner", "psi").is_empty());
            t.game = reopen(&t);
            t.apply(Action::Bid(n));
        }
        if runner != 1 {
            through(&mut t, |g| {
                g.run.as_ref().is_some_and(|r| r.ice == Some(nested))
            });
            t.game = reopen(&t);
        }
        through(&mut t, |g| {
            g.run
                .as_ref()
                .is_some_and(|r| r.ice == Some(source) && r.phase == Window::EncounterIce)
                && g.phase == Phase::Run
        });
        let g = t.game.trusted_game();
        assert_eq!(g.runner.hand.len(), if runner == 1 { 5 } else { 4 });
        assert_eq!(g.runner.tags, u16::from(runner != 1));
        assert_eq!((g.corp.credits, g.runner.credits), (19, 20 - runner));
        assert_eq!(hits(&t, "runner", "psi").len(), 1);
    }
}

#[test]
fn both_trace_bids_and_mandatory_trash_resume_on_the_same_printed_row() {
    let mut t = at_ice("winchester", json!(["cleaver"]), json!([]));
    let target = t.game.trusted_game().rig[0].uid;
    for side in [Corp, Runner] {
        through(&mut t, |g| g.actions().contains(&Action::Bid(1)));
        assert_eq!(t.game.trusted_game().side, side);
        assert_eq!(t.last()[side as usize]["traceBid"]["base"], 4);
        t.game = reopen(&t);
        t.apply(Action::Bid(1));
    }
    assert_eq!(t.game.menu(Corp), [Action::Select(target)]);
    let traces = hits(&t, "runner", "trace");
    assert_eq!(traces.len(), 1);
    assert_eq!(traces[0]["base"], 4);
    assert_eq!(traces[0]["id"], "winchester");
    t.game = reopen(&t);
    t.apply(Action::Select(target));
    let g = t.game.trusted_game();
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [target]
    );
    assert_eq!((g.corp.credits, g.runner.credits), (2, 1));
    assert_eq!(t.last()[0]["traceBid"]["base"], 3);
}

fn deal(corp: &str, runner: &str) -> Game {
    let deck = |identity, card| Deck {
        identity: id(identity).unwrap(),
        copies: vec![id(card).unwrap(); 20],
        format: "puzzle".into(),
    };
    Game::new(
        "puzzle/quoted",
        [
            deck("the_syndicate_profit_over_principle", corp),
            deck("the_catalyst_convention_breaker", runner),
        ],
    )
    .unwrap()
}

pub(super) fn opening() -> ManualMatch {
    ManualMatch::opened(deal("konjin", "cleaver"))
}

#[test]
fn an_offered_mulligan_and_turn_window_restore_without_redealing_or_auto_passing() {
    let mut t = Table::new(opening());
    assert!(t.game.menu(Corp).contains(&Action::Keep));
    t.game.set_priority([true; 2], false, false);
    t.game.set_start_smart([false; 2]);
    t.apply(Action::Keep);
    t.apply(Action::Keep);
    assert_eq!(t.game.trusted_game().phase, Phase::Start);
    let mut fork = Table::new(reopen(&t));
    let mut t = Table::new(t.game);
    for g in [&mut t, &mut fork] {
        g.apply(Action::Continue);
        assert_eq!(g.game.trusted_game().side, Runner);
    }
    assert_eq!(fork.last(), t.last());
}

#[test]
fn a_passed_draw_reopens_after_damage_but_not_an_accepted_prevention_cost() {
    let mut g = deal("measured_response", "stoneship_chart_room");
    g.corp.credits = 15;
    g.runner.credits = 8;
    g.runner.points = 4;
    g.runner.tags = 1;
    g.this_turn.successful.push("hq".into());
    g.this_turn.ran = g.this_turn.successful.clone();
    let mut room = g.runner.hand.remove(0);
    room.faceup = true;
    g.rig.push(room);
    let mut t = Table::new(ManualMatch::opened(g));
    t.smart();
    t.apply(Action::Keep);
    t.apply(Action::Keep);
    assert_eq!(t.game.trusted_game().side, Runner);
    assert!(
        t.game
            .menu(Runner)
            .iter()
            .any(|a| view::action(t.game.trusted_game(), a)["abilityMode"] == "draw")
    );
    t.apply(Action::Continue);
    t.choose(|a| matches!(a, Action::Play { .. }));
    for paid in [false, true] {
        let mut branch = Table::new(reopen(&t));
        branch.smart();
        branch.apply(Action::Answer(paid));
        let g = branch.game.trusted_game();
        assert_eq!(g.runner.hand.len(), if paid { 4 } else { 0 });
        assert_eq!(g.side, if paid { Corp } else { Runner });
        if !paid {
            assert!(
                branch
                    .game
                    .menu(Runner)
                    .iter()
                    .any(|a| view::action(g, a)["abilityMode"] == "draw")
            );
        }
    }
}

// position:217. A legacy recording can have resource transactions without
// owners. A later move still emits current receipts, never backfilled ones.
#[test]
fn a_receiptless_credit_keeps_its_historical_shape_when_the_next_move_adds_receipts() {
    use crate::native::matches::playback;
    let mut t = Table::new(opening());
    for action in [Action::Keep, Action::Keep, Action::Credit] {
        t.step(action);
    }
    for player in ["corp", "runner", "omni"] {
        let mut prior = t.frames.last().unwrap().view(player);
        for field in ["receipts", "boardReceipts"] {
            prior.as_object_mut().unwrap().remove(field);
        }
        for row in prior["resources"].as_array_mut().unwrap() {
            row.as_object_mut().unwrap().remove("owner");
        }
        let mut old = playback::compact(prior.clone()).unwrap();
        playback::messages::expand(&mut old).unwrap();
        assert!(old.get("receipts").is_none() && old.get("boardReceipts").is_none());
        assert_eq!(old["resources"], prior["resources"]);
        if player != "omni" {
            t.frames.last_mut().unwrap().seats[usize::from(player == "runner")] = old;
        }
    }
    let prior = t.last().clone();
    t.game = reopen(&t);
    t.step(Action::Credit);
    for (i, v) in t.last().iter().enumerate() {
        assert_eq!(v["receipts"], true);
        assert_eq!(v["resources"][0]["owner"], v["logCount"]);
        assert!(v["logCount"].as_u64().unwrap() > prior[i]["logCount"].as_u64().unwrap());
    }
}
