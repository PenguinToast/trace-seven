//! tests/ai/runnerOptional.test.ts. Exercise optional decisions in the
//! actual windows, with only the Runner's view and published decklists.
use super::*;
use trace7_rules::{Side::Corp, cards::Central};

fn probe(setup: Value, list: Value) -> Pilot {
    let mut p = access_position(setup);
    p.opponent = serde_json::from_value(list).unwrap();
    p
}
fn enter(p: &mut Pilot, server: &str) {
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some(server));
}

fn play(p: &mut Pilot) {
    for _ in 0..96 {
        if p.game.phase == Phase::Action || p.game.winner.is_some() {
            return;
        }
        if p.game.side == Corp {
            if p.game.actions().contains(&Action::Continue) {
                p.pass()
            } else {
                p.apply(p.game.actions().remove(0));
            }
        } else {
            let v = p.observe();
            let next = p.step();
            if next.answer == Some(true) {
                assert!(
                    !Seat::new(&v, &p.memory, p.context()).generic_yes(&next),
                    "{next:?}"
                );
            }
        }
    }
    panic!("did not settle");
}

#[test]
fn trash_an_unrezzed_draw_engine_only_where_its_bonus_is_live() {
    for protected in [false, true] {
        let mut p = probe(
            json!({"clicks":3,"runner":{"credits":3},
                "corp":{"credits":0},
                "servers":[{"id":"remote1","root":[{"id":"sensie_actors_union","rezzed":false}],
                    "ice":if protected {json!([{"id":"ice_wall","rezzed":false}])} else {json!([])}}]
            }),
            json!({"sensie_actors_union":3,"ice_wall":3,"hedge_fund":3}),
        );
        enter(&mut p, "remote1");
        settle(&mut p);
        assert_eq!(
            p.game
                .corp
                .discard
                .iter()
                .any(|c| c.id == id("sensie_actors_union").unwrap()),
            !protected
        );
        assert_eq!(p.game.runner.credits, if protected { 3 } else { 1 });
        assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    }
}

#[test]
fn do_not_revisit_a_trap_when_access_cannot_steal_or_trash() {
    let mut p = probe(
        json!({"clicks":1,"servers":[{"id":"remote1","root":["ganked","pad_campaign"],"ice":[{"id":"ansel_1_0","rezzed":true}]}]}),
        json!({"ansel_1_0":1,"ganked":1}),
    );
    enter(&mut p, "remote1");
    let mut resolved = false;
    for _ in 0..96 {
        if p.game.run.is_none() {
            break;
        }
        let v = p.observe();
        let legal = p.game.actions();
        let key = |a: &Offer| match a.kind {
            OfferKind::Choice if a.pick_purpose == Some(PickPurpose::AccessLimit) => 9,
            _ if a.answer == Some(true) => 7,
            _ if a.id == id("ganked").ok() => 6,
            _ if a.id == id("ansel_1_0").ok() => 5,
            _ if a.server.as_deref() == Some("remote1") => 4,
            OfferKind::Continue => 3,
            _ => 0,
        };
        let m = v
            .offers
            .iter()
            .enumerate()
            .max_by_key(|(_, a)| key(a))
            .unwrap()
            .0;
        if v.offers
            .iter()
            .any(|a| a.pick_purpose == Some(PickPurpose::AccessLimit))
        {
            assert!(p.game.run.as_ref().unwrap().steal_locked());
            assert_eq!(p.step().answer, Some(false));
            resolved = true;
        } else if v.side == Runner
            && !v
                .offers
                .iter()
                .any(|a| a.pick_purpose == Some(PickPurpose::Access))
            && legal.contains(&Action::Continue)
        {
            p.pass()
        } else {
            p.apply(legal[m].clone());
        }
    }
    assert!(resolved);
    assert!(p.game.run.is_none());
    assert!(
        p.game
            .server("remote1")
            .unwrap()
            .root
            .iter()
            .any(|c| c.id == id("ganked").unwrap())
    );
}

