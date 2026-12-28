use super::*;

mod copied;

fn activate(print: &str, mut sites: Value) -> Board {
    let mut agenda = setup(print)["servers"][0].take();
    agenda["id"] = "remote4".into();
    sites.as_array_mut().unwrap().push(agenda);
    let mut p = table(sites);
    p["corp"]["scored"] = json!([]);
    let mut b = Board::open(p);
    b.choose(|a| a["kind"] == "score" && a["id"] == print);
    use_score(&mut b);
    b
}

fn use_score(b: &mut Board) {
    let uid = b.game.uid(b.game.corp.scored[0].uid);
    b.choose(|a| a["card"] == uid);
}

pub(super) fn active(print: &str) -> Board {
    activate(print, json!([{"id":"hq","ice":["ice_wall","fire_wall"]}]))
}

#[test]
fn activated_search_spends_only_the_required_counters_and_hosted_cards_return_to_hq() {
    for print in [
        "project_atlas",
        "project_vitruvius",
        "the_basalt_spire",
        "reboot_nostalgiologists",
    ] {
        let mut b = active(print);
        pick(&mut b, "hedge_fund");
        assert!(b.game.corp.hand.iter().any(|p| p.id.name() == "hedge_fund"));
        assert_eq!(
            b.game.corp.scored[0].agenda,
            i16::from(matches!(
                print,
                "reboot_nostalgiologists" | "the_basalt_spire"
            ))
        );
    }
    let mut b = active("glenn_station");
    pick(&mut b, "ice_wall");
    assert_eq!(b.game.corp.hand.len(), 2);
    let host = b.game.corp.scored[0].uid;
    assert!(
        b.game
            .hosted
            .iter()
            .any(|p| p.host == Some(host) && p.id.name() == "ice_wall")
    );
    use_score(&mut b);
    assert_eq!(b.game.corp.hand.len(), 3);
    assert!(!b.game.hosted.iter().any(|p| p.host == Some(host)));
}

#[test]
fn activated_draw_recycles_only_the_selected_operation() {
    let mut b = active("next_big_thing");
    pick(&mut b, "hedge_fund");
    finish_optional(&mut b);
    assert_eq!(b.game.corp.hand.len(), 6);
    assert_eq!(b.game.corp.deck.len(), 7);
}

#[test]
fn ice_install_depth_is_explicit_and_does_not_change_the_waived_cost() {
    use crate::corp_extra::orders::Choice;
    for depth in [0, 1] {
        let mut b = activate(
            "timely_public_release",
            json!([{"id":"hq","ice":["fire_wall"]}]),
        );
        pick(&mut b, "ice_wall");
        let index=b.game.actions().iter().position(|a|matches!(a,Action::CorpChoice(Choice::IceSlot{server,position}) if server=="hq"&&*position==depth)).unwrap();
        b.choose_index(index, None);
        finish_optional(&mut b);
        assert_eq!(
            b.game.server("hq").unwrap().ice[depth].id.name(),
            "ice_wall"
        );
        assert_eq!(b.game.corp.credits, 20);
    }
}

#[test]
fn moving_a_rezzed_upgrade_preserves_its_state_and_the_other_site() {
    for target in ["rd", "archives", "remote1", "remote3"] {
        let mut b = activate(
            "lotus_haze",
            json!([
                {"id":"hq","root":[{"id":"crisium_grid","rezzed":true}]},
                {"id":"remote1","root":["pad_campaign"]},
                {"id":"remote2","root":[{"id":"sansan_city_grid","rezzed":true}]},
                {"id":"remote3","root":["hostile_takeover"]}
            ]),
        );
        pick(&mut b, "crisium_grid");
        pick(&mut b, target);
        assert!(
            b.game
                .server(target)
                .unwrap()
                .root
                .iter()
                .any(|p| p.id.name() == "crisium_grid" && p.rezzed)
        );
        assert_eq!(
            b.game.server("remote2").unwrap().root[0].id.name(),
            "sansan_city_grid"
        );
    }
}

#[test]
fn agenda_advancement_charges_and_temporary_bioroid_rez_expire_independently() {
    for (print, left) in [
        ("firmware_updates", 2),
        ("reboot_astroscript_pilot_program", 0),
    ] {
        let mut b = active(print);
        pick(&mut b, "ice_wall");
        assert_eq!(installed(&b, "ice_wall").unwrap().advancement, 1);
        assert_eq!(b.game.corp.scored[0].agenda, left);
    }
    for target in ["eli_1_0", "wage_workers"] {
        let mut b = activate(
            "sensor_net_activation",
            json!([{"id":"remote1","ice":[{"id":"eli_1_0","rezzed":false}],"root":[{"id":"wage_workers","rezzed":false}]}]),
        );
        pick(&mut b, target);
        assert!(installed(&b, target).unwrap().rezzed);
        assert_eq!(b.game.corp.credits, 20);
        finish_turn(&mut b);
        assert!(!installed(&b, target).unwrap().rezzed);
    }
}

