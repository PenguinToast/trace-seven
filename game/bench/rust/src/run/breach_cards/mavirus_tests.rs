use super::*;
use crate::{catalog::id, deal::Chance, menu::test_game};

fn pick(g: &mut Game, predicate: impl Fn(&Action) -> bool) {
    let mut options = vec![];
    g.actions(&mut options);
    let action = options.iter().find(|a| predicate(a)).unwrap();
    g.apply(*action).unwrap();
}

fn access(copies: usize, next: usize, seed: &str, hand: [&str; 5]) -> Game {
    let mut g = test_game(Side::Runner, &vec!["heliamphora"; copies], 4, 10);
    for _ in 0..copies {
        pick(&mut g, |a| a.kind == "play");
        if g.phase == Phase::Program {
            pick(&mut g, |a| a.mode == Some("decline"));
        }
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
    }
    g.deal.corp.hand = hand.map(|name| id(name).unwrap()).to_vec();
    g.rig.next_main = next;
    g.deal.chance = Chance::new(seed);
    pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
    for _ in 0..7 {
        pick(&mut g, |a| a.kind == "continue");
    }
    assert_eq!((g.side, g.phase), (Side::Corp, Phase::AccessChoice));
    assert_eq!(g.run.as_ref().unwrap().focused(&g), id("mavirus").ok());
    g
}

// Access HQ slot 1, then trash original slots 4 and 1 in that order.
const HAND: [&str; 5] = [
    "anvil",
    "mavirus",
    "measured_response",
    "spin_doctor",
    "measured_response",
];

#[test]
fn heliamphora_trashes_accessed_mavirus() {
    let mut g = access(1, 0, "hq-purge-37", HAND);
    pick(&mut g, |a| a.answer == Some(true));
    assert_eq!(
        g.discard[0],
        [id("measured_response").unwrap(), id("mavirus").unwrap()]
    );
    assert_eq!(g.discard[1], [id("heliamphora").unwrap()]);
    assert!(g.run.is_none());
    assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
    pick(&mut g, |a| a.kind == "continue");
}

#[test]
fn chained_purge_waits_before_leaving_access() {
    let mut g = access(2, 1, "hq-purge-37", HAND);
    pick(&mut g, |a| a.answer == Some(true));
    assert!(crate::reactions::ordering(&g));
    pick(&mut g, |a| a.rig == Some(1));
    // The first purge listener removed the accessed card. Resolve the
    // other listener before sampling the sole survivor for the next access.
    assert_eq!(g.discard[1], [id("heliamphora").unwrap(); 2]);
    assert_eq!(g.deal.corp.hand, [id("anvil").unwrap()]);
    let r = g.run.as_ref().unwrap();
    assert_eq!((r.index, r.total, r.focused(&g)), (2, 2, id("anvil").ok()));
    assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
    pick(&mut g, |a| a.access == Some("leave"));
    assert!(g.run.is_none());
}

#[test]
fn surviving_mavirus_rebases_with_the_hand() {
    // Access slot 4. Purging removes slots 1 and 0, leaving two copies.
    let mut hand = HAND;
    hand[2] = "mavirus";
    hand[4] = "mavirus";
    let mut g = access(1, 0, "hq-purge-43", hand);
    pick(&mut g, |a| a.answer == Some(true));
    let r = g.run.as_ref().unwrap();
    assert_eq!((r.slot, r.focused(&g)), (Some(2), id("mavirus").ok()));
    assert_eq!(r.accessed_hq, [(2, id("mavirus").unwrap())]);
    assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
    pick(&mut g, |a| a.access == Some("leave"));
    assert!(g.run.is_none());
}