#[test]
fn extra_access_uses_the_breach_site_and_respects_the_full_clear_and_both_lists() {
    for (clicks, kill, tagged, hq, bonus, expected) in [
        (0, true, true, 2, 0, 0),
        (0, false, false, 2, 0, 0),
        (0, false, true, 2, 0, 1),
        (1, true, false, 2, 0, 1),
        (1, false, true, 1, 0, 0),
        (1, false, true, 2, 1, 0),
    ] {
        let mut p = probe(
            json!({"clicks":clicks+1,"runner":{"credits":2,"hand":vec!["sure_gamble";3]},"rig":["rotary"],"corp":{"hand":vec!["hedge_fund";hq]}}),
            if kill {
                json!({"end_of_the_line":2})
            } else {
                json!({"hedge_fund":3})
            },
        );
        p.own = List::from([(
            id(if tagged {
                "manuel_lattes_de_moura"
            } else {
                "sure_gamble"
            })
            .unwrap(),
            3,
        )]);
        p.game.turn_effects.central_extra_access = bonus;
        enter(&mut p, "archives");
        p.game.run.as_mut().unwrap().breach.target = Some(Central::Hq);
        let mut accesses = 0;
        for _ in 0..60 {
            if p.game.run.is_none() {
                break;
            }
            if p.game.side == Runner {
                let v = p.observe();
                if v.accessing.is_some() {
                    accesses = accesses.max(v.access_index);
                }
                let next = p.step();
                if next.answer == Some(true) {
                    assert!(!Seat::new(&v, &p.memory, p.context()).generic_yes(&next));
                }
            } else {
                p.pass();
            }
        }
        assert_eq!(
            accesses,
            1 + bonus as usize + p.game.runner.tags as usize,
            "{clicks} {kill} {tagged} {hq} {bonus}"
        );
        assert_eq!(
            p.game.runner.tags, expected,
            "{clicks} {kill} {tagged} {hq} {bonus}"
        );
    }
}

#[test]
fn do_not_pay_a_random_grip_cost_that_enables_flatline() {
    for n in [4, 5] {
        let mut p = probe(
            json!({"runner":{"hand":vec!["sure_gamble";n]},"rig":["mystic_maemi"]}),
            json!({"end_of_the_line":2}),
        );
        let uid = p.game.rig[0].uid;
        p.game.rig[0].credits = 3;
        p.game.runner.tags = 1;
        p.game.runner.clicks = 0;
        p.choose(|a| a.kind == "end-turn");
        play(&mut p);
        assert_eq!(p.game.runner.discard.iter().any(|c| c.uid == uid), n == 4);
        assert_eq!(p.game.rig.iter().any(|c| c.uid == uid), n == 5);
        assert_eq!(p.game.runner.hand.len(), 4);
    }
}

#[test]
fn bypass_only_if_the_normal_break_is_not_affordable() {
    for (credits, left) in [(4, 3), (0, 0)] {
        let mut p = probe(
            json!({"runner":{"credits":credits},"rig":["curupira"],"servers":[{"id":"hq","ice":[{"id":"ping","rezzed":true}]}]}),
            json!({"ping":3}),
        );
        p.game.rig[0].power = 3;
        enter(&mut p, "hq");
        // Stop after the bypass decision. A later full break awards a
        // new counter independently of the paid encounter prompt.
        for _ in 0..30 {
            if p.game.side == Corp {
                p.pass();
                continue;
            }
            let next = p.step();
            if matches!(
                next.interaction,
                Some(trace7_rules::observation::Interaction::Bypass)
            ) || next.answer.is_some()
            {
                assert_eq!(next.answer, Some(credits == 0));
                break;
            }
        }
        assert_eq!(p.game.rig[0].power, left, "{credits}");
    }
}

fn mark(p: &mut Pilot) {
    p.game.runner_state.marked_ice.push((
        p.game.rig[0].uid,
        Some(p.game.server("hq").unwrap().ice[0].uid),
    ));
}
#[test]
fn combine_a_marked_break_with_a_single_round_to_keep_the_killer() {
    let mut p = probe(
        json!({"rig":["boomerang","revolver"],"corp":{"hand":["send_a_message"]},"servers":[{"id":"hq","ice":[{"id":"biawak","rezzed":true}]},{"id":"remote1","root":["send_a_message"],"ice":[{"id":"ballista","rezzed":true}]}]}),
        json!({"biawak":1,"send_a_message":2,"ballista":1}),
    );
    mark(&mut p);
    p.game.rig[1].power = 2;
    let (tool, killer) = (p.game.rig[0].uid, p.game.rig[1].uid);
    let first = p.game.corp.hand[0].uid;
    let last = p.game.server("remote1").unwrap().root[0].uid;
    enter(&mut p, "hq");
    play(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == first));
    assert!(!p.game.rig.iter().any(|c| c.uid == tool));
    assert_eq!(
        p.game.rig.iter().find(|p| p.uid == killer).unwrap().power,
        1
    );
    enter(&mut p, "remote1");
    play(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
    assert!(p.game.runner.scored.iter().any(|c| c.uid == last));
}

