//! The agenda supplies text. The Current owns the activation and all of
//! its consequences, including while a follow-up choice is suspended.
use super::*;

fn copy(print: &str) -> Board {
    copy_on(print, json!([]))
}

fn copy_on(print: &str, servers: Value) -> Board {
    let mut position = table(servers);
    position["corp"]["scored"] = json!([]);
    position["corp"]["credits"] = 8.into();
    position["corp"]["hand"] = json!(["media_blitz", "ice_wall", "hedge_fund"]);
    let other = if print == "government_takeover" {
        "domestic_sleepers"
    } else {
        "hostile_takeover"
    };
    position["runner"]["scored"] = json!([print, other]);
    position["rig"] = json!([]);
    position["runner"]["hand"] = json!([
        "kati_jones",
        "the_turning_wheel",
        "sure_gamble",
        "sure_gamble",
        "sure_gamble"
    ]);
    let mut b = Board::open(position);
    b.card("media_blitz");
    b.card(print);
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (2, 6));
    b
}

fn activate(b: &mut Board) {
    b.choose(|a| a["kind"] == "ability" && a["id"] == "media_blitz");
}

fn offered(b: &Board) -> bool {
    b.offers()
        .iter()
        .any(|a| a["kind"] == "ability" && a["id"] == "media_blitz")
}

#[test]
fn copied_income_binds_the_selected_print_and_attributes_one_gain_to_the_current() {
    for (print, gain) in [
        ("gila_hands_arcology", 3),
        ("government_contracts", 4),
        ("reboot_government_contracts", 5),
    ] {
        let mut b = copy(print);
        let g = &b.game;
        let owner = crate::Source::from(g.copied_agenda().unwrap());
        let menu = g.actions();
        let (i, action) = menu
            .iter()
            .enumerate()
            .find(|(_, a)| matches!(a, Action::Ability { uid, .. } if *uid == owner.uid))
            .unwrap();
        let seen = g.observe(Side::Corp, &menu).unwrap();
        let offer = &seen.offers[i];
        assert_eq!(offer.id, Some(id("media_blitz").unwrap()));
        assert_eq!(offer.click_cost, 2);
        assert_eq!(
            offer.direct_ability().unwrap().effects(),
            &[crate::Effect::Gain(gain)]
        );
        assert_eq!(g.action_terms(action).clicks, Some(2));
        assert_eq!(b.offers()[i]["card"], g.uid(owner.uid));
        let mut short = b.reopen();
        short.game.corp.clicks = 1;
        assert!(!offered(&short));
        assert!(short.game.apply(action.clone()).is_err());
        assert_eq!((short.game.corp.clicks, short.game.corp.credits), (1, 6));
        activate(&mut b);
        assert_eq!((b.game.corp.clicks, b.game.corp.credits), (0, 6 + gain));
        let receipts: Vec<_> = b
            .game
            .activity()
            .events
            .iter()
            .filter_map(|e| match &e.fact {
                crate::Occurrence::Credits(t) if t.side == Side::Corp => {
                    Some((e.origin.cause, t.delta))
                }
                _ => None,
            })
            .collect();
        assert_eq!(receipts, [(crate::Cause::Card(owner), gain)]);
    }
}

#[test]
fn copied_requirements_and_action_limits_apply_to_the_physical_source() {
    let mut b = copy("government_takeover");
    activate(&mut b);
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (1, 9));
    activate(&mut b);
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (0, 12));

    let mut b = copy("private_security_force");
    let mut none = b.reopen();
    none.game.runner.tags = 0;
    assert!(!offered(&none));
    activate(&mut b);
    assert_eq!((b.game.corp.clicks, b.game.runner.hand.len()), (1, 4));

    let mut b = copy("escalate_vitriol");
    activate(&mut b);
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (1, 8));
    assert!(!offered(&b.reopen()));
    assert_eq!(b.game.copied_agenda().unwrap().used, Some(b.game.serial));
    assert_eq!(b.game.runner.scored[0].used, None);

    let mut b = copy("geothermal_fracking");
    b.game.runner.scored[0].agenda = 1;
    assert!(!offered(&b));
    assert!(!offered(&copy("false_lead")));

    let b = copy("oracle_thinktank");
    assert!(!offered(&b));
    assert!(
        b.offers()
            .iter()
            .any(|a| a["kind"] == "ability" && a["id"] == "oracle_thinktank")
    );
}

