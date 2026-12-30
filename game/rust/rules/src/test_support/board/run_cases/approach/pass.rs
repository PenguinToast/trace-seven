//! Public information and a remembered pass determine whether a response
//! deserves another stop. The full offer stays available via Hold.
use super::*;

fn installed(format: &str, credits: i16) -> Game {
    let mut g = smart();
    g.corp.identity.id = id("weyland_consortium_built_to_last").unwrap();
    g.formats = [format.to_owned(), format.to_owned()];
    g.announced = true;
    g.corp.credits = credits;
    g
}

fn lead(g: &mut Game) -> Uid {
    let mut p = g.create_copy(id("false_lead").unwrap()).unwrap();
    p.faceup = true;
    let uid = p.uid;
    g.corp.scored.push(p);
    uid
}

fn advance(g: &mut Game, manual: bool) {
    settle_priority(g, 12, |g| {
        let mut actions = g.resolve_forced().unwrap();
        let response = manual && g.phase == Phase::Response;
        let mode = if response && g.side == Corp {
            Mode::Always
        } else {
            Mode::Smart
        };
        priority::policy(g, &actions, mode, !response).map_pass(|i| actions.swap_remove(i))
    });
}

fn open(g: &mut Game, manual: bool) {
    g.begin_turn(Runner).unwrap();
    advance(g, manual);
}

fn pass(g: &mut Game, manual: bool) {
    g.apply(Action::Continue).unwrap();
    advance(g, manual);
}

#[test]
fn a_combined_offer_keeps_the_responder_policy_that_authorized_it() {
    let mut g = installed("open", 5);
    let agenda = lead(&mut g);
    g.runner.clicks = 2;
    g.after_action().unwrap();
    // False Lead can take both remaining clicks. Smart would ask the Corp.
    assert!(!g.can_combine());
    settle_priority(&mut g, 0, |g| {
        let mut menu = g.actions();
        priority::policy_with_responder(g, &menu, Mode::Smart, Mode::Pass)
            .map_pass(|i| menu.swap_remove(i))
    });
    assert!(g.combined());
    assert_eq!(g.runner.clicks, 2);

    // A combined preview can still be split before the Runner acts.
    let mut g = restore(&g);
    g.reopen_response(Corp).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.side, Corp);
    assert!(g.actions().contains(&Action::Ability {
        uid: agenda,
        index: 0,
    }));
}

// responsePass:219
#[test]
fn losing_click_denial_does_not_renew_a_passed_purge() {
    for visible in [false, true] {
        let mut g = installed("open", 5);
        let virus = put(&mut g, "fermenter", "");
        g.piece_mut(virus).unwrap().virus = 2;
        lead(&mut g);
        if visible {
            rez(&mut g, "mavirus", "hq");
        } else {
            put(&mut g, "offworld_office", "new");
        }
        open(&mut g, false);
        let mut stops = vec![];
        for _ in 0..16 {
            if g.runner.clicks == 0 {
                break;
            }
            if g.phase == Phase::Action {
                if g.runner.clicks == 1 {
                    // The pass now covers only the purge. If the Runner
                    // gains time, the forfeit opportunity is urgent again.
                    let mut renewed = restore(&g);
                    renewed.runner.clicks = 2;
                    renewed.reopen_response(Corp).unwrap();
                    advance(&mut renewed, false);
                    assert_eq!((renewed.side, renewed.phase), (Corp, Phase::Response));
                }
                g.apply(Action::Credit).unwrap();
                advance(&mut g, false);
            } else {
                if g.side == Corp && g.phase == Phase::Response {
                    stops.push(g.runner.clicks);
                }
                pass(&mut g, false);
            }
        }
        assert_eq!(stops, [4, 2], "visible: {visible}");
        assert_eq!(g.runner.clicks, 0);
    }
}

// responsePass:244
#[test]
fn two_click_turns_keep_the_response_unless_new_information_or_manual_timing_intervenes() {
    for (manual, income) in [(false, false), (false, true), (true, false)] {
        let mut g = installed("open", 5);
        let agenda = lead(&mut g);
        g.next_clicks = -2;
        if income {
            put(&mut g, "rezeki", "");
        }
        open(&mut g, manual);
        assert_eq!((g.side, g.phase, g.runner.clicks), (Corp, Phase::Start, 2));
        pass(&mut g, manual);
        if manual || income {
            assert_eq!(
                (g.side, g.phase),
                (Corp, Phase::Response),
                "{manual} {income}"
            );
        } else {
            let mut next = restore(&g);
            assert_eq!(
                serde_json::to_value(&next).unwrap(),
                serde_json::to_value(&g).unwrap()
            );
            assert_eq!(next.phase, Phase::Action);
            next.reopen_response(Corp).unwrap();
            next.apply(Action::Continue).unwrap();
            let option = next
                .actions()
                .into_iter()
                .find(|a| matches!(a,Action::Ability{uid,..} if *uid==agenda))
                .unwrap();
            next.apply(option).unwrap();
            assert_eq!(next.runner.clicks, 0);
        }
    }
}