#[test]
fn reusable_breaker_wins_a_credit_price_tie_against_finite_power() {
    let mut p = probe(
        json!({"rig":["revolver","carmen"],"corp":{"hand":["send_a_message"]},"servers":[{"id":"hq","ice":[{"id":"f2p","rezzed":true}]}]}),
        json!({"f2p":1,"send_a_message":1}),
    );
    p.game.rig[0].power = 6;
    let first = p.game.corp.hand[0].uid;
    enter(&mut p, "hq");
    play(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == first));
    assert_eq!(p.game.rig[0].power, 6);
}

#[test]
fn reserve_a_steal_fee_if_advancement_can_only_land_on_ice() {
    for remote in [false, true] {
        let mut setup = json!({"runner":{"credits":5},"rig":["boomerang","shibboleth"],"servers":[{"id":"hq","ice":[{"id":"syailendra","rezzed":true}]}]});
        if remote {
            setup["servers"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":"remote1","root":["send_a_message"]}));
        } else {
            setup["corp"] = json!({"hand":["bellona"]});
        }
        let mut p = probe(
            setup,
            json!({"syailendra":1,"bellona":1,"send_a_message":1}),
        );
        mark(&mut p);
        p.game.runner.points = 4;
        enter(&mut p, "hq");
        play(&mut p);
        if !remote {
            assert_eq!(p.game.winner, Some(Runner));
        }
        assert_eq!(
            p.game.server("hq").unwrap().ice[0].advancement,
            i16::from(!remote)
        );
    }
}

#[test]
fn reserve_a_once_per_turn_bypass_for_uncovered_inner_ice() {
    for covered in [false, true] {
        let mut rig = vec!["malandragem"];
        if covered {
            rig.push("curupira");
        }
        let mut p = probe(
            json!({"rig":rig,"servers":[{"id":"remote1","root":["send_a_message"],"ice":[{"id":"flyswatter","rezzed":true},{"id":"ping","rezzed":true}]}]}),
            json!({"send_a_message":1,"flyswatter":1,"ping":1,"hedge_fund":8}),
        );
        p.game.rig[0].power = 2;
        p.game.runner.points = 3;
        p.game.server_mut("remote1").unwrap().root[0].faceup = true;
        if !covered {
            assert_ne!(p.pick().server.as_deref(), Some("remote1"));
            continue;
        }
        assert_eq!(p.step().server.as_deref(), Some("remote1"));
        play(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
        assert_eq!(p.game.rig[0].power, 1);
    }
}

#[test]
fn the_last_click_bypass_must_account_for_an_unused_stop() {
    let mut p = probe(
        json!({"clicks":1,"corp":{"identity":"leo_construction_labor_solutions"},"rig":["malandragem"],"servers":[{"id":"remote1","root":["offworld_office"],"ice":[{"id":"bran_1_0","rezzed":true}]}]}),
        json!({"offworld_office":1,"bran_1_0":1,"hedge_fund":8}),
    );
    let uid = p.game.rig[0].uid;
    p.game.rig[0].power = 2;
    p.game.runner.points = 4;
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.corp.identity.used = Some(p.game.serial);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    play(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
    assert!(!p.game.rig.iter().any(|c| c.uid == uid));
}

#[test]
fn a_rezzed_bioroid_in_the_root_can_stop_a_bypass_even_when_the_ice_cannot() {
    let mut p = probe(
        json!({"clicks":1, "corp":{"identity":"leo_construction_labor_solutions"},
            "rig":["malandragem"],
            "servers":[{"id":"remote1","root":["offworld_office",{"id":"mercia_b4ll4rd","rezzed":true}],
                "ice":[{"id":"ice_wall","rezzed":true}]}]}),
        json!({"offworld_office":1,"mercia_b4ll4rd":1,"ice_wall":1,"hedge_fund":8}),
    );
    p.game.rig[0].power = 2;
    p.game.runner.points = 4;
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.server_mut("remote1").unwrap().root[1].rezzed = false;
    assert_eq!(p.pick().server.as_deref(), Some("remote1"));
}

#[test]
fn generic_reveal_focused_on_a_companion_is_not_its_upkeep() {
    let p = probe(
        json!({"rig":["trickster_taka"]}),
        json!({"end_of_the_line":1}),
    );
    let mut v = p.observe();
    v.phase = "choice";
    v.focus = Some(v.rig.remove(0));
    v.offers = [false, true]
        .map(|answer| Offer {
            kind: OfferKind::Choice,
            answer: Some(answer),
            pick_purpose: Some(PickPurpose::Optional),
            ..Offer::default()
        })
        .into();
    let answer = crate::decide(&v, &p.memory, p.context()).unwrap().index;
    assert!(Seat::new(&v, &p.memory, p.context()).generic_yes(&v.offers[answer]));
    assert_eq!(v.offers[answer].answer, Some(true));
}

#[test]
fn prevent_a_dangerous_tag_and_decline_a_voluntary_one() {
    let mut p = probe(
        json!({"runner":{"credits":4},"corp":{"hand":["sync_rerouting"]}}),
        json!({"end_of_the_line":2,"sync_rerouting":1,"increased_drop_rates":1}),
    );
    let mut upgrade = p.game.corp.deck.pop().unwrap();
    upgrade.id = id("increased_drop_rates").unwrap();
    upgrade.faceup = true;
    p.game.corp.discard.push(upgrade);
    p.game.bad_pub = 1;
    enter(&mut p, "archives");
    p.game.runner.clicks = 0;
    let mut operation = p.game.corp.hand.remove(0);
    operation.faceup = true;
    p.game.corp.resolving.push(operation);
    play(&mut p);
    assert_eq!(p.game.bad_pub, 0);
    p.game.runner.clicks = 1;
    enter(&mut p, "hq");
    play(&mut p);
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.runner.tags, 0);
}

#[test]
fn keep_the_income_and_decline_a_losing_mark_run() {
    let mut p = probe(
        json!({"runner":{"credits":1,"hand":["carpe_diem"]},"servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":true}]}]}),
        json!({"palisade":3}),
    );
    // The reference starts after the printed price was paid.
    p.game.runner.credits += p.game.runner.hand[0].id.card().cost.unwrap();
    p.game.runner_state.this_turn.mark = Some("hq".into());
    p.choose(|a| a.id == id("carpe_diem").ok() && a.kind == "play");
    play(&mut p);
    assert_eq!(p.game.runner.credits, 5);
    assert!(p.game.run.is_none());
}

