//! tests/ai/advancedInstall.test.ts. Give the same seat all three clicks
//! and resolve each intervening answer before scoring the next action.
use super::office::{Office, pool};
use trace7_rules::{
    Action,
    Side::{self, Corp, Runner},
    Uid, id,
    observation::Offer,
};

fn start() -> Office {
    Office::standard()
}
fn discard(t: &mut Office, name: &str, faceup: bool) -> Uid {
    let mut p = t.copy(name);
    let uid = p.uid;
    p.faceup = faceup;
    t.game.player_mut(p.id.card().side).discard.push(p);
    uid
}
fn scored(t: &mut Office, side: Side, name: &str, points: i16) -> Uid {
    let mut p = t.copy(name);
    p.faceup = true;
    let uid = p.uid;
    let player = t.game.player_mut(side);
    player.scored.push(p);
    player.points += points;
    uid
}
fn turn(t: &mut Office, credits: i16, clicks: u8) -> Vec<Offer> {
    t.game.corp.credits = credits;
    t.game.corp.clicks = clicks;
    let mut out = vec![];
    for _ in 0..36 {
        if t.game.is_finished()
            || (t.game.corp.clicks == 0
                && !t
                    .game
                    .actions()
                    .iter()
                    .any(|a| matches!(a, Action::Score(_))))
        {
            return out;
        }
        out.push(t.act());
    }
    panic!("turn did not finish");
}

fn name(offer: &Offer) -> &'static str {
    offer.id.map_or(offer.kind.key(), |p| p.name())
}
fn names(actions: &[Offer]) -> Vec<&'static str> {
    actions.iter().map(name).collect()
}

#[test]
fn take_the_winning_point_on_the_copy_that_still_gains_it() {
    for level in 0..=2 {
        let mut t = start();
        t.level = level;
        t.roll = Some(0.99);
        t.add("hedge_fund");
        let spent = scored(&mut t, Corp, "domestic_sleepers", 1);
        t.game.piece_mut(spent).unwrap().agenda = 1;
        let fresh = scored(&mut t, Corp, "domestic_sleepers", 0);
        t.game.corp.points = t.game.goal - 1;
        let mut view = t.observe();
        for _ in 0..2 {
            let (decision, ranks) = crate::ranked(&view, &t.memory, t.context()).unwrap();
            let ability = |uid| {
                view.offers
                    .iter()
                    .position(|a| a.kind == "ability" && a.card == t.handle(uid))
                    .unwrap()
            };
            assert_eq!(decision.index, ability(fresh));
            assert!(ranks[ability(fresh)] > ranks[ability(spent)]);
            view.offers.reverse();
        }
        let win = t.step();
        assert_eq!(win.card, t.handle(fresh));
        assert_eq!(t.game.winner, Some(Corp));
        assert_eq!(t.game.corp.clicks, 0);
        assert_eq!(t.piece(spent).agenda, 1);
    }
}

#[test]
fn a_nonwinning_counter_does_not_take_priority_over_the_whole_turn() {
    let mut t = start();
    t.game.turn = 2;
    t.game.corp.credits = 3;
    t.add("quandary");
    let agenda = scored(&mut t, Corp, "domestic_sleepers", 0);
    let v = t.observe();
    assert!(
        v.offers
            .iter()
            .any(|a| a.kind == "ability" && a.card == t.handle(agenda))
    );
    assert_ne!(t.pick().card, t.handle(agenda));
}

#[test]
fn score_an_installed_asset_only_when_its_activation_is_offered() {
    let mut t = start();
    let uid = t.put("gene_splicer", "new");
    t.game.piece_mut(uid).unwrap().rezzed = true;
    t.game.corp.points = t.game.goal - 1;
    t.add("hedge_fund");
    assert!(
        !t.observe()
            .offers
            .iter()
            .any(|a| a.kind == "ability" && a.card == t.handle(uid))
    );
    t.game.piece_mut(uid).unwrap().advancement = 3;
    assert_eq!(t.step().kind, "ability");
    assert!(t.scored(uid));
    assert_eq!(t.game.winner, Some(Corp));
}

