//! Copied instructions, redirects and nested decisions from iceCopiesAndTraces.test.ts.
use super::*;
use crate::cards::ice::Template;

// A second, identical instruction still has a different template. Validate
// the captured template on the pending cascade, not the card title or label.
#[track_caller]
fn firing(b: &Board, source: Uid, row: usize) {
    let card = b.game.piece(source).unwrap();
    let cascade = b
        .game
        .cascades()
        .filter(|c| !c.complete && c.ice.uid == source && c.standalone)
        .last()
        .expect("missing pending copy");
    assert_eq!(cascade.rows.len(), 1);
    let firing = &cascade.rows[0];
    assert_eq!(firing.status, run::cascade::Status::Resolving);
    assert_eq!(
        firing.instruction,
        Template::Printed(card.id, (row - 1) as u16)
    );
}

fn current_ice(b: &Board) -> Uid {
    b.game.run.as_ref().unwrap().ice.unwrap()
}

#[test]
fn each_redirect_goes_to_the_chosen_central_and_pays_its_own_exit_cost() {
    for print in ["bullfrog", "sand_storm", "mind_game"] {
        for dest in ["rd", "hq", "archives"] {
            let server = if dest == "hq" { "rd" } else { "hq" };
            let mut b = attack(
                json!(print),
                json!({"server":server,"neighbors":[{"id":dest,"ice":["ice_wall"]}]}),
            );
            let ice = site(&b, server)[0].uid;
            if print != "sand_storm" {
                picks(&mut b, &["#positive", "#zero"]);
            }
            pick_action(
                &mut b,
                |a| matches!(a, Action::CorpChoice(Order::MoveTo(s)) if s == dest),
            );
            if print == "mind_game" {
                let mut out = b.reopen();
                choose(&mut out, "yes");
                assert_eq!(current_ice(&out), ice);
                choose(&mut out, "desperado");
                assert!(out.game.run.is_none());
                assert_eq!(out.game.runner.deck.last().unwrap().id.name(), "desperado");
                choose(&mut b, "no");
                assert_eq!(current_ice(&b), site(&b, dest)[0].uid);
            }
            assert_eq!(b.game.run.as_ref().unwrap().server, dest);
            if print == "bullfrog" {
                assert_eq!(site(&b, dest)[1].uid, ice);
            }
            if print == "sand_storm" {
                assert!(has(&b.game.corp.discard, ice));
            }
        }
    }
}

#[test]
fn trace_psi_and_matching_stack_types_target_the_chosen_card_or_nested_ice() {
    let mut b = encounter("burke_bugs");
    picks(&mut b, &["#positive", "#zero", "crypsis"]);
    resolve(&mut b);
    assert!(!b.game.rig.iter().any(|p| p.id.name() == "crypsis"));
    for corp in [true, false] {
        for print in ["slot_machine", "clairvoyant_monitor"] {
            let mut b = attack(json!(print), json!({"runner":{"deck":vec!["diesel";4]}}));
            let p = if corp {
                &site(&b, "hq")[0]
            } else {
                &b.game.rig[1]
            };
            let (uid, target) = (p.uid, p.id.name());
            if print == "clairvoyant_monitor" {
                picks(&mut b, &["#positive", "#zero"]);
            }
            choose(&mut b, target);
            resolve(&mut b);
            assert_eq!(
                b.game.piece(uid).unwrap().advancement,
                if print == "slot_machine" { 3 } else { 1 }
            );
        }
        let mut b = attack(json!("konjin"), json!({"inner":["ice_wall"]}));
        picks(
            &mut b,
            &[
                "#positive",
                "#zero",
                if corp { "ice_wall" } else { "decline" },
            ],
        );
        resolve(&mut b);
        assert_eq!(b.game.run.is_none(), corp);
    }
}

#[test]
fn jack_out_access_and_breach_decisions_are_independent() {
    for yes in [true, false] {
        let pick = if yes { "yes" } else { "no" };
        let mut b = encounter("cell_portal");
        choose(&mut b, pick);
        assert_eq!(b.game.run.is_none(), yes);
        assert!(!site(&b, "hq")[0].rezzed);
        let mut b = encounter("karuna");
        choose(&mut b, pick);
        resolve(&mut b);
        assert_eq!(b.game.runner.hand.len(), if yes { 3 } else { 1 });
        assert_eq!(b.game.run.is_none(), yes);
        let mut b = attack(
            json!("shiro"),
            json!({"corp":{"deck":["hedge_fund","ballista","project_atlas"]}}),
        );
        picks(&mut b, &["project_atlas", "ballista", pick]);
        resolve(&mut b);
        assert_eq!(b.game.corp.credits, 16 - i16::from(yes));
        assert_eq!(b.game.runner.scored.len(), usize::from(!yes));
    }
    let mut b = encounter("kitsune");
    choose(&mut b, "decline");
    resolve(&mut b);
    assert_eq!(b.game.corp.hand.len(), 4);
    assert_eq!(site(&b, "hq")[0].id.name(), "kitsune");
    assert_eq!(b.game.run.as_ref().unwrap().breach.index, 0);
    assert!(b.accesses.is_empty());

    let mut b = encounter("sadaka");
    let tail = |b: &Board| {
        b.game.corp.deck[3..]
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    };
    let before = tail(&b);
    picks(&mut b, &["shuffle", "no", "decline"]);
    resolve(&mut b);
    assert_ne!(tail(&b), before);
    assert!(b.game.corp.discard.iter().any(|p| p.id.name() == "sadaka"));
    assert_eq!(b.game.corp.hand.len(), 4);
    assert_eq!(b.game.rig.len(), 7);
}

