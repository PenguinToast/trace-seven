//! tests/matches/iceRestrictions.test.ts
use super::*;

fn price(print: &str) -> i16 {
    id(print).unwrap().card().cost.unwrap()
}

#[test]
fn basic_advancement_respects_ice_rez_requirements() {
    let advanceable = [
        "akhet",
        "asteroid_belt",
        "changeling",
        "colossus",
        "fire_wall",
        "hadrians_wall",
        "hortum",
        "ice_wall",
        "logjam",
        "lycan",
        "masvingo",
        "mausolus",
        "mestnichestvo",
        "nebula",
        "orion",
        "pharos",
        "searchlight",
        "shadow",
        "swarm",
        "syailendra",
        "tree_line",
        "wendigo",
        "wormhole",
    ];
    let rezzed_only = ["salvage", "tyrant", "woodcutter"];
    for print in advanceable.into_iter().chain(rezzed_only) {
        for rezzed in [false, true] {
            let mut b = Board::open(position(
                json!({"id":print,"rezzed":rezzed}),
                json!({}),
                Corp,
            ));
            b.until_action();
            let handle = b.game.handle(&hq(&b)[0]);
            let offered = |a: &Value| a["kind"] == "advance" && a["card"] == handle;
            if !rezzed && rezzed_only.contains(&print) {
                assert!(!b.offers().iter().any(offered), "{print}");
                continue;
            }
            assert!(b.offers().iter().any(offered), "{print}");
            b.choose(offered);
            assert_eq!(hq(&b)[0].advancement, 1);
            assert_eq!(b.game.corp.credits, 15);
            assert_eq!(b.game.corp.clicks, 2);
        }
    }
}

#[test]
fn space_ice_costs_three_less_per_advancement_to_a_floor_of_zero() {
    for print in ["asteroid_belt", "nebula", "orion", "wormhole"] {
        for n in [1, 6] {
            let mut b = attack(
                json!({"id":print,"rezzed":false,"counters":{"advancement":n}}),
                json!({}),
            );
            activate(&mut b, print, "rez");
            assert_eq!(
                b.game.corp.credits,
                16 - (price(print) - 3 * n).max(0),
                "{print}"
            );
            assert!(hq(&b)[0].rezzed);
        }
    }
}

#[test]
fn rez_modifiers_count_the_correct_cards_across_servers() {
    for (print, delta) in [
        ("iq", 4),
        ("ivik", -1),
        ("next_diamond", -1),
        ("reverb", -2),
    ] {
        let b = rez(
            print,
            json!({
                "inner":["next_bronze",{"id":"next_bronze","rezzed":false}],
                "neighbors":[{"id":"archives","ice":["pup",{"id":"ice_wall","rezzed":false}]}]
            }),
        );
        assert!(hq(&b)[2].rezzed);
        assert_eq!(b.game.corp.credits, 16 - price(print) - delta, "{print}");
    }
}

#[test]
fn publicity_or_removing_a_real_tag_pays_the_extra_cost() {
    for print in ["piranhas", "valentao"] {
        for payment in ["publicity", "tag", "untagged"] {
            let mut b = rez(
                print,
                json!({"runner":{"tags":u8::from(payment!="untagged")}}),
            );
            if payment != "untagged" {
                let observed = b.game.observe(Corp, &b.game.actions()).unwrap();
                for mode in ["publicity", "tag"] {
                    assert!(
                        observed
                            .offers
                            .iter()
                            .any(|a| a.mode.as_deref() == Some(mode) && a.answer.is_none())
                    );
                }
                pick_action(&mut b, |a| {
                    *a == crate::Action::Answer(payment == "publicity")
                });
            }
            assert!(hq(&b)[0].rezzed);
            assert_eq!(b.game.corp.credits, 16 - price(print));
            assert_eq!(b.game.bad_pub, u8::from(payment != "tag"));
            assert_eq!(b.game.runner.tags, u16::from(payment == "publicity"));
        }
    }
}

