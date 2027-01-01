//! tests/ai/assetPlan.test.ts. Use the registered list for planning,
//! seat-visible card copies for choices, and actual costs and transitions.
use super::office::{Office, pool};
use trace7_rules::{
    Action, Kind, Phase,
    Side::{Corp, Runner},
    Uid,
};

const GAGARIN: &str = "gagarin_deep_space_expanding_the_horizon";

fn archives(t: &mut Office, name: &str) -> Uid {
    let p = t.copy(name);
    let uid = p.uid;
    t.game.corp.discard.push(p);
    uid
}

fn close(t: &mut Office) {
    t.game.corp.clicks = 0;
    t.apply(Action::EndTurn);
    for _ in 0..16 {
        if t.game.phase != Phase::Discard {
            return;
        }
        t.step();
    }
    panic!("unresolved discard");
}

#[test]
fn recycle_a_second_hit_then_the_tag_operation_and_keep_both_hits_at_discard() {
    let mut t = Office::new();
    t.identity(GAGARIN);
    t.own = pool(&[
        ("museum_of_history", 1),
        ("mumbad_city_hall", 1),
        ("scorched_earth", 2),
        ("sea_source", 1),
        ("vanity_project", 3),
        ("liquidation", 1),
    ]);
    t.game.corp.deck.clear();
    t.game.runner.credits = 3;
    for _ in 0..5 {
        t.add("diesel");
    }
    t.live("museum_of_history", "new");
    archives(&mut t, "mumbad_city_hall");
    t.add("scorched_earth");
    let hit = archives(&mut t, "scorched_earth");
    let tag = archives(&mut t, "sea_source");
    for _ in 0..3 {
        t.add("vanity_project");
    }
    let spare = t.add("liquidation");
    t.game.reopen_response(Runner).unwrap();
    for uid in [hit, tag] {
        t.next_turn();
        t.game.side = Corp;
        t.game.phase = Phase::Start;
        t.settle();
        assert!(
            t.in_hq(uid),
            "expected {uid} {:?}",
            t.game
                .corp
                .hand
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>()
        );
        if uid == hit {
            close(&mut t);
        }
    }
    assert!(t.game.corp.discard.iter().any(|p| p.uid == spare));
    t.game.last_runner.successful.ensure_total(1);
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(t.game.reason.as_deref(), Some("flatline"));
}

#[test]
fn race_with_a_short_agenda_but_hold_a_funded_hand_ambush() {
    let mut t = Office::standard();
    t.identity("jinteki_personal_evolution");
    t.own = pool(&[("hedge_fund", 8), ("profiteering", 1), ("snare", 1)]);
    t.game.corp.credits = 8;
    let trap = t.add("snare");
    let score = t.add("profiteering");
    t.turn(1);
    assert!(!t.site(score).is_empty());
    assert!(t.in_hq(trap));
    t.next_turn();
    t.add("sure_gamble");
    t.turn(3);
    assert!(t.scored(score));
    assert_eq!(t.game.bad_pub, 3);
    assert_eq!(t.game.corp.credits, 20);
}

#[test]
fn an_unprotected_trap_can_bank_two_advances_for_a_score_next_turn() {
    let mut t = Office::new();
    t.identity("jinteki_personal_evolution");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("project_junebug", 1),
        ("trick_of_light", 1),
        ("braintrust", 1),
    ]);
    t.game.corp.credits = 5;
    let trap = t.add("project_junebug");
    t.add("trick_of_light");
    let score = t.add("braintrust");
    t.turn(3);
    assert_eq!(t.piece(trap).advancement, 2);
    assert!(t.in_hq(score));
    t.next_turn();
    t.add("sure_gamble");
    t.turn(3);
    assert!(t.scored(score));
    assert_eq!(t.piece(trap).advancement, 0);
}

#[test]
fn transfer_only_the_missing_advances_from_one_or_more_live_construction_sites() {
    for split in [false, true] {
        let mut t = Office::new();
        t.identity(GAGARIN);
        let first = t.live("mumbad_construction_co", "new");
        t.game.piece_mut(first).unwrap().advancement = if split { 1 } else { 3 };
        if split {
            let more = t.live("mumbad_construction_co", "new");
            t.game.piece_mut(more).unwrap().advancement = 1;
        }
        t.add("project_atlas");
        let score = t.add("oaktown_renovation");
        t.game.corp.credits = 6;
        t.turn(3);
        assert!(t.scored(score), "{split}");
        assert_eq!(t.game.corp.credits, 4);
        assert_eq!(t.piece(first).advancement, if split { 0 } else { 1 });
    }
}

