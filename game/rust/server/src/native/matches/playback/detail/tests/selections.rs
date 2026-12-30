//! Exercise actual commands from a reopened seat. An instruction is a
//! distinct choice even when two buttons name one visible physical copy.
use super::*;
use crate::native::matches::{
    board,
    playback::{self, Group},
    timeline::Decision,
};
use trace7_live::manual::{RunnerChoice, Side::Corp, view};

#[test]
fn installed_targets_keep_the_operation_without_disclosing_a_hidden_print() {
    use view::PickPurpose::{Derez, ReturnToHq};
    KEY.get_or_init(|| [42; 32]);
    let m: Match = serde_json::from_value(json!({
        "id":"quoted","title":"Test","seed":"puzzle/quoted","at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":test_seats()
    }))
    .unwrap();
    for (source, purpose, consent) in [
        ("hermes", ReturnToHq, Action::Encounter(RunChoice::Steal)),
        ("maglectric_rapid_748_mod", Derez, Action::Answer(true)),
    ] {
        let visible = purpose == Derez;
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,
                    "hand":["offworld_office"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":7,
                      "hand":["sure_gamble"],"deck":["diesel"]},
            "rig":[source],"servers":[{"id":"rd","ice":[
                {"id":"palisade","rezzed":visible},{"id":"ice_wall","rezzed":visible}
            ]}]
        }))
        .unwrap();
        game.set_priority([true; 2], false, false);
        for a in [Action::Run("hq".into()), consent] {
            let i = proceed_to(&mut game, &a);
            game.apply(Runner, game.revision(), i).unwrap();
        }
        let target = game.trusted_game().server("rd").unwrap().ice[0].uid;
        let pick = Action::Runner(RunnerChoice::Pick(target));
        let i = proceed_to(&mut game, &pick);
        let key = SignedMenu::new(&m, &game, Runner).key(i);
        let mut game = restore(&game);
        let i = SignedMenu::new(&m, &game, Runner).authorize(&key).unwrap();
        assert_eq!(game.menu(Runner)[i], pick);
        assert!(game.menu(Corp).is_empty());
        let g = game.trusted_game();
        let offer = &g.observe(Runner, game.menu(Runner)).unwrap().offers[i];
        assert_eq!(offer.pick_purpose, Some(purpose));
        assert_eq!(offer.id.is_some(), visible);
        assert!(view::action(g, &pick).get("pickPurpose").is_none());
        let movement = recorded_fact("pick", &game, &pick);
        assert_eq!(movement["kind"], "select");
        assert_eq!(movement["purpose"].as_str(), visible.then_some("derez"));
        if visible {
            assert_eq!(movement["targets"][0]["id"], "palisade");
        } else {
            assert_eq!(
                movement["targets"][0],
                json!({"server":"rd","zone":"ice","position":1})
            );
        }
        game.apply(Runner, game.revision(), i).unwrap();
        let after = game.trusted_game();
        if visible {
            assert!(!after.piece(target).unwrap().rezzed);
            assert!(after.runner.discard.iter().any(|p| p.id.name() == source));
        } else {
            assert!(after.corp.hand.iter().any(|p| p.uid == target));
        }
    }
}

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
            g.observe(Corp, menu).unwrap().offers[index]
                .pick_purpose
                .map(|p| p.key()),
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
            g.observe(Corp, game.menu(Corp)).unwrap().offers[index]
                .pick_purpose
                .map(|p| p.key()),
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

fn access_menu(id: &str, smart: bool) -> ManualMatch {
    let rig = if id == "pretty_mary_da_silva" {
        json!([id, "r_d_interface"])
    } else if id == "medium" {
        json!([{"id":id,"counters":{"virus":2}}])
    } else {
        json!([{"id":id,"counters":{"power":2}}])
    };
    let mut game=ManualMatch::from_puzzle(&json!({
        "id":"access-answer","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,"deck":["hedge_fund","hedge_fund","hedge_fund","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["diesel"]},
        "rig":rig
    })).unwrap();
    game.set_priority([smart; 2], false, false);
    for _ in 0..48 {
        let g = game.trusted_game();
        let side = g.side;
        let menu = game.menu(side);
        if menu.iter().any(|a| {
            matches!(
                a,
                Action::Runner(RunnerChoice::Confirm(_) | RunnerChoice::Amount(_))
            )
        }) {
            assert_eq!(side, Runner);
            return game;
        }
        let i = menu
            .iter()
            .position(|a| matches!(a,Action::Run(site) if site=="rd"))
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected {id} menu {menu:?}"));
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("no {id} access decision")
}

fn recorded_fact(group: &str, game: &ManualMatch, action: &Action) -> Value {
    let menu = game.menu(Runner);
    let selected = Choice::single(game, Runner, menu.iter().position(|a| a == action).unwrap())
        .unwrap()
        .selected()
        .unwrap();
    let detail = Detail::ordinary(
        game.trusted_game(),
        Runner,
        &selected,
        "choice",
        &json!({"key":"Decision"}),
    )
    .unwrap();
    let fact = detail.movement("runner");
    assert!(
        Decision::recorded_details(game, Runner).contains(&fact),
        "{fact:?}"
    );
    for role in ["runner", "corp"] {
        let (brief, mut steps) = playback::tests::recording(role);
        steps[1].kind = detail.kind().into();
        steps[1].by = Some(Runner);
        steps[1].detail = Some(Box::new(detail.clone()));
        let tape = playback::reply(
            "replay",
            &json!({"formatVersion":3,"perspective":role}),
            &brief,
            steps,
        )
        .unwrap();
        let actual = &tape["steps"][1]["move"];
        if role == "runner" {
            assert_eq!(actual, &fact);
        } else {
            assert_eq!(actual, &json!({"kind":"private","actor":"runner"}));
        }
    }
    wire::capture(group, "runner", &fact);
    fact
}

