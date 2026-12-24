//! Over-advanced Corp scores against the occupied board from tests/matches/agenda.ts.
//! Each move, including every resumed score choice, uses both seats' saved state.
use super::Board;
use crate::{Action, Game, Piece, Side, id};
use serde_json::{Value, json};

fn setup(print: &str) -> Value {
    let advancement = id(print).unwrap().card().advancement.unwrap() + 1;
    json!({
        "id":"agendas","side":"corp","active":"corp","turns":3,"clicks":3,
        "target":{"kind":"points"},
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":20,
            "scored":["hostile_takeover"],"hand":["pad_campaign","hostile_takeover","ice_wall"],
            "deck":["ice_wall","hostile_takeover","pad_campaign","hedge_fund","hedge_fund","hedge_fund","hedge_fund","hedge_fund","hedge_fund","hedge_fund"],
            "discard":[{"id":"hostile_takeover","faceup":false},{"id":"pad_campaign","faceup":false},"hedge_fund","ice_wall"]},
        "runner":{"identity":"kate_mac_mccaffrey_digital_tinker","credits":12,"tags":2,
            "hand":vec!["sure_gamble";5],"deck":vec!["diesel";5]},
        "rig":["daily_casts","corroder","akamatsu_mem_chip"],
        "servers":[
            {"id":"remote1","root":[{"id":print,"counters":{"advancement":advancement}}]},
            {"id":"remote2","root":[{"id":"pad_campaign","rezzed":true,"counters":{"power":1}}]},
            {"id":"hq","ice":[{"id":"eli_1_0","rezzed":false},{"id":"next_bronze","rezzed":true}]}
        ]
    })
}

fn score_position(position: Value) -> Board {
    let mut b = Board::open(position);
    b.game.bad_pub = 2;
    b.kind("score");
    b
}

fn score(print: &str) -> Board {
    score_position(setup(print))
}

fn installed<'a>(b: &'a Board, print: &str) -> Option<&'a Piece> {
    b.game.installed().find(|p| p.id.name() == print)
}

fn pick(b: &mut Board, print: &str) {
    b.choose(|a| {
        a["mode"] == print
            || a["id"] == print
            || a["server"] == print
            || (print == "decline" && a["answer"] == false)
    });
}

fn amount(b: &mut Board, n: i16) {
    b.choose(|a| {
        a["mode"] == n
            || a["mode"].as_str().and_then(|v| v.parse::<i16>().ok()) == Some(n)
            || a["amountOffer"]["value"] == n
            || a["bid"] == n
    });
}

fn answer(b: &mut Board, yes: bool) {
    let index = b
        .game
        .actions()
        .iter()
        .position(|a| *a == Action::Answer(yes))
        .expect("missing answer");
    b.choose_index(index, None);
}

#[derive(Clone, Copy)]
enum ValueOf {
    Bank,
    Wallet,
    Hq,
    Grip,
    Core,
    Tags,
    PointsPile,
    Installed,
    RezzedIce,
    OldCounters,
    NewCounters,
    Clicks,
    Publicity,
}
use ValueOf::*;

impl ValueOf {
    fn read(self, g: &Game) -> i16 {
        match self {
            Bank => g.corp.credits,
            Wallet => g.runner.credits,
            Hq => g.corp.hand.len() as i16,
            Grip => g.runner.hand.len() as i16,
            Core => g.runner.core.into(),
            Tags => g.runner.tags.try_into().unwrap(),
            PointsPile => g.corp.scored.len() as i16,
            Installed => g.rig.len() as i16,
            RezzedIce => i16::from(g.installed().any(|p| p.id.name() == "eli_1_0" && p.rezzed)),
            OldCounters => g.corp.scored[0].agenda,
            NewCounters => g.corp.scored[1].agenda,
            Clicks => g.corp.clicks.into(),
            Publicity => g.bad_pub.into(),
        }
    }
}

