//! Counterfactual answers in tests/recovery/continuation.mjs::verifyLine.
//! Each alternative starts at the same authenticated parent and persists
//! every intermediate answer independently of its siblings.
use super::*;
use trace7_rules::Occurrence;

pub(super) fn check(
    game: &ManualMatch,
    seed: &str,
    line: &str,
    frame: &Frame,
    command: &Value,
) -> usize {
    let g = game.trusted_game();
    let fork = |from: &ManualMatch, parent: &Frame, pick: Value| {
        let mut next = from.clone();
        choose(&mut next, &pick, line);
        let contests = next
            .trusted_game()
            .activity()
            .events
            .iter()
            .filter(|e| {
                matches!(
                    (&e.fact, line),
                    (Occurrence::Trace(_), "trace") | (Occurrence::Psi(_), "psi")
                )
            })
            .count();
        let (next, frame) = reload(&next, seed, line, parent.step() + 1, Some(parent));
        (next, frame, contests)
    };
    match line {
        "trace" | "psi" if g.funding.is_some() => {
            assert!(game.view(Side::Runner).unwrap()["funding"].is_object());
            assert!(game.view(Side::Corp).unwrap()["funding"].is_null());
            for amount in [0, 1] {
                let (next, _, contests) = fork(game, frame, json!({"kind":"choice","mode":amount}));
                let h = next.trusted_game();
                assert_eq!(h.corp.credits, g.corp.credits);
                assert_eq!(h.runner.credits, 3 + amount);
                assert_eq!(h.run.as_ref().unwrap().credits, 1 - amount);
                assert!(h.funding.is_none());
                assert_eq!(contests, 1);
            }
            2
        }
        "tributary" if command["pickPurpose"] == "draw" => {
            for draw in [true, false] {
                let (offer, base, _) = fork(game, frame, json!({"answer":draw}));
                let n = usize::from(draw);
                assert_eq!(offer.trusted_game().corp.deck.len(), g.corp.deck.len() - n);
                assert_eq!(offer.trusted_game().corp.hand.len(), g.corp.hand.len() + n);
                let (movement, base, _) = fork(&offer, &base, json!({"mode":"decline"}));
                let (done, _, _) = fork(&movement, &base, json!({"kind":"jack-out"}));
                let h = done.trusted_game();
                assert!(h.run.is_none());
                assert_eq!(h.phase_name(), "action");
                assert_eq!(
                    h.servers
                        .iter()
                        .map(|s| s.ice.len() + s.root.len())
                        .sum::<usize>(),
                    1
                );
                assert_eq!(h.corp.deck.len(), g.corp.deck.len() - n);
            }
            2
        }
        "tyr" if command["pickPurpose"] == "trash" => {
            assert_eq!(g.rig.len(), 2);
            for p in &g.rig {
                let mut stale = game.clone();
                assert!(stale.apply(Side::Corp, stale.revision() - 1, 0).is_err());
                let (next, _, _) = fork(&stale, frame, json!({"kind":"select","card":g.handle(p)}));
                let h = next.trusted_game();
                assert_eq!(h.corp.credits, g.corp.credits + 3);
                assert_eq!(h.rig.len(), 1);
                assert!(
                    g.rig
                        .iter()
                        .any(|q| q.uid != p.uid && q.uid == h.rig[0].uid)
                );
                assert!(h.run.is_none());
                assert_eq!(h.phase_name(), "action");
            }
            2
        }
        "smc" if g.funding.as_ref().is_some_and(|f| f.assigned.len() == 1) => {
            let discarded = |state: &Game| {
                state
                    .runner
                    .discard
                    .iter()
                    .filter(|p| p.id.name() == "self_modifying_code")
                    .count()
            };
            for amount in [0, 1] {
                let (search, base, _) = fork(game, frame, json!({"mode":amount}));
                let state = search.trusted_game();
                assert_eq!(state.runner.credits, 2 + amount);
                assert_eq!(
                    state.rig.iter().map(|p| p.credits).collect::<Vec<_>>(),
                    [0, 1 - amount]
                );
                assert_eq!(discarded(state), 1);
                for select in [false, true] {
                    let pick = if select {
                        // Use the exact copy chosen by the frozen full line.
                        let next = &CHOICES[line]["lines"].as_array().unwrap().last().unwrap()[2];
                        assert_eq!(next["id"], "mantle");
                        next.clone()
                    } else {
                        json!({"mode":"decline"})
                    };
                    let (result, _, _) = fork(&search, &base, pick);
                    let h = result.trusted_game();
                    assert_eq!(h.phase_name(), "action");
                    assert_eq!(h.rig.len(), 2 + usize::from(select));
                    assert_eq!(h.runner.credits, 2 + amount - i16::from(select));
                    assert_eq!(discarded(h), 1);
                }
            }
            4
        }
        _ => 0,
    }
}