fn fermenter(g: &mut Game) -> Uid {
    let uid = put(g, "fermenter", "");
    g.piece_mut(uid).unwrap().virus = 1;
    uid
}

#[test]
fn a_paid_action_rechecks_the_same_declined_purge_as_a_click() {
    let mut g = installed("open", 5);
    fermenter(&mut g);
    lead(&mut g);
    put(&mut g, "offworld_office", "new");
    let uid = put(&mut g, "coalescence", "");
    g.piece_mut(uid).unwrap().power = 2;
    open(&mut g, false);
    assert_eq!((g.side, g.phase), (Corp, Phase::Start));
    pass(&mut g, false);
    assert_eq!((g.side, g.phase), (Runner, Phase::Response));
    pass(&mut g, false);
    assert_eq!((g.side, g.phase), (Corp, Phase::Response));
    pass(&mut g, false);
    g.apply(Action::Credit).unwrap();
    advance(&mut g, false);
    assert!(g.combined());

    let gain = Action::Ability { uid, index: 0 };
    let credits = g.runner.credits;
    for (split, new_deadline) in [(false, false), (true, false), (false, true)] {
        let mut next = restore(&g);
        if split {
            next.reopen_response(Corp).unwrap();
        }
        if new_deadline {
            // The original response covered a purge, not a new opportunity
            // to take away the last two clicks.
            next.runner.clicks = 2;
        }
        next.apply(gain.clone()).unwrap();
        let mut next = restore(&next);
        advance(&mut next, false);
        assert_eq!(next.runner.credits, credits + 2);
        assert_eq!(next.piece(uid).unwrap().power, 1);
        if split || new_deadline {
            // Priority stays with the active player after a paid play. The
            // Runner can activate again before passing it back to the Corp.
            assert_eq!((next.side, next.phase), (Runner, Phase::Response));
            assert!(next.actions().contains(&gain));
            pass(&mut next, false);
            assert_eq!((next.side, next.phase), (Corp, Phase::Response));
        } else {
            assert!(next.combined());
            assert!(next.actions().contains(&gain));
            next.apply(gain.clone()).unwrap();
            assert_eq!(next.runner.credits, credits + 4);
            assert_eq!(next.piece(uid).unwrap().power, 0);
        }
    }
}

// responsePass:282
#[test]
fn purge_bluffs_depend_on_the_announced_pool_and_public_funding_paths() {
    for delayed in [false, true] {
        for (format, credits, stop) in [
            ("system_gateway", 5, false),
            ("open", 2, false),
            ("open", 3, true),
        ] {
            let mut g = installed(format, credits);
            put(&mut g, "offworld_office", "new");
            if delayed {
                let ice = rez(&mut g, "palisade", "rd");
                let virus = put(&mut g, "tranquilizer", "");
                let p = g.piece_mut(virus).unwrap();
                p.virus = 2;
                p.host = Some(ice);
            } else {
                fermenter(&mut g);
            }
            open(&mut g, false);
            let expected = if !stop {
                Phase::Action
            } else if delayed {
                Phase::Start
            } else {
                Phase::Response
            };
            assert_eq!(
                g.phase,
                expected,
                "{format} {credits} {delayed} {:?}",
                g.actions()
            );
        }
    }
    for hidden in [false, true] {
        let mut g = installed("open", 0);
        let purge = put(&mut g, "mavirus", "new");
        let cash = if hidden {
            put(&mut g, "charlotte_cacador", "new")
        } else {
            rez(&mut g, "charlotte_cacador", "new")
        };
        g.piece_mut(cash).unwrap().advancement = 1;
        let virus = fermenter(&mut g);
        open(&mut g, false);
        assert_eq!((g.side, g.phase), (Corp, Phase::Response));
        for (uid, rez) in [(cash, true), (cash, false), (purge, true), (purge, false)] {
            if uid == cash && rez && !hidden {
                continue;
            }
            let menu = g.actions();
            let option = menu
                .iter()
                .find(|a| match a {
                    Action::Rez { uid: u, .. } => rez && *u == uid,
                    Action::Ability { uid: u, .. } => !rez && *u == uid,
                    _ => false,
                })
                .unwrap_or_else(|| panic!("{hidden} {uid} {rez} {menu:?}"))
                .clone();
            g.apply(option).unwrap();
        }
        assert_eq!(g.piece(virus).unwrap().virus, 0);
    }
}

// responsePass:310
#[test]
fn a_manual_response_stop_survives_restore_in_a_format_without_purge_bluffs() {
    let mut g = installed("system_gateway", 3);
    put(&mut g, "offworld_office", "new");
    fermenter(&mut g);
    open(&mut g, true);
    assert_eq!((g.side, g.phase), (Corp, Phase::Response));
    let mut restored = restore(&g);
    for table in [&mut g, &mut restored] {
        pass(table, true);
    }
    assert_eq!(
        serde_json::to_value(&restored).unwrap(),
        serde_json::to_value(&g).unwrap()
    );
}