#[test]
fn a_paid_copy_cannot_borrow_an_agenda_counter_and_keeps_its_own_spend_on_reopen() {
    let site = json!([{"id":"remote1","ice":[{"id":"eli_1_0","rezzed":false}],
                      "root":[{"id":"wage_workers","rezzed":false}]}]);
    let mut b = copy_on("sensor_net_activation", site);
    let source = b.game.copied_agenda().unwrap().uid;
    b.game.runner.scored[0].agenda = 1;
    assert!(!offered(&b));
    // Isolate paid activation from how the counter was gained. Copying
    // text never runs the scoring ability that normally loads this counter.
    b.game
        .change_agenda_counters(source, Side::Corp, 1)
        .unwrap();
    activate(&mut b);
    let mut b = b.reopen();
    b.card("eli_1_0");
    assert!(installed(&b, "eli_1_0").unwrap().rezzed);
    assert!(!installed(&b, "wage_workers").unwrap().rezzed);
    assert_eq!(b.game.copied_agenda().unwrap().agenda, 0);
    assert_eq!(b.game.runner.scored[0].agenda, 1);
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (2, 6));
}

#[test]
fn copied_trace_keeps_the_selected_base_through_both_bids() {
    for (print, tags) in [
        ("restructured_datapool", 2),
        ("reboot_restructured_datapool", 3),
    ] {
        let mut b = copy(print);
        activate(&mut b);
        // Kate has one link. A resistance of two ties the original base,
        // but the Reboot printing has a base of three.
        access::bids(&mut b, 0, 1);
        assert_eq!(b.game.runner.tags, tags);
        assert_eq!((b.game.corp.clicks, b.game.corp.credits), (1, 6));
    }
}

#[test]
fn copied_storage_and_self_references_never_move_the_stolen_agenda() {
    let mut b = copy("glenn_station");
    let host = b.game.copied_agenda().unwrap().uid;
    activate(&mut b);
    b.card("ice_wall");
    assert_eq!(b.game.stored_cards(host).count(), 1);
    activate(&mut b);
    assert!(b.game.corp.hand.iter().any(|p| p.id.name() == "ice_wall"));
    assert_eq!(b.game.stored_cards(host).count(), 0);

    let mut b = copy("15_minutes");
    let current = b.game.copied_agenda().unwrap().uid;
    let stolen = b.game.runner.scored[0].uid;
    let mut native = b.reopen();
    let handle = native.game.uid(stolen);
    native.choose(|a| a["card"] == handle);
    assert_eq!(native.game.copied_agenda().unwrap().uid, current);
    assert!(native.game.corp.deck.iter().any(|p| p.uid == stolen));
    assert!(offered(&native));
    activate(&mut b);
    assert!(b.game.current(Side::Corp).is_none());
    assert!(b.game.corp.deck.iter().any(|p| p.uid == current));
    assert_eq!(b.game.runner.scored[0].uid, stolen);
    assert_eq!(b.game.runner.points, 2);
}

#[test]
fn copied_counter_belongs_to_the_current_outside_the_score_area() {
    let mut b = copy("domestic_sleepers");
    assert!(!offered(&b));
    b.game.corp.clicks = 3;
    activate(&mut b);
    assert_eq!(b.game.copied_agenda().unwrap().agenda, 1);
    assert_eq!(b.game.runner.scored[0].agenda, 0);
    assert_eq!((b.game.corp.points, b.game.runner.points), (0, 1));
}

#[test]
fn copied_continuous_text_has_a_live_source_and_never_awards_points() {
    let mut b = copy("self_destruct_chips");
    assert_eq!(b.game.hand_limit(Side::Runner), 4);
    b.game.expire_current(Side::Corp).unwrap();
    assert_eq!(b.game.hand_limit(Side::Runner), 5);

    let b = copy("the_cleaners");
    assert_eq!(b.game.extra_damage(trace7_cards::behavior::Damage::Meat), 1);
    assert_eq!(b.game.extra_damage(trace7_cards::behavior::Damage::Net), 0);
    let mut b = copy_on(
        "rebranding_team",
        json!([{"id":"remote1","root":["jackson_howard"]}]),
    );
    let asset = installed(&b, "jackson_howard").unwrap();
    assert!(b.game.corp_has_type(asset, "advertisement"));
    b.game.expire_current(Side::Corp).unwrap();
    assert!(
        !b.game
            .corp_has_type(installed(&b, "jackson_howard").unwrap(), "advertisement")
    );
    assert_eq!(b.game.corp.points, 0);
}

#[test]
fn copied_ice_and_trace_bonuses_use_the_same_text_as_native_agendas() {
    let site = json!([{"id":"hq","ice":[{"id":"hunter","rezzed":true}]}]);
    for (print, strength, credits) in [("improved_tracers", 5, 8), ("net_quarantine", 4, 9)] {
        let mut b = copy_on(print, site.clone());
        let hunter = installed(&b, "hunter").unwrap();
        assert_eq!(crate::run::strength(&b.game, hunter.uid), Some(strength));
        finish_turn(&mut b);
        b.run("hq");
        access::proceed(&mut b);
        access::bids(&mut b, 0, 2);
        assert_eq!(b.game.runner.tags, 3);
        assert_eq!(b.game.corp.credits, credits);
    }
}