#[test]
fn tutor_rez_funding_and_stop_after_the_last_alliance_target_leaves_rd() {
    let mut t = Office::new();
    t.identity(GAGARIN);
    t.game.runner.identity.id = trace7_rules::id("kate_mac_mccaffrey_digital_tinker").unwrap();
    t.game.runner.credits = 5;
    t.game.runner.deck.clear();
    t.game.corp.credits = 14;
    t.game.corp.clicks = 3;
    t.game.corp.deck.clear();
    for _ in 0..12 {
        t.top("ice_wall");
    }
    t.top("mumba_temple");
    t.top("museum_of_history");
    for name in [
        "sea_source",
        "sea_source",
        "hedge_fund",
        "hedge_fund",
        "hedge_fund",
    ] {
        t.add(name);
    }
    t.live("mumbad_city_hall", "new");
    t.own = pool(&[
        ("mumbad_city_hall", 1),
        ("sea_source", 2),
        ("hedge_fund", 3),
        ("mumba_temple", 1),
        ("museum_of_history", 1),
        ("ice_wall", 12),
    ]);
    let mut searches = 0;
    for _ in 0..32 {
        if t.game.active != Corp || t.game.corp.clicks == 0 {
            break;
        }
        if t.game.side == Runner {
            t.pass();
            continue;
        }
        let a = t.step();
        searches += usize::from(a.kind == "ability");
    }
    assert_eq!(searches, 2);
    let roots = || t.game.servers.iter().flat_map(|s| &s.root);
    assert!(roots().any(|p| p.id.name() == "mumba_temple" && p.rezzed));
    assert!(roots().any(|p| p.id.name() == "museum_of_history"));
}

#[test]
fn preserve_hq_agendas_when_their_defense_holds_or_the_recycler_is_blanked() {
    for blanked in [false, true] {
        let mut t = Office::standard();
        t.identity(GAGARIN);
        t.live("jackson_howard", "new");
        if blanked {
            t.add("rumor_mill");
            t.game.active = Runner;
            t.game.side = Runner;
            t.game.runner.clicks = 1;
            t.choose(|a| a.kind == "play" && a.id == trace7_rules::id("rumor_mill").ok());
            t.settle();
            t.game.side = Corp;
            t.game.active = Corp;
        } else {
            t.live("enigma", "hq");
        }
        for name in [
            "project_atlas",
            "oaktown_renovation",
            "global_food_initiative",
            "ice_wall",
            "ice_wall",
            "hive",
        ] {
            t.add(name);
        }
        close(&mut t);
        assert!(
            t.game
                .corp
                .discard
                .iter()
                .all(|p| p.id.card().kind != Kind::Agenda)
        );
        assert_eq!(t.game.corp.hand.len(), 5);
    }
}

#[test]
fn keep_a_tag_funded_score_through_a_quiet_turn() {
    let mut t = Office::standard();
    let place = t.add("psychographics");
    let target = t.add("astroscript_pilot_program");
    for id in ["hedge_fund", "sweeps_week", "ice_wall", "paper_wall"] {
        t.add(id);
    }
    close(&mut t);
    assert!(t.in_hq(place));
    assert!(t.in_hq(target));
}

#[test]
fn a_funded_access_hit_can_set_up_a_tag_attack_from_a_facedown_remote() {
    let mut t = Office::standard();
    t.own = pool(&[("ice_wall", 3), ("snare", 1), ("reboot_scorched_earth", 2)]);
    t.game.corp.credits = 10;
    let trap = t.add("snare");
    t.add("reboot_scorched_earth");
    t.add("reboot_scorched_earth");
    t.add("psychographics");
    t.add("exchange_of_information");
    t.turn(1);
    assert!(!t.in_hq(trap));
    assert!(!t.piece(trap).rezzed);
}

#[test]
fn an_install_tutor_works_without_an_identity_tax_on_remotes() {
    let mut t = Office::standard();
    t.identity("jinteki_personal_evolution");
    t.game.corp.deck.clear();
    t.top("mumba_temple");
    for _ in 0..12 {
        t.top("ice_wall");
    }
    let source = t.add("mumbad_city_hall");
    t.own = pool(&[
        ("mumbad_city_hall", 1),
        ("mumba_temple", 1),
        ("ice_wall", 12),
    ]);
    t.game.corp.credits = 7;
    t.turn(3);
    assert!(!t.in_hq(source));
    t.next_turn();
    t.turn(3);
    assert!(t.piece(source).rezzed);
    assert!(
        t.game
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| p.id.name() == "mumba_temple")
    );
}

#[test]
fn activate_the_recycler_before_an_empty_deck_draw() {
    let mut t = Office::new();
    t.game.corp.deck.clear();
    let target = archives(&mut t, "bio_ethics_association");
    let source = t.put("museum_of_history", "new");
    t.game.reopen_response(Runner).unwrap();
    t.game.phase = Phase::Start;
    let a = t.step();
    assert_eq!(a.kind, "rez");
    t.settle();
    assert!(t.piece(source).rezzed);
    assert!(t.in_hq(target));
}

