use super::*;

fn focus(b: &Board, uid: Uid) -> bool {
    view(b, b.game.side)["focus"]["uid"] == b.game.uid(uid)
}

// archivesOrder:222
#[test]
fn a_decline_scopes_to_the_named_tool_and_to_the_original_faceup_pile() {
    let mut b = ready();
    let cup = put(&mut b, "cupellation");
    let hel = put(&mut b, "heliamphora");
    let root = install(&mut b, "manegarm_skunkworks", "archives");
    let purge = archived(&mut b, "mavirus");
    let old = archived(&mut b, "hedge_fund");
    let agenda = archived(&mut b, "offworld_office");
    b.game.corp.hand.clear();
    let fresh = hand(&mut b, "hedge_fund");
    let mut n = open(&mut b);
    n += pick(&mut b, |a| {
        mode("skip-faceup")(a) && a["accessSource"] == "cupellation"
    });
    let mut hel_offered = false;
    let mut hidden = false;
    n += resolve(&mut b, |b| {
        let choices = orders(b);
        if !choices.is_empty() {
            if let Some(r) = choices.iter().find(|&a| matching(b, root)(a)) {
                assert!(r["id"].is_null());
                return target(b, root);
            }
            if choices.iter().any(matching(b, purge)) {
                return target(b, purge);
            }
            assert!(choices.iter().find(|&a| matching(b, fresh)(a)).unwrap()["id"].is_null());
            hidden = true;
            assert!(!choices.iter().any(matching(b, old)));
            return target(b, agenda);
        }
        if focus(b, hel) {
            hel_offered = true;
            return pick(b, |a| a["answer"] == false);
        }
        if b.game.side == Corp {
            assert!(focus(b, purge));
            return pick(b, |a| a["answer"] == true);
        }
        if b.game.accessed_card() == Some(agenda) {
            assert_eq!(b.game.actions(), [Action::Encounter(AccessChoice::Steal)]);
            return pick(b, |a| a["access"] == "steal");
        }
        assert!(show(b).iter().any(|a| a["accessSource"] == "cupellation"));
        if b.game.accessed_card() == Some(root) {
            return pick(b, |a| a["access"] == "leave");
        }
        assert_eq!(b.game.accessed_card(), Some(fresh));
        assert!(!piece(b, fresh).faceup);
        pick(b, |a| a["accessSource"] == "cupellation")
    });
    assert!(hel_offered && hidden);
    assert!(has(&b.game.runner.discard, hel));
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(held(&b, cup), [fresh]);
    assert_eq!(n, 5);
}

// archivesOrder:273
#[test]
fn a_dormant_purge_and_unaffordable_host_allow_automatic_order_only_under_smart() {
    for manual in [false, true] {
        let mut b = ready();
        put(&mut b, "cupellation");
        b.game.runner.credits = 0;
        b.game.manual_windows = [manual; 2];
        let purge = archived(&mut b, "mavirus");
        archived(&mut b, "hedge_fund");
        let mut n = open(&mut b);
        let mut prompts = vec![];
        n += resolve(&mut b, |b| {
            if !orders(b).is_empty() {
                prompts.push("order");
                return target(b, purge);
            }
            if b.game.side == Corp {
                prompts.push("purge");
                return pick(b, |a| a["answer"] == false);
            }
            prompts.push("leave");
            pick(b, |a| a["access"] == "leave")
        });
        assert_eq!(
            prompts,
            if manual {
                vec!["order", "purge", "leave", "leave"]
            } else {
                vec![]
            }
        );
        assert_eq!(n, 2);
    }
}

#[test]
fn an_opponents_private_stop_never_changes_a_runners_independent_order() {
    for confirm in [false, true] {
        let mut b = ready();
        b.game.manual_windows[Corp as usize] = confirm;
        archived(&mut b, "mavirus");
        archived(&mut b, "mavirus");
        let mut purges = 0;
        let mut n = open(&mut b);
        n += resolve(&mut b, |b| {
            assert!(orders(b).is_empty());
            assert_eq!(b.game.side, Corp);
            purges += 1;
            pick(b, |a| a["answer"] == false)
        });
        assert_eq!((n, purges), (2, if confirm { 2 } else { 0 }));
    }
}

