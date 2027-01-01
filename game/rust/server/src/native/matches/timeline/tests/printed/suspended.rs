//! Commands and information that must survive a suspended card effect.
use super::*;
use crate::native::matches::perspective;
use trace7_live::manual::{CorpChoice, Kind};

fn successful(layout: Value) -> Table {
    let mut t = Table::open(Corp, layout);
    let mut state = t.game.trusted_game().clone();
    state.last_runner.successful.ensure_total(1);
    t.game = ManualMatch::opened(state);
    t.timing.configure(&mut t.game);
    t.act("credit");
    t
}

#[test]
fn same_advancement_menu_preserves_the_selected_amount_and_price() {
    let mut balances = vec![];
    let mut targets = vec![];
    for amount in [1, 2] {
        let mut t = successful(json!({
            "corp":{"hand":["focus_group"],"credits":10},
            "runner":{"hand":["sure_gamble","sure_gamble"]},
            "rig":["cleaver"],"servers":[{"id":"hq","ice":["palisade"]}]
        }));
        t.play("focus_group");
        let event = t
            .game
            .menu(Corp)
            .iter()
            .position(|a| *a == Action::CorpChoice(CorpChoice::Type(Kind::Event)))
            .unwrap();
        let selected = t.menu()[event].clone();
        t.apply(&selected);
        t.take(|a| a["mode"] == amount);
        targets.push(t.game.menu(Corp).to_vec());
        let g = t.game.trusted_game();
        let slot = g.handle(&g.rig[0]);
        let target = t.offer(|a| a["card"] == slot);
        t.resume();
        t.apply(&target);
        let g = t.game.trusted_game();
        assert_eq!(g.rig[0].advancement, amount);
        balances.push(g.corp.credits);
    }
    assert_eq!(targets[0], targets[1]);
    assert_eq!(balances[0], balances[1] + 1);
}

#[test]
fn declining_a_nested_draw_resumes_only_the_selected_second_effect() {
    let mut menus = vec![];
    for (mode, extra) in [("gain", 0), ("gain-draw", 3)] {
        let mut t = Table::open(
            Corp,
            json!({
                "corp":{"identity":"the_zwicky_group_invisible_hands","hand":["predictive_planogram"],"deck":vec!["hedge_fund";5]},
                "runner":{"tags":1}
            }),
        );
        t.play("predictive_planogram");
        t.act(mode);
        menus.push(t.game.menu(Corp).to_vec());
        let before = t.game.trusted_game().corp.hand.len();
        let decline = t.offer(|a| a["answer"] == false && a["pickPurpose"] == "draw");
        t.resume();
        t.apply(&decline);
        assert_eq!(t.game.trusted_game().corp.hand.len(), before + extra);
    }
    assert_eq!(menus[0], menus[1]);
}

#[test]
fn sealed_wager_replay_binds_the_stake_without_identifying_it_to_other_seats() {
    use trace7_live::manual::RunnerChoice;
    for timing in [Timing::smart(), Timing::manual()] {
        for (print, kind) in [("push_your_luck", "parity"), ("rigged_results", "exact")] {
            let mut table = Table::with_timing(
                Runner,
                json!({
                    "runner":{"hand":[print]},
                    "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
                }),
                timing.clone(),
            );
            for _ in 0..4 {
                if table.menu().iter().any(|a| a["kind"] == "play") {
                    break;
                }
                table.act("continue");
            }
            table.play(print);
            let mut masked = None;
            for n in [0, 1] {
                let mut t = table.fork();
                let bid = if kind == "parity" {
                    Action::Bid(n)
                } else {
                    Action::Runner(RunnerChoice::Amount(n))
                };
                let i = t.game.menu(Runner).iter().position(|a| *a == bid).unwrap();
                let pick = &t.menu()[i];
                let balance = t.game.trusted_game().runner.credits;
                t.resume();
                let recorded = Decision::recorded_details(&t.game, Runner);
                assert_eq!(recorded[i]["kind"], "bid");
                assert_eq!(recorded[i]["contest"], kind);
                assert_eq!(recorded[i]["source"]["id"], print);
                assert_eq!(recorded[i]["credits"], n);
                let decision = t.apply(pick);
                assert_eq!(decision.caption(Corp), "Runner decision");
                t.resume();
                assert_eq!(t.side(), Corp);
                assert_eq!(t.game.trusted_game().runner.credits, balance);
                let peer = t.view(Corp);
                let public =
                    perspective::project(&[peer.clone(), t.view(Runner)], "public").unwrap();
                let views = (peer, public);
                if let Some(expected) = &masked {
                    assert_eq!(expected, &views);
                }
                masked = Some(views);
            }
        }
    }
}

