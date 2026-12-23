//! Smart priority may skip an irrelevant stop. It cannot remove an option
//! or reveal whether a facedown card can affect the current run.
use super::*;

fn scored(g: &mut Game, name: &str, counters: i16) -> Uid {
    let mut p = g.create_copy(id(name).unwrap()).unwrap();
    p.faceup = true;
    p.agenda = counters;
    let uid = p.uid;
    g.corp.scored.push(p);
    uid
}
fn card(menu: &[Action], source: Uid) -> Option<Action> {
    menu.iter().find(|a|matches!(a,Action::Ability{uid,..}|Action::Rez{uid,..}|Action::Select(uid) if *uid==source)).cloned()
}
fn windows(g: &mut Game, server: &str) -> Vec<&'static str> {
    approach(g, server);
    walk(g, Corp, |_, _| None)
}

// corpTiming:29
#[test]
fn an_archives_rescue_stops_only_before_the_relevant_breach() {
    let mut g = smart();
    let doctor = rez(&mut g, "spin_doctor", "new");
    let card_id = add(&mut g, "offworld_office");
    let agenda = g.take(card_id).unwrap();
    g.corp.discard.push(agenda);
    for _ in 0..2 {
        rez(&mut g, "rime", "archives");
    }
    assert!(windows(&mut g, "hq").is_empty());
    approach(&mut g, "archives");
    assert_eq!(
        walk(&mut g, Corp, |_, m| card(m, doctor)
            .or_else(|| card(m, card_id))),
        ["approach-server"]
    );
    assert!(g.corp.deck.iter().any(|p| p.uid == card_id));
    assert!(g.corp.removed.iter().any(|p| p.uid == doctor));
}

// corpTiming:48
#[test]
fn cross_server_rezzes_do_not_disclose_the_inner_ice() {
    for print in ["rime", "palisade"] {
        let mut g = smart();
        put(&mut g, "spin_doctor", "new");
        put(&mut g, print, "archives");
        rez(&mut g, "rime", "archives");
        assert_eq!(windows(&mut g, "archives"), ["approach-ice"], "{print}");
    }
}

// corpTiming:58
#[test]
fn only_an_unspent_purge_triggers_a_cross_server_income_stop() {
    let mut g = smart();
    rez(&mut g, "mavirus", "rd");
    scored(&mut g, "cyberdex_sandbox", 0);
    g.purged = true;
    assert!(windows(&mut g, "archives").is_empty());
    g.purged = false;
    assert_eq!(windows(&mut g, "archives"), ["approach-server"]);
}

// corpTiming:124
#[test]
fn declining_a_tag_cost_is_remembered_until_a_new_tag_or_server_approach() {
    let mut g = smart();
    let b = rez(&mut g, "b_1001", "new");
    let ping = put(&mut g, "ping", "rd");
    rez(&mut g, "rime", "rd");
    g.corp.credits = 20;
    g.runner.tags = 1;
    approach(&mut g, "rd");
    let stops = walk(&mut g, Corp, |g, m| {
        m.iter()
            .find(|a| matches!(a,Action::Rez{uid,..} if *uid==ping))
            .cloned()
            .or_else(|| (g.runner.tags == 2).then(|| card(m, b)).flatten())
    });
    assert_eq!(stops, ["initiation", "approach-ice", "approach-ice"]);
    assert_eq!(g.runner.tags, 1);
    assert!(g.successful.is_empty());
    assert_eq!(
        windows(&mut g, "archives"),
        ["initiation", "approach-server"]
    );
}

fn position() -> Game {
    let mut g = smart();
    g.runner.clicks = 2;
    for _ in 0..5 {
        add(&mut g, "hedge_fund");
        add(&mut g, "sure_gamble");
    }
    g
}

fn run_from(
    g: &mut Game,
    server: &str,
    choose: impl FnMut(&Game, &[Action]) -> Option<Action>,
) -> Vec<&'static str> {
    approach(g, server);
    walk(g, Corp, choose)
}

// corpSmartWindows:56
#[test]
fn only_an_imminent_click_toll_warrants_forfeiting_the_agenda() {
    for print in ["manegarm_skunkworks", "vertigo", "tithe"] {
        let mut g = position();
        let lead = scored(&mut g, "false_lead", 0);
        rez(&mut g, print, "rd");
        g.runner.credits = 1;
        let top = g.corp.deck.first_mut().unwrap();
        top.id = id("offworld_office").unwrap();
        let agenda = top.uid;
        let stops = run_from(&mut g, "rd", |_, m| card(m, lead));
        let ordinary = print == "tithe";
        assert_eq!(
            g.runner.scored.iter().any(|p| p.uid == agenda),
            ordinary,
            "{print} {stops:?}"
        );
        assert_eq!(g.corp.scored.iter().any(|p| p.uid == lead), ordinary);
        assert_eq!(g.corp.removed.iter().any(|p| p.uid == lead), !ordinary);
    }
}