#[test]
fn rezzing_rime_on_another_approach_strengthens_the_encountered_ice() {
    let mut b = start_run(
        json!("ice_wall"),
        json!({"inner":[{"id":"rime","rezzed":false}]}),
        true,
    );
    activate(&mut b, "rime", "rez");
    assert_eq!(strength(&b, 1), 2);
    assert!(hq(&b)[0].rezzed);
}

fn expose_with_blackguard(ice: &str, credits: i16, agenda: &str) -> Board {
    let mut b = Board::open(position(
        json!({"id":ice,"rezzed":false}),
        json!({
            "rig":["blackguard"],
            "runner":{"hand":["infiltration"],"deck":vec!["sure_gamble";8]},
            "corp":{"credits":credits,"scored":[agenda],"deck":vec!["hedge_fund";8]}
        }),
        Runner,
    ));
    b.until_action();
    assert_eq!(hq(&b)[0].id, id(ice).unwrap());
    assert_eq!(b.game.rig[0].id, id("blackguard").unwrap());
    assert_eq!(b.game.corp.scored[0].id, id(agenda).unwrap());
    for (deck, print) in [
        (&b.game.corp.deck, "hedge_fund"),
        (&b.game.runner.deck, "sure_gamble"),
    ] {
        assert_eq!(deck.len(), 8);
        assert!(deck.iter().all(|p| p.id == id(print).unwrap()));
    }
    b.choose(|a| a["kind"] == "play" && a["id"] == "infiltration");
    pick_action(&mut b, |a| *a == crate::Action::Answer(false));
    b
}

#[test]
fn blackguard_requires_tithoniums_full_price_without_forfeiture() {
    ruling!(
        [259],
        "Blackguard requires Tithonium’s credit cost even when an agenda could be forfeited"
    );
    for (credits, agenda) in [
        (16, "project_atlas"),
        (0, "project_atlas"),
        (15, "braintrust"),
        (0, "braintrust"),
        (price("tithonium") - 1, "braintrust"),
    ] {
        let b = expose_with_blackguard("tithonium", credits, agenda);
        let affordable = credits >= price("tithonium");
        let paid = if affordable { price("tithonium") } else { 0 };
        assert_eq!(b.game.corp.credits, credits - paid);
        assert_eq!(hq(&b)[0].rezzed, affordable);
        assert_eq!(b.game.corp.scored.len(), 1);
    }
}

#[test]
fn a_forced_rez_can_still_use_a_discount_to_pay_the_credit_cost() {
    for credits in [4, 16] {
        let b = expose_with_blackguard("biawak", credits, "project_atlas");
        let agenda = b.game.corp.scored[0].uid;
        let mut choices = vec![crate::Action::Select(agenda)];
        if credits >= price("biawak") {
            choices.push(crate::Action::Answer(false));
        }
        assert_eq!(b.game.actions(), choices);
        let mut cold = b.reopen();
        choose(&mut cold, "project_atlas");
        assert!(hq(&cold)[0].rezzed);
        assert!(cold.game.corp.scored.is_empty());
        assert_eq!(cold.game.corp.credits, credits - (price("biawak") - 10));
    }
}

#[test]
fn parasite_cannot_choose_rezzed_tithonium_as_a_host() {
    let mut b = Board::open(position(
        json!("tithonium"),
        json!({"inner":["pup","ice_wall"],"runner":{"hand":["parasite"]}}),
        Runner,
    ));
    b.until_action();
    b.choose(|a| a["kind"] == "play" && a["id"] == "parasite");
    assert!(!b.offers().iter().any(|a| a["id"] == "tithonium"));
    choose(&mut b, "ice_wall");
    let wall = hq(&b)[1].uid;
    assert_eq!(
        b.game
            .rig
            .iter()
            .find(|p| p.host == Some(wall))
            .unwrap()
            .id
            .name(),
        "parasite"
    );
}