// advancedInstall:26
#[test]
fn recover_a_two_advance_score_on_the_last_click_without_throwing_away_another_agenda() {
    let mut t = start();
    let target = discard(&mut t, "elivagar_bifurcation", true);
    let spare = t.add("send_a_message");
    t.add("kakurenbo");
    let a = turn(&mut t, 2, 3);
    assert_eq!(name(&a[0]), "kakurenbo", "{:?}", names(&a));
    assert!(t.scored(target));
    assert!(t.in_hq(spare));
    assert_eq!(t.game.corp.clicks, 0);
}

// advancedInstall:39
#[test]
fn route_an_hq_agenda_through_archives_only_for_an_install_bonus() {
    for bonus in [true, false] {
        let mut t = start();
        t.put("palisade", "new");
        let target = t.add(if bonus {
            "stoke_the_embers"
        } else {
            "offworld_office"
        });
        let spare = t.add("hedge_fund");
        t.add("kakurenbo");
        let a = turn(&mut t, 10, 3);
        assert_eq!(name(&a[0]) == "kakurenbo", bonus, "{:?}", names(&a));
        if bonus {
            assert_eq!(t.piece(target).advancement, 3);
            assert!(t.in_hq(spare));
            assert_eq!(t.game.corp.credits, 10);
        }
    }
}

// advancedInstall:56
#[test]
fn recovery_of_a_long_score_needs_a_funded_window_in_the_existing_remote() {
    for funded in [true, false] {
        let mut t = start();
        let ice = t.put("palisade", "new");
        let target = discard(&mut t, "send_a_message", false);
        t.add("kakurenbo");
        let a = turn(&mut t, if funded { 10 } else { 2 }, 3);
        assert_eq!(name(&a[0]) == "kakurenbo", funded, "{:?}", names(&a));
        if funded {
            assert_eq!(t.site(target), t.site(ice));
            assert_eq!(t.piece(target).advancement, 2);
        } else {
            assert!(t.game.corp.discard.iter().any(|p| p.uid == target));
        }
    }
}

// advancedInstall:71
#[test]
fn cover_the_delayed_agenda_with_ice_and_place_the_advanced_ambush_separately() {
    let mut t = start();
    t.identity("a_teia_ip_recovery");
    let agenda = t.add("send_a_message");
    let ice = t.add("palisade");
    let ambush = t.add("urtica_cipher");
    t.add("mitosis");
    let a = turn(&mut t, 10, 3);
    assert_eq!(name(&a[0]), "mitosis", "{:?}", names(&a));
    assert_eq!(t.site(agenda), t.site(ice));
    assert_ne!(t.site(ambush), t.site(agenda));
    for uid in [agenda, ambush] {
        assert_eq!(t.piece(uid).advancement, 2)
    }
}

fn pair() -> Office {
    let mut t = start();
    t.add("send_a_message");
    t.add("palisade");
    t.add("mitosis");
    t
}

// advancedInstall:87
#[test]
fn a_delayed_install_requires_both_an_ice_click_and_rez_money() {
    for (cash, clicks) in [(3, 3), (10, 2)] {
        let mut t = pair();
        let a = turn(&mut t, cash, clicks);
        assert!(
            !names(&a).contains(&"mitosis"),
            "{cash}/{clicks}: {:?}",
            names(&a)
        );
    }
}

// advancedInstall:97
#[test]
fn the_last_listed_fracter_in_the_heap_cannot_open_the_proposed_remote() {
    for spent in [true, false] {
        let mut t = pair();
        t.add("sure_gamble");
        if spent {
            discard(&mut t, "cleaver", true);
        }
        t.opponent = pool(&[("cleaver", 1), ("sure_gamble", 3)]);
        let a = turn(&mut t, 10, 3);
        assert_eq!(name(&a[0]) == "mitosis", spent, "{:?}", names(&a));
    }
}

