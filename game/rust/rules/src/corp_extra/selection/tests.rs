use super::*;
use crate::{
    id,
    test_support::{install, restore, table},
    view::view,
};

#[test]
fn approach_resolves_trash_before_the_private_swap_and_returns_to_the_origin_pile() {
    let mut g = table();
    let upgrade = install(&mut g, "mitra_aman");
    let inner = install(&mut g, "palisade");
    let outer = install(&mut g, "palisade");
    g.corp.hand[0].id = id("whitespace").unwrap();
    let hq = g.corp.hand[0].uid;
    let mut ice = g.corp.deck.pop().unwrap();
    ice.id = id("diviner").unwrap();
    let archives = ice.uid;
    g.corp.discard.push(ice);
    let credits = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
    let mut decline = g.clone();
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.corp.credits, credits);
    assert!(decline.piece(upgrade).unwrap().rezzed);
    assert_eq!(approached(&decline), Some(outer));
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.corp.credits, credits + 3);
    assert_eq!(g.corp.discard.last().unwrap().uid, upgrade);
    assert_eq!(
        g.actions(),
        [
            Action::Select(hq),
            Action::Select(archives),
            Action::Answer(false)
        ]
    );
    assert_eq!(
        view(&g, Corp, &g.actions())["promptMessage"]["args"]["0"]["args"]["0"],
        "Palisade"
    );
    let opponent = view(&g, Runner, &[]);
    assert_eq!(opponent["reaction"]["source"], "mitra_aman");
    assert!(opponent["pickHintMessage"].is_null());
    assert!(opponent["promptMessage"].is_null());
    for next in [hq, archives] {
        let mut swapped = g.clone();
        swapped.apply(Action::Select(next)).unwrap();
        assert_eq!(swapped.side, Runner);
        assert_eq!(approached(&swapped), Some(next));
        assert_eq!(swapped.server("hq").unwrap().ice[0].uid, inner);
        assert_eq!(swapped.this_turn.installed_hq, next == hq);
        let pile = if next == hq {
            &swapped.corp.hand
        } else {
            &swapped.corp.discard
        };
        assert_eq!(pile.last().unwrap().uid, outer);
        assert!(!swapped.piece(next).unwrap().rezzed);
        assert_eq!(swapped.corp.credits, credits + 3);
    }
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(approached(&g), Some(outer));
    assert_eq!(g.corp.credits, credits + 3);
}

#[test]
fn a_suspended_approach_only_follows_the_swap_while_it_still_holds_the_slot() {
    let mut g = table();
    let inner = install(&mut g, "bandwidth");
    let outer = install(&mut g, "palisade");
    g.corp.hand[0].id = id("tithe").unwrap();
    let incoming = g.corp.hand[0].uid;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(approached(&g), Some(outer));
    run::encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    swap(&mut g, outer, outer, incoming).unwrap();
    g.settle().unwrap();
    for destination in [None, Some("hq"), Some("rd")] {
        let mut branch = g.clone();
        if let Some(server) = destination {
            branch.return_to_hand(incoming).unwrap();
            branch.install_corp(incoming, server.into(), 0).unwrap();
            if branch.phase == crate::Phase::Replace {
                branch.apply(Action::Answer(false)).unwrap();
            }
            branch.settle().unwrap();
            assert_eq!(
                branch.server(server).unwrap().ice.last().unwrap().uid,
                incoming
            );
        }
        let mut branch = restore(&branch);
        assert_eq!(branch.run.as_ref().unwrap().ice, Some(inner));
        branch.apply(Action::Continue).unwrap();
        branch.apply(Action::Continue).unwrap();
        let run = branch.run.as_ref().unwrap();
        assert_eq!((run.position, run.passed), (2, 0));
        assert_eq!(branch.runner.tags, 1);
        assert!(run.replacement_ice.is_none());
        if destination.is_none() {
            assert_eq!(approached(&branch), Some(incoming));
        } else {
            assert_eq!((run.phase, run.ice), (Window::DisplacedApproach, None));
        }
    }
}

