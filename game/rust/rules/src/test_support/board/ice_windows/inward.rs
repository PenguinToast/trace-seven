//! Installations from hosted, archived, copied and granted instructions.
use super::super::{
    identity::{discard, hand},
    roots,
};
use super::*;

#[test]
fn awakening_center_cannot_install_inward_from_a_hosted_bran() {
    let mut b = roots::table();
    let center = roots::live(&mut b, "awakening_center", "new");
    let server = roots::site(&b, center);
    let host = format!("host/{}", b.game.uid(center));
    let bran = roots::install(&mut b, "bran_1_0", &host);
    let wall = hand(&mut b, "ice_wall");
    let barrier = discard(&mut b, "wall_of_static");
    roots::attack(&mut b, center);
    roots::select(&mut b, center, bran);
    roots::finish(&mut b);
    assert!(has(&b.game.corp.discard, bran));
    assert!(b.game.this_turn.successful.is_empty());
    assert!(has(&b.game.corp.hand, wall));
    assert!(has(&b.game.corp.discard, barrier));
    assert!(site(&b, &server).is_empty());
}

fn install_offer(b: &Board, uid: Uid, site: &str) -> Value {
    assert_eq!(b.game.side, Corp);
    let handle = b.game.uid(uid);
    let target = b
        .offers()
        .into_iter()
        .find(|a| a["card"] == handle)
        .unwrap_or_else(|| {
            panic!(
                "missing install offer for {} at {site} in {:?}",
                b.game.piece(uid).unwrap().id.name(),
                b.game.actions()
            )
        });
    assert_eq!(target["fixedServer"], site);
    let runner = view::view(&b.game, Runner, &b.game.actions());
    assert!(runner["actions"].as_array().unwrap().is_empty());
    target
}

#[test]
fn nanisivik_can_install_at_archives_but_cannot_place_ice_inward_from_discard() {
    for print in ["bran_1_0", "bloom", "howler", "minelayer"] {
        let mut b = roots::table();
        let grid = roots::live(&mut b, "nanisivik_grid", "new");
        let ice = discard(&mut b, print);
        let eli = hand(&mut b, "eli_1_0");
        b.game.piece_mut(ice).unwrap().faceup = false;
        roots::attack(&mut b, grid);
        roots::select(&mut b, grid, ice);
        let idx = u16::from(print == "bloom");
        if b.game
            .actions()
            .contains(&Action::CorpChoice(Order::Subroutine(idx)))
        {
            assert_eq!(b.game.prompt.as_ref().unwrap().source, ice);
            pick_action(&mut b, |a| *a == Action::CorpChoice(Order::Subroutine(idx)));
        } else {
            assert_eq!(
                run::live_subroutines(&b.game, b.game.piece(ice).unwrap()).count(),
                1
            );
        }
        if print == "minelayer" {
            proceed(&mut b);
            let target = install_offer(&b, eli, "archives");
            assert_eq!(target["installCost"], 0);
            let mut declined = b.reopen();
            choose(&mut declined, "decline");
            roots::finish(&mut declined);
            assert!(has(&declined.game.corp.hand, eli));
            assert!(site(&declined, "archives").is_empty());
            roots::select(&mut b, ice, eli);
        }
        roots::finish(&mut b);
        assert!(has(&b.game.corp.discard, ice));
        assert!(b.game.piece(ice).unwrap().faceup);
        if print == "minelayer" {
            assert_eq!(site(&b, "archives")[0].uid, eli);
        } else {
            assert!(has(&b.game.corp.hand, eli));
        }
    }
}

#[test]
fn trashing_the_encountered_ice_to_fire_its_arrow_keeps_its_server() {
    let mut b = roots::table();
    let grid = roots::live(&mut b, "zato_city_grid", "new");
    let server = roots::site(&b, grid);
    let ice = roots::live(&mut b, "minelayer", &server);
    let eli = hand(&mut b, "eli_1_0");
    roots::attack(&mut b, grid);
    pick_action(&mut b, |a| *a == Action::CorpChoice(Order::Subroutine(0)));
    choose(&mut b, "yes");
    assert!(has(&b.game.corp.discard, ice));
    install_offer(&b, eli, &server);
    roots::select(&mut b, ice, eli);
    roots::finish(&mut b);
    assert_eq!(site(&b, &server)[0].uid, eli);
    assert!(site(&b, "archives").is_empty());
}

fn names(b: &Board, server: &str) -> Vec<&'static str> {
    site(b, server).iter().map(|p| p.id.name()).collect()
}

