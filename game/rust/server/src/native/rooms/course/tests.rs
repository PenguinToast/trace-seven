use super::*;
use serde_json::json;
use std::collections::BTreeSet;

fn attempt(lesson: &str, side: &str, chapter: Option<u8>) -> Value {
    json!({"id":lesson,"runId":"lessons","campaign":"second-shift",
        "side":side, "winner":side, "chapter":chapter,"lesson":lesson})
}

fn credit(saves: &[Value]) -> BTreeSet<&'static str> {
    saves.iter().filter_map(completed).collect()
}

#[test]
fn progress_survives_seat_changes_but_does_not_credit_pending_story_or_retired_games() {
    let first = attempt("firstRun", "runner", None);
    let mut prior = attempt("runnerIntro", "runner", Some(1));
    prior["olderLessonDeal"] = true.into();
    let mut pending = attempt("corpIntro", "corp", Some(4));
    pending["winner"] = Value::Null;
    let mut story = pending.clone();
    story["winner"] = "corp".into();
    story["runId"] = "story".into();
    let mut retired = attempt("corpFlatline", "corp", Some(7));
    retired["campaign"] = Value::Null;
    let terms = attempt("runnerTerms", "runner", Some(2));
    assert_eq!(exercise(&pending).unwrap().0, "corpIntro");
    assert_eq!(completed(&pending), None);
    assert_eq!(exercise(&retired), None);
    assert_eq!(exercise(&story), None);
    assert_eq!(
        credit(&[first, prior, terms, pending, story, retired]),
        BTreeSet::from(["firstRun", "runnerIntro", "runnerTerms"])
    );
}

#[test]
fn only_full_starter_games_credit_a_normal_loss() {
    let mut exercises: Vec<_> = EXERCISES[..7]
        .iter()
        .map(|(name, _)| {
            attempt(
                name,
                if name.starts_with("corp") {
                    "corp"
                } else {
                    "runner"
                },
                None,
            )
        })
        .collect();
    let mut games = [
        attempt("corpGame", "corp", None),
        attempt("runnerGame", "runner", None),
    ];
    for (game, opponent) in games.iter_mut().zip(["runner", "corp"]) {
        game["winner"] = opponent.into();
        game["reason"] = "Agenda points".into();
    }
    assert_eq!(credit(&games), BTreeSet::from(["corpGame", "runnerGame"]));
    exercises.extend(games.iter().cloned());
    assert_eq!(credit(&exercises).len(), COUNT);
    assert!(!credit(&exercises[1..]).contains("firstRun"));
    games[0]["reason"] = "Concession".into();
    let mut terms = attempt("runnerTerms", "runner", Some(2));
    terms["winner"] = "corp".into();
    terms["reason"] = "Agenda points".into();
    let mut breakers = attempt("runnerBreakers", "runner", None);
    breakers["winner"] = "corp".into();
    breakers["reason"] = "Flatline".into();
    assert!(credit(&[games[0].clone(), terms, breakers]).is_empty());
}

#[test]
fn legacy_games_resolve_by_chapter_and_seat_without_colliding_with_shared_missions() {
    let old = |side: &str, chapter: Option<u8>| json!({"runId":"lessons","campaign":"second-shift","side":side,"chapter":chapter});
    let mut intro = old("runner", Some(1));
    intro["mission"] = "receipt".into();
    let mut breakers = attempt("runnerBreakers", "runner", None);
    breakers["mission"] = "receipt".into();
    breakers["winner"] = Value::Null;
    for (record, expected) in [
        (intro, "runnerIntro"),
        (old("runner", None), "runnerGame"),
        (breakers, "runnerBreakers"),
        (old("corp", None), "corpGame"),
        (old("corp", Some(4)), "corpIntro"),
        (old("corp", Some(7)), "corpFlatline"),
        (old("runner", Some(2)), "runnerTerms"),
        (old("runner", Some(3)), "runnerTrace"),
    ] {
        assert_eq!(exercise(&record).unwrap().0, expected);
        assert_eq!(completed(&record), None);
        let mut finished = record.clone();
        finished["winner"] = record["side"].clone();
        assert_eq!(completed(&finished), Some(expected));
    }
    assert_eq!(exercise(&old("corp", Some(1))), None);
}