#[test]
fn replacing_the_outer_slot_during_a_forced_encounter_displaces_only_the_outer_ice() {
    let mut g = table();
    let inner = install(&mut g, "bandwidth");
    let outer = install(&mut g, "palisade");
    g.corp.hand[0].id = id("tithe").unwrap();
    let incoming = g.corp.hand[0].uid;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..4 {
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.run.as_ref().unwrap().phase, Window::EncounterIce);
    run::encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    // Isolate the swap from any optional follow-up on the granting card.
    swap(&mut g, outer, outer, incoming).unwrap();
    g.settle().unwrap();
    for mut branch in [restore(&g), g] {
        let run = branch.run.as_ref().unwrap();
        assert_eq!((run.ice, run.position), (Some(inner), 2));
        assert!(run.replacement_in_place(&branch).is_none());
        branch.apply(Action::Continue).unwrap();
        branch.apply(Action::Continue).unwrap();
        let run = branch.run.as_ref().unwrap();
        assert_eq!(
            (run.phase, run.ice, run.passed),
            (Window::Displaced, None, 0)
        );
        assert_eq!(run.replacement_in_place(&branch).unwrap().uid, incoming);
        assert!(run.subs.is_empty());
    }
}

#[test]
fn smart_approach_does_not_commit_an_early_answer_until_both_players_pass() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let upgrade = install(&mut g, "mitra_aman");
    let ice = install(&mut g, "palisade");
    let credits = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(run::early(&g), Some(upgrade));
    assert_eq!(
        view(&g, Corp, &g.actions())["earlyChoice"]["id"],
        "mitra_aman"
    );
    assert!(view(&g, Runner, &[])["earlyChoice"].is_null());
    g.passed = false;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.credits, credits);
    assert!(g.piece(upgrade).unwrap().rezzed);
    let mut g = restore(&g);
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.corp.credits, credits + 3);
    assert_eq!(approached(&g), Some(ice));
    assert!(g.prompt.is_none());
}

#[test]
fn yagi_uda_cannot_replace_a_hosted_bioroid_with_an_ordinary_ice() {
    for protecting in [false, true] {
        let mut g = table();
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id("project_yagi_uda").unwrap();
        agenda.agenda = 1;
        let source = agenda.uid;
        g.corp.scored.push(agenda);
        let host = install(&mut g, "awakening_center");
        let mut child = g.corp.deck.pop().unwrap();
        child.id = id("eli_1_0").unwrap();
        child.host = Some(host);
        let eli = child.uid;
        g.server_mut("hq").unwrap().root.push(child);
        let enigma = protecting.then(|| install(&mut g, "enigma"));
        g.corp.hand[0].id = id("ice_wall").unwrap();
        let wall = g.corp.hand[0].uid;
        let activate = Action::Ability {
            uid: source,
            index: 0,
        };
        g.apply(Action::Run("hq".into())).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.side, Corp);
        let mut g = restore(&g);
        assert_eq!(g.actions().contains(&activate), protecting);
        let Some(enigma) = enigma else {
            assert!(g.apply(activate).is_err());
            assert_eq!(g.piece(source).unwrap().agenda, 1);
            continue;
        };
        g.apply(activate).unwrap();
        assert_eq!(g.actions(), [Action::Select(enigma)]);
        assert!(g.apply(Action::Select(eli)).is_err());
        // Prior writers could suspend after the illegal first half. An
        // untrusted pick must not choose another pair on the Corp's behalf.
        for remaining in [true, false] {
            let mut old = g.clone();
            old.prompt.as_mut().unwrap().effect = rule(SwapIn(eli));
            if !remaining {
                let ice = old.server_mut("hq").unwrap().ice.pop().unwrap();
                old.corp.hand.push(ice);
            }
            let mut saved: Game =
                serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
            saved
                .bind("production-rules", [&g.formats[0], &g.formats[1]])
                .unwrap();
            let saved = restore(&saved);
            assert_eq!(saved.piece(source).unwrap().agenda, 0);
            assert_eq!(saved.piece(eli).unwrap().host, Some(host));
            assert!(saved.corp.hand.iter().any(|p| p.uid == wall));
            if remaining {
                assert_eq!(saved.actions(), [Action::Select(enigma)]);
            } else {
                assert!(saved.prompt.is_none());
                assert!(!saved.actions().is_empty());
            }
        }
        let mut g = restore(&g);
        g.apply(Action::Select(enigma)).unwrap();
        assert_eq!(g.actions(), [Action::Select(wall)]);
        g.apply(Action::Select(wall)).unwrap();
        let g = restore(&g);
        let hq = g.server("hq").unwrap();
        assert_eq!(hq.ice[0].uid, wall);
        assert_eq!(hq.root_slots().map(|p| p.uid).collect::<Vec<_>>(), [host]);
        assert_eq!(g.piece(eli).unwrap().host, Some(host));
        assert_eq!(g.piece(source).unwrap().agenda, 0);
    }
}