fn attack_this_turn(p: &mut Pilot) {
    let mut actions = Vec::new();
    for _ in 0..8 {
        if p.game.runner.clicks == 0 || p.game.runner.points > 0 {
            break;
        }
        let a = p.step();
        actions.push((a.kind, a.id, a.server));
        play(p);
    }
    assert_eq!(p.game.runner.points, 2, "{actions:?}");
}

#[test]
fn portable_bypass_opens_a_central_before_spending_clicks_on_more_cards() {
    for vulnerable in [false, true] {
        let mut p = probe(
            json!({"clicks":4,"rig":if vulnerable {vec!["datasucker"]}else{vec![]},"runner":{"credits":23,"hand":["malandragem","hermes","lie_low","hermes","malandragem"]},
            "corp":{"identity":"leo_construction_labor_solutions","hand":["hedge_fund"],"deck":["offworld_office","hedge_fund"]},
            "servers":[{"id":"rd","ice":[{"id":"bumi_1_0","rezzed":true}]},{"id":"hq","ice":[{"id":"bran_1_0","rezzed":true}]}]}),
            json!({"offworld_office":1,"hedge_fund":2,"bumi_1_0":1,"bran_1_0":1}),
        );
        p.game.corp.points = 3;
        let first = p.step();
        // With no installed programs, one click buys off the core
        // damage. With a valuable program at risk, buy the bypass.
        if vulnerable {
            assert_eq!(first.id, id("malandragem").ok());
        } else {
            assert_eq!(first.server.as_deref(), Some("rd"), "{first:?}");
        }
        play(&mut p);
        attack_this_turn(&mut p);
        assert_eq!(p.game.runner.core, 0);
        if vulnerable {
            assert_eq!(p.game.rig[1].power, 1);
        }
    }
}