#[test]
fn automatic_scores_change_the_correct_hand_bank_or_turn() {
    for (print, effect, value) in [
        ("artificial_cryptocrash", Wallet, 5),
        ("reboot_smear_campaign", Wallet, 7),
        ("improved_protein_source", Wallet, 16),
        ("bellona", Bank, 25),
        ("offworld_office", Bank, 27),
        ("greenmail", Bank, 22),
        ("hostile_takeover", Bank, 27),
        ("hyperloop_extension", Bank, 23),
        ("corporate_war", Bank, 27),
        ("reboot_corporate_war", Bank, 27),
        ("fujii_asset_retrieval", Grip, 3),
        ("orbital_superiority", Grip, 1),
        ("sting", Grip, 4),
        ("show_of_force", Grip, 3),
        ("vulcan_coverup", Grip, 3),
        ("reboot_vulcan_coverup", Grip, 2),
        ("tomorrows_headline", Tags, 3),
        ("fly_on_the_wall", Tags, 3),
        ("reboot_fly_on_the_wall", Tags, 4),
        ("melies_city_luxury_line", Clicks, 4),
        ("luminal_transubstantiation", Clicks, 6),
        ("midnight_3_arcology", Hq, 6),
    ] {
        assert_eq!(effect.read(&score(print).game), value, "{print}");
    }
    let mut innocent = setup("orbital_superiority");
    innocent["runner"]["tags"] = json!(0);
    let b = score_position(innocent);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 5);
    let mut stolen = setup("philotic_entanglement");
    stolen["runner"]["scored"] = json!(["hostile_takeover"]);
    assert_eq!(score_position(stolen).game.runner.hand.len(), 4);
    for print in ["corporate_war", "reboot_corporate_war"] {
        let mut poor = setup(print);
        poor["corp"]["credits"] = json!(4);
        assert_eq!(score_position(poor).game.corp.credits, 0);
    }
    let mut heap = setup("chronos_project");
    heap["runner"]["discard"] = json!(["sure_gamble"]);
    let b = score_position(heap);
    assert!(b.game.runner.discard.is_empty());
    assert_eq!(b.game.runner.removed[0].id.name(), "sure_gamble");
}

#[test]
fn optional_scores_resume_with_both_outcomes_available() {
    for (print, effect, yes, no) in [
        ("cyberdex_sandbox", Bank, 24, 20),
        ("illicit_sales", Bank, 29, 26),
        ("post_truth_dividend", Hq, 4, 3),
        ("superconducting_hub", Hq, 5, 3),
        ("salvo_testing", Grip, 4, 5),
        ("next_wave_2", Core, 1, 0),
        ("posted_bounty", Tags, 3, 2),
        ("reboot_posted_bounty", PointsPile, 1, 2),
        ("broad_daylight", NewCounters, 3, 2),
        ("reboot_genetic_resequencing", OldCounters, 1, 0),
    ] {
        let mut accepted = score(print);
        let mut declined = accepted.reopen();
        answer(&mut accepted, true);
        answer(&mut declined, false);
        assert_eq!(effect.read(&accepted.game), yes, "{print} yes");
        assert_eq!(effect.read(&declined.game), no, "{print} no");
    }
}

#[test]
fn target_or_decline_resolves_only_the_selected_score_instruction() {
    for (print, target, effect, yes, no) in [
        ("above_the_law", "daily_casts", Installed, 2, 3),
        (
            "reboot_character_assassination",
            "daily_casts",
            Installed,
            2,
            3,
        ),
        ("bifrost_array", "hostile_takeover", Bank, 27, 20),
        (
            "genetic_resequencing",
            "hostile_takeover",
            OldCounters,
            1,
            0,
        ),
        ("regenesis", "hostile_takeover", PointsPile, 3, 2),
        ("priority_requisition", "eli_1_0", RezzedIce, 1, 0),
        ("reboot_priority_requisition", "eli_1_0", RezzedIce, 1, 0),
        ("send_a_message", "eli_1_0", RezzedIce, 1, 0),
    ] {
        let mut accepted = score(print);
        let mut declined = accepted.reopen();
        pick(&mut accepted, target);
        pick(&mut declined, "decline");
        assert_eq!(effect.read(&accepted.game), yes, "{print} yes");
        assert_eq!(effect.read(&declined.game), no, "{print} no");
    }
}

