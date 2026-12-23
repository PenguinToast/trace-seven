use super::*;
use crate::Occurrence;

// runTraversal:86
#[test]
fn a_facedown_end_the_run_source_discloses_neither_a_copy_nor_the_type_of_stop() {
    let mut g = table();
    let hidden = put(&mut g, "palisade", "rd");
    approach(&mut g, "rd");
    g.begin_recording();
    run::finish_by(&mut g, hidden).unwrap();
    g.settle().unwrap();
    let facts = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            Occurrence::RunEnded {
                stopped: Some((server, why)),
                ice_ahead,
                via,
                ..
            } => Some((server.as_str(), *why, *ice_ahead, *via)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(facts, [("rd", run::RunStop::Stop, 1, None)]);
    assert!(!board(&g, Runner).to_string().contains("palisade"));
}

// runTraversal:291
#[test]
fn a_standalone_breach_or_forced_encounter_has_no_run_history_or_traversal() {
    for breach in [false, true] {
        let mut g = table();
        let ice = rez(&mut g, "palisade", "rd");
        g.begin_recording();
        if breach {
            run::breach_server(&mut g, trace7_cards::Central::Rd, false).unwrap();
        } else {
            run::encounter_ice(&mut g, ice).unwrap();
        }
        g.settle().unwrap();
        let mut seen = 0;
        finish(&mut g, |g, _| {
            seen += 1;
            for side in [Corp, Runner] {
                let v = board(g, side);
                assert_eq!(v["run"].get("traversal"), Some(&Value::Null));
            }
            None
        });
        assert!(seen > 0);
        assert!(g.activity().events.iter().all(|e| !matches!(
            e.fact,
            Occurrence::RunStarted { .. }
                | Occurrence::RunEnded { .. }
                | Occurrence::SuccessfulRun(_)
        )));
    }
}
