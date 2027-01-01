use super::*;
use crate::{Kind, Occurrence, corp_extra::orders::Choice};

// IdentityOptional:531
#[test]
fn adam_has_the_grip_limit_of_the_retained_directives() {
    for (print, limit) in [("neutralize_all_threats", 3), ("safety_first", 5)] {
        let mut b = deal("adam_compulsive_hacker");
        let omitted = id(print).unwrap();
        choose_action(&mut b, Action::Name(omitted));
        identity::turn(&mut b, Corp);
        assert_eq!(b.game.rig.len(), 3);
        assert!(b.game.rig.iter().all(|p| p.id != omitted));
        assert_eq!(runner::hand_size(&b.game), limit);
    }
}

// IdentityOptional:577
#[test]
fn azmari_can_replace_hardware_by_any_non_installable_type() {
    for kind in [
        Kind::Asset,
        Kind::Ice,
        Kind::Upgrade,
        Kind::Operation,
        Kind::Agenda,
        Kind::Identity,
    ] {
        let mut b = fixture(Corp);
        set_identity(&mut b, "azmari_edtech_shaping_the_future");
        name_type(&mut b, Kind::Hardware);
        b.game.serial += 2;
        name_type(&mut b, kind);
        assert_eq!(b.game.chosen_type, Some(kind));
        active(&mut b, Runner);
        let credits = b.game.corp.credits;
        rig(&mut b, "akamatsu_mem_chip");
        assert_eq!(b.game.corp.credits, credits);
    }
}

// IdentityOptional:604
#[test]
fn restoring_the_remote_limit_trashes_by_game_rule_and_preserves_the_selected_ice() {
    for print in ["earth_station_sea_headquarters", "a_teia_ip_recovery"] {
        let mut b = fixture(Runner);
        set_identity(&mut b, print);
        let strike = hand(&mut b, "employee_strike");
        choose(&mut b, strike);
        finish(&mut b);
        active(&mut b, Corp);
        let lost = live(&mut b, "pad_campaign", "new");
        let kept = live(&mut b, "pad_campaign", "new");
        let wall = live(&mut b, "ice_wall", "remote2");
        let third = print
            .starts_with("a_teia")
            .then(|| live(&mut b, "pad_campaign", "new"));
        active(&mut b, Corp);
        let replace = hand(&mut b, "lag_time");
        choose(&mut b, replace);
        let keep = |i| Action::CorpChoice(Choice::KeepRemote(format!("remote{i}")));
        choose_action(&mut b, keep(2));
        if third.is_some() {
            choose_action(&mut b, keep(3));
        }
        assert!(has(&b.game.corp.discard, lost));
        assert!(
            b.game
                .activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Trash{card,by:None,..} if card.uid==lost))
        );
        assert!(installed(&b, kept) && installed(&b, wall));
        assert_eq!(site(&b, wall), "remote2");
        if let Some(third) = third {
            assert!(installed(&b, third));
        }
    }
}

// IdentityOptional:623
#[test]
fn aginfusion_redirects_the_theft_to_archives_and_leaves_rd_untouched() {
    let mut b = fixture(Runner);
    let me = set_identity(&mut b, "aginfusion_new_miracles_for_a_new_world");
    let wall = install(&mut b, "ice_wall", "rd");
    let left = top(&mut b, "project_atlas");
    let stolen = identity::discard(&mut b, "hostile_takeover");
    active(&mut b, Runner);
    b.run("rd");
    through(&mut b, |b| offered(b, me));
    choose(&mut b, me);
    // A subsequent Archives breach can turn up the ice, but the cost
    // itself neither identifies it nor counts as a Runner trash.
    assert!(b.game.activity().events.iter().any(|e| matches!(
        e.fact,
        Occurrence::Trash { card, by: Some(Corp), faceup: false, .. } if card.uid == wall
    )));
    assert!(!b.game.this_turn.trashed_corp);
    assert!(b.game.public_piece(wall).is_none());
    b = b.reopen();
    destination(&mut b, "archives");
    through(&mut b, |b| {
        has(&b.game.runner.scored, stolen)
            || offered(b, stolen)
            || b.offers().iter().any(|a| a["access"] == "steal")
    });
    if offered(&b, stolen) {
        choose(&mut b, stolen);
    }
    if !has(&b.game.runner.scored, stolen) {
        steal(&mut b);
    }
    assert!(has(&b.game.corp.discard, wall));
    assert!(has(&b.game.runner.scored, stolen));
    assert_eq!(b.game.corp.deck[0].uid, left);
}

