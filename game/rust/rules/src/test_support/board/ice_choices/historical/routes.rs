use super::*;

fn rows(g: &Game, uid: Uid) -> usize {
    run::live_subroutines(g, piece(g, uid)).count()
}

// historicalIce:1020
#[test]
fn resource_and_icebreaker_trash_retain_all_legal_victims_on_resume() {
    for (print, target, other) in [
        ("holmegaard", "corroder", "mimic"),
        ("machicolation_b", "daily_casts", "earthrise_hotel"),
    ] {
        let mut g = table();
        grip(&mut g, 4);
        rez(&mut g, print, "rd");
        let a = put(&mut g, target, "");
        let b = put(&mut g, other, "");
        approach(&mut g, "rd");
        drive(
            &mut g,
            |g| g.side == Corp && targets(&g.actions()).contains(&a),
            |_, _| None,
        );
        let mut g = restore(&g);
        assert!(targets(&g.actions()).contains(&b));
        pick_one(&mut g, a);
        assert!(has(&g.runner.discard, a));
        assert!(has(&g.rig, b));
    }
}

// historicalIce:1046
#[test]
fn the_projected_advancement_is_local_unspendable_and_lost_with_the_grid() {
    let mut g = table();
    let grid = rez(&mut g, "satellite_grid", "rd");
    let wall = rez(&mut g, "ice_wall", "rd");
    let tyrant = rez(&mut g, "tyrant", "rd");
    let remote = rez(&mut g, "ice_wall", "hq");
    assert_eq!(
        strength(&g, wall).unwrap(),
        strength(&g, remote).unwrap() + 1
    );
    assert_eq!(rows(&g, tyrant), 1);
    assert_eq!(piece(&g, tyrant).advancement, 0);
    g.trash(grid).unwrap();
    assert_eq!(strength(&g, wall), strength(&g, remote));
    assert_eq!(rows(&g, tyrant), 0);
}

// historicalIce:1059
#[test]
fn free_installs_either_side_of_the_grid_keep_projected_and_actual_advancements_distinct() {
    let (mut g, bloom) = setup("bloom", 4);
    rez(&mut g, "satellite_grid", "hq");
    let one = add(&mut g, "ice_wall");
    let two = add(&mut g, "masvingo");
    row(&mut g, bloom, 0, |_, a| {
        pick(a, one)
            .or_else(|| server(a, "rd"))
            .or_else(|| decline(a))
    });
    row(&mut g, bloom, 1, |_, a| pick(a, two).or_else(|| decline(a)));
    assert_eq!(ice_row(&g, "rd"), [one]);
    assert_eq!(ice_row(&g, "hq"), [two, bloom]);
    g.rez(two, 0).unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(piece(&g, two).advancement, 1);
    assert_eq!(rows(&g, two), 2);
    let od = rez(&mut g, "oduduwa", "hq");
    g.run.as_mut().unwrap().ice = Some(od);
    g.trigger(od, Event::Encountered).unwrap();
    play(&mut g, |_, a| pick(a, one));
    assert_eq!(piece(&g, one).advancement, 2);
}

// historicalIce:1075
#[test]
fn loki_borrows_the_sentry_rows_before_its_printed_offer_for_this_encounter_only() {
    use trace7_cards::ice::{RowLabel, Template};
    let mut g = table();
    grip(&mut g, 6);
    let loki = rez(&mut g, "loki", "hq");
    let target = rez(&mut g, "tithe", "rd");
    let print = piece(&g, target).id;
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| g.actions().contains(&Action::Select(target)),
        |_, _| None,
    );
    pick_one(&mut g, target);
    assert!(g.ice_has_type(piece(&g, loki), "sentry"));
    let mut labels = run::live_subroutines(&g, piece(&g, loki)).map(|r| r.label);
    for n in 0..rows(&g, target) {
        assert!(
            matches!(labels.next(),Some(RowLabel::Borrowed(Template::Printed(p,k))) if p==print&&usize::from(k)==n)
        );
    }
    assert!(matches!(labels.next(), Some(RowLabel::Printed(0))));
    assert!(labels.next().is_none());
    drop(labels);
    assert_eq!(
        g.run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .filter(|s| !s.granted)
            .count(),
        1
    );
    drive(
        &mut g,
        |g| g.run.as_ref().is_some_and(|r| r.phase == Window::Movement),
        |_, a| {
            a.contains(&Action::Answer(true))
                .then_some(Action::Answer(true))
        },
    );
    assert!(g.runner.hand.is_empty());
    assert!(!ended(&g));
    drive(&mut g, |g| g.run.is_none(), |_, _| None);
    assert_eq!(rows(&g, loki), 1);
}