#[test]
fn copied_taxes_and_waivers_follow_the_affected_card() {
    let mut b = copy_on("eden_fragment", json!([{"id":"hq","ice":["enigma"]}]));
    b.choose(|a| a["id"] == "ice_wall" && a["server"] == "hq");
    assert_eq!(b.game.corp.credits, 6);

    let mut b = copy("water_monopoly");
    finish_turn(&mut b);
    b.card("kati_jones");
    assert_eq!(b.game.runner.credits, 9);
    b.card("the_turning_wheel");
    assert_eq!(b.game.runner.credits, 7);

    let site =
        json!([{"id":"remote1","root":[{"id":"hostile_takeover","counters":{"advancement":2}}]}]);
    let mut b = copy_on("utopia_fragment", site);
    finish_turn(&mut b);
    b.run("remote1");
    access::proceed(&mut b);
    let mut leave = b.reopen();
    leave.choose(|a| a["access"] == "leave");
    assert_eq!(leave.game.runner.credits, 12);
    assert!(leave.game.copied_agenda().is_some());
    b.choose(|a| a["access"] == "steal");
    assert_eq!(b.game.runner.credits, 8);
    assert!(b.game.current(Side::Corp).is_none());
}

#[test]
fn copied_text_only_reveals_grip_while_active_and_skips_the_score_trigger() {
    let mut b = copy("reboot_oddly_specific_horoscope");
    assert!(b.game.named_cards.is_empty());
    assert_eq!(
        crate::view::view(&b.game, Side::Corp, &[])["runner"]["hand"][0]["id"],
        "kati_jones"
    );
    b.game.expire_current(Side::Corp).unwrap();
    assert!(crate::view::view(&b.game, Side::Corp, &[])["runner"]["hand"][0]["id"].is_null());
}

#[test]
fn copied_first_run_and_first_trash_triggers_reach_their_ordinary_decisions() {
    use crate::corp_extra::orders::Choice::Mode;
    use trace7_cards::orders::modes::ModeId;

    let mut b = copy("advanced_concept_hopper");
    finish_turn(&mut b);
    b.run("rd");
    access::proceed(&mut b);
    for (choice, credits) in [(ModeId::Gain, 9), (ModeId::Decline, 8)] {
        let mut branch = b.reopen();
        let offer = Action::CorpChoice(Mode(choice));
        let index = branch
            .game
            .actions()
            .iter()
            .position(|a| *a == offer)
            .unwrap();
        branch.choose_index(index, None);
        assert_eq!(branch.game.corp.credits, credits);
    }

    let mut b = copy("dedicated_neural_net");
    finish_turn(&mut b);
    b.run("hq");
    access::proceed(&mut b);
    access::bids(&mut b, 0, 1);
    assert_eq!(b.game.side, Side::Corp);
    b.card("ice_wall");
    assert_eq!(b.game.side, Side::Runner);

    let site = json!([{"id":"remote1","root":[{"id":"pad_campaign","rezzed":true}]}]);
    let mut b = copy_on("ar_enhanced_security", site);
    finish_turn(&mut b);
    b.run("remote1");
    access::proceed(&mut b);
    b.choose(|a| a["access"] == "trash");
    assert_eq!(b.game.runner.tags, 3);
}

#[test]
fn a_copied_pass_trigger_can_repeat_the_encounter_only_once() {
    let site = json!([{"id":"hq","ice":[{"id":"hunter","rezzed":true}]}]);
    let mut b = copy_on("sisyphus_protocol", site);
    finish_turn(&mut b);
    b.run("hq");
    access::proceed(&mut b);
    access::bids(&mut b, 0, 0);
    access::proceed(&mut b);
    let mut decline = b.reopen();
    pick(&mut decline, "decline");
    assert_eq!(
        (decline.game.corp.credits, decline.game.runner.tags),
        (8, 3)
    );
    pick(&mut b, "pay");
    access::proceed(&mut b);
    access::bids(&mut b, 0, 0);
    access::proceed(&mut b);
    assert_eq!((b.game.corp.credits, b.game.runner.tags), (7, 4));
    assert_eq!(b.game.copied_agenda().unwrap().used, Some(b.game.serial));
    assert_eq!(b.game.runner.scored[0].used, None);
    assert!(b.offers().iter().all(|a| a["mode"] != "pay"));
}