fn discounted_install(rig: &[&str], targets: [&str; 2]) -> Pilot {
    let mut p = access_position(json!({
        "rig":rig,
        "runner":{"hand":["bahia_bands",targets[0],targets[1]]}
    }));
    p.game.rig[0].power = 1;
    let original = p.game.rig[0].uid;
    p.choose(|a| a.kind == "play" && a.id == id("bahia_bands").ok());
    // Keep the implant out of the breach so its counter cannot be spent.
    p.choose(|a| a.mode.as_deref() == Some("archives"));
    settle(&mut p);
    assert!(p.game.rig.iter().any(|c| c.uid == original && c.power == 1));
    p
}

#[test]
fn a_run_reward_installs_the_useful_grip_card_in_either_order() {
    let implant = "wake_implant_v2a_jrj";
    for targets in [[implant, "carmen"], ["carmen", implant]] {
        let p = discounted_install(&[implant], targets);
        assert!(p.game.rig.iter().any(|c| c.id.name() == "carmen"));
        // Two draws and one install. Replacing the implant would also deal damage.
        assert_eq!(p.game.runner.hand.len(), 3);
    }
}

#[test]
fn a_run_reward_distinguishes_replacing_a_unique_card_from_stacking_access() {
    let implant = "wake_implant_v2a_jrj";
    for (second, adds) in [("docklands_pass", false), ("r_d_interface", true)] {
        let p = discounted_install(&[implant, second], [implant, second]);
        assert_eq!(p.game.rig.len(), 2 + usize::from(adds));
        assert_eq!(p.game.runner.hand.len(), 4 - usize::from(adds));
    }
}

#[test]
fn a_discount_cannot_make_install_damage_safe_with_an_empty_grip() {
    let mut p = access_position(json!({
        "runner":{"hand":["bahia_bands","wake_implant_v2a_jrj"]}
    }));
    p.game.runner.tags = 1;
    p.game.runner.deck.clear();
    p.choose(|a| a.kind == "play" && a.id == id("bahia_bands").ok());
    p.choose(|a| a.mode.as_deref() == Some("archives"));
    settle(&mut p);
    assert_eq!(p.game.runner.tags, 0);
    assert_eq!(p.game.runner.hand.len(), 1);
    assert!(p.game.rig.is_empty() && p.game.winner.is_none());
}

#[test]
fn install_before_loading_a_wider_breach_from_another_central() {
    let mut p = probe(
        json!({"runner":{"credits":15,"hand":["wake_implant_v2a_jrj","hermes","hermes","hermes"]},
            "corp":{"hand":["hedge_fund"],"deck":["hedge_fund","offworld_office"]}}),
        json!({"offworld_office":1,"hedge_fund":10}),
    );
    assert_eq!(p.step().id, id("wake_implant_v2a_jrj").ok());
    play(&mut p);
    attack_this_turn(&mut p);
    assert_eq!(p.game.rig[0].power, 0);
}

#[test]
fn a_loaded_breach_spends_up_to_its_printed_cap() {
    let mut p = probe(
        json!({"rig":["wake_implant_v2a_jrj"],
            "corp":{"deck":["hedge_fund","hedge_fund","hedge_fund","offworld_office"]}}),
        json!({"offworld_office":1,"hedge_fund":11}),
    );
    p.game.rig[0].power = 4;
    let v = p.observe();
    assert_eq!(Seat::new(&v, &p.memory, p.context()).stored_access(true), 3);
    enter(&mut p, "rd");
    play(&mut p);
    assert_eq!(p.game.runner.points, 2);
    assert_eq!(p.game.rig[0].power, 1);
}

