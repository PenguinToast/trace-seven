//! Hosted programs, forced encounters and successful-run replacements.
use super::*;
use crate::{pay, prevention::After};
use trace7_cards::behavior::Damage;

#[test]
fn parasite_requires_ice_grows_after_derez_and_is_suppressed_on_magnet() {
    let mut g = table();
    let wall = rez(&mut g, "bastion", "hq");
    let magnet = put(&mut g, "magnet", "rd");
    let sucker = rig(&mut g, "datasucker");
    let djinn = rig(&mut g, "djinn");
    let parasite = add(&mut g, "parasite");
    runner::install_free(&mut g, parasite).unwrap();
    play(&mut g, |g, m| {
        if !m.contains(&Action::Runner(runner::Choice::Keep)) {
            assert!(target(g, m, djinn).is_none(), "{m:?}");
        }
        target(g, m, wall)
    });
    assert_eq!(piece(&g, parasite).host, Some(wall));
    assert!(piece(&g, sucker).host.is_none());
    g.derez(wall).unwrap();
    g.piece_mut(parasite).unwrap().virus = 3;
    runner::start(&mut g).unwrap();
    settle(&mut g);
    assert_eq!(piece(&g, parasite).virus, 4);
    assert!(g.installed().any(|p| p.uid == wall));
    g.rez(magnet, 0).unwrap();
    play(&mut g, |g, m| target(g, m, parasite));
    assert_eq!(piece(&g, parasite).host, Some(magnet));
    assert!(g.installed().any(|p| p.uid == magnet));
    assert_eq!(
        run::strength(&g, magnet),
        piece(&g, magnet).id.card().strength
    );
}

#[test]
fn temporary_ice_checks_breaker_restrictions_on_the_encountered_copy() {
    let mut g = table();
    let infected = rig(&mut g, "reboot_moha");
    let central = rig(&mut g, "passport");
    let unrestricted = rig(&mut g, "gordian_blade");
    let ice = g.create_copy(id("archangel").unwrap()).unwrap();
    let original = ice.uid;
    g.corp.deck.insert(0, ice);
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce) && g.side == Runner,
        |_, m| prefer(m, Answer(true)),
    );
    let temporary = g.run.as_ref().unwrap().ice.unwrap();
    assert_ne!(temporary, original);
    let menu = g.actions();
    assert!(full(&menu, unrestricted).is_some());
    assert!(full(&menu, central).is_none());
    assert!(full(&menu, infected).is_none());
    assert!(
        menu.iter()
            .any(|a| matches!(a, Encounter(Choice::Pump { uid, .. }) if *uid == infected))
    );
    let before = g.runner.credits;
    activate(&mut g, infected);
    let g = super::super::ice_rows::restore(&g);
    assert_eq!(g.runner.credits, before - 2);
    assert_eq!(piece(&g, temporary).virus, 1);
    assert_eq!(piece(&g, original).virus, 0);
    assert!(full(&g.actions(), infected).is_some());
    assert!(full(&g.actions(), central).is_none());
}

#[test]
fn accessing_archangel_permits_leech_but_not_datasucker() {
    let mut g = table();
    let leech = rig(&mut g, "leech");
    let sucker = rig(&mut g, "datasucker");
    let ice = g.create_copy(id("archangel").unwrap()).unwrap();
    g.corp.deck.insert(0, ice);
    // A successful central supplies the one virus each program has at access.
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce) && g.side == Runner,
        |_, m| prefer(m, Answer(true)),
    );
    for uid in [leech, sucker] {
        assert_eq!(piece(&g, uid).virus, 1);
    }
    assert!(ability(&g, sucker).is_none());
    activate(&mut g, leech);
    drive(&mut g, ended, |_, _| None);
    assert_eq!(piece(&g, sucker).virus, 1);
}

#[test]
fn sneakdoor_redirect_outlives_grim_but_crisium_stops_success_on_either_server() {
    for server in ["hq", "archives", "none"] {
        let mut g = table();
        let sneak = rig(&mut g, "sneakdoor_beta");
        rig(&mut g, "red_team");
        if server != "none" {
            rez(&mut g, "crisium_grid", server);
        }
        rez(&mut g, "grim", "archives");
        activate(&mut g, sneak);
        pass(&mut g);
        assert!(has(&g.runner.discard, sneak));
        assert_eq!(!g.successful.is_empty(), server == "none");
        assert!(g.breached.iter().any(|s| s
            == if server == "archives" {
                "archives"
            } else {
                "hq"
            }));
        assert_eq!(g.ran.servers(), ["archives"]);
    }
}