// IdentityOptional:639
#[test]
fn ob_exhausts_the_search_on_a_deliberate_miss_without_installing() {
    let mut b = fixture(Corp);
    set_identity(&mut b, "ob_superheavy_logistics_extract_export_excel");
    let [first, second] = ["hq", "rd"].map(|site| live(&mut b, "ansel_1_0", site));
    let alternative = top(&mut b, "ballista");
    let target = top(&mut b, "piranhas");
    let handle = b.game.uid(target);
    trash(&mut b, first);
    boolean(&mut b, true);
    assert!(offered(&b, target));
    assert!(offered(&b, alternative));
    // A search discloses eligible copies, never their relative positions.
    let menu = b.game.actions();
    let mut permuted = b.reopen();
    permuted.game.corp.deck.reverse();
    assert_eq!(permuted.game.actions(), menu);
    identity::decline(&mut b);
    assert_ne!(b.game.uid(target), handle);
    trash(&mut b, second);
    finish(&mut b);
    assert!(!b.game.installed().any(|p| p.id.card().side == Corp));
    assert!(has(&b.game.corp.deck, target));
    assert_eq!(b.game.bad_pub, 0);
}

// IdentityOptional:652
#[test]
fn steve_can_abandon_recovery_before_the_second_pick() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "steve_cambridge_master_grifter");
    let first = identity::discard(&mut b, "sure_gamble");
    let second = identity::discard(&mut b, "cleaver");
    b.run("hq");
    through(&mut b, |b| offered(b, first));
    choose(&mut b, first);
    assert!(offered(&b, second));
    identity::decline(&mut b);
    finish(&mut b);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
    assert!(has(&b.game.runner.discard, first) && has(&b.game.runner.discard, second));
}

// IdentityOptional:666
#[test]
fn the_current_and_identity_keep_independent_public_names_without_hidden_handles() {
    let mut b = fixture(Corp);
    let me = set_identity(&mut b, "azmari_edtech_shaping_the_future");
    let current = hand(&mut b, "targeted_marketing");
    let hidden = hand(&mut b, "sure_gamble");
    choose(&mut b, current);
    choose_action(&mut b, Action::Name(id("sure_gamble").unwrap()));
    finish(&mut b);
    name_type(&mut b, Kind::Event);
    let current_handle = b.game.uid(current);
    let check = |b: &Board, expected: &str, marketing: bool| {
        for side in [Corp, Runner] {
            let view = crate::view::view(&b.game, side, &b.game.actions());
            let choices = view["choices"].as_array().unwrap();
            let current = choices.iter().find(|row| row["source"] == current_handle);
            assert_eq!(current.is_some(), marketing);
            if let Some(row) = current {
                assert_eq!(row["valueMessage"]["args"]["0"], "Sure Gamble");
                assert!(row.get("card").is_none());
                assert!(!row.to_string().contains(&b.game.uid(hidden)));
            }
            let entry = choices
                .iter()
                .find(|row| row["source"] == b.game.uid(me))
                .unwrap();
            assert_eq!(entry["valueMessage"]["key"], expected);
        }
    };
    check(&b, "Event", true);
    b.game.serial += 2;
    trigger(&mut b, me, crate::Event::DiscardEnded);
    identity::decline(&mut b);
    finish(&mut b);
    let replacement = hand(&mut b, "paywall_implementation");
    choose(&mut b, replacement);
    check(&b, "Event", false);
    b.game.serial += 2;
    name_type(&mut b, Kind::Hardware);
    check(&b, "Hardware", false);
}

// IdentityOptional:691
#[test]
fn freedom_spends_a_virus_from_either_installed_side_without_derezzing_the_wall() {
    for from_program in [true, false] {
        let mut b = fixture(Runner);
        let me = set_identity(&mut b, "freedom_khumalo_crypto_anarchist");
        let program = rig(&mut b, "datasucker");
        let wall = live(&mut b, "ice_wall", "rd");
        b.game.corp.deck.append(&mut b.game.corp.hand);
        let target = hand(&mut b, "ice_wall");
        active(&mut b, Runner);
        b.run("hq");
        let trash = Action::Encounter(run::Choice::TrashWithVirus(me));
        through(&mut b, |b| {
            b.game.run.as_ref().is_some_and(|r| {
                b.game.this_turn.successful.servers() == ["hq"] && r.server == "hq"
            })
        });
        for uid in [program, wall] {
            edit(&mut b, uid).virus = 2;
        }
        through(&mut b, |b| b.game.actions().contains(&trash));
        choose_action(&mut b, trash);
        choose(&mut b, if from_program { program } else { wall });
        assert!(has(&b.game.corp.discard, target));
        assert_eq!(piece(&b, program).virus, 2 - i16::from(from_program));
        assert_eq!(piece(&b, wall).virus, 2 - i16::from(!from_program));
        assert!(piece(&b, wall).rezzed);
    }
}