#[test]
fn the_same_incoming_ice_does_not_authorize_a_different_site_copy_or_price() {
    for print in ["minelayer", "bran_1_0"] {
        let mut b = attack(json!(print), json!({"rig":["diwan"]}));
        proceed(&mut b);
        let uid = b.game.corp.hand[0].uid;
        let inward = print == "bran_1_0";
        let pick = if inward {
            Action::Encounter(run::Choice::InstallIce(uid))
        } else {
            Action::Select(uid)
        };
        let terms = |b: &Board| {
            assert!(b.game.actions().contains(&pick));
            serde_json::to_vec(&b.game.offer_terms(&pick)).unwrap()
        };
        let initial = terms(&b);
        assert_eq!(terms(&b.reopen()), initial);
        b.game
            .runner_state
            .designated
            .push((b.game.rig[0].uid, "hq".into()));
        assert_eq!(terms(&b) == initial, inward);
        let offer = install_offer(&b, uid, "hq");
        assert_eq!(offer["installCost"], i16::from(!inward));
        b.game.runner_state.designated.clear();
        assert_eq!(terms(&b), initial);
        let ice = b.game.server_mut("hq").unwrap().ice.pop().unwrap();
        b.game.server_mut("rd").unwrap().ice.push(ice);
        assert_ne!(terms(&b), initial);
        let moved = terms(&b);
        b.game.server_mut("rd").unwrap().ice[0].handle += 1;
        assert_ne!(terms(&b), moved);
        let new_source = terms(&b);
        b.game.corp.hand[0].handle += 1;
        assert_ne!(terms(&b), new_source);
    }
}

#[test]
fn wormhole_uses_the_original_defender_while_loki_installs_from_its_own_copy() {
    for print in ["wormhole", "loki"] {
        let mut b = attack(
            json!(print),
            json!({"neighbors":[{"id":"rd","ice":["pup","bran_1_0"]}]}),
        );
        let elsewhere = print == "wormhole";
        if elsewhere {
            copy_row(&mut b, "bran_1_0", 1);
        } else {
            choose(&mut b, "bran_1_0");
        }
        proceed(&mut b);
        let wall = b.game.corp.discard[0].uid;
        let (server, from) = if elsewhere {
            ("rd", site(&b, "rd")[1].uid)
        } else {
            ("hq", site(&b, "hq")[0].uid)
        };
        let target = install_offer(&b, wall, server);
        assert_eq!(target["serverInstall"]["server"], server);
        assert_eq!(target["serverInstall"]["inwardFrom"], b.game.uid(from));
        choose(&mut b, "wall_of_static");
        keep_defenders(&mut b);
        if elsewhere {
            assert_eq!(names(&b, "hq"), [print]);
            assert_eq!(names(&b, "rd"), ["pup", "wall_of_static", "bran_1_0"]);
        } else {
            assert_eq!(names(&b, "hq"), ["wall_of_static", print]);
            assert_eq!(names(&b, "rd"), ["pup", "bran_1_0"]);
        }
        assert_eq!(b.game.corp.credits, 16);
    }
}

#[test]
fn loki_reinstalled_by_a_borrowed_howler_starts_with_its_printed_row() {
    let mut b = attack(
        json!("loki"),
        json!({"neighbors":[{"id":"rd","ice":["howler"]}],"corp":{"discard":["loki"]}}),
    );
    let first = site(&b, "hq")[0].uid;
    let second = b.game.corp.discard[0].uid;
    let donor = site(&b, "rd")[0].uid;
    // Rezzing each incoming unique copy trashes its predecessor. The
    // second install brings the original physical copy back from Archives.
    for (source, target) in [(first, second), (second, first)] {
        choose(&mut b, "howler");
        assert!(b.game.ice_has_type(b.game.piece(source).unwrap(), "trap"));
        pick_action(&mut b, |a| {
            *a == Action::Encounter(run::Choice::InstallIce(target))
        });
        keep_defenders(&mut b);
        assert!(has(&b.game.corp.discard, source));
        let card = &site(&b, "hq")[0];
        assert_eq!(card.uid, target);
        assert!(card.rezzed && !b.game.ice_has_type(card, "trap"));
        assert_eq!(run::live_subroutines(&b.game, card).count(), 1);
        assert_eq!(run::displayed_subroutines(&b.game, card).count(), 1);
        for _ in 0..8 {
            if b.game.actions().contains(&Action::Select(donor)) {
                break;
            }
            b.kind("continue");
        }
    }
    choose(&mut b, "howler");
    assert_eq!(b.game.run.as_ref().unwrap().subs.len(), 2);
}

#[test]
fn either_stop_on_bran_ends_the_run_without_installing() {
    for row in [2, 3] {
        let mut b = attack(
            json!("wormhole"),
            json!({"neighbors":[{"id":"rd","ice":["bran_1_0"]}]}),
        );
        copy_row(&mut b, "bran_1_0", row);
        keep_defenders(&mut b);
        assert!(b.game.run.is_none());
        assert_eq!(names(&b, "rd"), ["bran_1_0"]);
    }
}