#[test]
fn duplicate_rows_keep_their_identity_through_trace_and_lucky_charm_interrupts() {
    for print in ["eli_1_0", "searchlight"] {
        for number in [1, 2] {
            let setup = position(
                json!("wormhole"),
                json!({
                    "server":"rd","inner":["pup",{"id":print,"counters":{"advancement":2}}],
                    "rig":["lucky_charm"],"corp":{"hand":["hedge_fund"]},
                }),
                Runner,
            );
            let mut b = Board::open(setup);
            b.until_action();
            b.run("hq");
            super::super::roots::finish(&mut b);
            assert_eq!(b.accesses, ["hq"]);
            b.until_action();
            b.run("rd");
            let source = site(&b, "rd")[1].uid;
            copy_row(&mut b, print, number);
            firing(&b, source, number);
            firing(&b.reopen(), source, number);
            if print == "eli_1_0" {
                choose(&mut b, "no");
            }
            resolve(&mut b);
            assert_eq!(b.game.run.is_none(), print == "eli_1_0");
            assert_eq!(b.game.runner.tags, u16::from(print == "searchlight"));
        }
    }
}

#[test]
fn wormhole_uses_the_selected_defender_for_triggers_and_follow_up_chains() {
    for print in [
        "viktor_1_0",
        "ice_wall",
        "meridian",
        "data_raven",
        "snowflake",
        "mind_game",
        "bloom",
    ] {
        for number in 1..=if matches!(print, "viktor_1_0" | "bloom") {
            2
        } else {
            1
        } {
            let mut b = attack(json!("wormhole"), json!({"inner":["pup",print]}));
            let source = site(&b, "hq")[1].uid;
            copy_row(&mut b, print, number);
            if matches!(print, "snowflake" | "mind_game") {
                picks(&mut b, &["#positive", "#zero"]);
            }
            if print == "mind_game" {
                pick_action(
                    &mut b,
                    |a| matches!(a, Action::CorpChoice(Order::MoveTo(s)) if s == "rd"),
                );
                choose(&mut b, "no");
                assert_eq!(b.game.run.as_ref().unwrap().server, "rd");
                continue;
            }
            if print == "bloom" {
                choose(&mut b, "ice_wall");
            }
            keep_defenders(&mut b);
            if print == "bloom" {
                let dest = b
                    .game
                    .servers
                    .iter()
                    .find(|s| s.ice.iter().any(|p| p.id.name() == "ice_wall"))
                    .unwrap();
                assert_eq!(dest.id, if number == 1 { "rd" } else { "hq" });
            }
            if print == "data_raven" {
                assert_eq!(b.game.piece(source).unwrap().power, 1);
            }
            if print == "meridian" {
                assert!(has(&b.game.runner.scored, source));
            }
            assert_eq!(
                b.game.runner.core,
                u8::from(print == "viktor_1_0" && number == 1)
            );
            assert_eq!(
                b.game.run.is_none(),
                matches!(print, "ice_wall" | "snowflake") || print == "viktor_1_0" && number == 2
            );
        }
    }
}

#[test]
fn orion_ravana_and_loki_resolve_bioroid_rows_through_nested_copies() {
    for print in ["orion", "ravana_1_0", "loki"] {
        let mut inner = vec!["eli_1_0", "viktor_1_0"];
        if print == "loki" {
            inner.push("ravana_1_0");
        }
        let mut b = attack(json!(print), json!({"inner":inner}));
        if print == "orion" {
            choose(&mut b, "corroder");
        }
        if print == "loki" {
            choose(&mut b, "ravana_1_0");
        }
        copy_row(&mut b, "viktor_1_0", 1);
        if print != "orion" {
            copy_row(&mut b, "eli_1_0", 2);
        }
        resolve(&mut b);
        assert_eq!(b.game.runner.core, 1);
        assert!(b.game.run.is_none());
    }
    for yes in [true, false] {
        let mut b = encounter("loki");
        choose(&mut b, if yes { "yes" } else { "no" });
        resolve(&mut b);
        assert_eq!(b.game.run.is_some(), yes);
        assert_eq!(b.game.runner.deck.len(), if yes { 12 } else { 7 });
    }
}

