//! The stream reads a verified branch in order and stops at the requested
//! revision. Authenticated decision boundaries can move without a new caption.
use super::*;
use crate::native::matches::{board::Projected, grants::View};
use trace7_live::manual::{EventId, Rule};

fn collect(views: &[Value], rev: usize, structured: bool, grant: View) -> Value {
    let side = if views[0]["side"] == "runner" {
        Runner
    } else {
        Corp
    };
    let frame = json!({"revision":rev,"branch":1,"structured":structured});
    let brief = json!({"revision":views.len()-1,"branch":1,"side":side});
    let mut stream = playback::Stream::granted("log", &frame, &brief, side, grant).unwrap();
    for (step, view) in views.iter().enumerate() {
        stream
            .push(playback::Step {
                rev: step as i32,
                at: Some(100 + step as u64),
                label: String::new(),
                message: None,
                view: Projected::for_test(grant, view.clone()),
                kind: "preference".into(),
                by: (step > 0).then_some(Corp),
                group: None,
                detail: None,
            })
            .unwrap();
    }
    stream.finish().unwrap()
}

fn window(log: &[&str], count: Option<usize>) -> Value {
    let mut v = json!({"side":"corp","decision":"runner","corp":{},"runner":{},"log":log});
    if let Some(count) = count {
        v["logCount"] = count.into()
    }
    v
}

// logEvents:8
#[test]
fn identical_public_bursts_survive_private_interleaving_and_counted_log_requests() {
    let t = ledger::table(SYNDICATE, json!(["ice_wall"]), json!([]), json!([]), 5, 0);
    let mut tape = vec![];
    let mut tracks = None;
    let mut previous = None;
    let mut seq = 0;
    for rev in 0..4 {
        let mut journal = gain_audit::journal((0..if rev == 0 { 65 } else { 1 }).flat_map(|_| {
            let public = Fact::NamedCard {
                side: Corp,
                print: trace7_rules::id("ice_wall").unwrap(),
            };
            let private = Fact::Look {
                side: Runner,
                deck: Runner,
                ids: vec![trace7_rules::id("diesel").unwrap()],
                public_count: false,
                revealed: false,
            };
            [Some(public), (rev == 0).then_some(private)]
                .into_iter()
                .flatten()
                .map(|fact| (Cause::Rule(Rule::Action), fact))
        }));
        for e in &mut journal.events {
            seq += 1;
            e.id = EventId::from_raw(seq);
            e.origin.invocation = seq;
        }
        let mut facts = Events::derive(&t.game, &journal);
        facts.bind_slots(&Slots::capture(&t.game));
        if let Some(prev) = &previous {
            facts.offsets(prev)
        }
        let seats = SIDES.map(|seat| {
            let mut v = board::view(&t.game, seat);
            facts.project(&t.game, seat, Corp, "continue", &mut v);
            v
        });
        let (observers, next) = crate::native::matches::timeline::test_tracks(
            &t.game,
            facts,
            Corp,
            "continue",
            &seats,
            tracks.as_deref(),
        );
        previous = Some(seats.clone());
        tracks = Some(next);
        tape.push(Frame {
            seats,
            observers: Some(observers),
        });
    }
    let mut runner = None;
    for who in ["corp", "public", "runner", "omni"] {
        let views = tape.iter().map(|f| f.view(who)).collect::<Vec<_>>();
        let private = matches!(who, "runner" | "omni");
        let expected = if private { 133 } else { 68 };
        assert_eq!(views.last().unwrap()["logCount"], expected, "{who}");
        // The native stream delivers a full burst and then only each new
        // decision's lines. It has no fixed-size overlapping live suffix.
        assert_eq!(views[0]["log"].as_array().unwrap().len(), expected - 3);
        assert_eq!(views[3]["log"].as_array().unwrap().len(), 1);
        let grant = match who {
            "corp" => View::Seat(Corp),
            "runner" => View::Seat(Runner),
            "public" => View::Public,
            "omni" => View::Full,
            _ => unreachable!(),
        };
        let raw = collect(&views, 3, false, grant);
        let messages = collect(&views, 3, true, grant);
        let lines = raw.as_array().unwrap();
        assert_eq!(lines.len(), expected);
        assert_eq!(
            lines
                .iter()
                .filter(|s| s.as_str().unwrap().contains("Ice Wall"))
                .count(),
            68
        );
        assert_eq!(
            lines
                .iter()
                .filter(|s| s.as_str().unwrap().contains("Diesel"))
                .count(),
            if private { 65 } else { 0 }
        );
        assert_eq!(
            messages
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["raw"].clone())
                .collect::<Vec<_>>(),
            *lines
        );
        for v in views {
            assert_eq!(
                v["logMessages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|m| m["raw"].clone())
                    .collect::<Vec<_>>(),
                *v["log"].as_array().unwrap()
            );
        }
        if who == "runner" {
            runner = Some(raw.clone())
        }
        if who == "omni" {
            assert_eq!(runner.as_ref(), Some(&raw));
        }
    }
}