// advancedInstall:110
#[test]
fn an_agenda_recovered_from_archives_is_no_longer_an_advancement_source() {
    let mut t = start();
    t.put("moon_pool", "new");
    let agenda = discard(&mut t, "tomorrows_headline", false);
    t.add("kakurenbo");
    let a = turn(&mut t, 8, 3);
    assert!(!names(&a).contains(&"kakurenbo"), "{:?}", names(&a));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == agenda));
}

// advancedInstall:119
#[test]
fn use_a_ready_remote_instead_of_spending_ice_for_the_same_scoring_schedule() {
    let mut t = start();
    let existing = t.put("palisade", "new");
    let target = t.add("send_a_message");
    let spare = t.add("palisade");
    let op = t.add("mitosis");
    let a = turn(&mut t, 12, 3);
    assert_eq!(name(&a[0]), "send_a_message", "{:?}", names(&a));
    assert_eq!(t.site(target), t.site(existing));
    assert_eq!(t.piece(target).advancement, 2);
    assert!(t.in_hq(spare) && t.in_hq(op));
}

// advancedInstall:133
#[test]
fn medium_skirmish_can_recover_a_winning_agenda_without_the_runner_list() {
    for (level, practice) in [(1., true), (1.5, true), (2., true), (0., true), (1., false)] {
        let mut t = Office::new();
        t.level = crate::planning_depth(level, &t.observe());
        t.practice = practice;
        let target = discard(&mut t, "elivagar_bifurcation", false);
        t.add("kakurenbo");
        t.game.corp.points = t.game.goal_for(Corp) - 1;
        let a = turn(&mut t, 2, 3);
        if practice && level > 0. {
            assert!(t.scored(target), "{level} {:?}", names(&a));
        } else {
            assert!(t.game.corp.discard.iter().any(|p| p.uid == target));
        }
    }
}

// advancedInstall:144
#[test]
fn an_exposed_second_agenda_demands_archives_protection_before_nonwinning_recovery() {
    for mode in ["clear", "residual", "win"] {
        let mut t = start();
        let ice = t.add("palisade");
        t.add("kakurenbo");
        let target = discard(&mut t, "elivagar_bifurcation", false);
        if mode != "clear" {
            discard(&mut t, "send_a_message", false);
        }
        t.game.runner.points = 5;
        if mode == "win" {
            t.game.corp.points = t.game.goal - 1;
        }
        let a = turn(&mut t, 12, 3);
        if mode == "residual" {
            assert_eq!(name(&a[0]), "palisade", "{:?}", names(&a));
            assert_eq!(t.site(ice), "archives");
        } else {
            assert_eq!(name(&a[0]), "kakurenbo", "{mode}: {:?}", names(&a));
            assert!(t.scored(target));
        }
    }
}

// advancedInstall:164
#[test]
fn the_last_hq_agenda_cannot_be_left_as_a_winning_steal_after_covering_another() {
    for exposed in [false, true] {
        let mut t = start();
        let ice = t.add("palisade");
        t.add("mitosis");
        t.add("send_a_message");
        if exposed {
            t.add("offworld_office");
        }
        t.game.runner.points = 5;
        let a = turn(&mut t, 12, 3);
        assert_eq!(
            name(&a[0]),
            if exposed { "palisade" } else { "mitosis" },
            "{:?}",
            names(&a)
        );
        if exposed {
            assert_eq!(t.site(ice), "hq");
        }
    }
}