#[test]
fn bank_for_passage_before_buying_an_unfunded_central_combo() {
    let mut p = probe(
        json!({"clicks":2,"runner":{"credits":1,
            "hand":["wake_implant_v2a_jrj","cupellation","hermes","sure_gamble","curupira"]},
            "rig":["dreamnet","curupira"],
            "corp":{"hand":["hedge_fund"],"deck":["hedge_fund","offworld_office"],"credits":7},
            "servers":[{"id":"hq","ice":[{"id":"maskirovka","rezzed":true}]},
                {"id":"rd","ice":[{"id":"lotus_field"}]}]}),
        json!({"offworld_office":1,"hedge_fund":10,"maskirovka":1,"lotus_field":1}),
    );
    let first = p.step();
    assert_eq!(first.kind, "credit", "{first:?}");
}

#[test]
fn a_click_cannot_clear_a_tag_due_at_turn_end() {
    for (opponent, take) in [("hedge_fund", true), ("scorched_earth", false)] {
        let mut p = access_position(
            json!({"clicks":4,"runner":{"credits":9, "hand":["sure_gamble"]},"rig":["joshua_b"],"corp":{"credits":8,"hand":["hedge_fund"]}}),
        );
        p.opponent = List::from([(id(opponent).unwrap(), 2)]);
        p.game
            .ask(
                Runner,
                Runner,
                p.game.rig[0].uid,
                trace7_rules::cards::Effect::Resolve(trace7_rules::Event::TurnStarted),
            )
            .unwrap();
        assert_eq!(p.step().answer, Some(take));
        assert_eq!(p.game.runner.clicks, 4 + u8::from(take));
        assert_eq!(p.game.runner.tags, 0);
    }
}

