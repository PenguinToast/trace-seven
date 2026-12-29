//! Exercise actual commands from a reopened seat. An instruction is a
//! distinct choice even when two buttons name one visible physical copy.
use super::*;
use crate::native::matches::{
    board,
    playback::{self, Group},
    timeline::Decision,
};
use trace7_live::manual::{RunnerChoice, Side::Corp, view};

fn pending(order: bool) -> ManualMatch {
    let (active, clicks) = if order { ("corp", 0) } else { ("runner", 1) };
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"decisions", "side":"runner", "active":active, "clicks":clicks, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                "scored":["offworld_office"],"deck":["hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble","diesel"]},
        "rig":[{"id":"algo_trading","counters":{"credit":3}}],
        "servers":[{"id":"hq","ice":[{"id":"archer","rezzed":false}]},
                   {"id":"rd","ice":[{"id":"reboot_bowstring","rezzed":true}]}]
    })).unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..48 {
        let g = game.trusted_game();
        let side = g.side;
        let menu = game.menu(side);
        if order
            && menu
                .iter()
                .any(|a| matches!(a, Action::Runner(RunnerChoice::OrderPart(..))))
            || !order
                && menu
                    .iter()
                    .filter(|a| matches!(a, Action::Select(_)))
                    .count()
                    == 2
        {
            let reopened = restore(&game);
            assert_eq!(menu, reopened.menu(side));
            return reopened;
        }
        let wanted = |a: &Action| {
            if order {
                return *a == Action::EndTurn;
            }
            matches!(a, Action::Run(site) if site=="hq")
                || matches!(a,Action::Rez{uid,..} if g.piece(*uid).unwrap().id.name()=="archer")
        };
        let next = menu
            .iter()
            .position(wanted)
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
        game.apply(side, game.revision(), next).unwrap();
    }
    panic!("did not reach decision");
}

#[test]
fn repeated_instructions_keep_their_meaning_singly_and_together() {
    let game = pending(true);
    let g = game.trusted_game();
    let prior = board::view(&game, Runner);
    wire::checkpoint("decision", &game, None, Runner, &prior);
    let actions = game
        .menu(Runner)
        .iter()
        .filter(|a| matches!(a, Action::Runner(RunnerChoice::OrderPart(..))))
        .collect::<Vec<_>>();
    assert_eq!(actions.len(), 2);
    let singles = Decision::recorded_details(&game, Runner)
        .into_iter()
        .filter(|m| m["kind"] == "order")
        .collect::<Vec<_>>();
    assert_eq!(singles.len(), 2);
    use trace7_rules::Event::{FundDeposit, FundInterest};
    let part = |a: &Action| g.trigger_part(game.menu(Runner), a).unwrap().0.unwrap();
    let deposit = actions.iter().position(|a| part(a) == FundDeposit).unwrap();
    let interest = actions
        .iter()
        .position(|a| part(a) == FundInterest)
        .unwrap();
    for (action, movement) in actions.iter().zip(&singles) {
        let live = view::action(g, action);
        let target = &movement["targets"][0];
        assert_eq!(target["id"], "algo_trading");
        assert_eq!(target["uid"], live["card"]);
        let text = &target["instruction"]["args"]["1"];
        if part(action) == FundDeposit {
            assert_eq!(*text, live["triggerMessage"]);
        } else {
            assert!(
                live["triggerMessage"]
                    .to_string()
                    .contains("No effect if resolved now.")
            );
            assert_eq!(*text, json!({"key":"Place {0}₡","args":{"0":2}}));
        }
        wire::capture("ordered", "runner", movement);
    }
    assert_ne!(singles[0], singles[1]);
    for (first, second, balance) in [(deposit, interest, 8), (interest, deposit, 6)] {
        let ordered = [actions[first].clone(), actions[second].clone()];
        let group = Group::ordered(g, &prior, ordered.iter()).unwrap();
        let movement = group.movement("runner");
        assert_eq!(
            movement["targets"],
            json!([singles[first]["targets"][0], singles[second]["targets"][0]])
        );
        assert!(!movement.to_string().contains("No effect if resolved now."));
        wire::capture("ordered", "runner", &movement);
        for grouped in [false, true] {
            let mut played = restore(&game);
            if grouped {
                played
                    .apply_order(
                        Runner,
                        played.revision(),
                        &ordered,
                        trace7_live::manual::TriggerPlan::Order,
                    )
                    .unwrap();
            } else {
                let index = played
                    .menu(Runner)
                    .iter()
                    .position(|a| *a == ordered[0])
                    .unwrap();
                played.apply(Runner, played.revision(), index).unwrap();
            }
            for _ in 0..8 {
                played = restore(&played);
                let menu = played.menu(Runner);
                let Some(index) = menu
                    .iter()
                    .position(|a| *a == Action::Deposit(3) || *a == ordered[1])
                else {
                    break;
                };
                played.apply(Runner, played.revision(), index).unwrap();
            }
            assert_eq!(played.trusted_game().rig[0].credits, balance);
            assert_eq!(played.trusted_game().runner.credits, 5);
        }
    }
    let group = Group::ordered(g, &prior, actions.into_iter()).unwrap();
    let movement = group.movement("runner");
    for private in [
        "trigger",
        "fundDeposit",
        "fundInterest",
        "deferred",
        "binding",
    ] {
        assert!(!movement.to_string().contains(private));
    }
    for role in ["runner", "corp"] {
        let (brief, mut steps) = playback::tests::recording(role);
        steps[1].kind = group.kind().into();
        steps[1].label = group.caption();
        steps[1].group = Some(group.clone());
        let tape = playback::reply(
            "replay",
            &json!({"formatVersion":3,"perspective":role}),
            &brief,
            steps,
        )
        .unwrap();
        if role == "runner" {
            assert_eq!(tape["steps"][1]["move"], movement);
        } else {
            assert_eq!(
                tape["steps"][1]["move"],
                json!({"kind":"private","actor":"runner"})
            );
            assert!(!tape.to_string().contains("algo_trading"));
            assert!(!tape.to_string().contains("Credit pool"));
        }
    }
}