#[test]
fn access_answers_distinguish_power_price_virus_limit_and_free_choice() {
    use trace7_live::manual::RunChoice;
    for (id, max, numbered) in [
        ("nyashia", 1, false),
        ("the_twinning", 2, true),
        ("medium", 2, true),
        ("pretty_mary_da_silva", 1, false),
    ] {
        for smart in [true, false] {
            let game = access_menu(id, smart);
            let before = game.menu(Runner);
            assert_eq!(before.len(), max as usize + 1, "{id}");
            wire::checkpoint("decision", &game, None, Runner, &board::view(&game, Runner));
            for n in 0..=max {
                let mut played = restore(&game);
                assert_eq!(before, played.menu(Runner));
                let action = Action::Runner(if numbered {
                    RunnerChoice::Amount(n)
                } else {
                    RunnerChoice::Confirm(n != 0)
                });
                let index = before.iter().position(|a| a == &action).unwrap();
                let source = played
                    .trusted_game()
                    .rig
                    .iter()
                    .find(|p| p.id.name() == id)
                    .unwrap()
                    .uid;
                let fact = recorded_fact("reply", &played, &action);
                assert_eq!(fact["source"]["id"], id);
                assert!(fact.get("instruction").is_none());
                let paid = matches!(id, "nyashia" | "the_twinning");
                if id == "pretty_mary_da_silva" {
                    assert_eq!(fact["answer"], n != 0);
                } else {
                    assert_eq!(fact["amount"], n);
                }
                assert_eq!(
                    fact["reply"],
                    if paid {
                        "powerAccess"
                    } else if id == "medium" {
                        "virusAccess"
                    } else {
                        "freeAccess"
                    }
                );
                played.apply(Runner, played.revision(), index).unwrap();
                let mut seen = 0;
                for _ in 0..48 {
                    played = restore(&played);
                    let g = played.trusted_game();
                    if g.run.is_none() {
                        break;
                    }
                    let side = g.side;
                    let menu = played.menu(side);
                    let i = menu
                        .iter()
                        .position(|a| matches!(a, Action::Encounter(RunChoice::Leave)))
                        .map(|i| {
                            seen += 1;
                            i
                        })
                        .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                        .unwrap_or_else(|| panic!("unexpected {id} menu after {n} {menu:?}"));
                    played.apply(side, played.revision(), i).unwrap();
                }
                let g = played.trusted_game();
                assert!(g.run.is_none());
                assert_eq!(
                    seen,
                    1 + n + i16::from(id == "pretty_mary_da_silva"),
                    "{id}"
                );
                let piece = g.piece(source).unwrap();
                if paid {
                    assert_eq!(piece.power, 2 - n);
                }
                if id == "medium" {
                    assert_eq!(piece.virus, 3);
                }
                assert_eq!(g.runner.credits, 8);
            }
        }
    }
}

#[test]
fn replay_names_the_deposit_even_when_zero_is_selected() {
    let mut game = pending(true);
    let g = game.trusted_game();
    let menu = game.menu(Runner);
    let i = menu
        .iter()
        .position(|a| {
            g.trigger_part(menu, a)
                .is_some_and(|(e, _)| e == Some(trace7_rules::Event::FundDeposit))
        })
        .unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    let game = restore(&game);
    wire::checkpoint("decision", &game, None, Runner, &board::view(&game, Runner));
    for n in [0, 3] {
        let movement = recorded_fact("reply", &game, &Action::Deposit(n));
        assert_eq!(movement["source"]["id"], "algo_trading");
        assert_eq!(movement["amount"], n);
        assert_eq!(movement["reply"], "deposit");
        let mut played = restore(&game);
        let i = played
            .menu(Runner)
            .iter()
            .position(|a| a == &Action::Deposit(n))
            .unwrap();
        played.apply(Runner, played.revision(), i).unwrap();
        assert_eq!(restore(&played).trusted_game().runner.credits, 8 - n);
    }
}

#[test]
fn quoted_access_can_be_declined_or_paid_once_from_the_saved_parent() {
    let mut game=ManualMatch::from_puzzle(&json!({
        "id":"price","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["napd_contract","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4,"deck":["diesel"]}
    })).unwrap();
    let i = proceed_to(&mut game, &Action::Run("rd".into()));
    game.apply(Runner, game.revision(), i).unwrap();
    let steal = Action::Encounter(RunChoice::Steal);
    let i = proceed_to(&mut game, &steal);
    for (group, mut played) in [("resumed", restore(&game)), ("decision", game)] {
        let view = board::view(&played, Runner);
        wire::checkpoint(group, &played, None, Runner, &view);
        assert_eq!(
            trace7_live::manual::view::action(played.trusted_game(), &steal)["creditCost"],
            4
        );
        let facts = Decision::recorded_details(&played, Runner);
        let quote = facts.iter().find(|m| m["kind"] == "steal").unwrap();
        assert_eq!(quote["credits"], 4);
        assert_eq!(quote["card"], json!({"id":"napd_contract"}));
        let mut declined = restore(&played);
        let leave = proceed_to(&mut declined, &Action::Encounter(RunChoice::Leave));
        declined.apply(Runner, declined.revision(), leave).unwrap();
        assert_eq!(declined.trusted_game().runner.credits, 4);
        assert!(declined.trusted_game().runner.scored.is_empty());
        played.apply(Runner, played.revision(), i).unwrap();
        let after = restore(&played);
        assert_eq!(after.trusted_game().runner.credits, 0);
        assert_eq!(after.trusted_game().runner.scored.len(), 1);
    }
}
