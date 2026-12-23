//! Public sightings change the expected next attack, never the number
//! of accesses in a run that has already been made.
use super::{
    ARCHITECT, Memory, Seat, card,
    office::{Office, pool},
    printed,
};
use trace7_rules::id;

fn office(runner: &str) -> Office {
    let mut t = Office::new();
    t.identity("nbn_reality_plus");
    t.game.runner.identity.id = id(runner).unwrap();
    t
}

// A previous sighting stays in memory even after a card leaves the heap.
fn remember(t: &Office, print: &str) -> Memory {
    let mut v = t.observe();
    v.runner.discard.push(card(print, "seen"));
    let mut memory = Memory::default();
    memory.knowledge.observe(&v, ARCHITECT, false);
    memory
}

#[test]
fn finality_scouting_adds_a_bounded_premium_only_to_a_vulnerable_valuable_rd() {
    let mut t = office("rene_loup_arcemont_party_animal");
    let ice = t.add("palisade");
    t.add("sure_gamble");
    let priority = |t: &Office, seen: bool, agenda: bool| {
        let mut v = t.observe();
        if seen {
            v.runner.discard.push(card("finality", "used"));
        }
        let mut memory = Memory::default();
        memory.knowledge.observe(&v, ARCHITECT, false);
        let count = u16::from(agenda);
        let own = pool(&[
            ("hedge_fund", v.corp.deck as u16 - count),
            ("palisade", 1),
            ("offworld_office", count),
        ]);
        let seat = Seat::new(
            &v,
            &memory,
            crate::Context {
                own: Some(&own),
                ..t.context()
            },
        );
        let offer = v
            .offers
            .iter()
            .find(|o| o.card == t.handle(ice) && o.server.as_deref() == Some("rd"))
            .unwrap();
        let bonus = memory.knowledge.expected_extra_accesses(&v, None, "rd");
        (
            bonus,
            seat.ice_install(offer, printed(offer).unwrap(), seat.server("rd")),
        )
    };
    assert_eq!(priority(&t, true, true).0, 0.);
    t.add("sure_gamble");
    t.game.runner.credits = 1;
    assert_eq!(priority(&t, true, true).0, 0.);
    t.game.runner.credits = 2;
    let (bonus, score) = priority(&t, true, true);
    assert!(
        (bonus - 3. * (1. - 8. / 10. * 7. / 9.)).abs() < 1e-10,
        "{bonus}"
    );
    assert!(
        score > priority(&t, false, true).1 && score < 10.,
        "{score}"
    );
    assert_eq!(priority(&t, true, false).1, priority(&t, false, false).1);
    t.live("palisade", "rd");
    assert_eq!(priority(&t, true, true).1, priority(&t, false, true).1);
}

#[test]
fn hq_scouting_checks_the_ice_discount_and_current_tags() {
    let mut t = office("zahya_sadeghi_versatile_smuggler");
    t.add("sure_gamble");
    t.game.runner.credits = 2;
    let bonus = |t: &Office, print: &str| {
        let v = t.observe();
        let mut m = remember(t, print);
        m.knowledge.observe(&v, ARCHITECT, false);
        m.knowledge.expected_extra_accesses(&v, None, "hq")
    };
    assert_eq!(bonus(&t, "tailgate"), 0.);
    t.live("palisade", "hq");
    assert!(bonus(&t, "tailgate") > 0.);
    assert!(bonus(&t, "eye_for_an_eye") > 0.);
    t.game.runner.tags = 1;
    assert_eq!(bonus(&t, "eye_for_an_eye"), 0.);
}

#[test]
fn only_a_rich_rd_pulls_the_next_layer_away_from_a_scoring_server_after_a_sighting() {
    let mut t = office("rene_loup_arcemont_party_animal");
    t.game.corp.clicks = 3;
    t.game.corp.credits = 6;
    t.live("palisade", "hq");
    t.add("palisade");
    t.add("offworld_office");
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    for (count, seen, expected) in [(3, false, "new"), (3, true, "rd"), (1, true, "new")] {
        t.own = pool(&[
            ("palisade", 2),
            ("offworld_office", 1),
            ("project_ingatan", count),
            ("hedge_fund", 3),
            ("hansei_review", 2),
            ("seamless_launch", 3 - count),
        ]);
        t.memory = if seen {
            remember(&t, "finality")
        } else {
            Memory::default()
        };
        let play = t.pick();
        assert_eq!(
            play.server.as_deref(),
            Some(expected),
            "count={count} seen={seen} {play:?}"
        );
    }
}