#[test]
fn activate_expansion_income_before_creating_two_rooms() {
    let mut t = Office::standard();
    t.game.corp.credits = 6;
    let source = t.put("turtlebacks", "new");
    t.add("commercial_bankers_group");
    t.add("commercial_bankers_group");
    t.turn(1);
    assert!(t.piece(source).rezzed);
    assert_eq!(t.game.corp.credits, 5);
}

#[test]
fn a_recycler_returns_a_fresh_income_engine_in_preference_to_passing() {
    let mut t = Office::standard();
    t.identity(GAGARIN);
    let target = archives(&mut t, "commercial_bankers_group");
    let source = t.put("museum_of_history", "new");
    super::turn_assets::start(&mut t);
    assert!(t.piece(source).rezzed);
    assert!(!t.game.corp.discard.iter().any(|p| p.uid == target));
}

#[test]
fn prepare_the_next_income_installment_without_wasting_clicks_on_a_funded_copy() {
    for (name, load) in [("marked_accounts", 3), ("reboot_marked_accounts", 4)] {
        let mut t = Office::standard();
        t.game.corp.credits = 7;
        t.game.corp.deck.truncate(5);
        let bank = t.add(name);
        let install = t.act();
        assert_eq!(install.id, trace7_rules::id(name).ok(), "{install:?}");
        assert_eq!(t.act().kind, "rez");
        assert_eq!(t.act().kind, "ability");
        assert_eq!(t.game.piece(bank).unwrap().credits, load);
        assert_ne!(t.pick().kind, "ability");
    }
}

#[test]
fn save_to_the_interest_threshold_without_spending_the_last_liquid_credits() {
    for (credits, balance, expected) in [(3, 0, 0), (9, 3, 8), (9, 7, 9)] {
        let mut t = Office::standard();
        let fund = t.live("c_i_fund", "new");
        t.game.piece_mut(fund).unwrap().credits = balance;
        t.game.corp.credits = credits;
        t.game.side = Runner;
        t.game.active = Runner;
        t.game.runner.clicks = 0;
        t.apply(Action::EndTurn);
        t.ai_both_until(30, |o| o.game.side == Corp && o.game.phase == Phase::Action);
        assert_eq!(t.piece(fund).credits, expected, "{credits} {balance}");
    }
}

#[test]
fn retire_a_funded_install_observer_when_the_bank_is_empty() {
    for name in ["alix_t4lb07", "reboot_alix_t4lb07"] {
        let mut t = Office::standard();
        let source = t.live(name, "new");
        t.game.piece_mut(source).unwrap().power = 3;
        t.game.corp.credits = 1;
        assert_eq!(t.act().id, trace7_rules::id(name).ok());
        assert!(t.game.corp.credits >= 7);
    }
}

#[test]
fn divert_spare_income_to_power_only_when_the_sale_will_return_more() {
    let mut t = Office::standard();
    t.game.corp.deck.truncate(5);
    let asset = t.live("nasx", "new");
    let income = t.add("hedge_fund");
    t.game.corp.credits = 6;
    assert_eq!(t.act().card, t.handle(income));
    assert_eq!(t.piece(asset).power, 2);
    assert_eq!(t.game.corp.credits, 8);
}

#[test]
fn move_a_duplicate_out_of_open_hq_and_recover_it_before_archives_is_breached() {
    for active in [false, true] {
        let mut t = Office::standard();
        if active {
            t.live("jackson_howard", "new");
        } else {
            t.put("jackson_howard", "new");
        }
        for name in [
            "project_atlas",
            "project_atlas",
            "ice_wall",
            "ice_wall",
            "hive",
            "hedge_fund",
            "hedge_fund",
        ] {
            t.add(name);
        }
        close(&mut t);
        assert_eq!(
            t.game
                .corp
                .hand
                .iter()
                .filter(|p| p.id.card().kind == Kind::Agenda)
                .count(),
            1
        );
        // Skip every voluntary window until the first attack.
        for _ in 0..20 {
            if t.game.side == Runner && t.game.phase == Phase::Action {
                break;
            }
            t.apply(Action::Continue);
        }
        assert!(
            t.game
                .corp
                .discard
                .iter()
                .any(|p| p.id.card().kind == Kind::Agenda)
        );
        t.apply(Action::Run("archives".into()));
        for _ in 0..12 {
            if t.game.window() == Some("approach-server") && t.game.side == Corp {
                break;
            }
            t.apply(Action::Continue);
        }
        use trace7_rules::priority::{Decision, Mode, policy};
        assert_eq!(t.game.window(), Some("approach-server"));
        for kind in (!active).then_some("rez").into_iter().chain(["ability"]) {
            assert_eq!(
                policy(&t.game, &t.game.actions(), Mode::Smart, true),
                Decision::Stop
            );
            assert_eq!(t.step().kind, kind);
        }
        t.ai_both_until(45, |t| t.game.run.is_none());
        assert!(
            t.game
                .corp
                .deck
                .iter()
                .any(|p| p.id.card().kind == Kind::Agenda)
        );
        assert_eq!(t.game.runner.points, 0);
    }
}
