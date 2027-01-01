//! Run interruptions and turn-start decisions with real seat receipts.
//! Table authenticates and restores each committed step before the next pick.
use super::*;
use trace7_rules::runner::Choice;

// runnerOrder:6
#[test]
fn the_first_corp_stop_is_spent_even_when_a_different_source_prevents_it() {
    for branch in ["charm", "pay", "decline"] {
        let mut t = Table::position(json!({
            "id":"quoted", "side":"runner", "clicks":4, "target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
                    "hand":["hedge_fund"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":30,
                      "hand":["shred"],"deck":["sure_gamble"]},
            "rig":["lucky_charm"], "flags":{"success:hq":1},
            "servers":[{"id":"remote1","ice":["palisade","palisade"],
                        "root":[{"id":"regolith_mining_license","rezzed":false}]}]
        }));
        let g = t.game.trusted_game();
        let site = g.server("remote1").unwrap();
        let (inner, outer) = (site.ice[0].uid, site.ice[1].uid);
        assert!(site.ice.iter().all(|p| p.rezzed));
        let payment = g.corp.hand[0].uid;
        let shred = g.runner.hand[0].uid;
        let charm = g.rig[0].uid;
        let mut order_count = 0;
        let mut taxes = 0;
        t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==shred));
        t.step(Action::Runner(Choice::Run("remote1".into())));
        for _ in 0..64 {
            let g = t.game.trusted_game();
            let Some(run) = g.run.as_ref() else { break };
            let menu = t.game.menu(g.side);
            let order = |uid| Action::Runner(Choice::Order(uid));
            let next = if menu.contains(&order(charm)) {
                assert!(menu.contains(&order(shred)));
                assert_eq!(run.ice, Some(outer));
                order_count += 1;
                let other = &t.last()[Corp as usize]["runner"]["other"];
                let printed = other
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["id"] == "shred")
                    .unwrap();
                assert_eq!(printed["runLimits"][0]["used"], true);
                order(if branch == "charm" { charm } else { shred })
            } else if menu.contains(&Action::Answer(true)) {
                if g.side == Corp {
                    taxes += 1;
                    assert_eq!(g.prompt.unwrap().source, shred);
                    assert_eq!(run.ice, Some(outer));
                    Action::Answer(branch == "pay")
                } else {
                    assert_eq!(g.prompt.unwrap().source, charm);
                    assert_eq!(
                        run.ice,
                        Some(if branch == "decline" { inner } else { outer })
                    );
                    Action::Answer(true)
                }
            } else if menu.contains(&Action::Continue) {
                Action::Continue
            } else {
                Action::Encounter(RunChoice::Leave)
            };
            t.apply(next);
        }
        let g = t.game.trusted_game();
        assert!(g.run.is_none(), "{branch}");
        assert_eq!(order_count, 1);
        assert_eq!(taxes, usize::from(branch != "charm"));
        assert_eq!(
            g.corp.discard.iter().any(|p| p.uid == payment),
            branch == "pay"
        );
        assert_eq!(
            g.corp.hand.iter().any(|p| p.uid == payment),
            branch != "pay"
        );
        assert_eq!(
            g.this_turn
                .successful
                .servers()
                .iter()
                .any(|s| s == "remote1"),
            branch == "decline"
        );
        assert!(g.runner.removed.iter().any(|p| p.uid == charm));
        let expected = if branch == "decline" {
            json!(["shred", "lucky_charm"])
        } else {
            json!(["lucky_charm"])
        };
        for seat in VIEWERS {
            let views = t.frames.iter().map(|f| f.view(seat)).collect::<Vec<_>>();
            let events = views
                .iter()
                .flat_map(|v| v["events"].as_array().unwrap())
                .filter(|e| e["kind"] == "prevent" && e["intercept"] == "endRun")
                .map(|e| e["id"].clone())
                .collect::<Vec<_>>();
            assert_eq!(json!(events), expected, "{branch} {seat}");
            // The seat protocol emits each completed sequence once. Include
            // both ice even when the run advances across separate commands.
            let prevented = views
                .iter()
                .flat_map(|v| v["cascades"].as_array().into_iter().flatten())
                .filter(|c| c["complete"] == true)
                .flat_map(|c| c["rows"][0]["prevented"].as_array().into_iter().flatten())
                .map(|p| p["source"].clone())
                .collect::<Vec<_>>();
            assert_eq!(json!(prevented), expected, "{branch} {seat}");
        }
    }
}

