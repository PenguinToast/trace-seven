use super::super::ice_rows::{encounter, fire};
use super::*;
use crate::corp_extra::orders::Choice as Order;

fn corp(g: &mut Game) {
    g.side = Corp;
    g.active = Corp;
    g.phase = Phase::Action;
    g.corp.clicks = 5;
}

fn sites(g: &Game, uid: Uid) -> Vec<String> {
    g.actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Install {
                uid: card, server, ..
            } if card == uid => server,
            _ => None,
        })
        .collect()
}

fn install(g: &mut Game, target: Uid, dest: &str) {
    select(
        g,
        |a| matches!(a,Action::Install{uid,server:Some(server),..} if *uid==target&&server==dest),
    )
}

// installLocations:37,65
#[test]
fn ice_protecting_another_server_cannot_be_hosted_on_either_server() {
    for print in ["bloom", "tributary", "ablative_barrier"] {
        let mut g = table();
        let host = rez(&mut g, "awakening_center", "rd");
        if print != "bloom" {
            rez(&mut g, "awakening_center", "hq");
        }
        let ice = if print == "ablative_barrier" {
            put(&mut g, print, "hq")
        } else {
            rez(&mut g, print, "hq")
        };
        let target = add(&mut g, "viktor_1_0");
        assert!(
            g.install_destinations(piece(&g, target))
                .any(|(site, _)| g.install_host(&site).is_some_and(|(p, _)| p.uid == host))
        );
        g.runner.points = 3;
        if print == "ablative_barrier" {
            approach(&mut g, "hq");
            until(&mut g, Window::ApproachIce);
            g.rez(ice, 0).unwrap();
            g.settle().unwrap();
        } else {
            encounter(&mut g, ice);
            fire(&mut g, ice, 0);
        }
        for _ in 0..3 {
            if !g.actions().contains(&Action::Answer(true)) {
                break;
            }
            g.apply(Action::Answer(true)).unwrap();
        }
        assert!(
            g.actions().contains(&Action::Select(target)),
            "{print}: {:?}",
            g.actions()
        );
        select(&mut g, |a| *a == Action::Select(target));
        let mut resumed = restore(&g);
        assert_eq!(board(&resumed, Corp)["actions"], board(&g, Corp)["actions"]);
        assert_eq!(
            sites(&resumed, target),
            ["rd", "archives", "new"],
            "{print}"
        );
        install(&mut resumed, target, "rd");
        assert_eq!(resumed.server("rd").unwrap().ice[0].uid, target);
    }
}

// installLocations:85
#[test]
fn a_legal_host_does_not_duplicate_positions_on_the_same_server() {
    let mut g = table();
    rez(&mut g, "awakening_center", "rd");
    let card = add(&mut g, "viktor_1_0");
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("timely_public_release").unwrap();
    agenda.faceup = true;
    agenda.agenda = 1;
    let source = agenda.uid;
    g.corp.scored.push(agenda);
    corp(&mut g);
    g.phase = Phase::Response;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Select(card)).unwrap();
    let slots = g
        .actions()
        .into_iter()
        .filter(|a| matches!(a,Action::CorpChoice(Order::IceSlot{server,..}) if server=="rd"))
        .collect::<Vec<_>>();
    assert_eq!(slots.len(), 1);
    g.apply(slots[0].clone()).unwrap();
    assert!(g.server("rd").unwrap().ice.iter().any(|p| p.uid == card));
}

// installLocations:97
#[test]
fn a_remote_root_requirement_keeps_new_remotes_but_excludes_hosts() {
    for print in ["peer_review", "kakurenbo", "digital_rights_management"] {
        let mut g = table();
        rez(&mut g, "full_immersion_recstudio", "new");
        corp(&mut g);
        let target = add(&mut g, "hostile_takeover");
        if print == "kakurenbo" {
            let mut archived = g.corp.hand.remove(0);
            archived.faceup = true;
            g.corp.discard.push(archived);
        }
        let source = add(&mut g, print);
        select(&mut g, |a| matches!(a,Action::Play{uid,..} if *uid==source));
        drive(
            &mut g,
            |g| !sites(g, target).is_empty(),
            |_, a| a.iter().find(|x| **x == Action::Select(target)).cloned(),
        );
        let options = sites(&g, target);
        assert!(options.contains(&"new".to_string()));
        assert!(
            options
                .iter()
                .all(|k| k == "new" || k.starts_with("remote")),
            "{print}: {options:?}"
        );
        install(&mut g, target, "new");
        assert!(
            g.servers
                .iter()
                .any(|s| s.root.iter().any(|p| p.uid == target)),
            "{print}"
        );
    }
}