#[test]
fn the_card_selected_for_a_rez_distinguishes_a_forfeit_from_its_substitute() {
    let game = pending(false);
    let g = game.trusted_game();
    let menu = game.menu(Corp);
    wire::checkpoint("decision", &game, None, Corp, &board::view(&game, Corp));
    let singles = Decision::recorded_details(&game, Corp);
    for (id, purpose) in [
        ("offworld_office", "forfeit"),
        ("reboot_bowstring", "trash"),
    ] {
        let index = menu
            .iter()
            .position(|a| matches!(a,Action::Select(uid) if g.piece(*uid).unwrap().id.name()==id))
            .unwrap();
        let live = view::action(g, &menu[index]);
        assert_eq!(
            g.observe(Corp, menu).unwrap().offers[index].pick_purpose,
            Some(purpose)
        );
        assert!(
            live.get("pickPurpose").is_none(),
            "the mixed chooser must remain neutral"
        );
        let movement = singles
            .iter()
            .find(|m| m["targets"][0]["id"] == id)
            .unwrap();
        assert_eq!(movement["purpose"], purpose);
        assert_eq!(movement["targets"][0]["uid"], live["card"]);
        wire::capture("pick", "corp", movement);
        let mut played = restore(&game);
        played.apply(Corp, played.revision(), index).unwrap();
        let after = played.trusted_game();
        assert_eq!(after.corp.scored.len(), usize::from(purpose == "trash"));
        assert_eq!(
            after
                .corp
                .discard
                .iter()
                .any(|p| p.id.name() == "reboot_bowstring"),
            purpose == "trash"
        );
    }
}

#[test]
fn a_turn_start_trash_and_an_archive_reveal_share_a_prompt_but_not_a_purpose() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"cohort", "side":"corp", "active":"runner", "clicks":0, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                "hand":["hedge_fund"],"discard":[{"id":"ice_wall","faceup":false}],
                "deck":["petty_cash","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"cohort_guidance_program","rezzed":true}]}]
    }))
    .unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..32 {
        let g = game.trusted_game();
        let side = g.side;
        let menu = game.menu(side);
        if side == Corp && menu.iter().any(|a| matches!(a, Action::Select(_))) {
            break;
        }
        let next = menu
            .iter()
            .position(|a| matches!(a, Action::EndTurn | Action::Answer(true)))
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
        game.apply(side, game.revision(), next).unwrap();
    }
    let game = restore(&game);
    let g = game.trusted_game();
    wire::checkpoint("decision", &game, None, Corp, &board::view(&game, Corp));
    let facedown = g.corp.discard[0].uid;
    let hand = g.corp.hand[0].uid;
    for (uid, verb, purpose) in [
        (facedown, "Turn faceup", None),
        (hand, "Trash", Some("trash")),
    ] {
        let action = Action::Select(uid);
        let index = game.menu(Corp).iter().position(|a| *a == action).unwrap();
        let row = view::action(g, &action);
        assert_eq!(
            g.observe(Corp, game.menu(Corp)).unwrap().offers[index].pick_purpose,
            purpose
        );
        assert_eq!(row["pickPurpose"].as_str(), purpose);
        assert_eq!(row["pickVerbMessage"]["key"], verb);
        let mut played = restore(&game);
        played.apply(Corp, played.revision(), index).unwrap();
        let after = played.trusted_game();
        assert_eq!(after.piece(facedown).unwrap().faceup, uid == facedown);
        assert_eq!(
            after.corp.discard.iter().any(|p| p.uid == hand),
            uid == hand
        );
    }
    assert!(!board::view(&game, Runner).to_string().contains("ice_wall"));
}

#[test]
fn a_private_rd_permutation_names_the_same_prints_singly_and_together_without_handles() {
    let mut game=ManualMatch::from_puzzle(&json!({
        "id":"private-order","side":"runner","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["offworld_office","tithe","palisade","tithe"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"deck":["sure_gamble"]},
        "rig":[{"id":"cataloguer","counters":{"power":2}}]
    })).unwrap();
    for action in [Action::Run("rd".into()), Action::Answer(true)] {
        let i = proceed_to(&mut game, &action);
        game.apply(Runner, game.revision(), i).unwrap();
    }
    let game = restore(&game);
    let g = game.trusted_game();
    let actions = game.menu(Runner);
    let singles = Decision::recorded_details(&game, Runner);
    let prior = board::view(&game, Runner);
    let group = Group::selected(&prior, g, actions.iter().rev().cloned())
        .unwrap()
        .movement("runner");
    assert_eq!(group["purpose"], "order");
    let targets = group["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 4);
    assert_eq!(singles.len(), 4);
    for ((action, movement), target) in actions.iter().zip(&singles).zip(targets.iter().rev()) {
        let Action::Select(uid) = action else {
            panic!("expected R&D selection")
        };
        assert_eq!(movement["purpose"], "order");
        assert_eq!(&movement["targets"][0], target);
        assert_eq!(*target, json!({"id":g.piece(*uid).unwrap().id.name()}));
    }
    wire::capture("playback", "runner", &group);
}