#[test]
fn two_net_shields_can_only_stop_the_first_net_hit() {
    let mut g = table();
    for _ in 0..2 {
        rig(&mut g, "net_shield");
    }
    grip(&mut g, 1);
    for left in [1, 0] {
        g.offer_damage(None, 1, Damage::Net, After::Continue)
            .unwrap();
        play(&mut g, |_, m| {
            m.iter().find(|a| matches!(a, Action::Prevent(_))).cloned()
        });
        assert_eq!(g.runner.hand.len(), left);
    }
}

#[test]
fn consume_spends_shared_counters_then_witnesses_apocalypse_before_turning_facedown() {
    let mut g = table();
    let c = rig(&mut g, "consume");
    let hive = rig(&mut g, "hivemind");
    for p in [c, hive] {
        g.piece_mut(p).unwrap().virus = 2;
    }
    activate(&mut g, c);
    pass(&mut g);
    assert_eq!(g.runner.credits, 38);
    for p in [c, hive] {
        assert_eq!(piece(&g, p).virus, 0);
    }
    rez(&mut g, "vanilla", "hq");
    g.successful = ["hq".into(), "rd".into(), "archives".into()].into();
    cast(&mut g, "apocalypse");
    pass(&mut g);
    assert_eq!(piece(&g, c).virus, 1);
    assert!(!piece(&g, c).faceup);
}

#[test]
fn puffer_outgrows_omni_drive_and_leaves_play() {
    let mut g = table();
    let host = rig(&mut g, "omni_drive");
    let p = add(&mut g, "puffer");
    install_on(&mut g, p, host);
    assert_eq!(piece(&g, p).host, Some(host));
    activate(&mut g, p);
    pass(&mut g);
    assert!(has(&g.runner.discard, p));
}

#[test]
fn moving_ika_with_flame_out_credits_saves_it_at_turn_end() {
    let mut g = table();
    let host = rig(&mut g, "flame_out");
    let ice = rez(&mut g, "tithe", "hq");
    let p = add(&mut g, "ika");
    install_on(&mut g, p, host);
    assert_eq!(piece(&g, p).host, Some(host));
    g.runner.credits = 0;
    activate(&mut g, p);
    play(&mut g, |g, m| target(g, m, ice));
    runner::turn_end(&mut g).unwrap();
    settle(&mut g);
    assert!(piece(&g, host).credits < 9);
    assert_eq!(piece(&g, p).host, Some(ice));
}

#[test]
fn pawn_can_join_a_rook_on_magnet_but_other_caissa_cannot_and_knight_skips_one() {
    let mut g = table();
    let a = rez(&mut g, "vanilla", "hq");
    let magnet = rez(&mut g, "magnet", "hq");
    let b = rez(&mut g, "vanilla", "hq");
    let knight = rig(&mut g, "knight");
    let rook = rig(&mut g, "rook");
    let pawn = rig(&mut g, "pawn");
    for (p, to, forbidden) in [
        (knight, b, false),
        (knight, a, true),
        (rook, magnet, false),
        (pawn, b, false),
    ] {
        activate(&mut g, p);
        drive(&mut g, done, |g, m| {
            if forbidden && target(g, m, to).is_some() {
                assert!(target(g, m, magnet).is_none());
            }
            target(g, m, to)
        });
        assert_eq!(piece(&g, p).host, Some(to));
    }
    approach(&mut g, "rd");
    pass(&mut g);
    for uid in [rook, pawn] {
        assert_eq!(piece(&g, uid).host, Some(magnet));
    }
    let bishop = rig(&mut g, "bishop");
    g.runner.clicks = 1;
    activate(&mut g, bishop);
    play(&mut g, |g, m| {
        assert!(target(g, m, magnet).is_none());
        target(g, m, b)
    });
    assert_eq!(piece(&g, bishop).host, Some(b));
}

#[test]
fn keyhole_trashes_a_faceup_card_even_after_grim_trashes_keyhole() {
    let mut g = table();
    let p = rig(&mut g, "keyhole");
    let top = g.corp.deck[0].uid;
    rez(&mut g, "grim", "rd");
    activate(&mut g, p);
    drive(&mut g, done, |g, m| target(g, m, top));
    assert!(has(&g.runner.discard, p));
    assert!(has(&g.corp.discard, top));
    assert!(piece(&g, top).faceup);
}

#[test]
fn endless_hunger_requires_an_unconditional_end_the_run() {
    for print in ["diviner", "ballista", "quandary"] {
        let mut g = table();
        let p = rig(&mut g, "endless_hunger");
        let ice = rez(&mut g, print, "hq");
        encounter(&mut g, ice);
        g.run.as_mut().unwrap().breaks.strengthen(p, 20).unwrap();
        assert_eq!(
            target(&g, &g.actions(), p).is_some(),
            print == "quandary",
            "{print}"
        );
    }
}