#[test]
fn matching_ice_must_be_rezzed_to_earn_income() {
    for (print, income) in [
        ("cfc_excavation_contract", 2),
        ("reboot_chronal_retrofitting", 1),
        ("encrypted_portals", 1),
        ("reboot_encrypted_portals", 2),
        ("superior_cyberwalls", 1),
        ("reboot_superior_cyberwalls", 1),
    ] {
        let mut board = setup(print);
        board["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"rd","ice":["eli_1_0"]}));
        assert_eq!(
            score_position(board).game.corp.credits,
            20 + income,
            "{print}"
        );
    }
}

#[test]
fn counters_respect_thresholds_prior_claims_and_printed_edition() {
    for (print, n) in [
        ("project_wotan", 3),
        ("reboot_project_wotan", 6),
        ("house_of_knives", 3),
        ("nisei_mk_ii", 1),
        ("transport_monopoly", 2),
        ("proprionegation", 1),
        ("project_kusanagi", 1),
        ("project_yagi_uda", 1),
        ("armored_servers", 1),
        ("lightning_laboratory", 1),
        ("market_research", 1),
        ("reboot_market_research", 1),
        ("reboot_firmware_updates", 5),
        ("reboot_braintrust", 1),
    ] {
        assert_eq!(score(print).game.corp.scored[1].agenda, n, "{print}");
    }
    for (print, n) in [
        ("labyrinthine_servers", 2),
        ("reboot_labyrinthine_servers", 5),
    ] {
        assert_eq!(score(print).game.corp.scored[1].power, n, "{print}");
    }
    let mut duplicate = setup("megaprix_qualifier");
    duplicate["runner"]["scored"] = json!(["megaprix_qualifier"]);
    assert_eq!(score_position(duplicate).game.corp.scored[1].agenda, 1);
    for print in ["braintrust", "project_beale"] {
        let mut board = setup(print);
        board["servers"] =
            json!([{"id":"remote1","root":[{"id":print,"counters":{"advancement":5}}]}]);
        assert_eq!(
            score_position(board).game.corp.scored[1].agenda,
            1,
            "{print}"
        );
    }
    let mut stoke = score("stoke_the_embers");
    pick(&mut stoke, "eli_1_0");
    assert_eq!(stoke.game.corp.credits, 23);
    assert_eq!(installed(&stoke, "eli_1_0").unwrap().advancement, 1);
    let mut ares = score("reboot_project_ares");
    pick(&mut ares, "daily_casts");
    pick(&mut ares, "corroder");
    if ares.game.side == Side::Runner && ares.offers().len() == 1 {
        pick(&mut ares, "akamatsu_mem_chip");
    }
    assert!(ares.game.rig.is_empty());
    assert_eq!(ares.game.bad_pub, 3);
}

#[test]
fn choosing_consequences_spends_the_selected_amount_only() {
    for (print, effect, values) in [
        ("armed_intimidation", Tags, &[2, 4][..]),
        ("reboot_armed_intimidation", Tags, &[2, 5]),
        ("clone_retirement", Publicity, &[2, 1]),
        ("veterans_program", Publicity, &[2, 1, 0]),
        ("reboot_veterans_program", Publicity, &[2, 1, 0]),
        ("profiteering", Bank, &[20, 25, 30, 35]),
        ("meteor_mining", Bank, &[27, 20, 20]),
    ] {
        for (n, &expected) in values.iter().enumerate() {
            let mut board = setup(print);
            if print == "meteor_mining" {
                board["runner"]["hand"] = json!(vec!["sure_gamble"; 8]);
            }
            let mut b = score_position(board);
            if print.ends_with("armed_intimidation") {
                answer(&mut b, n == 0);
                assert_eq!(b.game.runner.hand.len(), if n == 0 { 0 } else { 5 });
            } else if print == "meteor_mining" {
                b.choose_index(n, None);
            } else {
                amount(&mut b, n as i16);
            }
            assert_eq!(effect.read(&b.game), expected, "{print} {n}");
            if print == "meteor_mining" {
                assert_eq!(b.game.runner.hand.len(), if n == 2 { 1 } else { 8 });
            }
        }
    }
}

#[test]
fn derez_is_scoped_to_one_target_or_neither() {
    for selected in ["pad_campaign", "next_bronze", "decline"] {
        let mut b = score("elivagar_bifurcation");
        pick(&mut b, selected);
        for print in ["pad_campaign", "next_bronze"] {
            assert_eq!(installed(&b, print).unwrap().rezzed, selected != print);
        }
    }
}

#[test]
fn replacing_the_grip_for_zero_is_different_from_declining() {
    for n in [-1, 0, 3] {
        let mut b = score("brain_rewiring");
        if n < 0 {
            answer(&mut b, false);
        } else {
            amount(&mut b, n);
        }
        assert_eq!(Grip.read(&b.game), if n < 0 { 5 } else { 6 - n });
        assert_eq!(Bank.read(&b.game), 20 - n.max(0));
    }
}

#[test]
fn helium_uses_the_powered_target_and_the_correct_edition_limit() {
    for (print, limit) in [("helium_3_deposit", 2), ("reboot_helium_3_deposit", 4)] {
        for n in -1..=limit {
            let mut b = score(print);
            if n < 0 {
                pick(&mut b, "decline");
            } else {
                pick(&mut b, "pad_campaign");
                let view = crate::view::view(&b.game, Side::Corp, &b.game.actions());
                assert_eq!(view["focus"]["id"], "pad_campaign");
                amount(&mut b, n);
            }
            assert_eq!(installed(&b, "pad_campaign").unwrap().power, 1 + n.max(0));
            assert_eq!(b.game.phase, crate::Phase::Action);
        }
    }
}

#[test]
fn adding_an_agenda_after_drawing_does_not_pay_its_score_income() {
    for n in 0..=3 {
        let mut b = score("kingmaking");
        amount(&mut b, n);
        pick(
            &mut b,
            if n == 0 {
                "decline"
            } else {
                "hostile_takeover"
            },
        );
        assert_eq!(Hq.read(&b.game), 3 + n - i16::from(n > 0));
        assert_eq!(PointsPile.read(&b.game), if n == 0 { 2 } else { 3 });
        assert_eq!(b.game.corp.credits, 20);
    }
}

#[test]
fn scoring_trash_and_queued_removal_can_target_the_same_program() {
    for target in ["nanuq", "corroder"] {
        let mut position = setup("sds_drone_deployment");
        position["rig"] = json!(["nanuq", "corroder"]);
        let mut b = score_position(position);
        let copy = installed(&b, "nanuq").unwrap().uid;
        pick(&mut b, target);
        assert!(installed(&b, "nanuq").is_none());
        let [removed] = b.game.runner.removed.as_slice() else {
            panic!("expected one removal");
        };
        assert_eq!(removed.uid, copy);
        assert_eq!(installed(&b, "corroder").is_some(), target == "nanuq");
        assert_eq!(
            b.game.runner.discard.len(),
            usize::from(target == "corroder")
        );
    }
}

#[test]
fn mandatory_trashes_and_the_two_halves_of_an_optional_exchange() {
    let mut azef = score("azef_protocol");
    pick(&mut azef, "eli_1_0");
    assert!(installed(&azef, "eli_1_0").is_none());
    assert_eq!(azef.game.runner.hand.len(), 3);
    for (print, target) in [
        ("character_assassination", "daily_casts"),
        ("sds_drone_deployment", "corroder"),
        ("project_ares", "akamatsu_mem_chip"),
    ] {
        let mut board = setup(print);
        board["rig"]
            .as_array_mut()
            .unwrap()
            .extend([json!("same_old_thing"), json!("mimic")]);
        let mut b = score_position(board);
        pick(&mut b, target);
        assert_eq!(b.game.runner.discard[0].id.name(), target);
    }
    let mut b = score("kimberlite_field");
    let mut declined = b.reopen();
    pick(&mut declined, "decline");
    assert_eq!(declined.game.rig.len(), 3);
    assert!(
        installed(&declined, "next_bronze").is_some()
            && installed(&declined, "pad_campaign").is_some()
    );
    assert_eq!(declined.game.phase, crate::Phase::Action);
    pick(&mut b, "next_bronze");
    assert!(
        b.game
            .corp
            .discard
            .iter()
            .any(|p| p.id.name() == "next_bronze")
    );
    pick(&mut b, "corroder");
    assert_eq!(b.game.runner.discard[0].id.name(), "corroder");
    assert!(installed(&b, "next_bronze").is_none());
}

#[test]
fn standoff_rewards_only_the_side_left_standing() {
    let mut b = score("standoff");
    pick(&mut b, "daily_casts");
    assert_eq!(b.game.rig.len(), 2);
    let mut refused = b.reopen();
    pick(&mut b, "pad_campaign");
    pick(&mut b, "decline");
    assert_eq!(b.game.corp.hand.len(), 4);
    assert_eq!(b.game.corp.credits, 25);
    pick(&mut refused, "decline");
    assert_eq!(refused.game.corp.credits, 20);
}

#[test]
fn agenda_damage_bonuses_apply_the_correct_edition() {
    for (prefix, core, meat) in [("", 3, 2), ("reboot_", 2, 1)] {
        let mut board = setup("next_wave_2");
        board["corp"]["scored"] = json!([format!("{prefix}sentinel_defense_program")]);
        let mut b = score_position(board);
        answer(&mut b, true);
        assert_eq!(b.game.runner.hand.len(), core);
        let mut board = setup("show_of_force");
        board["corp"]["scored"] = json!([format!("{prefix}the_cleaners")]);
        assert_eq!(score_position(board).game.runner.hand.len(), meat);
    }
}

fn focus(b: &Board) -> Value {
    crate::view::view(&b.game, Side::Corp, &b.game.actions())["focus"]["id"].clone()
}

fn corp_installed(b: &Board) -> usize {
    b.game
        .servers
        .iter()
        .map(|s| s.root.len() + s.ice.len())
        .sum()
}

fn untouched(b: &Board, position: &Value) {
    let deck: Vec<_> = b.game.corp.deck.iter().map(|c| c.id.name()).collect();
    assert_eq!(json!(deck), position["corp"]["deck"]);
}

fn offered(b: &Board, id: &str, purpose: &str) -> bool {
    b.offers()
        .iter()
        .any(|a| a["id"] == id && a["pickPurpose"] == purpose)
}

fn shuffled(b: &Board) -> bool {
    b.game.activity().events.iter().any(|entry| {
        matches!(
            entry.fact,
            crate::Occurrence::Shuffled {
                side: Side::Corp,
                ..
            }
        )
    })
}

fn finish_optional(b: &mut Board) {
    if b.offers()
        .iter()
        .any(|a| a["mode"] == "decline" || a["answer"] == false)
    {
        pick(b, "decline");
    }
}

#[test]
fn predictions_block_only_the_named_subtype() {
    for (index, subtype) in ["sentry", "code gate", "barrier"].iter().enumerate() {
        let mut b = score("unorthodox_predictions");
        b.choose_index(index, None);
        assert_eq!(
            b.game
                .blocked_breaks
                .iter()
                .filter_map(|class| class.subtype())
                .collect::<Vec<_>>(),
            [*subtype]
        );
    }
}

#[test]
fn fresh_remote_grants_retain_the_selected_copy_and_rez_terms() {
    for print in [
        "architect_deployment_test",
        "eminent_domain",
        "hybrid_release",
        "license_acquisition",
        "reboot_license_acquisition",
        "successful_field_test",
    ] {
        if print == "eminent_domain" {
            let mut b = score(print);
            answer(&mut b, false);
            assert_eq!(b.game.phase, crate::Phase::Action);
            untouched(&b, &setup(print));
        }
        for target in ["hostile_takeover", "pad_campaign", "decline"] {
            if print.contains("license") && target == "hostile_takeover" {
                continue;
            }
            let mut b = score(print);
            if print == "eminent_domain" {
                answer(&mut b, true);
                assert!(offered(&b, "hostile_takeover", "install"));
            }
            pick(&mut b, target);
            if target == "decline" {
                assert_eq!(b.game.corp.hand.len(), 3);
                assert_eq!(b.game.corp.deck.len(), 10);
                assert_eq!(b.game.corp.discard.len(), 4);
                assert_eq!(corp_installed(&b), 3);
            } else {
                assert_eq!(focus(&b), target);
                pick(&mut b, "new");
                finish_optional(&mut b);
                let fresh = b
                    .game
                    .servers
                    .iter()
                    .filter(|s| s.id != "remote2")
                    .flat_map(|s| &s.root)
                    .find(|p| p.id.name() == target)
                    .unwrap();
                assert_eq!(
                    fresh.rezzed,
                    target == "pad_campaign"
                        && !matches!(print, "hybrid_release" | "successful_field_test"),
                    "{print} {target}"
                );
                assert_eq!(corp_installed(&b), 4);
            }
            assert_eq!(b.game.phase, crate::Phase::Action, "{print} {target}");
        }
    }
}

#[test]
fn expending_can_install_an_agenda_or_rez_an_asset_from_hq() {
    for target in ["hostile_takeover", "pad_campaign"] {
        let mut position = setup("eminent_domain");
        position["servers"] = json!([]);
        position["corp"]["hand"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!("eminent_domain"));
        let mut b = Board::open(position);
        b.kind("expend");
        pick(&mut b, target);
        if b.offers().iter().any(|a| a["server"] == "new") {
            pick(&mut b, "new");
        }
        assert_eq!(
            installed(&b, target).unwrap().rezzed,
            target == "pad_campaign"
        );
    }
}

#[test]
fn independent_choices_to_search_and_pay_the_additional_rez_cost() {
    let mut position = setup("remote_enforcement");
    position["corp"]["deck"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!("archer"));
    let scored = score_position(position);
    for choice in ["decline", "shuffle"] {
        let mut b = scored.reopen();
        pick(&mut b, choice);
        assert_eq!(shuffled(&b), choice == "shuffle");
        if choice == "decline" {
            assert_eq!(b.game.corp.deck[0].id.name(), "archer");
        }
        assert!(installed(&b, "archer").is_none());
    }
    for yes in [false, true] {
        let mut b = scored.reopen();
        pick(&mut b, "archer");
        assert_eq!(focus(&b), "archer");
        pick(&mut b, "remote2");
        answer(&mut b, yes);
        if yes {
            pick(&mut b, "hostile_takeover");
        }
        assert_eq!(installed(&b, "archer").unwrap().rezzed, yes);
        assert_eq!(b.game.corp.scored.len(), if yes { 1 } else { 2 });
        assert_eq!(b.game.phase, crate::Phase::Action);
    }
}

#[test]
fn beta_test_inspects_only_the_printed_number_and_rezzes_one_selected_ice() {
    for (print, left) in [
        ("accelerated_beta_test", 7),
        ("reboot_accelerated_beta_test", 8),
    ] {
        let mut b = score(print);
        let mut no = b.reopen();
        answer(&mut no, false);
        assert_eq!(no.game.phase, crate::Phase::Action);
        untouched(&no, &setup(print));
        answer(&mut b, true);
        let mut skipped = b.reopen();
        pick(&mut skipped, "decline");
        assert_eq!(skipped.game.corp.deck.len(), left);
        assert!(offered(&b, "ice_wall", "install"));
        pick(&mut b, "ice_wall");
        assert_eq!(focus(&b), "ice_wall");
        pick(&mut b, "new");
        assert!(installed(&b, "ice_wall").unwrap().rezzed);
        assert_eq!(b.game.corp.deck.len(), left);
    }
}

#[test]
fn pet_project_places_selected_hq_cards_in_one_fresh_remote() {
    let mut b = score("director_haas_pet_project");
    pick(&mut b, "ice_wall");
    assert_eq!(b.game.corp.hand.len(), 2);
    pick(&mut b, "hostile_takeover");
    pick(&mut b, "decline");
    assert_eq!(b.game.corp.hand.len(), 1);
    assert_eq!(b.game.corp.hand[0].id.name(), "pad_campaign");
    assert_eq!(corp_installed(&b), 5);
    assert!(
        b.game
            .servers
            .iter()
            .any(|s| s.ice.iter().any(|p| p.id.name() == "ice_wall")
                && s.root.iter().any(|p| p.id.name() == "hostile_takeover"))
    );
}

#[test]
fn seed_replacement_can_cancel_a_partially_selected_swap() {
    let mut b = score("mandatory_seed_replacement");
    pick(&mut b, "eli_1_0");
    assert_eq!(focus(&b), "eli_1_0");
    let mut cancelled = b.reopen();
    pick(&mut b, "next_bronze");
    pick(&mut b, "decline");
    assert_eq!(b.game.server("hq").unwrap().ice[0].id.name(), "next_bronze");
    assert_eq!(b.game.phase, crate::Phase::Action);
    pick(&mut cancelled, "decline");
    assert_eq!(
        cancelled.game.server("hq").unwrap().ice[0].id.name(),
        "eli_1_0"
    );
}

#[test]
fn research_grant_can_score_its_unadvanced_duplicate() {
    for yes in [false, true] {
        let mut position = setup("research_grant");
        position["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"remote3","root":["research_grant"]}));
        let mut b = score_position(position);
        pick(&mut b, if yes { "research_grant" } else { "decline" });
        assert_eq!(b.game.corp.scored.len(), if yes { 3 } else { 2 });
    }
}

#[test]
fn dream_preserves_failed_search_and_final_placement_choices() {
    for search in [false, true] {
        let mut b = score("let_them_dream");
        if search {
            pick(&mut b, "rd");
        }
        pick(&mut b, "decline");
        assert_eq!(b.game.phase, crate::Phase::Action);
        assert_eq!(b.game.corp.hand.len(), 3);
        assert_eq!(shuffled(&b), search);
        if !search {
            untouched(&b, &setup("let_them_dream"));
        }
    }
    let mut bottom = score("let_them_dream");
    pick(&mut bottom, "hq");
    // A single matching card is still a legal explicit reveal in native play.
    if bottom.offers().len() == 1 {
        pick(&mut bottom, "hostile_takeover");
    }
    pick(&mut bottom, "bottom");
    assert_eq!(
        bottom.game.corp.deck.last().unwrap().id.name(),
        "hostile_takeover"
    );
    assert_eq!(bottom.game.corp.hand.len(), 2);
    for origin in ["rd", "archives"] {
        let mut b = score("let_them_dream");
        pick(&mut b, origin);
        if origin == "rd" || b.offers().len() == 1 {
            pick(&mut b, "hostile_takeover");
        }
        pick(&mut b, "hq");
        assert_eq!(
            b.game
                .corp
                .hand
                .iter()
                .filter(|p| p.id.name() == "hostile_takeover")
                .count(),
            2
        );
    }
}

#[test]
fn research_exchanges_keep_each_selected_card_in_its_intended_zone() {
    for print in ["the_future_is_now", "reboot_the_future_is_now", "graft"] {
        let mut b = score(print);
        pick(&mut b, "hedge_fund");
        finish_optional(&mut b);
        assert_eq!(b.game.corp.hand.len(), 4);
        assert!(b.game.corp.hand.iter().any(|p| p.id.name() == "hedge_fund"));
    }
    let mut serum = score("longevity_serum");
    pick(&mut serum, "pad_campaign");
    finish_optional(&mut serum);
    assert_eq!(serum.game.corp.hand.len(), 2);
    assert_eq!(serum.game.corp.discard.len(), 5);
    pick(&mut serum, "hostile_takeover");
    finish_optional(&mut serum);
    assert_eq!(serum.game.corp.deck.len(), 11);
    let mut exchange = score("reeducation");
    pick(&mut exchange, "pad_campaign");
    finish_optional(&mut exchange);
    assert_eq!(exchange.game.runner.hand.len(), 4);
    assert_eq!(
        exchange.game.corp.deck.last().unwrap().id.name(),
        "pad_campaign"
    );
}

#[test]
fn stoke_can_place_advancement_on_the_rig_after_scoring_or_revealing() {
    let scored = score("stoke_the_embers");
    let mut position = setup("architect_deployment_test");
    position["corp"]["deck"] = json!(["stoke_the_embers", "ice_wall"]);
    let mut installed = score_position(position);
    pick(&mut installed, "stoke_the_embers");
    pick(&mut installed, "new");
    answer(&mut installed, true);
    for (mut b, credits, public) in [(scored, 23, true), (installed, 22, false)] {
        let mut restored = b.reopen();
        for state in [&mut b, &mut restored] {
            assert_eq!(state.game.side, Side::Corp);
            let target = state
                .game
                .rig
                .iter()
                .find(|p| p.id.name() == "corroder")
                .unwrap()
                .uid;
            assert!(state.game.actions().contains(&Action::Select(target)));
            assert!(!state.game.actions().contains(&Action::Answer(false)));
            assert_eq!(state.game.corp.credits, 20);
            pick(state, "corroder");
            assert_eq!(state.game.piece(target).unwrap().advancement, 1);
            assert_eq!(state.game.corp.credits, credits);
            let placement = state
                .game
                .activity()
                .events
                .iter()
                .find(|e| {
                    matches!(e.fact, crate::Occurrence::Counter {
                    card, kind: crate::CounterKind::Advancement, ..
                } if card.uid == target)
                })
                .unwrap();
            let source = placement.origin.cause.source().unwrap();
            assert_eq!(source.print.name(), "stoke_the_embers");
            assert!(matches!(placement.fact, crate::Occurrence::Counter {
                purpose: Some(crate::CounterPurpose::Placement { public: visible }), ..
            } if visible == public));
        }
    }
}

#[test]
fn a_failed_free_rez_identifies_only_the_revealed_installation_after_restore() {
    let mut position = setup("architect_deployment_test");
    position["corp"]["deck"] = json!(["let_them_dream", "ice_wall"]);
    position["servers"][1]["root"] = json!([{"id":"let_them_dream","rezzed":false}]);
    let mut b = score_position(position);
    let hidden = installed(&b, "let_them_dream").unwrap().uid;
    let revealed = b.game.corp.deck[0].uid;
    pick(&mut b, "let_them_dream");
    pick(&mut b, "new");
    let restored = b.reopen();
    let g = &restored.game;
    let board = crate::view::view(g, Side::Runner, &g.actions());
    for (uid, expected) in [(revealed, json!("let_them_dream")), (hidden, Value::Null)] {
        let face = board["servers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["root"].as_array().unwrap())
            .find(|p| p["uid"] == g.uid(uid))
            .unwrap();
        assert!(face["id"].is_null());
        assert_eq!(face["seenId"], expected);
    }
}

#[test]
fn suspended_rez_disclosure_never_follows_a_copy_out_of_play_or_into_a_new_installation() {
    use crate::{Source, effects::Task};
    for remove_copies in [false, true] {
        let mut b = Board::open(setup("hostile_takeover"));
        let target = Source::from(installed(&b, "hostile_takeover").unwrap());
        b.game.queue.push(if remove_copies {
            Task::RemoveArchiveCopies(target)
        } else {
            Task::RevealIfUnrezzed(target)
        });
        for (left, returned) in [(false, false), (true, false), (true, true)] {
            let mut branch = b.reopen();
            let g = &mut branch.game;
            if left {
                let mut card = g.take(target.uid).unwrap();
                g.rotate(&mut card);
                if returned {
                    g.server_mut("remote1").unwrap().root.push(card);
                } else {
                    g.corp.hand.push(card);
                }
            }
            g.settle().unwrap();
            assert_eq!(g.piece(target.uid).unwrap().runner_seen, !left);
            assert_eq!(g.revealed.contains(&target.print), !left);
            assert_eq!(
                g.corp.removed.iter().any(|p| p.id == target.print),
                remove_copies && !left
            );
        }
    }
}

#[test]
fn architect_reveals_the_install_even_when_the_optional_expend_is_declined() {
    for yes in [true, false] {
        let mut position = setup("architect_deployment_test");
        position["corp"]["deck"] = json!(["stoke_the_embers", "ice_wall"]);
        let mut b = score_position(position);
        let reveals = |b: &Board| {
            b.game.activity().events.iter().filter(|entry|matches!(&entry.fact,crate::Occurrence::Reveal{ids,..} if ids.iter().any(|id|id.name()=="stoke_the_embers"))).count()
        };
        pick(&mut b, "stoke_the_embers");
        let mut count = reveals(&b);
        pick(&mut b, "new");
        count += reveals(&b);
        answer(&mut b, yes);
        count += reveals(&b);
        if yes {
            pick(&mut b, "stoke_the_embers");
            count += reveals(&b);
        }
        assert_eq!(b.game.phase, crate::Phase::Action);
        assert_eq!(count, if yes { 2 } else { 1 });
        assert_eq!(
            installed(&b, "stoke_the_embers").unwrap().advancement,
            i16::from(yes)
        );
        assert_eq!(b.game.corp.credits, if yes { 22 } else { 20 });
    }
}

#[test]
fn programming_partitions_inspected_cards_before_reordering_the_remainder() {
    let mut b = score("bacterial_programming");
    let mut no = b.reopen();
    answer(&mut no, false);
    assert_eq!(no.game.corp.deck[0].id.name(), "ice_wall");
    answer(&mut b, true);
    assert_eq!(
        b.offers().iter().filter(|a| a["kind"] == "select").count(),
        7
    );
    pick(&mut b, "ice_wall");
    finish_optional(&mut b);
    assert_eq!(b.game.corp.hand.len(), 4);
    pick(&mut b, "hostile_takeover");
    finish_optional(&mut b);
    assert!(!b.offers().iter().any(|a| a["id"] == "hostile_takeover"));
    for id in ["hedge_fund", "pad_campaign", "hedge_fund", "hedge_fund"] {
        pick(&mut b, id);
    }
    assert_eq!(b.game.corp.discard.len(), 5);
    assert_eq!(b.game.corp.deck[0].id.name(), "hedge_fund");
    assert_eq!(b.game.corp.deck[1].id.name(), "pad_campaign");
}

#[test]
fn patent_reopens_the_install_then_the_ice_flips_back_into_score() {
    let mut b = score("reboot_patent_acquisition").reopen();
    let board = crate::view::view(&b.game, Side::Corp, &b.game.actions());
    assert_eq!(board["reaction"]["parent"], "reboot_patent_acquisition");
    pick(&mut b, "rd");
    let ice = installed(&b, "reboot_injunction").unwrap();
    assert!(ice.rezzed);
    let uid = b.game.uid(ice.uid);
    b.choose(|a| a["card"] == uid && a["kind"] == "ability");
    assert_eq!(b.game.corp.scored[1].id.name(), "reboot_patent_acquisition");
}

#[test]
fn reboot_scoring_tracks_the_named_card_runner_group_and_specific_archived_cards() {
    let mut tax = score("reboot_oddly_specific_horoscope");
    pick(&mut tax, "sure_gamble");
    assert_eq!(crate::runner::cost(&tax.game, &tax.game.runner.hand[0]), 8);
    for (hardware, expected) in [(true, "akamatsu_mem_chip"), (false, "dreamnet")] {
        let mut position = setup("reboot_power_grid_reroute");
        position["rig"]
            .as_array_mut()
            .unwrap()
            .push(json!("dreamnet"));
        let mut board = score_position(position);
        answer(&mut board, hardware);
        assert_eq!(board.game.runner.discard[0].id.name(), expected);
    }
    let mut position = setup("reboot_psychomagnetic_pulse");
    position["rig"].as_array_mut().unwrap().push(json!("mimic"));
    let mut pulse = score_position(position);
    pulse.choose_index(0, None);
    pulse.choose_index(0, None);
    pick(&mut pulse, "mimic");
    assert_eq!(pulse.game.runner.discard[0].id.name(), "mimic");
    assert_eq!(pulse.game.runner.hand.len(), 5);
    let mut draw = score("reboot_uncanny_compulsion");
    for _ in 0..4 {
        draw.choose_index(0, None);
    }
    for card in ["ice_wall", "pad_campaign", "hostile_takeover"] {
        pick(&mut draw, card);
    }
    assert_eq!(draw.game.corp.deck[0].id.name(), "hostile_takeover");
    assert_eq!(draw.game.corp.deck.last().unwrap().id.name(), "hedge_fund");
    assert!(draw.game.corp.discard.is_empty());
}

fn table(servers: Value) -> Value {
    let mut position = setup("hostile_takeover");
    position["servers"] = servers;
    position
}

fn finish_turn(b: &mut Board) {
    let active = b.game.active;
    for _ in 0..24 {
        if b.game.active != active {
            b.until_action();
            return;
        }
        let rows = b.offers();
        let index = ["credit", "end-turn", "continue"]
            .into_iter()
            .find_map(|kind| rows.iter().position(|r| r["kind"] == kind))
            .expect("unexpected turn decision");
        b.choose_index(index, None);
    }
    panic!("turn did not change");
}

mod activated;
mod operations;
mod threats;

mod access;
pub(super) use access::{bids, hold_agendas};

mod modifiers;
