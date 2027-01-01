//! A cost is not affordable if a mandatory prevention effect would forbid
//! paying it. Check both the forecast on Archives and the actual access.
use super::*;
use crate::tests::pilot::Pilot;
use trace7_rules::{Action, Phase, Side::Runner, id};

#[test]
fn a_mandatory_shield_blocks_the_obokata_steal_even_with_five_cards() {
    let mut p = Pilot::rig(Runner);
    p.game.corp.identity.id = id("jinteki_potential_unleashed").unwrap();
    let mut prize = p.game.corp.deck.remove(0);
    prize.id = id("obokata_protocol").unwrap();
    prize.faceup = true;
    let target = prize.uid;
    p.opponent.insert(prize.id, 1);
    p.game.corp.discard.push(prize);
    p.game.runner.hand.extend(p.game.runner.deck.drain(..5));
    let estimate = |p: &Pilot| {
        let view = p.observe();
        let ai = Seat::new(&view, &p.memory, p.context());
        let site = view.servers.iter().find(|s| s.id == "archives").unwrap();
        let charge = ai.prize(site);
        (charge.points > 0
            && charge.spend.credits <= 5
            && charge.spend.clicks <= 1
            && charge.spend.cards <= 5)
            .then_some(charge.points)
    };
    assert_eq!(estimate(&p), Some(3));
    let mut guard = p.game.runner.deck.remove(0);
    guard.id = id("guru_davinder").unwrap();
    guard.faceup = true;
    p.game.rig.push(guard);
    assert_eq!(estimate(&p), None);
    p.apply(Action::Run("archives".into()));
    for _ in 0..32 {
        if p.game.phase == Phase::Response && p.game.can_combine() {
            p.game.combine().unwrap();
        }
        if p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            p.pass();
        }
    }
    assert!(p.game.run.is_none());
    assert!(
        p.game
            .this_turn
            .successful
            .servers()
            .iter()
            .any(|s| s == "archives")
    );
    assert!(p.game.corp.discard.iter().any(|p| p.uid == target));
}
