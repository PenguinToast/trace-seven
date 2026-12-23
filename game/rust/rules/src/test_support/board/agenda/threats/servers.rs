//! Server, host and copy identity must survive each payment and placement.
use super::*;
use crate::Uid;

fn progress(b: &Board) -> usize {
    crate::view::view(&b.game, Side::Corp, &b.game.actions())["pickProgress"]["picked"]
        .as_array()
        .unwrap()
        .len()
}

fn wall(b: &Board, site: &str) -> Uid {
    b.game.server(site).unwrap().ice[0].uid
}

#[test]
fn a_condition_attaches_only_to_the_chosen_duplicate() {
    for (print, host, rezzed) in [
        ("rover_algorithm", "ice_wall", true),
        ("patch", "ice_wall", true),
        ("sub_boost", "ice_wall", true),
        ("eavesdrop", "ice_wall", true),
        ("wetwork_refit", "eli_1_0", true),
        ("bioroid_efficiency_research", "eli_1_0", false),
        ("oversight_ai", "ice_wall", false),
        ("mca_informant", "film_critic", false),
        ("transparency_initiative", "offworld_office", false),
    ] {
        let mut p = fixture(print);
        let ice = id(host).unwrap().card().kind == trace7_catalog::Kind::Ice;
        if host == "film_critic" {
            p["rig"] = json!([host, host]);
        } else {
            let zone = if ice { "ice" } else { "root" };
            p["servers"] = json!(
                ["remote1", "remote2"]
                    .map(|site| json!({"id":site,(zone):[{"id":host,"rezzed":rezzed}]}))
            );
        }
        let mut b = play(p, |_| {});
        let [first, second] = std::array::from_fn(|i| {
            if host == "film_critic" {
                b.game.rig[i].uid
            } else {
                let site = b.game.server(["remote1", "remote2"][i]).unwrap();
                if ice {
                    site.ice[0].uid
                } else {
                    site.root[0].uid
                }
            }
        });
        choose_copy(&mut b, second);
        assert!(
            b.game.operations_on(second).any(|p| p.id.name() == print),
            "{print}"
        );
        assert!(b.game.operations_on(first).next().is_none());
        if ice {
            assert!(b.game.piece(second).unwrap().rezzed);
        }
    }
}

#[test]
fn advancement_placement_and_transfer_preserve_totals_across_repeated_targets() {
    let cases: &[(&str, &[&str], i16, i16)] = &[
        ("audacity", &["agenda", "agenda"], 2, 0),
        ("shipment_from_tennin", &["agenda"], 2, 0),
        (
            "shipment_from_vladisibirsk",
            &["agenda", "agenda", "agenda", "agenda"],
            4,
            0,
        ),
        ("seamless_launch", &["agenda"], 2, 0),
        ("shipment_from_sansan", &["2", "agenda"], 2, 0),
        ("shipment_from_sansan", &["0"], 0, 0),
        ("shipment_from_kaguya", &["agenda", "decline"], 1, 0),
        ("trick_of_light", &["agenda", "wall", "2"], 2, 2),
        ("trick_of_light", &["agenda", "wall", "0"], 0, 0),
        ("trick_of_light", &["agenda", "decline"], 0, 0),
        ("red_planet_couriers", &["agenda"], 3, 3),
        ("big_deal", &["agenda", "no"], 4, 0),
        ("big_deal", &["wall"], 0, -4),
        ("dedication_ceremony", &["wall"], 0, -3),
        ("commercialization", &["wall"], 0, 0),
        ("success", &["forfeit", "agenda"], 4, 0),
    ];
    for &(print, sequence, added, transferred) in cases {
        let mut p = fixture(print);
        p["servers"] = json!([
            {"id":"remote1","root":["offworld_office"]},{"id":"remote2","root":["offworld_office"]},
            {"id":"rd","ice":[{"id":"ice_wall","rezzed":true,"counters":{"advancement":3}}]},
            {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}
        ]);
        p["runner"]["tags"] = 2.into();
        p["corp"]["scored"] = json!(["hostile_takeover", "offworld_office"]);
        let mut b = play(p, |_| {});
        let target = b.game.server("remote1").unwrap().root[0].uid;
        let source = wall(&b, "rd");
        let forfeited = b.game.corp.scored[1].uid;
        for &step in sequence {
            match step {
                "agenda" => choose_copy(&mut b, target),
                "wall" => choose_copy(&mut b, source),
                "forfeit" => choose_copy(&mut b, forfeited),
                "no" => answer(&mut b, false),
                "decline" => pick(&mut b, "decline"),
                _ => amount(&mut b, step.parse().unwrap()),
            }
            match (step, print) {
                ("agenda", "shipment_from_kaguya") => assert_eq!(progress(&b), 1),
                ("agenda", "big_deal") => assert_eq!(b.game.piece(target).unwrap().advancement, 4),
                ("wall", "trick_of_light") => assert_eq!(
                    b.offers()
                        .iter()
                        .map(|a| a["mode"].as_i64().unwrap())
                        .collect::<Vec<_>>(),
                    [0, 1, 2]
                ),
                _ => {}
            }
        }
        assert_eq!(b.game.server("remote1").unwrap().root[0].uid, target);
        assert_eq!(b.game.piece(target).unwrap().advancement, added, "{print}");
        assert_eq!(
            b.game.piece(source).unwrap().advancement,
            3 - transferred,
            "{print}"
        );
        match print {
            "shipment_from_sansan" | "shipment_from_kaguya" | "trick_of_light" => {
                assert_eq!(seen(&b.game.corp.discard, print), 1);
                assert_eq!(
                    b.game.installed().map(|p| p.advancement).sum::<i16>(),
                    3 - transferred + added
                );
            }
            "commercialization" => assert_eq!(b.game.corp.credits, 33),
            "audacity" => assert!(b.game.corp.hand.is_empty()),
            "success" => assert!(!b.game.corp.scored.iter().any(|c| c.uid == forfeited)),
            _ => {}
        }
    }
}

