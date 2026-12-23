//! Independent release 183 outcomes. Reopen a native frame before every
//! original decision and require the chosen offer to be unique.
use super::*;

fn check(index: usize) {
    let histories: Value = serde_json::from_str(include_str!("prior.json")).unwrap();
    let sample = &histories[index];
    let seed = sample["match"]["seed"].as_str().unwrap();
    let mut game = smart_opening(opening_game(sample, sample));
    let mut parent = None;
    for (step, line) in sample["lines"].as_array().unwrap().iter().enumerate() {
        let context = format!("{seed}/{step}");
        let (mut cold, frame) = reload(&game, seed, seed, step as u32, parent.as_ref());
        let g = cold.trusted_game();
        assert_eq!(g.winner, None, "{context}");
        assert_eq!(g.side.name(), line[0], "{context}: {:?}", cold.menu(g.side));
        let state = totals(g);
        assert_eq!(state["corp"], line[1], "{context}");
        assert_eq!(state["runner"], line[2], "{context}");
        choose(&mut cold, &line[3], &context);
        game = cold;
        parent = Some(frame);
    }
    let g = game.trusted_game();
    assert_eq!(g.winner.unwrap().name(), sample["winner"]);
    assert_eq!(g.reason.as_deref().unwrap(), sample["condition"]);
}

#[test]
fn starter_flatline() {
    check(0)
}
#[test]
fn mirror_flatline() {
    check(1)
}
#[test]
fn built_to_last_score() {
    check(2)
}
#[test]
fn warehouse_bonus() {
    check(3)
}