// corpSmartWindows:100
#[test]
fn intercepting_damage_or_boosting_ice_requires_a_public_payoff() {
    for tags in [0, 1] {
        let mut g = position();
        g.runner.tags = tags;
        rez(&mut g, "vicsek", "rd");
        let prana = put(&mut g, "prana_condenser", "new");
        let stops = run_from(&mut g, "rd", |g, m| {
            if g.side == Corp && g.window().is_none() {
                m.first().cloned()
            } else {
                card(m, prana)
            }
        });
        assert_eq!(
            piece(&g, prana).power,
            i16::try_from(tags).unwrap(),
            "{stops:?}"
        );
        assert_eq!(piece(&g, prana).rezzed, tags > 0);
    }
    for boost in [true, false] {
        let mut g = position();
        let edition = scored(&mut g, "remastered_edition", 1);
        let ice = rez(&mut g, "palisade", "rd");
        if boost {
            rez(&mut g, "isaac_liberdade", "rd");
        }
        put(&mut g, "cleaver", "");
        g.runner.credits = 1;
        let stops = run_from(&mut g, "rd", |g, m| {
            if g.window() == Some("approach-ice") {
                card(m, edition)
            } else if g.side == Corp {
                card(m, ice)
            } else {
                m.iter()
                    .find(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
                    .cloned()
            }
        });
        assert_eq!(
            run::strength(&g, ice),
            Some(if boost { 4 } else { 2 }),
            "{boost} {stops:?}"
        );
        assert_eq!(g.successful.is_empty(), boost);
    }
}

// corpSmartWindows:128
#[test]
fn the_central_defense_stop_is_independent_of_the_hidden_card_type() {
    for print in ["spin_doctor", "moon_pool"] {
        let spin = print == "spin_doctor";
        for card_name in ["offworld_office", "hedge_fund"] {
            let mut g = position();
            let asset = put(&mut g, print, "new");
            g.corp.hand.clear();
            let target = if spin {
                g.corp.deck[0].id = id(card_name).unwrap();
                g.corp.deck[0].uid
            } else {
                add(&mut g, card_name)
            };
            let stops = run_from(&mut g, if spin { "rd" } else { "hq" }, |g, m| {
                if g.side != Corp {
                    None
                } else if g.window().is_none() {
                    card(m, target)
                } else if spin && piece(g, asset).rezzed {
                    None
                } else {
                    card(m, asset)
                }
            });
            let zone = if spin { &g.corp.hand } else { &g.corp.deck };
            assert!(
                zone.iter().any(|p| p.uid == target),
                "{print} {card_name} {stops:?}"
            );
        }
    }
}

// corpSmartWindows:146
#[test]
fn visible_agendas_enable_off_site_defense_but_empty_and_replaced_access_do_not() {
    for print in [
        "magistrate_revontulet",
        "vera_ivanovna_shuyskaya",
        "phat_gioan_baotixita",
        "the_red_room",
        "perfect_recall",
    ] {
        let mut g = position();
        let room = print == "the_red_room";
        let defense = put(&mut g, print, if room { "hq" } else { "new" });
        assert!(windows(&mut g, "archives").is_empty(), "{print}");
        if !room {
            start(&mut g, "chastushka");
            assert_eq!(
                walk(&mut g, Corp, |_, _| None),
                Vec::<&str>::new(),
                "{print}"
            );
        }
        let agenda = put(&mut g, "sacrifice_zone_expansion", "new");
        let server = g
            .servers
            .iter()
            .find(|s| s.root.iter().any(|p| p.uid == agenda))
            .unwrap()
            .id
            .clone();
        g.runner.credits = 2;
        let stops = run_from(&mut g, &server, |_, m| {
            m.iter()
                .find(|a| matches!(a,Action::Rez{uid,..}if *uid==defense))
                .cloned()
        });
        assert!(piece(&g, defense).rezzed, "{print} {stops:?}");
        assert_eq!(
            g.runner.scored.iter().any(|p| p.uid == agenda),
            print != "magistrate_revontulet",
            "{print}"
        );
    }
}

// corpSmartWindows:164
#[test]
fn an_imminent_shortfall_can_be_supplied_by_another_server() {
    for print in ["charlotte_cacador", "cybersand_harvester", "spin_doctor"] {
        let mut g = position();
        let grid = rez(&mut g, "anoetic_void", "hq");
        let cash = print != "spin_doctor";
        let supplier = if cash {
            rez(&mut g, print, "new")
        } else {
            put(&mut g, print, "new")
        };
        if !cash {
            g.corp.hand.clear();
        } else {
            g.corp.credits = 0;
            if print == "charlotte_cacador" {
                g.piece_mut(supplier).unwrap().advancement = 1;
            } else {
                g.piece_mut(supplier).unwrap().credits = 2;
            }
        }
        let stops = run_from(&mut g, "hq", |g, m| {
            if g.side == Corp
                && (run::early(g) == Some(grid)
                    || g.run.as_ref().is_some_and(|r| r.focus == Some(grid)))
                && m.contains(&Action::Answer(true))
            {
                Some(Action::Answer(true))
            } else {
                card(m, supplier)
            }
        });
        assert!(g.successful.is_empty(), "{print} {stops:?}");
        assert_eq!(
            g.corp.hand.len(),
            if cash { 3 } else { 0 },
            "{print} {stops:?}"
        );
    }
}

// corpSmartWindows:184
#[test]
fn only_spendable_credits_need_to_be_disabled_before_the_encounter() {
    for print in [
        "daily_casts",
        "red_team",
        "side_hustle",
        "telework_contract",
        "cezve",
        "mantle",
    ] {
        let mut g = position();
        put(&mut g, "shackleton_grid", "rd");
        rez(&mut g, "palisade", "rd");
        put(&mut g, "cleaver", "");
        let money = put(&mut g, print, "");
        assert!(piece(&g, money).credits > 0, "{print}");
        approach(&mut g, "rd");
        let _ = next_stop(&mut g);
        assert_eq!(
            g.window(),
            Some(if matches!(print, "cezve" | "mantle") {
                "approach-ice"
            } else {
                "encounter-ice"
            }),
            "{print}"
        );
    }
}

fn stop(g: &mut Game) -> Vec<Action> {
    for _ in 0..32 {
        let menu = g.actions();
        match priority::policy(g, &menu, Mode::Smart, true) {
            Decision::Stop => return menu,
            Decision::Pass(i) => {
                g.apply_automatic(menu[i].clone()).unwrap();
            }
            Decision::Combine => {
                g.combine().unwrap();
            }
        }
    }
    panic!("failed to stop at a decision {:?}", g.actions());
}

// corpTiming:144
#[test]
fn declining_a_start_forfeit_does_not_waive_the_last_two_clicks() {
    let mut g = smart();
    let lead = scored(&mut g, "false_lead", 0);
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 0;
    g.apply(Action::EndTurn).unwrap();
    let menu = stop(&mut g);
    assert_eq!(
        (g.window(), g.side),
        (Some("start-window"), Corp),
        "{menu:?}"
    );
    g.apply(Action::Continue).unwrap();
    for _ in 0..2 {
        let menu = stop(&mut g);
        assert!(menu.contains(&Action::Credit), "{menu:?}");
        g.apply(Action::Credit).unwrap();
    }
    let menu = stop(&mut g);
    assert_eq!((g.window(), g.side), (Some("response"), Corp), "{menu:?}");
    g.apply(card(&menu, lead).unwrap()).unwrap();
    assert_eq!(g.runner.clicks, 0);
}

// corpSmartWindows:69
#[test]
fn an_urgent_purge_preempts_a_virus_cashout_or_a_host_derez() {
    for (print, window, critical) in [
        ("fermenter", Phase::Response, 4),
        ("tranquilizer", Phase::Start, 2),
    ] {
        let mut g = position();
        let ice = rez(&mut g, "palisade", "rd");
        let program = put(&mut g, print, "");
        let grid = put(&mut g, "mavirus", "hq");
        g.phase = window;
        g.side = Corp;
        g.passed = true;
        g.piece_mut(program).unwrap().virus = 1;
        assert!(
            matches!(
                priority::policy(&g, &g.actions(), Mode::Smart, true),
                Decision::Pass(_)
            ),
            "{print}"
        );
        g.piece_mut(program).unwrap().virus = critical;
        for _ in 0..8 {
            if g.corp.discard.iter().any(|p| p.uid == grid) {
                break;
            }
            let menu = stop(&mut g);
            let action = card(&menu, grid).unwrap_or_else(|| panic!("{print}: {menu:?}"));
            g.apply(action).unwrap();
        }
        assert!(g.corp.discard.iter().any(|p| p.uid == grid));
        assert_eq!(piece(&g, program).virus, 0);
        if print == "tranquilizer" {
            let _ = stop(&mut g);
            assert_eq!(piece(&g, program).virus, 1);
            assert!(piece(&g, ice).rezzed);
        }
    }
}

// corpSmartWindows:90
#[test]
fn the_last_window_allows_rez_and_advancement_transfer() {
    let mut g = position();
    let agenda = put(&mut g, "offworld_office", "new");
    let target = g
        .servers
        .iter()
        .find(|s| s.root.iter().any(|p| p.uid == agenda))
        .unwrap()
        .id
        .clone();
    let grid = put(&mut g, "vladisibirsk_city_grid", &target);
    g.piece_mut(grid).unwrap().advancement = 2;
    g.side = Corp;
    g.phase = Phase::End;
    g.passed = true;
    for _ in 0..8 {
        let menu = stop(&mut g);
        if piece(&g, agenda).advancement == 2 {
            break;
        }
        let option = if g.window().is_some() { grid } else { agenda };
        let action = card(&menu, option).unwrap_or_else(|| panic!("{menu:?}"));
        g.apply(action).unwrap();
    }
    assert!(piece(&g, grid).rezzed);
    assert_eq!(piece(&g, agenda).advancement, 2);
}

// corpSmartWindows:15
#[test]
fn a_forced_encounter_allows_encounter_plays_but_does_not_create_a_run() {
    for mode in ["smart", "able", "always", "run"] {
        let mut g = position();
        g.successful.push("rd".into());
        g.runner.tags = 1;
        let cat = put(&mut g, "cataloguer", "");
        g.runner_state.next_main_access.push((cat, g.serial, 1));
        let room = rez(&mut g, "the_red_room", "hq");
        g.piece_mut(room).unwrap().power = 1;
        g.corp.identity.id = id("leo_construction_labor_solutions").unwrap();
        let sources = [
            room,
            rez(&mut g, "b_1001", "new"),
            g.corp.identity.uid,
            rez(&mut g, "perfect_recall", "new"),
            scored(&mut g, "project_yagi_uda", 1),
            scored(&mut g, "transport_monopoly", 1),
        ];
        let ice = rez(&mut g, "bumi_1_0", "rd");
        add(&mut g, "palisade");
        g.corp.deck[0].id = id("ganked").unwrap();
        g.corp.deck[1].id = id("offworld_office").unwrap();
        let agenda = g.corp.deck[1].uid;
        g.phase = Phase::Action;
        g.side = Runner;
        if mode == "run" {
            approach(&mut g, "rd")
        } else {
            select(&mut g, |a| matches!(a,Action::Ability{uid,..} if *uid==cat));
        }
        let mut runner = false;
        let mut corp = false;
        let mut trace = vec![];
        for _ in 0..90 {
            if g.is_finished()
                || g.run.is_none() && matches!(g.phase, Phase::Action | Phase::Response)
            {
                break;
            }
            let menu = g.actions();
            let forced = g.run.as_ref().is_some_and(|r| r.forced_encounter())
                && g.window() == Some("encounter-ice");
            let policy = match mode {
                "always" if g.side == Corp => Mode::Always,
                "able" if g.side == Corp && forced => Mode::Able,
                _ => Mode::Smart,
            };
            if let Decision::Pass(i) = priority::policy(&g, &menu, policy, false) {
                g.apply_automatic(menu[i].clone()).unwrap();
                continue;
            }
            if forced {
                assert_eq!(g.active_run().is_some(), mode == "run");
                if g.side == Runner {
                    runner = true;
                    assert!(menu.contains(&Action::Continue));
                } else {
                    corp = true;
                    for uid in sources {
                        assert_eq!(
                            card(&menu, uid).is_some(),
                            mode == "run",
                            "{mode} {uid:?} {menu:?}"
                        );
                    }
                }
            }
            let pick = if g.window().is_some() {
                Action::Continue
            } else {
                card(&menu, ice)
                    .or_else(|| {
                        [
                            Action::Answer(false),
                            Action::Continue,
                            Action::Encounter(Choice::Leave),
                        ]
                        .into_iter()
                        .find(|a| menu.contains(a))
                    })
                    .unwrap_or_else(|| menu[0].clone())
            };
            trace.push((menu, pick.clone()));
            g.apply(pick).unwrap();
        }
        assert!(runner, "{mode} {trace:?}");
        assert_eq!(corp, matches!(mode, "always" | "run"), "{mode} {trace:?}");
        assert!(
            g.runner.scored.iter().any(|p| p.uid == agenda),
            "{mode} {trace:?}"
        );
    }
}