#[test]
fn terminal_score_income_precedes_the_end_of_the_action_phase() {
    let mut p = fixture("big_deal");
    p["servers"] = json!([{"id":"remote1","root":["offworld_office"]},{"id":"remote2","root":["offworld_office"]}]);
    let mut b = play(p, |_| {});
    let target = b.game.server("remote1").unwrap().root[0].uid;
    choose_copy(&mut b, target);
    answer(&mut b, true);
    assert!(b.game.corp.scored.iter().any(|p| p.uid == target));
    assert_eq!(b.game.corp.credits, 20);
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn sunset_can_exchange_only_the_two_ice_protecting_the_chosen_site() {
    let sites = ["hq", "rd", "archives", "remote1"];
    for site in sites {
        let mut p = fixture("sunset");
        p["servers"]=json!(sites.map(|id|json!({"id":id,"root":if id=="remote1"{vec!["nico_campaign"]}else{vec![]},"ice":["ice_wall","rototurret"]})));
        let mut b = play(p, |_| {});
        let pair = |b: &Board| {
            let ice = &b.game.server(site).unwrap().ice;
            [ice[0].uid, ice[1].uid]
        };
        let mut expected = pair(&b);
        expected.reverse();
        let index = b
            .game
            .actions()
            .iter()
            .position(|a| matches!(a,Action::CorpChoice(Choice::MoveTo(id)) if id==site))
            .unwrap();
        b.choose_index(index, None);
        let options = b.offers();
        assert_eq!(options.len(), 2);
        for uid in expected {
            assert!(options.iter().any(|a| a["card"] == b.game.uid(uid)));
        }
        choose_copy(&mut b, expected[0]);
        assert_eq!(pair(&b), expected);
    }
}

#[test]
fn mutating_a_copy_uses_the_next_ice_even_when_it_normally_demands_a_forfeit() {
    let mut p = fixture("mutate");
    p["servers"] = json!([{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]);
    p["corp"]["deck"] = json!(["hedge_fund", "archer", "enigma"]);
    let mut b = play(p, |_| {});
    let old = wall(&b, "hq");
    let keep = wall(&b, "rd");
    choose_copy(&mut b, old);
    assert_eq!(seen(&b.game.corp.discard, "ice_wall"), 1);
    assert_eq!(wall(&b, "rd"), keep);
    let new = &b.game.server("hq").unwrap().ice[0];
    assert_eq!(new.id.name(), "archer");
    assert!(new.rezzed);
}

fn address(g: &Game, uid: Uid) -> Option<&str> {
    g.servers
        .iter()
        .find(|s| s.ice.iter().chain(&s.root).any(|p| p.uid == uid))
        .map(|s| s.id.as_str())
}

fn source_pair(b: &Board, from: &str, print: &str) -> [Uid; 2] {
    let cards = match from {
        "hand" => &b.game.corp.hand,
        "discard" => &b.game.corp.discard,
        "deck" => &b.game.corp.deck,
        "scored" => &b.game.runner.scored,
        _ => unreachable!(),
    };
    cards
        .iter()
        .filter(|p| p.id.name() == print)
        .map(|p| p.uid)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

#[test]
fn operation_installations_move_exactly_the_selected_copy_from_the_original_zone() {
    for (print, target, rezzed, counters) in [
        ("ad_blitz", "pad_campaign", true, 0),
        ("restore", "pad_campaign", true, 0),
        ("casting_call", "offworld_office", false, 0),
        ("building_blocks", "ice_wall", true, 0),
        ("ad_blitz", "product_placement", true, 0),
        ("ad_blitz", "pop_up_window", true, 0),
        ("retirement_plan", "ice_wall", false, 0),
        ("reanimation_protocol", "grubber", true, 0),
        ("reanimation_protocol", "ice_wall", true, 0),
        ("trust_operation", "offworld_office", false, 0),
        ("trust_operation", "ice_wall", true, 0),
        ("restore", "offworld_office", false, 0),
        ("mushin_no_shin", "offworld_office", false, 3),
        ("ip_enforcement", "offworld_office", false, 1),
    ] {
        let mut p = fixture(print);
        let from = match print {
            "retirement_plan" | "restore" | "trust_operation" | "reanimation_protocol" => "discard",
            "ip_enforcement" => "scored",
            _ => "hand",
        };
        p["corp"]["hand"] = json!([print, "hedge_fund", "hedge_fund"]);
        match from {
            "hand" => p["corp"]["hand"] = json!([print, target, target]),
            "discard" => p["corp"]["discard"] = json!([target, target]),
            _ => p["runner"]["scored"] = json!([target, target]),
        }
        p["servers"] = json!([{"id":"remote1","ice":["ice_wall"]}]);
        p["runner"]["tags"] = 3.into();
        p["rig"] = json!(["film_critic", "film_critic"]);
        let mut b = Board::open(p);
        let resource = b.game.rig[0].uid;
        let [other, selected] = source_pair(&b, from, target);
        b.card(print);
        match print {
            "trust_operation" => choose_copy(&mut b, resource),
            "ad_blitz" => amount(&mut b, 1),
            "ip_enforcement" => amount(&mut b, 2),
            _ => {}
        }
        choose_copy(&mut b, selected);
        if print != "mushin_no_shin" {
            pick(&mut b, "new");
        }
        assert!(
            address(&b.game, selected).is_some_and(|site| site.starts_with("remote")),
            "{print}"
        );
        let card = b.game.piece(selected).unwrap();
        assert_eq!(card.rezzed, rezzed, "{print} {target}");
        assert_eq!(card.advancement, counters);
        assert_eq!(address(&b.game, other), None);
        if print == "trust_operation" {
            assert!(b.game.runner.discard.iter().any(|p| p.uid == resource));
        }
        if print == "reanimation_protocol" {
            assert_eq!(b.game.bad_pub, u8::from(target != "grubber"));
        }
    }
}

#[test]
fn install_decline_and_replacement_leave_the_guard_and_selected_bonus_on_the_correct_site() {
    for print in [
        "greasing_the_palm",
        "fast_break",
        "priority_construction",
        "psychokinesis",
    ] {
        for site in ["remote1", "new", "decline"] {
            if print == "priority_construction" && site == "decline" {
                continue;
            }
            let top = print == "psychokinesis";
            let target = if top { "offworld_office" } else { "ice_wall" };
            let mut p = fixture(print);
            p["runner"]["tags"] = 1.into();
            p["runner"]["scored"] = json!(["hostile_takeover"]);
            if top {
                p["servers"] = json!([{"id":"remote1","ice":["ice_wall"]}]);
                p["corp"]["deck"] =
                    json!([target, target, "hedge_fund", "hedge_fund", "hedge_fund"]);
            } else {
                p["servers"] = json!([{"id":"remote1","root":["nico_campaign"]}]);
                p["corp"]["hand"] = json!([print, target, target]);
            }
            let mut b = Board::open(p);
            let guard = b.game.installed().next().unwrap().uid;
            let from = if top { "deck" } else { "hand" };
            let selected = source_pair(&b, from, target)[1];
            b.card(print);
            let existing = site == "remote1";
            if print == "fast_break" {
                let count = i16::from(existing);
                let before = b.game.corp.hand.len();
                amount(&mut b, count);
                assert_eq!(b.game.corp.hand.len(), before + count as usize);
            }
            if site == "decline" {
                pick(&mut b, "decline");
                assert_eq!(seen(&b.game.corp.discard, print), 1);
                assert_eq!(
                    b.game.installed().map(|p| p.uid).collect::<Vec<_>>(),
                    [guard]
                );
                assert!(source_pair(&b, from, target).contains(&selected));
                continue;
            }
            choose_copy(&mut b, selected);
            assert!(
                b.offers()
                    .iter()
                    .any(|a| a["server"] == "remote1" || a["mode"] == "remote1")
            );
            assert_eq!(seen(&b.game.corp.resolving, print), 1);
            pick(&mut b, site);
            if print == "greasing_the_palm" {
                answer(&mut b, existing);
                assert_eq!(b.game.runner.tags, u16::from(!existing));
                assert_eq!(
                    b.game.piece(selected).unwrap().advancement,
                    i16::from(existing)
                );
            }
            assert!(address(&b.game, selected).is_some());
            assert_eq!(
                address(&b.game, selected) == address(&b.game, guard),
                existing
            );
            if print == "priority_construction" {
                assert_eq!(b.game.piece(selected).unwrap().advancement, 3);
            }
        }
    }
}

#[test]
fn business_as_usual_can_decline_after_advancing_or_clear_one_selected_virus() {
    for clear in [false, true] {
        let mut p = fixture("business_as_usual");
        p["corp"]["scored"] = json!(["send_a_message"]);
        p["servers"] = json!([{"id":"hq","ice":["ice_wall"]},{"id":"rd","ice":["ice_wall"]}]);
        p["rig"] =
            json!([{"id":"leech","counters":{"virus":2}},{"id":"leech","counters":{"virus":2}}]);
        let mut b = play(p, |_| {});
        let target = wall(&b, "hq");
        let leech = b.game.rig[0].uid;
        pick(&mut b, "advance");
        choose_copy(&mut b, target);
        assert_eq!(progress(&b), 1);
        pick(&mut b, "decline");
        answer(&mut b, clear);
        if clear {
            choose_copy(&mut b, leech);
        }
        assert_eq!(seen(&b.game.corp.discard, "business_as_usual"), 1);
        assert_eq!(b.game.piece(target).unwrap().advancement, 1);
        assert_eq!(b.game.server("rd").unwrap().ice[0].advancement, 0);
        assert_eq!(b.game.rig[0].virus, if clear { 0 } else { 2 });
        assert_eq!(b.game.rig[1].virus, 2);
    }
}

fn three_sites(print: &str, active: bool, target: bool) -> Board {
    let mut p = fixture(print);
    p["runner"]["tags"] = 2.into();
    p["servers"] = json!([
        {"id":"hq","ice":[{"id":"ice_wall","rezzed":active}]},
        {"id":"rd","ice":[{"id":"ice_wall","rezzed":active}]},
        {"id":"archives","ice":[{"id":"rototurret","rezzed":target}]}
    ]);
    play(p, |_| {})
}

#[test]
fn a_discounted_rez_after_derezzing_one_ice_is_optional() {
    for rez in [false, true] {
        let mut b = three_sites("divert_power", true, false);
        let first = wall(&b, "hq");
        let target = wall(&b, "archives");
        choose_copy(&mut b, first);
        assert_eq!(progress(&b), 1);
        pick(&mut b, "decline");
        if rez {
            choose_copy(&mut b, target);
        } else {
            pick(&mut b, "decline");
        }
        assert!(b.game.server("rd").unwrap().ice[0].rezzed);
        assert!(!b.game.piece(first).unwrap().rezzed);
        assert_eq!(b.game.piece(target).unwrap().rezzed, rez);
        assert_eq!(b.game.corp.credits, if rez { 27 } else { 28 });
    }
}

#[test]
fn selecting_two_ice_changes_their_rez_status_without_touching_the_third() {
    for derez in [true, false] {
        let mut b = three_sites(
            if derez { "realloc" } else { "shoot_the_moon" },
            derez,
            derez,
        );
        for site in ["archives", "hq"] {
            let uid = wall(&b, site);
            choose_copy(&mut b, uid);
        }
        for site in ["archives", "hq", "rd"] {
            assert_eq!(
                b.game.server(site).unwrap().ice[0].rezzed,
                if site == "rd" { derez } else { !derez }
            );
        }
        assert_eq!(b.game.corp.credits, if derez { 35 } else { 27 });
    }
}

#[test]
fn a_next_trash_can_advance_a_different_ice_without_losing_the_matching_copy() {
    let mut p = fixture("reboot_next_level_clearance");
    p["servers"] = json!([
        {"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]},
        {"id":"rd","ice":["next_bronze"]},{"id":"archives","ice":["next_bronze"]}
    ]);
    let mut b = play(p, |_| {});
    let first = wall(&b, "rd");
    let keep = wall(&b, "archives");
    let target = wall(&b, "hq");
    choose_copy(&mut b, first);
    assert_eq!(progress(&b), 1);
    pick(&mut b, "decline");
    choose_copy(&mut b, target);
    assert!(b.game.corp.discard.iter().any(|p| p.uid == first));
    assert_eq!(wall(&b, "archives"), keep);
    assert_eq!(b.game.piece(target).unwrap().advancement, 1);
}

#[test]
fn multi_install_instructions_preserve_the_destination_of_prior_placements() {
    for print in [
        "friends_in_high_places",
        "ultraviolet_clearance",
        "shipment_from_mirrormorph",
        "mitosis",
        "replanting",
    ] {
        let mut p = fixture(print);
        let from = if print == "friends_in_high_places" {
            "discard"
        } else {
            "hand"
        };
        p["corp"]["hand"] = json!([print, "hedge_fund", "pad_campaign"]);
        if from == "discard" {
            p["corp"]["discard"] = json!(["offworld_office"]);
        } else {
            p["corp"]["hand"]
                .as_array_mut()
                .unwrap()
                .push(json!("offworld_office"));
        }
        p["servers"] = json!([{"id":"hq","ice":["ice_wall"]},{"id":"remote1","ice":["ice_wall"]}]);
        let mut b = Board::open(p);
        let agenda = if from == "discard" {
            b.game.corp.discard[0].uid
        } else {
            b.game.corp.hand[3].uid
        };
        let first = wall(&b, "hq");
        b.card(print);
        if print == "replanting" {
            choose_copy(&mut b, first);
        }
        choose_copy(&mut b, agenda);
        if print == "mitosis" {
            assert!(address(&b.game, agenda).is_some());
        } else {
            assert_eq!(seen(&b.game.corp.resolving, print), 1);
            pick(&mut b, "new");
        }
        if print == "replanting" {
            choose_copy(&mut b, first);
            pick(&mut b, "rd");
        }
        if matches!(print, "shipment_from_mirrormorph" | "mitosis") {
            pick(&mut b, "decline");
        }
        assert_eq!(b.game.installed().count(), 3);
        if print == "mitosis" {
            assert_eq!(seen(&b.game.corp.discard, print), 1);
        }
        assert!(address(&b.game, agenda).is_some());
        assert_eq!(
            address(&b.game, first),
            Some(if print == "replanting" { "rd" } else { "hq" })
        );
        assert_eq!(
            b.game.piece(agenda).unwrap().advancement,
            if print == "mitosis" { 2 } else { 0 }
        );
    }
}

#[test]
fn unleashing_archer_charges_the_tag_before_the_optional_subroutine_resolves() {
    for sub in [Some(0), Some(1), None] {
        let mut p = fixture("unleash");
        p["runner"]["tags"] = 1.into();
        p["rig"] = json!(["cleaver"]);
        p["servers"] = json!([{"id":"rd","ice":[{"id":"archer","rezzed":false}]},{"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]}]);
        let mut b = play(p, |_| {});
        pick(&mut b, "archer");
        if let Some(n) = sub {
            amount(&mut b, n);
        } else {
            pick(&mut b, "decline");
        }
        assert_eq!(b.game.runner.tags, 0);
        assert!(installed(&b, "archer").unwrap().rezzed);
        assert_eq!(b.game.corp.credits, if sub == Some(0) { 32 } else { 30 });
        if sub == Some(1) && installed(&b, "cleaver").is_some() {
            pick(&mut b, "cleaver");
        }
        assert_eq!(installed(&b, "cleaver").is_none(), sub == Some(1));
        assert_eq!(
            seen(&b.game.runner.discard, "cleaver"),
            usize::from(sub == Some(1))
        );
    }
}

#[test]
fn reinstalling_one_copy_then_paying_to_purge_leaves_the_other_copy_in_place() {
    let mut p = fixture("reboot_mise_en_place");
    p["servers"] = json!([{"id":"rd","ice":["ice_wall"]},{"id":"archives","ice":["ice_wall"]}]);
    p["rig"] = json!([{"id":"leech","counters":{"virus":1}}]);
    let mut b = play(p, |_| {});
    let first = wall(&b, "rd");
    let keep = wall(&b, "archives");
    pick(&mut b, "reinstall");
    choose_copy(&mut b, first);
    pick(&mut b, "hq");
    pick(&mut b, "purge");
    assert_eq!(address(&b.game, first), Some("hq"));
    assert!(b.game.piece(first).unwrap().rezzed);
    assert_eq!(address(&b.game, keep), Some("archives"));
    assert_eq!(b.game.rig[0].virus, 0);
    assert_eq!(b.game.corp.credits, 29);
}