#[test]
fn guard_blocks_inside_job_but_an_ordinary_sentry_is_bypassed() {
    for print in ["guard", "rototurret"] {
        let mut b = Board::open(position(
            json!(print),
            json!({"runner":{"hand":["inside_job"]}}),
            Runner,
        ));
        b.until_action();
        b.choose(|a| a["kind"] == "play" && a["id"] == "inside_job");
        choose(&mut b, "hq");
        resolve(&mut b);
        assert_eq!(b.game.run.is_some(), print != "guard");
    }
}

#[test]
fn parasite_cannot_reduce_protected_ice_or_trash_kessleroid() {
    for print in ["lotus_field", "self_adapting_code_wall", "kessleroid"] {
        let n = id(print).unwrap().card().strength.unwrap();
        let mut b = attack(
            json!({"id":print,"hosted":[{"id":"parasite","counters":{"virus":n}}]}),
            json!({}),
        );
        let uid = hq(&b)[0].uid;
        assert_eq!(
            strength(&b, 0),
            if print == "kessleroid" { 0 } else { n },
            "{print}"
        );
        resolve(&mut b);
        assert!(b.game.run.is_none());
        assert_eq!(hq(&b)[0].uid, uid);
    }
}

#[test]
fn hakarl_disables_its_own_click_break_when_it_derezzes_another_card() {
    for lock in [true, false] {
        let mut b = rez("hakarl_1_0", json!({"inner":["pup"]}));
        choose(&mut b, if lock { "pup" } else { "decline" });
        for _ in 0..8 {
            if b.game.run.as_ref().unwrap().phase == Window::EncounterIce {
                break;
            }
            b.kind("continue");
        }
        assert_eq!(b.game.run.as_ref().unwrap().phase, Window::EncounterIce);
        let offered = b
            .offers()
            .iter()
            .any(|a| a["id"] == "hakarl_1_0" && a["kind"] == "runner-ability");
        assert_eq!(offered, !lock);
        if offered {
            break_row(&mut b, "hakarl_1_0", 0);
        }
        resolve(&mut b);
        assert_eq!(b.game.runner.core, u8::from(lock));
    }
}

#[test]
fn bioroids_spend_one_click_per_selected_row() {
    for print in ["eli_1_0", "viktor_1_0", "zed_1_0"] {
        let mut b = attack(json!(print), json!({}));
        for row in [0, 1] {
            break_row(&mut b, print, row);
        }
        resolve(&mut b);
        assert_eq!(b.game.runner.clicks, 1);
        assert_eq!(b.game.runner.core, 0);
        assert!(b.game.run.is_some());
    }
}

#[test]
fn counting_as_tagged_cannot_pay_by_removing_a_nonexistent_tag_even_in_older_pools() {
    for print in ["piranhas", "valentao"] {
        for pool in [None, Some(9)] {
            let b = rez(print, json!({"rig":["paparazzi"],"replayPool":pool}));
            assert_eq!(
                b.game.pool_version,
                pool.unwrap_or(crate::CURRENT_CARD_POOL)
            );
            assert!(hq(&b)[0].rezzed);
            assert_eq!(b.game.runner.tags, 0);
            assert_eq!(b.game.bad_pub, 1);
            assert!(!b.offers().iter().any(|a| a["mode"] == "tag"));
        }
    }
}

#[test]
fn optional_forfeiture_may_be_declined_only_when_full_price_is_affordable() {
    for print in ["tithonium", "biawak"] {
        for enough in [true, false] {
            let credits = if enough { price(print) } else { 4 };
            let mut b = rez(
                print,
                json!({"corp":{"credits":credits,"scored":["project_atlas","hostile_takeover"]}}),
            );
            assert_eq!(b.offers().iter().any(|a| a["mode"] == "decline"), enough);
            choose(
                &mut b,
                if enough {
                    "decline"
                } else {
                    "hostile_takeover"
                },
            );
            assert!(hq(&b)[0].rezzed);
            assert_eq!(b.game.corp.scored.len(), if enough { 2 } else { 1 });
            assert_eq!(
                b.game.corp.credits,
                if !enough && print == "tithonium" {
                    4
                } else {
                    0
                }
            );
        }
    }
}
