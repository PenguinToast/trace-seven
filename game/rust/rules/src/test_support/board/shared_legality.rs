//! tests/engine/outcomesSharedLegality.test.ts. Restrictions, warnings and
//! additional costs apply at different points in a play or access.
use super::ice_rows::{add, approach, drive, encounter, piece, play, put, rez, table};
use crate::{
    Action, Game, Phase,
    Side::{Corp, Runner},
    Uid, run, view,
};

fn corp_action(g: &mut Game) {
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
}

fn remote(g: &Game, uid: Uid) -> String {
    g.servers
        .iter()
        .find(|s| s.root.iter().any(|p| p.uid == uid))
        .unwrap()
        .id
        .clone()
}

fn offered(g: &Game, uid: Uid) -> Option<Action> {
    g.actions().into_iter().find(|a| match a {
        Action::Play { uid: from, .. } | Action::Install { uid: from, .. } => *from == uid,
        _ => false,
    })
}

#[test]
fn empty_targets_warn_but_still_charge_the_printed_price_and_clicks() {
    for name in [
        "seamless_launch",
        "neurospike",
        "mitosis",
        "retribution",
        "bravado",
        "kompromat",
        "boomerang",
    ] {
        let mut g = table();
        let uid = add(&mut g, name);
        let print = piece(&g, uid).id;
        let owner = print.card().side;
        if owner == Corp {
            corp_action(&mut g);
        }
        if name == "retribution" {
            assert!(!g.can_play(print));
            assert!(offered(&g, uid).is_none());
            g.runner.tags = 1;
        }
        let choice = offered(&g, uid).unwrap_or_else(|| panic!("missing {name}"));
        let display = view::action(&g, &choice);
        assert_eq!(display["secondary"], true, "{name} {display}");
        if matches!(name, "bravado" | "kompromat") {
            let warning = &display["playWarningMessage"];
            assert_eq!(
                warning["args"]["0"]["key"], "No server has ice.",
                "{name} {warning}"
            );
            assert_eq!(
                warning["args"]["1"]["key"], "You’ll still spend {0}.",
                "{name} {warning}"
            );
        }
        g.apply(choice).unwrap();
        play(&mut g, |_, _| None);
        assert_eq!(
            g.player(owner).credits,
            30 - print.card().cost.unwrap(),
            "{name}"
        );
        assert_eq!(
            g.player(owner).clicks,
            if name == "mitosis" { 2 } else { 3 },
            "{name}"
        );
        assert!(g.this_turn.ran.is_empty() && g.run.is_none(), "{name}");
        if name == "boomerang" {
            assert!(g.rig.iter().any(|p| p.uid == uid));
            let ice = rez(&mut g, "palisade", "hq");
            encounter(&mut g, ice);
            assert_eq!(g.side, Runner);
            assert!(
                !g.actions()
                    .iter()
                    .any(|a| matches!(a, Action::Ability { uid: source, .. } if *source == uid))
            );
        } else {
            let pile = if name == "kompromat" {
                &g.runner.removed
            } else {
                &g.player(owner).discard
            };
            assert!(pile.iter().any(|p| p.uid == uid), "{name}");
        }
    }
}

#[test]
fn operation_requirements_distinguish_last_turns_theft_trash_and_success() {
    for (name, allowed) in [
        ("active_policing", [true, true, false]),
        ("bring_them_home", [true, true, false]),
        ("oppo_research", [true, true, false]),
        ("game_over", [true, false, false]),
        ("focus_group", [false, false, true]),
        ("public_trail", [false, false, true]),
        ("scapenet", [false, false, true]),
    ] {
        let mut clean = table();
        let uid = add(&mut clean, name);
        let print = piece(&clean, uid).id;
        assert!(!clean.can_play(print), "{name}");
        for (i, legal) in allowed.into_iter().enumerate() {
            let mut g = clean.clone();
            g.this_turn.stole = i == 0;
            g.this_turn.trashed_corp = i == 1;
            if i == 2 {
                g.this_turn.successful.push("hq".into());
            }
            g.begin_turn(Corp).unwrap();
            assert_eq!(g.can_play(print), legal, "{name} condition {i}");
        }
    }
    let mut g = table();
    let uid = add(&mut g, "complete_image");
    let print = piece(&g, uid).id;
    g.corp.points = 4;
    g.runner.points = 2;
    g.last_runner.successful.ensure_total(1);
    assert!(!g.can_play(print));
    g.runner.points = 3;
    assert!(g.can_play(print));
    g.last_runner.successful.clear();
    assert!(!g.can_play(print));
}