// advancedInstall:178
#[test]
fn the_second_install_accounts_for_hq_dilution_after_the_covering_ice_leaves_hand() {
    for mode in ["cover", "exposed", "protected", "nonlethal"] {
        let mut t = start();
        if mode == "protected" {
            t.put("palisade", "hq");
        }
        scored(&mut t, Corp, "send_a_message", 3);
        scored(&mut t, Runner, "offworld_office", 2);
        if mode != "nonlethal" {
            scored(&mut t, Runner, "offworld_office", 2);
        }
        let ice = t.add("palisade");
        t.add("mitosis");
        let target = t.add("send_a_message");
        let prize = t.add("offworld_office");
        let income = t.add("regolith_mining_license");
        if mode == "cover" {
            // At four of six points either agenda wins. Even keeping
            // one blank after Mitosis leaves a winning card in half
            // of HQ, open to repeated runs. Test the actual defense.
            let a = turn(&mut t, 12, 3);
            assert_eq!(name(&a[0]), "palisade");
            assert_eq!(t.site(ice), "hq");
            super::secure::run(&mut t, "hq");
            assert!(t.piece(ice).rezzed);
            assert!(t.in_hq(prize) && t.in_hq(target));
            continue;
        }
        if mode == "exposed" {
            // If committed to the operation, keep the last blank.
            t.game.corp.credits = 12;
            t.game.corp.clicks = 3;
            t.choose(|a| a.kind == "play" && name(a) == "mitosis");
            t.settle();
            let (cash, clicks) = (t.game.corp.credits, t.game.corp.clicks);
            turn(&mut t, cash, clicks);
        } else {
            let a = turn(&mut t, 12, 3);
            assert_eq!(name(&a[0]), "mitosis", "{mode}: {:?}", names(&a));
        }
        assert_eq!(t.site(target), t.site(ice));
        assert!(t.in_hq(prize));
        if mode == "exposed" {
            assert!(t.in_hq(income));
        } else {
            assert!(t.site(income).starts_with("remote"));
        }
    }
}

// advancedInstall:199
#[test]
fn an_immediate_winning_score_outraces_the_last_archives_steal() {
    for win in [false, true] {
        let mut t = start();
        let ice = t.add("palisade");
        discard(&mut t, "send_a_message", false);
        let target = t.add("elivagar_bifurcation");
        t.game.runner.points = 5;
        if win {
            t.game.corp.points = t.game.goal - 1;
        }
        let a = turn(&mut t, 12, 3);
        if win {
            assert!(t.scored(target), "{:?}", names(&a));
        } else {
            assert_eq!(name(&a[0]), "palisade");
            assert_eq!(t.site(ice), "archives");
        }
    }
}

// advancedInstall:216
#[test]
fn visible_ice_removal_can_rule_out_the_weaker_stop_on_a_new_remote() {
    for wall in ["flyswatter", "palisade"] {
        let mut t = start();
        t.rig("arruaceiras_crew");
        t.add(wall);
        t.add("mitosis");
        t.add("send_a_message");
        let a = turn(&mut t, 12, 3);
        assert_eq!(
            name(&a[0]) == "mitosis",
            wall == "palisade",
            "{wall}: {:?}",
            names(&a)
        );
    }
}

// advancedInstall:227
#[test]
fn retain_rez_money_for_the_only_ice_on_a_lethal_archives_breach() {
    for cash in [3, 4, 5] {
        let mut t = start();
        t.put("palisade", "archives");
        discard(&mut t, "send_a_message", false);
        let target = t.add("elivagar_bifurcation");
        t.game.runner.points = 5;
        let a = turn(&mut t, cash, 3);
        if cash < 5 {
            assert_eq!(a[0].kind, "credit", "{cash}: {:?}", names(&a));
        } else {
            assert!(t.scored(target));
        }
        assert!(t.game.corp.credits >= 3);
    }
}

// advancedInstall:241
#[test]
fn the_score_from_a_tag_operation_only_takes_priority_over_archives_defense_when_it_wins() {
    for win in [true, false] {
        let mut t = start();
        let ice = t.add("palisade");
        t.add("backroom_machinations");
        discard(&mut t, "send_a_message", false);
        t.game.runner.points = 5;
        t.game.runner.tags = 1;
        if win {
            t.game.corp.points = t.game.goal - 1;
        }
        let a = turn(&mut t, 8, 3);
        assert_eq!(
            name(&a[0]),
            if win {
                "backroom_machinations"
            } else {
                "palisade"
            },
            "{:?}",
            names(&a)
        );
        if !win {
            assert_eq!(t.site(ice), "archives");
        }
    }
}