#[test]
fn reopening_at_either_psi_bid_protects_the_first_bid_and_debits_once() {
    for print in ["cerebral_cast", "voter_intimidation"] {
        let mut t = successful(json!({
            "corp":{"hand":[print],"credits":8},
            "runner":{"scored":["hostile_takeover"]},
            "rig":["kati_jones","daily_casts"]
        }));
        let g = t.game.trusted_game();
        let operation = g.corp.hand[0].uid;
        let kati = g.rig[0].uid;
        let slot = g.handle(&g.rig[0]);
        t.play(print);
        let g = t.game.trusted_game();
        let (corp, runner) = (g.corp.credits, g.runner.credits);
        assert_eq!(t.view(Corp)["psiBid"]["id"], print);
        let mut equal = t.fork();
        equal.take(|a| a["mode"] == 1);
        t.take(|a| a["mode"] == 2);
        let mut restored = t.fork();
        let spectator = |table: &Table| {
            perspective::project(&[Corp, Runner].map(|s| table.view(s)), "public").unwrap()
        };
        assert_eq!(equal.view(Runner), restored.view(Runner));
        assert_eq!(spectator(&equal), spectator(&restored));
        for (game, matched) in [(&mut equal, true), (&mut t, false), (&mut restored, false)] {
            assert_eq!(game.game.trusted_game().corp.credits, corp);
            game.take(|a| a["mode"] == 1);
            if !matched {
                let seat = game.side();
                assert_eq!(game.game.trusted_game().prompt.unwrap().source, operation);
                if print == "cerebral_cast" {
                    assert_eq!(seat, Runner);
                    let offer = game
                        .game
                        .menu(seat)
                        .iter()
                        .position(|a| matches!(a, trace7_live::manual::Action::Answer(true)))
                        .unwrap();
                    let choice = game.menu()[offer].clone();
                    game.apply(&choice);
                } else {
                    assert_eq!(seat, Corp);
                    game.take(|a| a["card"] == slot);
                }
            }
            let g = game.game.trusted_game();
            assert_eq!(g.corp.credits, corp - if matched { 1 } else { 2 });
            assert_eq!(g.runner.credits, runner - 1);
            assert_eq!(
                g.runner.tags,
                u16::from(!matched && print == "cerebral_cast")
            );
            assert_eq!(
                g.runner.discard.iter().any(|p| p.uid == kati),
                !matched && print == "voter_intimidation"
            );
            assert!(g.corp.discard.iter().any(|p| p.uid == operation));
        }
        let state = |table: &Table| {
            let mut bytes = vec![];
            table.game.write_position(&mut bytes);
            bytes
        };
        assert_eq!(state(&t), state(&restored));
    }
}

#[test]
fn replaying_a_score_ability_after_scoring_and_forfeiting_never_scores_a_second_copy() {
    let mut t = Table::open(
        Corp,
        json!({
            "servers":[{"id":"hq","ice":[{"id":"next_bronze","rezzed":true}]},
                {"id":"remote1","root":[{"id":"bifrost_array","counters":{"advancement":4}}]}],
            "corp":{"credits":10,"hand":["24_7_news_cycle"],"scored":["next_wave_2"]},
            "runner":{"credits":10,"hand":["sure_gamble","sure_gamble"]}
        }),
    );
    t.take(|a| a["id"] == "bifrost_array" && a["kind"] == "score");
    t.take(|a| a["id"] == "next_wave_2");
    for answer in [true, false] {
        let mut branch = t.fork();
        branch.take(|a| a["answer"] == answer);
        let g = branch.game.trusted_game();
        assert_eq!(g.runner.core, u8::from(answer));
        assert_eq!(g.corp.scored.len(), 2);
        branch.play("24_7_news_cycle");
        branch.take(|a| a["id"] == "bifrost_array");
        branch.resume();
        branch.take(|a| a["answer"] == answer);
        let g = branch.game.trusted_game();
        assert_eq!(g.runner.core, 2 * u8::from(answer));
        assert_eq!(
            g.corp
                .scored
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            ["next_wave_2"]
        );
        assert_eq!(g.corp.discard[0].id.name(), "24_7_news_cycle");
    }
}

#[test]
fn nested_installs_resume_each_replication_and_can_stop_before_the_third_copy() {
    let chip = "akamatsu_mem_chip";
    let mut t = Table::open(
        Runner,
        json!({
            "rig":["bazaar","replicator"],
            "runner":{"credits":10,"hand":[chip],"deck":[chip,chip]}
        }),
    );
    t.take(|a| a["id"] == chip);
    for copies in [1, 2] {
        t.take(|a| a["id"] == "replicator");
        t.take(|a| a["answer"] == true);
        t.take(|a| a["id"] == chip);
        t.resume();
        if copies == 2 {
            let mut skip = t.fork();
            skip.take(|a| a["kind"] == "choice");
            let g = skip.game.trusted_game();
            assert_eq!(g.rig.iter().filter(|p| p.id.name() == chip).count(), 2);
            assert_eq!(g.runner.hand[0].id.name(), chip);
            assert_eq!(g.runner.credits, 8);
        }
        t.take(|a| a["id"] == chip);
        t.resume();
    }
    t.take(|a| a["id"] == "replicator");
    t.resume();
    t.take(|a| a["answer"] == false);
    let g = t.game.trusted_game();
    assert_eq!(g.rig.iter().filter(|p| p.id.name() == chip).count(), 3);
    assert_eq!(g.runner.credits, 7);
}