#[test]
fn zero_one_and_two_tags_have_distinct_play_restrictions() {
    let mut g = table();
    for (name, allowed) in [
        ("hypoxia", [false, true, true]),
        ("trust_operation", [false, true, true]),
        ("unleash", [false, true, true]),
        ("backroom_machinations", [false, true, true]),
        ("shipment_from_vladisibirsk", [false, false, true]),
        ("eye_for_an_eye", [true, false, false]),
        ("privileged_access", [true, false, false]),
    ] {
        let uid = add(&mut g, name);
        for (tags, legal) in allowed.into_iter().enumerate() {
            g.runner.tags = tags as u16;
            assert_eq!(
                g.can_play(piece(&g, uid).id),
                legal,
                "{name} with {tags} tags"
            );
        }
    }
}

#[test]
fn active_lockdown_blocks_all_lockdowns_and_next_strength_ends_when_it_leaves() {
    let mut g = table();
    corp_action(&mut g);
    let ice = rez(&mut g, "palisade", "hq");
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    let lockdowns: Vec<_> = trace7_catalog::prints()
        .filter(|id| id.card().has_subtype("lockdown"))
        .map(|id| add(&mut g, id.name()))
        .collect();
    assert!(!lockdowns.is_empty());
    let check = |g: &Game, allowed: bool| {
        for uid in &lockdowns {
            let print = piece(g, *uid).id;
            assert_eq!(g.can_play(print), allowed, "{}", print.name());
        }
    };
    check(&g, true);
    let before = run::strength(&g, ice).unwrap();
    let next = add(&mut g, "next_activation_command");
    g.apply(offered(&g, next).unwrap()).unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(g.lockdown().unwrap().uid, next);
    assert_eq!(run::strength(&g, ice), Some(before + 2));
    check(&g, false);
    g.trash(next).unwrap();
    play(&mut g, |_, _| None);
    assert!(g.lockdown().is_none());
    assert_eq!(run::strength(&g, ice), Some(before));
    check(&g, true);
}

fn successful_run(g: &mut Game, site: &str) {
    approach(g, site);
    drive(
        g,
        |g| g.run.is_none() && g.phase == Phase::Action,
        |_, _| None,
    );
    assert_eq!(
        g.this_turn.successful.servers().last().map(String::as_str),
        Some(site)
    );
}

#[test]
fn one_successful_central_unlocks_time_bomb_but_deep_dive_needs_all_three() {
    let mut g = table();
    let bomb = add(&mut g, "time_bomb");
    let dive = add(&mut g, "deep_dive");
    let asset = put(&mut g, "nico_campaign", "new");
    let site = remote(&g, asset);
    successful_run(&mut g, &site);
    assert!(offered(&g, bomb).is_none());
    for central in ["hq", "rd", "archives"] {
        assert!(offered(&g, dive).is_none());
        successful_run(&mut g, central);
        assert!(offered(&g, bomb).is_some(), "{central}");
    }
    assert!(offered(&g, dive).is_some());
}

#[test]
fn the_steal_enables_reprise_but_myoshu_needs_a_prior_turn_installation() {
    let mut g = table();
    let reprise = add(&mut g, "reprise");
    let stolen = add(&mut g, "offworld_office");
    assert!(offered(&g, reprise).is_none());
    successful_run(&mut g, "hq");
    assert!(g.runner.scored.iter().any(|p| p.uid == stolen));
    assert!(offered(&g, reprise).is_some());
    corp_action(&mut g);
    let op = add(&mut g, "myoshu");
    for old in [false, true] {
        let office = put(&mut g, "offworld_office", "new");
        if old {
            g.serial += 1;
        }
        g.piece_mut(office).unwrap().advancement = 4;
        g.after_action().unwrap();
        assert!(g.actions().contains(&Action::Score(office)));
        g.apply(Action::Score(office)).unwrap();
        play(&mut g, |_, _| None);
        assert!(g.corp.scored.iter().any(|p| p.uid == office));
        assert_eq!(g.can_play(piece(&g, op).id), old);
    }
}

