use super::*;

#[test]
fn both_seats_track_memory_usage_separately_from_a_departing_console_limit() {
    let mut b = board(Runner);
    let check = |b: &Board, used: i16, limit: i16| {
        for seat in [Runner, Corp] {
            let player = &frame(b, seat)["runner"];
            assert_eq!(player["memory"], used);
            assert_eq!(player["maxMemory"], limit);
        }
    };
    place(&mut b, "mayfly", "");
    check(&b, 2, 4);
    place(&mut b, "mayfly", "");
    check(&b, 4, 4);
    let console = place(&mut b, "keiko", "");
    check(&b, 4, 6);
    let third = place(&mut b, "mayfly", "");
    check(&b, 6, 6);
    let removed = b.game.detach(console).unwrap();
    b.game
        .give_to_hand(removed, crate::Location::Installed(None));
    check(&b, 6, 4);
    b.game.trash_by(Runner, third).unwrap();
    check(&b, 4, 4);
}

#[test]
fn paid_rez_and_derez_keep_the_same_slot_on_exactly_the_selected_copy() {
    for (name, counter) in [("superdeep_borehole", 0), ("nico_campaign", 9)] {
        let mut b = board(Corp);
        let first = live(&mut b, name, "new");
        let second = install(&mut b, name, "new");
        act(&mut b, Corp);
        let original = b.game.uid(second);
        assert_eq!(face(&b, Corp, second)["id"], name);
        assert!(face(&b, Runner, second).get("id").is_none());
        let price = offers(&b, second)
            .into_iter()
            .find(|a| a["kind"] == "rez")
            .unwrap();
        b.choose(|a| a == &price);
        for viewer in [Corp, Runner] {
            let turned = face(&b, viewer, second);
            assert_eq!(turned["uid"], original);
            assert_eq!(turned["id"], name);
            assert_eq!(turned["rezzed"], true);
            if counter > 0 {
                assert_eq!(turned["counters"]["credit"], counter);
            }
            assert_ne!(face(&b, viewer, first)["uid"], original);
        }
        b.game.derez(second).unwrap();
        let before = face(&b, Runner, second);
        assert_ne!(before["rezzed"], true);
        assert!(before.get("id").is_none());
        assert_eq!(face(&b, Runner, first)["id"], name);
    }
}

#[test]
fn a_hosted_rez_exposes_the_child_without_turning_the_other_facedown_card() {
    let mut b = board(Corp);
    let studio = live(&mut b, "full_immersion_recstudio", "new");
    let site = format!("host/{}", b.game.uid(studio));
    let sibling = install(&mut b, "hostile_takeover", &site);
    let child = install(&mut b, "pad_campaign", &site);
    act(&mut b, Corp);
    let slot = b.game.uid(child);
    assert_eq!(face(&b, Corp, child)["id"], "pad_campaign");
    assert!(face(&b, Runner, child).get("id").is_none());
    b.choose(|a| a["kind"] == "rez" && a["card"] == slot);
    for viewer in [Corp, Runner] {
        let host = face(&b, viewer, studio);
        let installed = host["hosted"].as_array().unwrap();
        assert_eq!(installed.len(), 2);
        assert!(
            installed
                .iter()
                .any(|r| r["uid"] == slot && r["id"] == "pad_campaign" && r["rezzed"] == true)
        );
    }
    assert!(face(&b, Runner, sibling).get("id").is_none());
}

#[test]
fn the_third_advancement_changes_pharos_strength_but_an_unrelated_counter_does_not() {
    let mut b = board(Corp);
    let ice = install(&mut b, "pharos", "rd");
    edit(&mut b, ice).advancement = 2;
    assert!(face(&b, Runner, ice).get("strength").is_none());
    b.game.rez(ice, 0).unwrap();
    b.game.settle().unwrap();
    act(&mut b, Corp);
    for seat in [Corp, Runner] {
        let before = face(&b, seat, ice);
        assert_eq!(before["strength"], 5);
        assert_eq!(before["counters"]["advancement"], 2);
    }
    exact(&mut b, Action::Advance(ice));
    edit(&mut b, ice).power = 1;
    for seat in [Corp, Runner] {
        let after = face(&b, seat, ice);
        assert_eq!(after["strength"], 10);
        assert_eq!(after["counters"]["advancement"], 3);
        assert_eq!(after["counters"]["power"], 1);
    }
}

#[test]
fn advancing_and_scoring_keep_public_progress_and_the_earned_agenda_counters_distinct() {
    let mut b = board(Corp);
    let agenda = install(&mut b, "project_yagi_uda", "new");
    edit(&mut b, agenda).advancement = 5;
    act(&mut b, Corp);
    assert!(face(&b, Runner, agenda).get("id").is_none());
    for seat in [Runner, Corp] {
        assert_eq!(face(&b, seat, agenda)["counters"]["advancement"], 5);
    }
    exact(&mut b, Action::Score(agenda));
    for seat in [Runner, Corp] {
        let scored = face(&b, seat, agenda);
        assert_eq!(scored["id"], "project_yagi_uda");
        assert_eq!(scored["counters"]["agenda"], 2);
        assert!(scored["counters"].get("advancement").is_none());
    }
}

#[test]
fn two_botulus_copies_keep_their_own_virus_counts_and_the_same_host_slot() {
    let mut b = board(Runner);
    let ice = live(&mut b, "karuna", "rd");
    let a = attach(&mut b, ice, "botulus");
    let c = attach(&mut b, ice, "botulus");
    for (left, right) in [(1, 1), (2, 0)] {
        edit(&mut b, a).virus = left;
        edit(&mut b, c).virus = right;
        edit(&mut b, ice).advancement = 1;
        for seat in [Runner, Corp] {
            let host = face(&b, seat, ice);
            assert_eq!(host["counters"]["advancement"], 1);
            assert_eq!(host["hosted"].as_array().unwrap().len(), 2);
            assert_eq!(face(&b, seat, a)["counters"]["virus"], left);
            assert_eq!(
                face(&b, seat, c)["counters"]["virus"]
                    .as_i64()
                    .unwrap_or_default(),
                i64::from(right)
            );
        }
    }
}