#[test]
fn upayoga_repeats_either_row_and_can_nest_another_psi() {
    for number in [1, 2] {
        let mut b = attack(json!("upayoga"), json!({"inner":["snowflake"]}));
        let source = site(&b, "hq")[1].uid;
        picks(&mut b, &["#zero", "#zero"]);
        copy_row(&mut b, "upayoga", number);
        firing(&b, source, number);
        if number == 2 {
            copy_row(&mut b, "snowflake", 1);
        }
        picks(&mut b, &["#positive", "#zero"]);
        resolve(&mut b);
        assert_eq!(b.game.runner.credits, if number == 1 { 14 } else { 16 });
        assert_eq!(b.game.run.is_none(), number == 2);
    }
}

#[test]
fn mycoweb_installs_the_selected_archives_copy_on_rd_or_declines() {
    for install in [true, false] {
        let mut b = encounter("mycoweb");
        let wall = b.game.corp.discard[0].uid;
        if install {
            choose(&mut b, "wall_of_static");
            pick_action(
                &mut b,
                |a| matches!(a, Action::Install{uid,server:Some(site),..} if *uid==wall && site=="rd"),
            );
        } else {
            choose(&mut b, "decline");
        }
        resolve(&mut b);
        assert_eq!(has(&b.game.corp.discard, wall), !install);
        assert_eq!(has(site(&b, "rd"), wall), install);
    }
}

#[test]
fn mycoweb_selects_a_sentry_arrow_then_an_independent_code_gate_arrow() {
    for target in ["whitespace", "anvil"] {
        for number in [1, 2] {
            let mut b = attack(
                json!("mycoweb"),
                json!({"inner":["tithe","whitespace","anvil"],"runner":{"credits":6}}),
            );
            choose(&mut b, "decline");
            copy_row(&mut b, "tithe", number);
            copy_row(&mut b, target, number);
            resolve(&mut b);
            assert_eq!(b.game.runner.hand.len(), if number == 1 { 4 } else { 5 });
            assert_eq!(b.game.run.is_none(), target == "whitespace" && number == 2);
            assert_eq!(
                b.game.runner.credits,
                if number == 2 {
                    6
                } else if target == "whitespace" {
                    3
                } else {
                    5
                }
            );
            assert_eq!(
                b.game.rig.len(),
                7 - usize::from(number == 2 && target == "anvil")
            );
            assert_eq!(
                b.game.corp.credits,
                16 + i16::from(number == 2 || target == "anvil")
            );
        }
    }
    for number in [1, 4] {
        let mut b = attack(json!("mycoweb"), json!({"inner":["mycoweb","whitespace"]}));
        let source = site(&b, "hq")[0].uid;
        choose(&mut b, "decline");
        copy_row(&mut b, "mycoweb", number);
        firing(&b, source, number);
        if number == 4 {
            copy_row(&mut b, "whitespace", 1);
        } else {
            choose(&mut b, "wall_of_static");
        }
        keep_defenders(&mut b);
        assert_eq!(b.game.runner.credits, if number == 4 { 13 } else { 16 });
        assert_eq!(site(&b, "hq").len(), if number == 1 { 4 } else { 3 });
    }
}

#[test]
fn grail_ice_can_reveal_a_second_arrow_without_spending_the_hq_copy() {
    for print in ["merlin", "galahad", "lancelot"] {
        for reveal in [true, false] {
            let mut b = attack(
                json!({"id":print,"rezzed":true,"hosted":[{"id":"botulus","counters":{"virus":1}}]}),
                json!({"corp":{"hand":["merlin","lancelot"]}}),
            );
            choose(&mut b, if reveal { "lancelot" } else { "decline" });
            if b.offers()
                .iter()
                .any(|a| a["mode"] == "decline" && a["kind"] == "choice")
            {
                choose(&mut b, "decline");
            }
            assert_eq!(
                b.game.run.as_ref().unwrap().subs.len(),
                if reveal { 2 } else { 1 }
            );
            break_row(&mut b, "botulus", 0);
            if reveal {
                choose(&mut b, "corroder");
            }
            resolve(&mut b);
            assert!(b.game.run.is_some());
            assert_eq!(b.game.corp.hand.len(), 2);
            assert_eq!(
                b.game.rig.iter().any(|p| p.id.name() == "corroder"),
                !reveal
            );
            assert_eq!(b.game.runner.hand.len(), 5);
        }
    }
}

#[test]
fn second_mycoweb_can_discount_a_rez_or_start_another_sentry_arrow() {
    for number in [2, 3] {
        let mut b = attack(
            json!("mycoweb"),
            json!({"inner":["mycoweb",{"id":"eli_1_0","rezzed":false},"tithe"]}),
        );
        let source = site(&b, "hq")[0].uid;
        picks(&mut b, &["decline", "decline"]);
        copy_row(&mut b, "tithe", 2);
        copy_row(&mut b, "mycoweb", number);
        firing(&b, source, number);
        if number == 2 {
            choose(&mut b, "eli_1_0");
        } else {
            copy_row(&mut b, "tithe", 1);
        }
        resolve(&mut b);
        assert_eq!(site(&b, "hq")[1].rezzed, number == 2);
        assert_eq!(b.game.runner.hand.len(), if number == 2 { 5 } else { 4 });
        assert_eq!(b.game.corp.credits, if number == 2 { 16 } else { 17 });
    }
}