fn until_runner_start(t: &mut Table) {
    until(t, |g, _| {
        g.active == Runner && matches!(g.phase, Phase::Runner | Phase::Choice | Phase::Action)
    });
}

#[test]
fn a_breach_assignment_shows_the_reacting_copy_before_the_public_choice() {
    for site in [None, Some("hq")] {
        let mut t = placed(&["security_testing"], |_| {});
        until_runner_start(&mut t);
        let g = t.game.trusted_game();
        let source = g.handle(&g.rig[0]);
        let question = t.frames.last().unwrap();
        for viewer in VIEWERS {
            let view = question.view(viewer);
            // The reaction banner is live decision metadata. Public
            // recordings carry only the committed server declaration.
            if matches!(viewer, "corp" | "runner") {
                assert_eq!(view["reaction"], json!({"source":"security_testing"}));
            } else {
                assert!(view.get("reaction").is_none(), "{viewer}");
            }
            assert!(view.get("choices").is_none(), "{viewer}");
        }
        assert!(t.game.menu(Corp).is_empty());
        play(
            &mut t,
            Action::Runner(Choice::Assign(site.map(String::from))),
        );
        for viewer in VIEWERS {
            let view = t.frames.last().unwrap().view(viewer);
            assert!(view.get("reaction").is_none(), "{viewer}");
            if let Some(site) = site {
                let choice = &view["choices"][0];
                assert_eq!(choice["id"], "security_testing");
                assert_eq!(choice["source"], source);
                assert_eq!(choice["server"], site);
            } else {
                assert!(view.get("choices").is_none(), "{viewer}");
            }
        }
    }
}

// runnerOrder:115
#[test]
fn three_mark_sources_identify_one_server_and_do_not_delay_income() {
    let mut t = placed(&["info_bounty", "tunnel_vision", "rezeki"], |g| {
        g.runner.identity.id = id("nyusha_sable_sintashta_symphonic_prodigy").unwrap();
    });
    let before = t.game.trusted_game().runner.credits;
    until_runner_start(&mut t);
    let g = t.game.trusted_game();
    assert_eq!(g.phase, Phase::Action, "{:?}", t.game.menu(g.side));
    assert_eq!(g.runner.credits, before + 1);
    let mark = g.runner_state.this_turn.mark.as_deref().unwrap();
    assert!(matches!(mark, "hq" | "rd" | "archives"));
    let announcements = t
        .frames
        .iter()
        .flat_map(|f| f.seats[Runner as usize]["logMessages"].as_array().unwrap())
        .filter(|r| has_argument(&r["message"], &json!({"key":"Mark"})))
        .count();
    assert_eq!(announcements, 1);
}

// runnerOrder:127
#[test]
fn the_routine_payout_precedes_the_optional_reveal_and_the_decline_stays_private() {
    for reveal in [true, false] {
        let mut t = placed(&["daily_casts"], |g| {
            g.rig[0].credits = 8;
            g.runner.identity.id = id("muslihat_multifarious_marketeer").unwrap();
            g.runner.deck[0].id = id("cleaver").unwrap();
        });
        let g = t.game.trusted_game();
        let top = g.runner.deck[0].uid;
        let before = g.runner.credits;
        until_runner_start(&mut t);
        let g = t.game.trusted_game();
        assert_eq!(g.runner.credits, before + 2);
        assert_eq!(g.rig[0].credits, 6);
        let prompt = &t.last()[Runner as usize]["promptMessage"];
        assert_eq!(prompt["key"], "Reveal {0} and add it to your grip?");
        assert!(has_argument(prompt, &printed_title(id("cleaver").unwrap())));
        assert!(!named(&t, "corp", "cleaver"));
        play(&mut t, Action::Answer(reveal));
        until_runner_start(&mut t);
        let g = t.game.trusted_game();
        assert_eq!(g.phase, Phase::Action);
        assert_eq!(g.runner.hand.iter().any(|p| p.uid == top), reveal);
        assert_eq!(g.runner.deck.iter().any(|p| p.uid == top), !reveal);
        for seat in ["corp", "public"] {
            assert_eq!(named(&t, seat, "cleaver"), reveal, "{seat}");
        }
    }
}
