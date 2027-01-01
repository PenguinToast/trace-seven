//! Ganked! encounters the same HQ ice in both cases. Only a breach
//! belonging to the attack can spend Shred's first stop opportunity.
use super::*;

#[test]
fn a_borrowed_stop_prices_the_attacked_root_and_ends_or_returns_to_that_attack() {
    for reopen in [false, true] {
        for pay in [false, true] {
            let mut g = table();
            let wall = install(&mut g, "ice_wall");
            let remote = roots::remote(
                &mut g,
                "remote1",
                &[("offworld_office", false), ("kitsune", true)],
            );
            g.corp.hand[0].id = id("ganked").unwrap();
            let trap = g.corp.hand[0].uid;
            let hq = g.corp.hand.len();
            let shred = launch(&mut g, reopen);
            let parent = RunOwner::current(&g).unwrap();
            let mut selected = Vec::new();
            let mut questions = 0;
            for _ in 0..64 {
                if g.run.is_none() {
                    break;
                }
                let menu = g.actions();
                let action = if g.prompt.is_some_and(|p| p.source == shred) {
                    questions += 1;
                    assert_eq!(g.side, Corp);
                    let access = active(&g).unwrap();
                    assert_eq!(access.server, "hq");
                    assert_eq!(access.ice, Some(wall));
                    assert_ne!(access.owner, parent);
                    assert_eq!(g.active_run().unwrap().owner, parent);
                    assert!(menu.contains(&Action::Answer(true)));
                    assert!(menu.contains(&Action::Answer(false)));
                    Action::Answer(pay)
                } else if let Some(uid) = [trap, wall]
                    .into_iter()
                    .find(|&uid| menu.contains(&Action::Select(uid)))
                {
                    selected.push(uid);
                    Action::Select(uid)
                } else if menu.contains(&Encounter(Choice::Steal)) {
                    assert!(!pay);
                    assert_eq!(RunOwner::current(&g), Some(parent));
                    assert_eq!(g.accessed_card(), Some(remote[0]));
                    Encounter(Choice::Steal)
                } else {
                    Continue
                };
                step(&mut g, action, reopen);
            }
            assert_eq!(selected, [trap, wall]);
            assert_eq!(questions, 1);
            assert!(g.run.is_none());
            assert_eq!(g.this_turn.ran.servers(), ["remote1"]);
            // HQ has no root cards. Shred charges for the remote's agenda
            // in addition to Ganked! trashing itself from HQ.
            assert_eq!(g.corp.hand.len(), hq - 1 - usize::from(pay));
            assert!(g.corp.discard.iter().any(|p| p.uid == trap));
            assert!(g.corp.discard.iter().any(|p| p.uid == remote[1]));
            assert_eq!(g.this_turn.successful.len(), usize::from(!pay));
            assert_eq!(g.runner.points, if pay { 0 } else { 2 });
            assert_eq!(g.runner.scored.iter().any(|p| p.uid == remote[0]), !pay);
        }
    }
}

#[test]
fn a_standalone_stop_leaves_the_parked_attack_its_first_stop() {
    let mut g = table();
    let wall = install(&mut g, "ice_wall");
    roots::remote(
        &mut g,
        "remote1",
        &[("offworld_office", false), ("ice_wall", true)],
    );
    g.corp.hand.truncate(1);
    g.corp.hand[0].id = id("ganked").unwrap();
    let shred = launch(&mut g, true);
    let parent = RunOwner::current(&g).unwrap();
    breach_server(&mut g, trace7_cards::Central::Hq, true).unwrap();
    g.settle().unwrap();
    let mut chosen = false;
    for _ in 0..32 {
        if RunOwner::current(&g) == Some(parent) {
            break;
        }
        assert!(g.active_run().is_none());
        assert!(!g.prompt.is_some_and(|p| p.source == shred));
        let action = if g.actions().contains(&Action::Select(wall)) {
            assert!(!chosen);
            chosen = true;
            Action::Select(wall)
        } else {
            Continue
        };
        step(&mut g, action, true);
    }
    assert!(chosen);
    assert_eq!(RunOwner::current(&g), Some(parent));
    assert!(!g.active_run().unwrap().run_effects().stopped_once);
    // With no cards left in HQ the Corp cannot pay for the actual stop.
    assert!(g.corp.hand.is_empty());
    pass(&mut g, Window::Access);
    assert_eq!(g.this_turn.successful.servers(), ["remote1"]);
    step(&mut g, Encounter(Choice::Steal), true);
    assert_eq!(g.runner.points, 2);
}

fn launch(g: &mut Game, reopen: bool) -> Uid {
    g.runner.hand[0].id = id("shred").unwrap();
    let event = g.runner.hand[0].uid;
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid, .. } if *uid == event))
        .unwrap();
    step(g, play, reopen);
    step(
        g,
        Action::Runner(runner::Choice::Run("remote1".into())),
        reopen,
    );
    event
}