fn full(m: &[Action], p: Uid) -> Option<Action> {
    m.iter()
        .find(|a| matches!(a,Encounter(Choice::FullBreak{uid,..})if *uid==p))
        .cloned()
}

#[test]
fn sensei_adds_one_final_row_to_each_spiderweb() {
    let mut g = table();
    for print in ["spiderweb", "spiderweb", "sensei"] {
        rez(&mut g, print, "hq");
    }
    let p = rig(&mut g, "corroder");
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, m| full(m, p));
    assert!(!g.successful.is_empty());
    assert_eq!(g.runner.credits, 22);
}

#[test]
fn chum_needs_a_following_encounter_with_at_least_one_unbroken_row() {
    for mode in ["jack", "stop", "break"] {
        let mut g = table();
        let p = rig(&mut g, "corroder");
        rez(&mut g, "wall_of_static", "hq");
        rez(&mut g, "chum", "hq");
        grip(&mut g, 3);
        approach(&mut g, "hq");
        drive(&mut g, ended, |_, m| match mode {
            "jack" => prefer(m, Encounter(Choice::JackOut)),
            "break" => full(m, p),
            _ => None,
        });
        assert_eq!(
            g.runner.hand.len(),
            if mode == "stop" { 0 } else { 3 },
            "{mode}"
        );
        assert_eq!(g.runner.credits, if mode == "break" { 26 } else { 30 });
    }
}

#[test]
fn paricia_credits_pay_only_for_accessed_assets() {
    for (print, server, n) in [("pad_campaign", "new", 2), ("crisium_grid", "hq", 0)] {
        let mut g = table();
        let p = rig(&mut g, "paricia");
        let accessed = put(&mut g, print, server);
        let remote = g
            .servers
            .iter()
            .find(|s| has(&s.root, accessed))
            .unwrap()
            .id
            .clone();
        g.runner.credits = 0;
        approach(&mut g, &remote);
        drive(&mut g, |g| g.accessed_card() == Some(accessed), |_, _| None);
        assert_eq!(pay::trash(&g), n);
        if n > 0 {
            pay::trash_pay(&mut g, n).unwrap();
            assert_eq!(piece(&g, p).credits, 0);
        }
    }
}

#[test]
fn rng_key_pays_only_on_the_first_successful_central() {
    let mut g = table();
    rig(&mut g, "rng_key");
    add(&mut g, "hedge_fund");
    for server in ["rd", "hq"] {
        approach(&mut g, server);
        drive(&mut g, done, |_, m| {
            prefer(m, Action::Runner(runner::Choice::Amount(5)))
        });
        assert_eq!(g.runner.credits, 33);
    }
}

#[test]
fn gatekeeper_shuffles_even_with_no_draw_or_return() {
    let mut g = table();
    let p = rez(&mut g, "gatekeeper", "hq");
    let order = |g: &Game| g.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    let before = order(&g);
    encounter(&mut g, p);
    arrow(&mut g, p, 0);
    assert!(g.corp.hand.is_empty());
    assert_ne!(order(&g), before);
}

#[test]
fn zahya_counts_a_zero_advancement_otoroshi_access_before_a_failed_hq_run() {
    let mut g = table();
    g.runner.identity.id = id("zahya_sadeghi_versatile_smuggler").unwrap();
    let agenda = put(&mut g, "hostile_takeover", "new");
    rez(&mut g, "vanilla", "hq");
    rez(&mut g, "otoroshi", "hq");
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        target(g, m, agenda)
            .or_else(|| prefer(m, Answer(false)))
            .or_else(|| prefer(m, Encounter(Choice::Steal)))
    });
    assert!(has(&g.runner.scored, agenda));
    assert!(g.successful.is_empty());
    assert_eq!(g.runner.credits, 31);
}

#[test]
fn capybara_can_derez_bypassed_anansi_before_encounter_end_damage() {
    for cap in [false, true] {
        let mut g = table();
        let ice = rez(&mut g, "anansi", "hq");
        rig(&mut g, "hunting_grounds");
        if cap {
            rig(&mut g, "capybara");
        }
        grip(&mut g, 4);
        cast(&mut g, "inside_job");
        drive(&mut g, done, |_, m| prefer(m, Answer(true)));
        assert_eq!(g.runner.hand.len(), if cap { 4 } else { 1 });
        assert_eq!(piece(&g, ice).rezzed, !cap);
    }
}
