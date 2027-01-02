use super::*;
use serde_json::json;

fn row(id: &str, extra: Value) -> Value {
    let mut game = json!({"id":id,"title":id,"revision":10,"branch":0,"side":"corp","winner":"runner","shared":false,"share":false,"rematch":false});
    game.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    game
}
fn lobby(games: &[Value]) -> Vec<Value> {
    let entries = games
        .iter()
        .cloned()
        .map(|brief| Entry::projected(brief, String::new()))
        .collect();
    select(entries, 10).into_iter().map(|e| e.brief).collect()
}
fn first_page(fields: Value) -> Vec<Value> {
    (0..PAGE)
        .map(|i| row(&format!("table-{i}"), fields.clone()))
        .collect()
}
#[test]
fn archive_limits_preserve_active_offers_chapters_puzzle_progress_and_reopened_lessons() {
    let mut games = first_page(json!({}));
    let lesson = json!({"runId":"lessons","lesson":"corpGame","reason":"Agenda points"});
    games.extend([
        row("active", json!({"winner":null})),
        row("offer", json!({"room":"table","opponent":{"rematch":true}})),
        row(
            "closedOffer",
            json!({"room":"table","opponent":{"rematch":true},"replayExpiresAt":1}),
        ),
        row("retry", json!({"puzzle":"puzzle"})),
        row(
            "solved",
            json!({"puzzle":"puzzle","solved":true,"replayExpired":true}),
        ),
        row(
            "practice",
            json!({"campaign":"second-shift","chapter":4,"runId":"practice"}),
        ),
        row(
            "story",
            json!({"campaign":"second-shift","chapter":4,"runId":"current"}),
        ),
        row(
            "olderStory",
            json!({"campaign":"second-shift","chapter":4,"runId":"previous"}),
        ),
        row("latestLesson", lesson.clone()),
        row("priorLesson", lesson.clone()),
        row("firstLesson", lesson),
        row("corpWin", json!({"winner":"corp","replayExpired":true})),
        row(
            "runnerWin",
            json!({"side":"runner","runId":"lessons","lesson":"runnerIntro","replayExpired":true}),
        ),
    ]);
    games.extend((0..2000).map(|i| {
        row(
            &format!("archived{i}"),
            json!({"winner":"corp","replayExpired":true}),
        )
    }));
    for (i, g) in games.iter_mut().enumerate() {
        g["at"] = json!(3000 - i);
    }
    let selected = lobby(&games);
    assert_eq!(selected[..PAGE], games[..PAGE]);
    let older: Vec<_> = selected[PAGE..]
        .iter()
        .map(|g| g["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        older,
        [
            "active",
            "offer",
            "retry",
            "solved",
            "story",
            "latestLesson",
            "corpWin",
            "runnerWin"
        ]
    );
    games
        .iter_mut()
        .find(|g| g["id"] == "latestLesson")
        .unwrap()["winner"] = Value::Null;
    let completed = |items: &[Value]| {
        items
            .iter()
            .filter_map(course::completed)
            .collect::<HashSet<_>>()
    };
    assert_eq!(completed(&lobby(&games)), completed(&games));
    assert!(completed(&games).contains("corpGame"));
}
#[test]
fn skirmish_rematch_retains_exactly_the_last_replayable_game_after_the_room_page() {
    let mut games = first_page(json!({"room":"club","side":"runner","winner":"corp"}));
    let at = |id: &str, time, expired| {
        row(
            id,
            json!({"title":"Skirmish","at":time,"side":"runner","winner":"corp","replayExpired":expired}),
        )
    };
    let latest = at("last", 2, false);
    games.extend([
        at("expired", 3, true),
        latest.clone(),
        at("older", 1, false),
    ]);
    assert_eq!(lobby(&games)[PAGE..], [latest]);
}