// archivesOrder:293
#[test]
fn manual_order_keeps_both_host_choices_and_omits_bulk_declines() {
    let mut b = ready();
    put(&mut b, "cupellation");
    b.game.manual_windows[Runner as usize] = true;
    pile(&mut b, "hedge_fund", 2);
    let mut n = open(&mut b);
    let mut offers = 0;
    n += resolve(&mut b, |b| {
        if !orders(b).is_empty() {
            assert!(show(b).iter().all(|a| a["cardPick"] == true));
            return pick(b, |_| true);
        }
        offers += 1;
        assert!(show(b).iter().any(|a| a["accessSource"] == "cupellation"));
        pick(b, |a| a["access"] == "leave")
    });
    assert_eq!((offers, n), (2, 2));
}

// archivesOrder:312
#[test]
fn a_secret_discard_added_by_purging_is_accessed_but_stays_facedown() {
    let mut b = ready();
    let hel = put(&mut b, "heliamphora");
    b.game.corp.hand.clear();
    let secret = hand(&mut b, "hedge_fund");
    let purge = archived(&mut b, "mavirus");
    let mut n = open(&mut b);
    let mut read = false;
    n += resolve(&mut b, |b| {
        if b.game.side == Corp {
            assert!(focus(b, purge));
            return pick(b, |a| a["answer"] == true);
        }
        if focus(b, hel) {
            return pick(b, |a| a["answer"] == false);
        }
        assert_eq!(b.game.accessed_card(), Some(secret));
        assert!(!piece(b, secret).faceup);
        read = true;
        pick(b, |a| a["access"] == "leave")
    });
    assert!(read && has(&b.game.corp.discard, secret));
    assert!(!piece(&b, secret).faceup);
    assert_eq!(n, 2);
}

// archivesOrder:339
#[test]
fn a_recorded_title_survives_its_copy_leaving_archives_but_an_unread_one_is_lost() {
    for first in [true, false] {
        let mut b = ready();
        let wall = live(&mut b, "palisade", "hq");
        let copy = archived(&mut b, "palisade");
        let spire = archived(&mut b, "the_basalt_spire");
        launch(&mut b, "charm_offensive");
        let mut order = 0;
        resolve(&mut b, |b| {
            if !orders(b).is_empty() {
                order += 1;
                return target(b, if first { copy } else { spire });
            }
            pass(
                b,
                &[
                    Access("steal"),
                    Branch(true),
                    Answer(true),
                    Card(copy),
                    Card(wall),
                ],
            )
        });
        assert_eq!(order, 1);
        assert!(has(&b.game.corp.hand, copy));
        assert_eq!(has(&b.game.corp.discard, wall), first);
        assert_eq!(installed(&b, wall), !first);
    }
}

// archivesOrder:365
#[test]
fn independent_accesses_keep_both_matching_titles_for_the_event_selection() {
    let mut b = ready();
    identity(&mut b, "bangun_when_disaster_strikes");
    put(&mut b, "cupellation");
    let first = live(&mut b, "palisade", "hq");
    let second = live(&mut b, "tithe", "rd");
    for id in ["palisade", "tithe", "mavirus", "mavirus"] {
        archived(&mut b, id);
    }
    launch(&mut b, "charm_offensive");
    let mut order = 0;
    let mut targets = false;
    resolve(&mut b, |b| {
        if !orders(b).is_empty() {
            order += 1;
            return pick(b, |a| a["accessSource"] == "cupellation");
        }
        if show(b).iter().any(matching(b, first)) && show(b).iter().any(matching(b, second)) {
            targets = true;
            return target(b, second);
        }
        pass(b, &[])
    });
    assert!(targets);
    assert_eq!(order, 1);
    assert!(installed(&b, first));
    assert!(has(&b.game.corp.discard, second));
}

// archivesOrder:387
#[test]
fn the_order_of_root_trash_and_purge_decides_whether_the_virus_counter_survives() {
    for first in [true, false] {
        let mut b = ready();
        let virus = put(&mut b, "audrey_v2");
        let root = install(&mut b, "manegarm_skunkworks", "archives");
        let purge = archived(&mut b, "mavirus");
        open(&mut b);
        target(&mut b, if first { purge } else { root });
        let mut offers = 0;
        resolve(&mut b, |b| {
            if b.game.accessed_card() == Some(root) {
                return pick(b, |a| a["access"] == "trash");
            }
            assert!(focus(b, purge));
            offers += 1;
            pick(b, |a| a["answer"] == true)
        });
        assert!(has(&b.game.corp.discard, root));
        assert_eq!(offers, usize::from(!first));
        assert_eq!(piece(&b, virus).virus, i16::from(first));
    }
}