#[test]
fn force_the_draw_to_change_rd_only_if_the_known_top_is_not_a_prize() {
    for (head, draw) in [("offworld_office", false), ("hedge_fund", true)] {
        let mut p = probe(
            json!({"clicks":3,"corp":{"hand":["hedge_fund"]}}),
            json!({"offworld_office":2,"hedge_fund":3}),
        );
        p.game.runner.identity.id = id("laramy_fisk_savvy_investor").unwrap();
        p.game.corp.deck[0].id = id(head).unwrap();
        enter(&mut p, "rd");
        for _ in 0..36 {
            if p.observe().offers.iter().any(|a| a.question.is_some())
                && p.observe().phase == "choice"
            {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else {
                p.pass();
            }
        }
        p.memory = p.memory.observed(&p.observe());
        p.memory.knowledge.remember_public(&[head], &[]);
        assert_eq!(p.step().answer, Some(draw));
        assert_eq!(p.game.corp.hand.len(), 1 + usize::from(draw));
    }
}

#[test]
fn collect_the_success_bonus_at_full_memory() {
    let mut p = access_position(json!({"clicks":3,"rig":["unity","cleaver","leech","fermenter"]}));
    p.game.runner.identity.id = id("dewi_subrotoputri_pedagogical_dhalang").unwrap();
    let before = p.game.runner.credits;
    enter(&mut p, "archives");
    play(&mut p);
    assert_eq!(p.game.runner.identity.face, 1);
    assert_eq!(p.game.runner.credits, before + 1);
}

#[test]
fn inspect_before_the_last_run_and_spend_the_rebate_only_for_a_prize() {
    for (head, known, attack) in [
        ("napd_contract", false, true),
        ("napd_contract", true, true),
        ("hedge_fund", false, false),
    ] {
        let mut p = probe(
            json!({
                "clicks":1, "runner":{"credits":3,"hand":["corroder","corroder","corroder"]},
                "rig":["spy_camera","tech_trader"],
                "corp":{"hand":["hedge_fund"],"deck":[head]}
            }),
            json!({"hedge_fund":9,"napd_contract":1}),
        );
        p.game.runner.points = 4;
        if known {
            p.memory = p.memory.observed(&p.observe());
            p.memory.knowledge.remember_public(&[head], &[]);
        }
        // A pure action phase has already closed the paid window.
        p.game.phase = Phase::Response;
        if !known {
            p.game.combine().unwrap();
        }
        let first = p.step();
        assert_eq!(first.id, id("spy_camera").ok(), "{first:?}");
        assert_eq!(first.click_cost, 0);
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 4);
        let next = p.pick();
        assert_eq!(
            next.kind == "run" && next.server.as_deref() == Some("rd"),
            attack,
            "{next:?}"
        );
        if attack {
            p.step();
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}

#[test]
fn install_the_rebate_source_before_the_first_inspection() {
    let mut p = probe(
        json!({"clicks":3,"runner":{"credits":6,"hand":["tech_trader","spy_camera","spy_camera","spy_camera"]},
        "corp":{"hand":["hedge_fund"],"deck":["napd_contract"]}}),
        json!({"napd_contract":1,"hedge_fund":9}),
    );
    for id_str in ["tech_trader", "spy_camera"] {
        let a = p.step();
        assert_eq!(a.id, id(id_str).ok(), "{a:?}");
        settle(&mut p);
    }
    assert_eq!(p.game.runner.clicks, 1);
    assert_eq!(p.game.runner.credits, 6);
    assert_eq!(p.pick().server.as_deref(), Some("rd"));
}

#[test]
fn first_rd_charge_can_open_a_guard_or_replenish_the_extra_access() {
    for guarded in [false, true] {
        let ice = if guarded {
            json!([{"id":"enigma","rezzed":true}])
        } else {
            json!([])
        };
        let mut p = probe(
            json!({
                "runner":{"identity":"captain_padma_isbister_intrepid_explorer","credits":2},
                "corp":{"deck":["hedge_fund","offworld_office"]},
                "rig":[{"id":"devadatta_drone","counters":{"power":1}},
                    {"id":"hyperbaric","counters":{"power":1}}],
                "servers":[{"id":"rd","ice":ice}]
            }),
            json!({"enigma":3,"offworld_office":3}),
        );
        enter(&mut p, "rd");
        play(&mut p);
        // When the path is clear, replace the counter spent at the
        // breach. Otherwise use the charge to reach that breach.
        assert_eq!(p.game.rig[0].power, i16::from(!guarded));
        assert_eq!(p.game.rig[1].power, 1 + i16::from(guarded));
        assert_eq!(p.game.runner.scored.len(), 1);
    }
}

#[test]
fn a_refill_on_success_can_target_either_side_but_only_fund_our_own_tools() {
    for spent in [true, false] {
        let mut p = probe(
            json!({
                "corp":{"identity":"nbn_making_news", "deck":["offworld_office"]},
                "rig":["mirror", "lockpick", "gordian_blade"]
            }),
            json!({"offworld_office":3}),
        );
        let slot = p
            .game
            .rig
            .iter()
            .position(|p| p.id == id("lockpick").unwrap())
            .unwrap();
        p.game.rig[slot].credits = i16::from(!spent);
        p.game.corp.identity.credits = 0;
        enter(&mut p, "rd");
        play(&mut p);
        assert_eq!(p.game.rig[slot].credits, 1);
        assert_eq!(p.game.corp.identity.credits, 0);
    }
    let mut p = probe(
        json!({
            "corp":{"identity":"nbn_making_news", "deck":["offworld_office"]},
            "runner":{"identity":"ele_smoke_scovak_cynosure_of_the_net"},
            "rig":["mirror","gordian_blade"]
        }),
        json!({"offworld_office":3}),
    );
    p.game.runner.identity.credits = 0;
    p.game.corp.identity.credits = 0;
    enter(&mut p, "rd");
    play(&mut p);
    assert_eq!(p.game.runner.identity.credits, 1);
    assert_eq!(p.game.corp.identity.credits, 0);
}

#[test]
fn a_free_exchange_can_both_replace_the_card_and_collect_its_trash_reward() {
    for (card, draws, cash) in [
        ("steelskin_scarring", 2, 0),
        ("strike_fund", 0, 2),
        ("corroder", 0, 0),
    ] {
        let mut p = probe(
            json!({
                "runner":{"hand":[card,"mimic"],"credits":5,"deck":vec!["inti";4]},
                "corp":{"deck":["hedge_fund"]},"rig":["abaasy"],
                "servers":[{"id":"rd","ice":[{"id":"quandary","rezzed":true}]}]
            }),
            json!({"quandary":3}),
        );
        enter(&mut p, "rd");
        play(&mut p);
        assert_eq!(p.game.runner.hand.len(), 2 + draws);
        assert_eq!(p.game.runner.credits, 4 + cash);
        let kept = p
            .game
            .runner
            .hand
            .iter()
            .any(|p| Some(p.id) == id(card).ok());
        assert_eq!(kept, card == "corroder");
    }
}