// advancedInstall:259
#[test]
fn reclaiming_a_point_removes_the_risk_of_losing_to_an_archives_steal() {
    let mut t = start();
    let target = scored(&mut t, Runner, "oracle_thinktank", 1);
    for _ in 0..2 {
        scored(&mut t, Runner, "offworld_office", 2);
    }
    t.add("palisade");
    t.add("ip_enforcement");
    discard(&mut t, "elivagar_bifurcation", false);
    t.game.runner.tags = 2;
    let a = turn(&mut t, 12, 3);
    assert_eq!(name(&a[0]), "ip_enforcement", "{:?}", names(&a));
    assert!(t.scored(target));
    assert_eq!(t.game.runner.points, 4);
}

// advancedInstall:274
#[test]
fn a_new_recycling_asset_can_finish_the_agenda_without_replacing_the_income_source() {
    for (credits, down, clicks, score) in [
        (4, true, 3, true),
        (3, true, 3, false),
        (4, false, 3, false),
        (4, true, 2, false),
    ] {
        let mut t = start();
        let engine = t.put("phat_gioan_baotixita", "new");
        let target = t.add("longevity_serum");
        t.add("moon_pool");
        t.add("fujii_asset_retrieval");
        discard(&mut t, "fujii_asset_retrieval", !down);
        let a = turn(&mut t, credits, clicks);
        if score {
            assert!(t.scored(target), "{credits} {clicks}: {:?}", names(&a));
            assert!(t.site(engine).starts_with("remote"));
            assert!(
                a.iter()
                    .any(|o| o.kind == "ability" && o.id == Some(id("moon_pool").unwrap()))
            );
        } else {
            assert!(t.in_hq(target), "{credits} {clicks}: {:?}", names(&a));
        }
    }
}

#[test]
fn use_an_encounter_install_for_defense_until_the_runner_spends_the_last_click() {
    for last in [false, true] {
        let mut t = start();
        t.game.corp.credits = 8;
        t.live("scatter_field", "hq");
        let prize = t.add("project_ingatan");
        let wall = t.add("ice_wall");
        t.game.active = Runner;
        t.game.side = Runner;
        t.game.runner.clicks = if last { 1 } else { 3 };
        t.apply(Action::Run("hq".into()));
        t.settle();
        assert_eq!(t.in_hq(prize), !last);
        assert_eq!(t.in_hq(wall), last);
        if last {
            t.apply(Action::EndTurn);
            t.settle();
            t.turn(3);
            assert!(t.scored(prize));
        } else {
            assert!(
                t.game
                    .servers
                    .iter()
                    .any(|s| s.ice.iter().any(|p| p.uid == wall))
            );
        }
    }
}

#[test]
fn an_encounter_can_install_a_recycler_while_an_agenda_is_at_risk() {
    let mut t = start();
    t.live("scatter_field", "hq");
    t.add("ice_wall");
    let doctor = t.add("spin_doctor");
    let prize = t.add("project_ingatan");
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = 3;
    t.apply(Action::Run("hq".into()));
    t.settle();
    assert!(
        t.game
            .servers
            .iter()
            .any(|s| s.root.iter().any(|p| p.uid == doctor))
    );
    assert!(
        t.game
            .servers
            .iter()
            .all(|s| s.root.iter().all(|p| p.uid != prize))
    );
}

#[test]
fn an_encounter_can_return_scoring_acceleration_before_installing_defense() {
    let mut t = start();
    t.live("drafter", "rd");
    let boost = discard(&mut t, "nanomanagement", true);
    let wall = t.add("ice_wall");
    t.top("hedge_fund");
    super::rez_review::attack(&mut t, "rd");
    t.settle();
    assert!(t.in_hq(boost));
    assert!(!t.in_hq(wall));
}

#[test]
fn use_a_free_resource_trash_after_scoring() {
    let mut t = start();
    let resource = t.rig("professional_contacts");
    let prize = t.put("above_the_law", "new");
    t.game.piece_mut(prize).unwrap().advancement = 4;
    t.apply(Action::Score(prize));
    t.settle();
    assert!(t.scored(prize));
    assert!(t.game.runner.discard.iter().any(|p| p.uid == resource));
}