// historicalIce:1089
#[test]
fn sand_storm_redirects_from_its_new_server_after_a_cross_server_swap() {
    let (mut g, m) = setup("metamorph", 3);
    let a = rez(&mut g, "palisade", "rd");
    let b = rez(&mut g, "sand_storm", "archives");
    row(&mut g, m, 0, |_, menu| {
        pick(menu, a).or_else(|| pick(menu, b))
    });
    assert_eq!(ice_row(&g, "archives"), [a]);
    assert_eq!(ice_row(&g, "rd"), [b]);
    let run = g.run.as_mut().unwrap();
    run.ice = Some(b);
    run.server = "rd".into();
    row(&mut g, b, 0, |_, menu| server(menu, "hq"));
    assert!(has(&g.corp.discard, b));
    assert_eq!(g.run.as_ref().unwrap().server, "hq");
}

// historicalIce:1112
#[test]
fn forfeit_for_tithonium_then_trash_a_resource_before_ending_the_run() {
    let mut g = table();
    let ice = put(&mut g, "tithonium", "hq");
    let agenda = score(&mut g, "offworld_office");
    let victim = put(&mut g, "daily_casts", "");
    g.corp.credits = 0;
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| {
            g.actions()
                .iter()
                .any(|a| matches!(a,Action::Rez{uid,..}if *uid==ice))
        },
        |_, _| None,
    );
    choose(&mut g, |a| matches!(a,Action::Rez{uid,..}if *uid==ice));
    play(&mut g, |_, a| pick(a, agenda));
    assert!(g.corp.scored.is_empty());
    assert!(piece(&g, ice).rezzed);
    enter(&mut g, Window::EncounterIce);
    first(&mut g, ice, 2);
    assert!(has(&g.runner.discard, victim));
    assert!(ended(&g));
}

// historicalIce:1126
#[test]
fn live_encounter_choices_reopen_each_priority_and_preserve_the_chosen_resource() {
    for ice in ["anansi", "sadaka", "tithonium", "miraju"] {
        let mut g = table();
        grip(&mut g, 7);
        add(&mut g, "hedge_fund");
        rez(&mut g, ice, "rd");
        let resource = put(&mut g, "daily_casts", "");
        put(&mut g, "earthrise_hotel", "");
        let old = g.corp.hand.len();
        approach(&mut g, "rd");
        for _ in 0..55 {
            if g.run.is_none() {
                break;
            }
            g = restore(&g);
            let menu = g.actions();
            let chosen = menu
                .contains(&Action::Continue)
                .then_some(Action::Continue)
                .or_else(|| pick(&menu, resource))
                .or_else(|| {
                    menu.contains(&Action::Answer(true))
                        .then_some(Action::Answer(true))
                })
                .unwrap_or_else(|| menu[0].clone());
            g.apply(chosen).unwrap();
        }
        assert!(g.run.is_none(), "{ice}");
        match ice {
            "sadaka" | "tithonium" => assert!(has(&g.runner.discard, resource), "{ice}"),
            "miraju" => assert_eq!(g.corp.hand.len(), old),
            "anansi" => assert_eq!(g.corp.hand.len(), old + 1),
            _ => unreachable!(),
        }
    }
}

// historicalIce:1148
#[test]
fn next_sapphire_moves_the_same_archived_copies_to_hq_then_rd() {
    let (mut g, ice) = setup("next_sapphire", 3);
    let diamond = rez(&mut g, "next_diamond", "rd");
    let pair = [(); 2].map(|_| zone(&mut g, "hedge_fund", "discard"));
    row(&mut g, ice, 0, |_, a| {
        assert_eq!(a.len(), 3);
        a.last().cloned()
    });
    assert_eq!(g.corp.hand.len(), 2);
    for i in [1, 2] {
        row(&mut g, ice, i, |_, a| {
            pair.iter().find_map(|uid| pick(a, *uid))
        });
        assert_eq!(g.corp.hand.len(), if i == 1 { 4 } else { 2 });
        assert!(
            pair.iter()
                .all(|uid| has(if i == 1 { &g.corp.hand } else { &g.corp.deck }, *uid))
        );
    }
    assert!(piece(&g, diamond).rezzed);
}