#[test]
fn isolation_and_rejig_require_different_installed_costs_and_groove_requires_first_action() {
    let mut g = table();
    let isolation = add(&mut g, "isolation");
    let rejig = add(&mut g, "rejig");
    let groove = add(&mut g, "in_the_groove");
    assert!(g.can_play(piece(&g, groove).id));
    g.this_turn.acted = true;
    assert!(!g.can_play(piece(&g, groove).id));
    for name in ["unity", "t400_memory_diamond", "verbal_plasticity"] {
        let uid = put(&mut g, name, "");
        let resource = name == "verbal_plasticity";
        assert_eq!(g.can_play(piece(&g, isolation).id), resource, "{name}");
        assert_eq!(g.can_play(piece(&g, rejig).id), !resource, "{name}");
        g.trash(uid).unwrap();
        play(&mut g, |_, _| None);
    }
}

#[test]
fn restricted_upgrades_offer_only_the_printed_server_classes() {
    let mut g = table();
    corp_action(&mut g);
    let asset = put(&mut g, "nico_campaign", "new");
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    let site = remote(&g, asset);
    for (name, mut expected) in [
        ("flagship", vec!["hq", "rd"]),
        ("the_red_room", vec!["hq", "rd", "archives"]),
        ("tucana", vec![site.as_str(), "new"]),
        ("zato_city_grid", vec![site.as_str(), "new"]),
    ] {
        let uid = add(&mut g, name);
        let mut servers: Vec<_> = g
            .actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Install { uid: u, server, .. } if u == uid => server,
                _ => None,
            })
            .collect();
        servers.sort();
        expected.sort();
        assert_eq!(servers, expected, "{name}");
    }
}

#[test]
fn unaffordable_additional_costs_exclude_steal_and_score_actions() {
    for name in ["sds_drone_deployment", "melies_city_luxury_line"] {
        let mut g = table();
        let agenda = add(&mut g, name);
        g.runner.clicks = 0;
        approach(&mut g, "hq");
        drive(
            &mut g,
            |g| g.run.is_none(),
            |_, a| {
                assert!(
                    !a.contains(&Action::Encounter(run::Choice::Steal)),
                    "{name}"
                );
                None
            },
        );
        assert!(g.corp.hand.iter().any(|p| p.uid == agenda));
        assert_eq!(g.this_turn.successful.servers(), ["hq"]);
    }
    let mut g = table();
    corp_action(&mut g);
    let azef = put(&mut g, "azef_protocol", "new");
    let site = remote(&g, azef);
    g.piece_mut(azef).unwrap().advancement = 3;
    g.after_action().unwrap();
    assert!(!g.actions().contains(&Action::Score(azef)));
    put(&mut g, "palisade", &site);
    g.after_action().unwrap();
    assert!(g.actions().contains(&Action::Score(azef)));
}

#[test]
fn front_company_requires_the_corp_turn_and_plutus_requires_available_additional_costs() {
    let mut g = table();
    let front = put(&mut g, "front_company", "new");
    let can_rez = |g: &Game, uid| g.discounted_rez_cost(piece(g, uid), 0).is_some();
    assert!(!can_rez(&g, front));
    corp_action(&mut g);
    assert!(can_rez(&g, front));
    let plutus = put(&mut g, "plutus", "new");
    g.draw(Corp, 2).unwrap();
    play(&mut g, |_, _| None);
    assert!(!can_rez(&g, plutus));
    g.draw(Corp, 1).unwrap();
    play(&mut g, |_, _| None);
    assert!(can_rez(&g, plutus));
}
