use super::*;
use crate::native::matches::{perspective, playback};

// The browser orders titles. Its inputs are the authorized offer and
// disclosed facts, never a second server-provided list of hidden names.
#[test]
fn a_revealed_grip_print_can_be_prioritized_without_restricting_the_saved_offer() {
    let mut t = Table::open(
        Runner,
        json!({
            "clicks":1,"runner":{"hand":["corroder"],"deck":["diesel","sure_gamble"]},
            "corp":{"hand":["salems_hospitality"],"credits":8},
            "rig":["find_the_truth"]
        }),
    );
    let draw = t.offer(|a| a["kind"] == "draw");
    let observed = t.report(&draw, Corp);
    let events = observed["events"].as_array().unwrap();
    assert!(
        events
            .iter()
            .any(|e| e["kind"] == "reveal" && e["ids"] == json!(["diesel"])),
        "{events:?}"
    );
    assert!(!observed["runner"]["hand"].to_string().contains("corroder"));
    t.act("end-turn");
    let play = t.wait_for(|a| a["kind"] == "play" && a["id"] == "salems_hospitality");
    t.apply(&play);
    let seats = [Corp, Runner].map(|side| t.view(side));
    assert_eq!(seats[0]["naming"], "runner");
    assert!(seats[1].get("naming").is_none());
    assert!(
        perspective::project(&seats, "public")
            .unwrap()
            .get("naming")
            .is_none()
    );
    assert!(!seats[0]["runner"]["hand"].to_string().contains("corroder"));
    t.offer(|a| a["id"] == "diesel");
    t.offer(|a| a["id"] == "hedge_fund");
    let secret = t.offer(|a| a["id"] == "corroder");
    let mut before = seats[0].clone();
    before.as_object_mut().unwrap().remove("naming");
    assert_eq!(
        playback::compact(before).unwrap(),
        playback::compact(seats[0].clone()).unwrap()
    );
    t.resume();
    assert_eq!(t.view(Corp)["naming"], "runner");
    t.apply(&secret);
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.id.name() == "corroder")
    );
}

#[test]
fn discard_naming_marks_only_the_relevant_pile_and_ends_before_choosing_copies() {
    for (op, pile, owner, title) in [
        ("ark_lockdown", "heap", "runner", "sure_gamble"),
        ("reclamation_order", "archives", "corp", "hedge_fund"),
    ] {
        let mut t = Table::open(
            Corp,
            json!({
                "runner":{"discard":["sure_gamble"]},
                "corp":{"hand":[op],"discard":["hedge_fund","hedge_fund","reclamation_order"]}
            }),
        );
        t.play(op);
        let v = t.view(Corp);
        assert_eq!(v["naming"], pile);
        let menu = t.menu();
        let eligible: std::collections::BTreeSet<_> = v[owner]["discard"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["id"].as_str())
            .filter(|id| menu.iter().any(|a| a["id"] == *id))
            .collect();
        assert_eq!(eligible, std::collections::BTreeSet::from([title]));
        assert!(menu.iter().any(|a| a["id"] == "corroder"));
        t.take(|a| a["id"] == title);
        assert!(t.view(Corp).get("naming").is_none());
    }
}