// archivesOrder:407
#[test]
fn declining_one_device_title_preserves_another_and_resets_for_the_next_breach() {
    let mut b = ready();
    let devices = [
        put(&mut b, "archives_interface"),
        put(&mut b, "archives_interface"),
    ];
    let film = put(&mut b, "film_critic");
    let junk = pile(&mut b, "hedge_fund", 15);
    let agendas = pile(&mut b, "offworld_office", 2);
    let mut n = open(&mut b);
    assert_eq!(skipped(&b), ["archives_interface", "film_critic"]);
    for _ in 0..2 {
        n += pick(&mut b, mode("skip-faceup"));
    }
    n += resolve(&mut b, |b| {
        assert!(!focus(b, film) && !devices.iter().any(|&d| focus(b, d)));
        if orders(b).is_empty() {
            pick(b, |a| a["access"] == "steal")
        } else {
            pick(b, |a| a["pickPurpose"] == "access")
        }
    });
    assert_eq!(n, 17);
    assert!(agendas.into_iter().all(|u| has(&b.game.runner.scored, u)));
    assert_eq!(b.game.runner.points, 4);
    assert!(held(&b, film).is_empty());
    n += open(&mut b);
    assert!(devices.into_iter().all(|d| {
        b.game
            .before_archives_access(junk[0])
            .any(|source| source == d)
    }));
    n += target(&mut b, junk[0]);
    n += resolve(&mut b, |b| {
        if !skipped(b).is_empty() {
            pick(b, mode("skip-faceup"))
        } else {
            pick(b, |a| a["answer"] == true)
        }
    });
    assert!(has(&b.game.corp.removed, junk[0]));
    assert_eq!(
        junk.into_iter()
            .filter(|&u| has(&b.game.corp.discard, u))
            .count(),
        14
    );
    assert_eq!(n, 31);
}

// archivesOrder:440
#[test]
fn declining_all_immolation_targets_retains_both_copies_and_the_installed_wall() {
    let mut b = ready();
    let wall = live(&mut b, "ice_wall", "hq");
    let copies = pile(&mut b, "ice_wall", 2);
    let event = launch(&mut b, "immolation_script");
    let mut shortcuts = 0;
    resolve(&mut b, |b| {
        if skipped(b) == ["immolation_script"] {
            shortcuts += 1;
            return pick(b, mode("skip-faceup"));
        }
        assert!(
            !show(b)
                .iter()
                .any(|a| matching(b, wall)(a) && a["kind"] == "select")
        );
        pass(b, &[])
    });
    assert_eq!(shortcuts, 1);
    assert!(installed(&b, wall));
    assert!(copies.into_iter().all(|u| has(&b.game.corp.discard, u)));
    assert!(has(&b.game.runner.discard, event));
}

// archivesOrder:480
#[test]
fn declining_a_pair_for_one_card_leaves_two_distinct_removals() {
    let mut b = ready();
    let devices = [
        put(&mut b, "archives_interface"),
        put(&mut b, "archives_interface"),
    ];
    let agenda = archived(&mut b, "offworld_office");
    let junk = [archived(&mut b, "hedge_fund"), archived(&mut b, "ice_wall")];
    let mut n = open(&mut b);
    n += target(&mut b, agenda);
    n += pick(&mut b, mode("skip-card"));
    n += pick(&mut b, |a| a["access"] == "steal");
    let mut used = vec![];
    n += resolve(&mut b, |b| {
        if !orders(b).is_empty() {
            return pick(b, |a| a["pickPurpose"] == "access");
        }
        used.push(*devices.iter().find(|&&d| focus(b, d)).unwrap());
        pick(b, |a| a["answer"] == true)
    });
    assert_eq!(n, 1);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.runner.points, 2);
    assert!(junk.into_iter().all(|u| has(&b.game.corp.removed, u)));
    used.sort_unstable();
    assert_eq!(used, devices);
}