#[test]
fn take_the_identity_rez_discount_after_a_bioroid_pass() {
    let mut t = start();
    t.identity("haas_bioroid_architects_of_tomorrow");
    t.add("sure_gamble");
    t.add("sure_gamble");
    t.live("ichi_1_0", "rd");
    let target = t.put("eli_1_0", "hq");
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = 4;
    t.apply(Action::Run("rd".into()));
    t.settle();
    assert!(t.piece(target).rezzed);
}

#[test]
fn reclaim_a_scoring_operation_after_the_agenda_is_stolen() {
    let mut t = start();
    discard(&mut t, "ice_wall", true);
    let launch = discard(&mut t, "seamless_launch", true);
    t.put("the_basalt_spire", "new");
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = 4;
    t.apply(Action::Run("remote1".into()));
    t.settle();
    assert!(t.in_hq(launch));
}

#[test]
fn finish_from_hq_with_two_individual_placements_and_a_basic_advance() {
    let mut t = start();
    let prize = t.add("project_beale");
    t.add("audacity");
    t.add("palisade");
    t.add("palisade");
    t.put("urtica_cipher", "new");
    let a = turn(&mut t, 10, 3);
    assert!(names(&a).contains(&"audacity"), "{:?}", names(&a));
    assert!(t.scored(prize));
    assert!(t.game.corp.hand.is_empty());
}

#[test]
fn an_hq_cost_cannot_count_the_agenda_after_install_or_reuse_discarded_tools() {
    for (target, cards) in [
        ("project_beale", ["audacity", "palisade"].as_slice()),
        (
            "offworld_office",
            ["audacity", "audacity", "palisade"].as_slice(),
        ),
        (
            "project_beale",
            ["audacity", "offworld_office", "palisade"].as_slice(),
        ),
    ] {
        let mut t = start();
        t.add(target);
        for &id in cards {
            t.add(id);
        }
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        assert!(seat.fast_score().is_none(), "{target} {cards:?}");
    }
}

#[test]
fn keep_a_long_agenda_hidden_until_advancing_speeds_up_the_score() {
    for (cash, ask, exposed) in [(2, "credit", 0), (6, "advance", 2)] {
        let mut t = Office::standard();
        t.live("vanilla", "new");
        let room = t.game.servers.last().unwrap().id.clone();
        let uid = t.put("send_a_message", &room);
        t.game.corp.credits = cash;
        t.game.corp.clicks = 2;
        assert_eq!(t.pick().kind, ask);
        t.turn(2);
        assert_eq!(t.game.piece(uid).unwrap().advancement, exposed);
    }
}

#[test]
fn invest_in_a_safe_score_when_hq_runs_can_take_the_entire_bank() {
    for (sapphires, protected, expected) in [
        (0, false, "advance"),
        (3, false, "advance"),
        (3, true, "credit"),
    ] {
        let mut t = Office::listed(&[("lamprey", 1)]);
        t.game.runner.deck.clear();
        t.rig("lamprey");
        t.live("vanilla", "new");
        let room = t.game.servers.last().unwrap().id.clone();
        let uid = t.put("ikawah_project", &room);
        t.game.corp.credits = 1;
        t.game.corp.clicks = 2;
        t.game.corp.points = t.game.goal - 2;
        // The Runner can let the Corp draw, recover and shuffle cards on
        // every encounter. None of these rows costs money to pass.
        t.game.runner.credits = 6;
        for _ in 0..sapphires {
            t.live("next_sapphire", "hq");
        }
        if protected {
            t.live("vanilla", "hq");
        }
        // With no HQ stop, even two credit clicks leave the entire
        // three-credit pool vulnerable. A counter stays on the agenda.
        assert_eq!(
            t.act().kind,
            expected,
            "{sapphires} layers, stop {protected}"
        );
        assert_eq!(
            t.game.piece(uid).unwrap().advancement,
            i16::from(!protected)
        );
    }
}