// Only the archive adapter takes a rolling window. It must retain repeats,
// including a line identical to the last one on the preceding page.
fn archive(views: &[Value], rev: usize) -> Value {
    let frame = json!({"revision":rev,"branch":1});
    let brief = json!({"revision":views.len() - 1,"branch":1,"side":"corp"});
    let mut stream = playback::Stream::new("log", &frame, &brief).unwrap();
    for (i, view) in views.iter().take(rev + 1).enumerate() {
        stream
            .position(playback::Position {
                rev: i as i32,
                at: Some(100 + i as u64),
                label: String::new(),
                view: playback::recorded(Projected::for_test(View::Seat(Corp), view.clone()))
                    .unwrap(),
                movement: Value::Null,
            })
            .unwrap()
    }
    stream.finish().unwrap()
}

#[test]
fn a_new_caption_on_the_previous_decision_cannot_swallow_the_next_entry() {
    // The saved prefix contained one line, the current caption renders two.
    // Both credits are real decisions even when the captions coincide.
    let views = [
        window(&["Install", "Gain 1 credit"], Some(2)),
        window(&["Gain 1 credit"], Some(2)),
        window(&[], Some(2)),
        window(&["Score"], Some(1)),
    ];
    assert_eq!(
        collect(&views, 3, false, View::Seat(Corp)),
        json!(["Install", "Gain 1 credit", "Gain 1 credit", "Score"])
    );
    assert_eq!(
        collect(&views, 1, true, View::Seat(Corp))
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

// logEvents:43
#[test]
fn an_older_recording_merges_only_the_identical_overlapping_suffix() {
    let views = [
        window(&["Install", "Advance"], None),
        window(&["Install", "Advance", "Advance"], None),
        window(&["Advance", "Advance", "Score"], None),
        window(&["Advance", "Advance", "Score"], None),
    ];
    assert_eq!(archive(&views, 1), json!(["Install", "Advance", "Advance"]));
    assert_eq!(
        archive(&views, 3),
        json!(["Install", "Advance", "Advance", "Score"])
    );
}

// logEvents:55
#[test]
fn a_seek_to_an_approach_keeps_all_twenty_five_repeats_and_excludes_a_later_reveal() {
    let mut lines = vec!["Install ice"];
    lines.extend(["Gain 1 credit"; 25]);
    lines.extend(["Run on HQ", "Rez Whitespace"]);
    let mut views = (1..=lines.len())
        .map(|n| window(&lines[n.saturating_sub(18)..n], Some(n)))
        .collect::<Vec<_>>();
    views.insert(15, views[14].clone());
    let approach = views.len() - 2;
    assert_eq!(archive(&views, approach + 1), json!(lines));
    assert_eq!(archive(&views, approach), json!(&lines[..lines.len() - 1]));
    assert_eq!(archive(&views, 0), json!(["Install ice"]));
}