#[test]
fn advancing_a_public_agenda_can_grant_an_install_or_place_another_pair_of_counters() {
    for (print, targets) in [
        ("hollywood_renovation", &["ice_wall", "decline"][..]),
        (
            "new_construction",
            &["hostile_takeover", "pad_campaign", "decline"],
        ),
    ] {
        for &target in targets {
            let mut b = Board::open(table(
                json!([{"id":"remote1","ice":["ice_wall"],"root":[{"id":print,"faceup":true,"counters":{"advancement":5}}]}]),
            ));
            b.choose(|a| a["kind"] == "advance" && a["id"] == print);
            pick(&mut b, target);
            assert_eq!(installed(&b, print).unwrap().advancement, 6);
            if print == "new_construction" {
                assert_eq!(
                    b.game.corp.hand.len(),
                    if target == "decline" { 3 } else { 2 }
                );
                if target != "decline" {
                    assert_eq!(
                        installed(&b, target).unwrap().rezzed,
                        target == "pad_campaign"
                    );
                }
            } else {
                assert_eq!(
                    installed(&b, "ice_wall").unwrap().advancement,
                    if target == "decline" { 0 } else { 2 }
                );
            }
        }
    }
}

#[test]
fn scored_click_rates_restrictions_and_opponent_owned_activations_are_print_specific() {
    for (print, clicks, reward) in [
        ("gila_hands_arcology", 2, 3),
        ("government_contracts", 2, 4),
        ("reboot_government_contracts", 2, 5),
        ("government_takeover", 1, 3),
        ("high_risk_investment", 1, 12),
        ("escalate_vitriol", 1, 2),
        ("geothermal_fracking", 1, 7),
        ("reboot_geothermal_fracking", 1, 9),
    ] {
        let b = active(print);
        assert_eq!(b.game.corp.credits, 20 + reward, "{print}");
        assert_eq!(b.game.corp.clicks, 3 - clicks);
        if print.contains("fracking") {
            assert_eq!(b.game.bad_pub, 1);
        }
    }
    for print in ["efficiency_committee", "elective_upgrade"] {
        let b = active(print);
        assert_eq!(b.game.corp.clicks, 4);
        assert_eq!(
            b.offers().iter().any(|a| a["kind"] == "advance"),
            print == "elective_upgrade"
        );
    }
    for print in ["executive_retreat", "reboot_executive_retreat"] {
        assert_eq!(active(print).game.corp.hand.len(), 5);
    }
    assert_eq!(active("domestic_sleepers").game.corp.points, 1);
    assert_eq!(active("private_security_force").game.runner.hand.len(), 4);
    assert!(active("15_minutes").game.corp.scored.is_empty());
    for print in [
        "astroscript_pilot_program",
        "remastered_edition",
        "reboot_firmware_updates",
    ] {
        let mut b = active(print);
        pick(&mut b, "ice_wall");
        assert_eq!(installed(&b, "ice_wall").unwrap().advancement, 1);
    }
    let mut p = table(json!([]));
    p["runner"]["scored"] = json!(["oracle_thinktank"]);
    let mut b = Board::open(p);
    let uid = b.game.uid(b.game.runner.scored[0].uid);
    b.choose(|a| a["card"] == uid);
    assert_eq!(b.game.runner.points, 0);
    assert_eq!(b.game.runner.tags, 1);
}

#[test]
fn credits_damage_and_advancement_stay_with_the_selected_agenda_or_ice() {
    assert_eq!(score("ssl_endorsement").game.corp.scored[1].credits, 9);
    let mut b = score("broad_daylight");
    answer(&mut b, true);
    pick(&mut b, "broad_daylight");
    assert_eq!(b.game.runner.hand.len(), 3);
    assert_eq!(b.game.corp.scored[1].agenda, 2);
    let mut p = table(json!([{"id":"hq","ice":["ice_wall","fire_wall"]}]));
    p["corp"]["hand"] = json!(["slash_and_burn_agriculture"]);
    let mut b = Board::open(p);
    b.kind("expend");
    pick(&mut b, "fire_wall");
    assert_eq!(installed(&b, "fire_wall").unwrap().advancement, 2);
}
