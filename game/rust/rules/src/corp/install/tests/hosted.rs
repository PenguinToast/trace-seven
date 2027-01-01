//! A host has a server. Its guests do not occupy that server's slots.
use super::*;
use crate::{Server, Side::Runner, corp_extra::orders::Choice::Mode};
use trace7_cards::orders::modes::ModeId;

fn remote(g: &mut Game, roots: &[&str]) {
    let mut site = Server::new(format!("remote{}", g.next_remote));
    g.next_remote += 1;
    for print in roots {
        install(g, print);
        site.root
            .push(g.server_mut("hq").unwrap().root.pop().unwrap());
    }
    g.servers.push(site);
}

fn place(g: &mut Game, card: Uid, dest: &str) {
    g.apply(at(g, card, dest).unwrap()).unwrap();
    if g.phase == Phase::Replace {
        g.apply(Action::Answer(false)).unwrap();
    }
}

fn host(g: &mut Game, print: &str) -> Uid {
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    let parent = &g.server("remote1").unwrap().root[0];
    let uid = parent.uid;
    let dest = format!("host/{}", g.handle(parent));
    let card = incoming(g, print);
    place(g, card, &dest);
    assert_eq!(g.piece(card).unwrap().host, Some(uid));
    assert!(g.corp_installed_this_turn() && g.this_turn.installed_hq);
    assert!(g.this_turn.installed_roots.is_empty());
    assert_eq!(g.phase, Phase::Response);
    assert!(g.actions().contains(&Action::Continue), "{:?}", g.actions());
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.phase, Phase::Action);
    card
}

#[test]
fn the_first_hosted_install_consumes_only_the_general_reward() {
    for print in ["worlds_plaza", "full_immersion_recstudio"] {
        let mut g = table();
        g.corp.identity.id = id("haas_bioroid_engineering_the_future").unwrap();
        remote(&mut g, &[print, "tranquility_home_grid"]);
        install(&mut g, "lago_paranoa_shelter");
        let pool = g.corp.credits;
        host(&mut g, "pad_campaign");
        assert_eq!(g.corp.credits, pool + 1);
        for mut branch in [g.clone(), restore(&g)] {
            let upgrade = incoming(&mut branch, "mavirus");
            place(&mut branch, upgrade, "remote1");
            assert_eq!(branch.this_turn.installed_roots, ["remote1"]);
            assert_eq!(branch.side, Corp);
            branch
                .apply(Action::CorpChoice(Mode(ModeId::Gain)))
                .unwrap();
            assert_eq!(branch.corp.credits, pool + 3);
            assert_eq!(branch.side, Runner);
            for draw in [false, true] {
                let mut end = restore(&branch);
                end.apply(Action::Answer(draw)).unwrap();
                assert_eq!(
                    end.runner.discard.len(),
                    g.runner.discard.len() + usize::from(draw)
                );
                assert_eq!(
                    end.runner.hand.len(),
                    g.runner.hand.len() + usize::from(draw)
                );
                assert_eq!(end.corp.credits, pool + 3);
            }
        }
    }
}

#[test]
fn only_a_direct_install_consumes_a_teias_first_remote_install() {
    for (parent, guest, next) in [
        ("worlds_plaza", "pad_campaign", "mavirus"),
        ("awakening_center", "eli_1_0", "architect"),
    ] {
        let mut g = table();
        g.corp.identity.id = id("a_teia_ip_recovery").unwrap();
        remote(&mut g, &[parent]);
        remote(&mut g, &["estelle_moon"]);
        let moon = g.server("remote2").unwrap().root[0].uid;
        let follow = g.corp.hand[2].uid;
        g.corp.hand[2].id = id("ice_wall").unwrap();
        host(&mut g, guest);
        assert_eq!(g.piece(moon).unwrap().power, 0);
        assert_ne!(g.corp.identity.used, Some(g.serial));
        for mut branch in [g.clone(), restore(&g)] {
            let direct = incoming(&mut branch, next);
            place(&mut branch, direct, "remote1");
            assert_eq!(branch.corp.identity.used, Some(g.serial));
            if next == "mavirus" {
                let order = branch.trigger_order();
                assert_eq!(order.len(), 2);
                assert!(order.contains(&branch.corp.identity.uid) && order.contains(&moon));
                branch.apply(Action::Select(moon)).unwrap();
            }
            let pick = Action::Select(follow);
            assert_eq!(branch.fixed_install(&pick), Some((follow, "remote2", 0)));
            let mut resumed = restore(&branch);
            resumed.apply(Action::Answer(false)).unwrap();
            assert_eq!(
                resumed.piece(moon).unwrap().power,
                i16::from(next == "mavirus")
            );
            assert!(resumed.corp.hand.iter().any(|p| p.uid == follow));
        }
    }
}

#[test]
fn only_protecting_ice_can_rez_at_amazons_discount() {
    let mut g = table();
    remote(&mut g, &["awakening_center", "amazon_industrial_zone"]);
    let guest = host(&mut g, "eli_1_0");
    assert!(g.this_turn.installed_ice);
    assert!(!g.piece(guest).unwrap().rezzed);
    let direct = incoming(&mut g, "architect");
    place(&mut g, direct, "remote1");
    let pool = g.corp.credits;
    for accept in [true, false] {
        let mut branch = restore(&g);
        branch.apply(Action::Answer(accept)).unwrap();
        assert!(!branch.piece(guest).unwrap().rezzed);
        assert_eq!(branch.piece(direct).unwrap().rezzed, accept);
        assert_eq!(branch.corp.credits, pool - i16::from(accept));
    }
}

#[test]
fn an_install_from_archives_lasts_as_a_fact_after_the_hosted_card_leaves() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    g.corp.identity.id = id("haas_bioroid_engineering_the_future").unwrap();
    remote(&mut g, &["full_immersion_recstudio"]);
    let dest = format!("host/{}", g.handle(&g.server("remote1").unwrap().root[0]));
    let mut pad = g.corp.deck.pop().unwrap();
    pad.id = id("pad_campaign").unwrap();
    let guest = pad.uid;
    g.corp.discard.push(pad);
    let op = incoming(&mut g, "interns");
    let pool = g.corp.credits;
    g.apply(Action::Play { uid: op, cost: 0 }).unwrap();
    g.apply(Action::Select(guest)).unwrap();
    place(&mut g, guest, &dest);
    assert_eq!(g.corp.credits, pool + 1);
    // Isolate losing the child before a second installation.
    g.trash(guest).unwrap();
    g.settle().unwrap();
    for mut branch in [g.clone(), restore(&g)] {
        assert!(!branch.this_turn.installed_hq && !branch.this_turn.installed_ice);
        assert!(branch.this_turn.installed_roots.is_empty());
        assert!(branch.observe(Corp, &[]).unwrap().corp.installed_any);
        branch.apply(Action::Continue).unwrap();
        assert!(!branch.observe(Runner, &[]).unwrap().corp.installed_any);
        branch.apply(Action::Continue).unwrap();
        let upgrade = incoming(&mut branch, "mavirus");
        place(&mut branch, upgrade, "remote1");
        assert_eq!(branch.corp.credits, pool + 1);
    }
}
