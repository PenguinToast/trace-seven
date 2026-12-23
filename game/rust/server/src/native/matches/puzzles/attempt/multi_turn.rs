use super::*;
#[test]
fn after_hours_punishes_either_exposing_the_agenda_or_missing_the_rez() {
    for server in ["new", "remote1"] {
        let def = puzzle("after-hours");
        let mut g = start("after-hours");
        for movement in def["moves"]
            .as_array()
            .unwrap()
            .iter()
            .take_while(|m| m["kind"] != "install")
        {
            let step = solution::Step::deserialize(movement).unwrap();
            let choice = step.selection(&g.game).unwrap();
            g.apply(choice);
            g.respond();
        }
        g.play([Install("vulnerability_audit", server)]);
        while g.active == Runner && g.winner.is_none() {
            g.play([Pass]);
        }
        assert_eq!(
            g.runner
                .scored
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            ["vulnerability_audit"]
        );
    }
}

#[test]
fn demolition_contract_allows_a_borehole_win_before_the_second_runner_turn() {
    let mut g = start("demolition-contract");
    g.play([Credit, End]);
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.reason.as_deref(), Some("superdeep_borehole"));
}

#[test]
fn eviction_notice_requires_one_more_damage_than_the_grip_on_the_last_turn() {
    let id = "clearinghouse";
    for fourth in [false, true] {
        let mut g = start("eviction-notice");
        g.play([
            Advance(id),
            Rez("dr_vientiane_keeling"),
            End,
            Pick(id),
            Decline,
            Play("seamless_launch"),
            Pick(id),
            Credit,
            if fourth { Advance(id) } else { Credit },
            End,
        ]);
        assert_eq!(g.runner.hand.len(), 3);
        g.play([Pick(id), Answer(true)]);
        if !fourth {
            assert!(g.runner.hand.is_empty());
            g.play([Credit, Credit, Credit, End]);
        }
        assert_eq!(g.winner, Some(if fourth { Corp } else { Runner }));
        assert_eq!(
            g.reason.as_deref(),
            Some(if fourth { "flatline" } else { "turnEnded" })
        );
    }
}