#[test]
fn yagi_uda_preserves_the_host_and_offers_the_exit_once() {
    let mut g = table();
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("project_yagi_uda").unwrap();
    agenda.agenda = 1;
    let source = agenda.uid;
    g.corp.scored.push(agenda);
    let center = install(&mut g, "awakening_center");
    let old = crate::test_support::hosted_ice(&mut g, center, "eli_1_0", false);
    g.corp.hand[0].id = id("viktor_1_0").unwrap();
    g.corp.hand[1].id = id("ice_wall").unwrap();
    let next = g.corp.hand[0].uid;
    let credits = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.actions(), [Action::Select(old)]);
    g.apply(Action::Select(old)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(next)]);
    assert!(view(&g, Runner, &[])["pickHintMessage"].is_null());
    g.apply(Action::Select(next)).unwrap();
    let g = restore(&g);
    assert_eq!(g.side, Runner);
    assert_eq!(g.corp.credits, credits);
    assert_eq!(g.piece(source).unwrap().agenda, 0);
    assert_eq!(g.piece(next).unwrap().host, Some(center));
    assert!(!g.piece(next).unwrap().rezzed);
    assert!(g.corp.hand.iter().any(|p| p.uid == old && p.host.is_none()));
    assert!(g.server("hq").unwrap().ice.is_empty());
    assert!(g.server("hq").unwrap().in_root(next));
    for exit in [false, true] {
        let mut branch = restore(&g);
        branch.apply(Action::Answer(exit)).unwrap();
        assert_eq!(branch.run.is_none(), exit);
        assert_eq!(branch.piece(source).unwrap().agenda, 0);
        assert!(branch.apply(Action::Answer(exit)).is_err());
    }
}

#[test]
fn daruma_and_advancement_instructions_distinguish_the_root_from_its_protection() {
    let mut g = table();
    let center = install(&mut g, "awakening_center");
    let first = crate::test_support::hosted_ice(&mut g, center, "eli_1_0", true);
    let other = install(&mut g, "awakening_center");
    let mut remote = Server::new("remote1".into());
    remote
        .root
        .push(g.server_mut("hq").unwrap().root.pop().unwrap());
    g.servers.push(remote);
    let second = crate::test_support::hosted_ice(&mut g, other, "viktor_1_0", true);
    let wall = install(&mut g, "ice_wall");
    g.corp.hand[0].id = id("eli_1_0").unwrap();
    g.apply(Action::Run("hq".into())).unwrap();
    // The other server's hosted ice is in its root. Daruma's HQ
    // alternative expressly allows only agendas, assets and upgrades.
    assert_eq!(
        root_replacements(&g, first)
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [second]
    );
    let mut roots = Vec::new();
    options(&g, center, AdvanceRoot, &mut roots);
    assert_eq!(roots, [Action::Select(center), Action::Select(first)]);
    let mut defending = Vec::new();
    options(&g, center, AdvanceProtectingIce, &mut defending);
    assert_eq!(defending, [Action::Select(wall)]);
}

#[test]
fn replacement_restores_the_physical_slot_and_keeps_the_hq_hint_private() {
    let mut g = table();
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("project_yagi_uda").unwrap();
    agenda.agenda = 1;
    let uid = agenda.uid;
    g.corp.scored.push(agenda);
    install(&mut g, "malapert_data_vault");
    let old = install(&mut g, "spin_doctor");
    g.piece_mut(old).unwrap().rezzed = false;
    g.ensure_server("remote6").unwrap();
    let root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
    g.server_mut("remote6").unwrap().root = root;
    g.corp.hand[0].id = id("regolith_mining_license").unwrap();
    let next = g.corp.hand[0].uid;
    g.apply(Action::Run("remote6".into())).unwrap();
    for _ in 0..8 {
        if g.actions().contains(&Action::Ability { uid, index: 0 }) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    g.apply(Action::Select(old)).unwrap();
    let mut g = restore(&g);
    assert_eq!(
        view(&g, Corp, &g.actions())["pickHintMessage"]["args"]["0"]["args"]["0"],
        "Spin Doctor"
    );
    assert!(view(&g, Runner, &[])["pickHintMessage"].is_null());
    g.apply(Action::Select(next)).unwrap();
    assert_eq!(g.server("remote6").unwrap().root[1].uid, next);
    let mut restored = restore(&g);
    // A later redirect cannot change where the swap took place.
    restored.run.as_mut().unwrap().server = "rd".into();
    let prompt = "Corp replaced {0} in {1}. Jack out?";
    assert_eq!(
        view(&restored, Runner, &restored.actions())["promptMessage"]["key"],
        prompt
    );
    restored.apply(Action::Answer(false)).unwrap();
    assert!(restored.run.is_some());

    g.apply(Action::Answer(true)).unwrap();
    assert!(g.run.is_none());
}
