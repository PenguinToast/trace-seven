//! Follow references from four independently projected journals. The number
//! of rows delivered to each reader is deliberately allowed to diverge.
use super::*;

const SEATS: [&str; 4] = ["runner", "corp", "public", "omni"];
const OFFICE: &str = "offworld_office";

fn position(deck: Value, hand: Value, grip: Value, rig: Value) -> Table {
    let t = Table::position(json!({
        "id":"attribution","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":SYNDICATE,"credits":20,"deck":deck,"hand":hand},
        "runner":{"identity":CATALYST,"credits":20,"deck":["sure_gamble"],"hand":grip},
        "rig":rig
    }));
    let mut g = t.game.trusted_game().clone();
    g.goal = 6;
    Table::new(ManualMatch::opened(g))
}

fn finish_run(t: &mut Table, accept: bool) {
    for _ in 0..80 {
        let g = t.game.trusted_game();
        if g.winner.is_some() || g.run.is_none() && g.phase_name() == "action" {
            return;
        }
        let actions = t.game.menu(g.side);
        let answer = [
            Action::Encounter(RunChoice::Steal),
            Action::Continue,
            Action::Answer(accept),
            Action::Encounter(RunChoice::Leave),
        ]
        .into_iter()
        .find(|a| actions.contains(a))
        .or_else(|| actions.first().cloned())
        .unwrap_or_else(|| panic!("empty {}", g.phase_name()));
        t.apply(answer);
    }
    panic!("unresolved run");
}

fn matching<'a>(events: &'a [Value], kind: &str) -> Vec<&'a Value> {
    events.iter().filter(|e| e["kind"] == kind).collect()
}
fn runs<'a>(events: &'a [Value], field: &str) -> Vec<&'a Value> {
    matching(events, "run")
        .into_iter()
        .filter(|e| !e[field].is_null())
        .collect()
}
fn event(row: &Value) -> Value {
    assert!(row["eventId"].is_string(), "{row}");
    json!({"kind":"event","event":row["eventId"]})
}
fn played(row: &Value) -> Value {
    assert_eq!(row["action"]["kind"], "play");
    json!({"kind":"card","id":row["id"],"uid":row["uid"],"playEvent":row["eventId"]})
}
fn causes(rows: &[&Value]) -> Vec<Value> {
    rows.iter().map(|row| row["cause"].clone()).collect()
}

fn verify_win(t: &Table, seat: &str, last: &Value) {
    let board = t.frames.last().unwrap().view(seat);
    assert_eq!(board["winner"], "runner");
    assert_eq!(
        board["agendaWin"]["event"], last["eventId"],
        "{seat} {}",
        board["agendaWin"]
    );
    let lines = history(t, seat, "logMessages");
    assert_eq!(lines.last().unwrap()["cause"], event(last), "{seat}");
}

// stealCause:13
#[test]
fn a_private_rd_steal_and_two_jailbreak_steals_link_to_the_original_run_and_play_per_seat() {
    let mut t = position(
        json!([OFFICE]),
        json!([OFFICE, OFFICE]),
        json!(["jailbreak", "jailbreak"]),
        json!([]),
    );
    let g = t.game.trusted_game();
    let top = g.handle(&g.corp.deck[0]);
    let first = g.runner.hand[0].uid;
    let held = g.handle(&g.runner.hand[1]);
    t.step(Action::Run("rd".into()));
    for _ in 0..12 {
        if t.game
            .menu(Runner)
            .contains(&Action::Encounter(RunChoice::Steal))
        {
            break;
        }
        t.apply(Action::Continue);
    }
    let access = t.frames.last().unwrap();
    assert_eq!(access.view("runner")["accessing"]["id"], OFFICE);
    for who in ["corp", "public"] {
        let v = access.view(who);
        assert!(v.get("accessing").is_none());
        assert!(!v.to_string().contains(&top));
    }
    finish_run(&mut t, false);
    assert_ne!(
        history(&t, "runner", "logMessages").len(),
        history(&t, "public", "logMessages").len()
    );
    t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==first));
    finish_run(&mut t, true);
    for who in SEATS {
        let journal = history(&t, who, "events");
        let starts = runs(&journal, "start");
        assert_eq!(starts.len(), 2, "{who} {starts:?}");
        assert_eq!(starts[0]["start"]["server"], "rd");
        assert_eq!(starts[1]["start"]["server"], "hq");
        let play = matching(&journal, "play")[0];
        assert_eq!(play["id"], "jailbreak");
        let grant = played(play);
        assert_eq!(starts[1]["cause"], grant);
        let expected = [event(starts[0]), grant.clone(), grant];
        assert_eq!(
            causes(&matching(&journal, "successfulRun")),
            [event(starts[0]), event(starts[1])],
            "{who}"
        );
        let hidden = matches!(who, "corp" | "public");
        assert_eq!(
            causes(&runs(&journal, "access")),
            expected[usize::from(hidden)..],
            "{who}"
        );
        let steals = matching(&journal, "steal");
        assert_eq!(causes(&steals), expected, "{who}");
        assert!(steals[0].get("action").is_none());
        assert_eq!(steals[1]["action"], play["action"]);
        assert_eq!(steals[2]["action"], play["action"]);
        verify_win(&t, who, steals[2]);
        if hidden {
            assert!(!journal.iter().any(|row| row.to_string().contains(&held)))
        }
    }
}

// stealCause:60
#[test]
fn transport_monopoly_owns_only_the_suppressed_success_even_after_a_cold_resume() {
    let t = position(
        json!(["greenmail", "transport_monopoly"]),
        json!([]),
        json!([]),
        json!([]),
    );
    let mut g = t.game.trusted_game().clone();
    let mut source = g.corp.deck.pop().unwrap();
    assert_eq!(source.id.name(), "transport_monopoly");
    let uid = source.uid;
    source.faceup = true;
    source.agenda = 2;
    g.corp.scored.push(source);
    let mut t = Table::new(ManualMatch::opened(g));
    t.step(Action::Run("rd".into()));
    for _ in 0..12 {
        let g = t.game.trusted_game();
        if g.window() == Some("approach-server") && g.side == Corp {
            break;
        }
        t.apply(Action::Continue);
    }
    let id = t.game.trusted_game().uid(uid);
    t.choose(|a| matches!(a,Action::Ability{uid:source,..} if *source==uid));
    assert_eq!(t.game.view(Corp).unwrap()["phase"], "approach-server");
    let paid = SEATS.map(|s| history(&t, s, "logMessages").len() - 1);
    finish_run(&mut t, false);
    for (s, index) in SEATS.into_iter().zip(paid) {
        let journal = history(&t, s, "events");
        let lines = history(&t, s, "logMessages");
        let charge = &lines[index];
        assert_eq!(
            charge["cause"],
            json!({"kind":"card","id":"transport_monopoly","uid":id}),
            "{s} {charge}"
        );
        assert_eq!(charge["action"]["uid"], id);
        assert_eq!(lines[index + 1]["action"], charge["action"]);
        let costs = history(&t, s, "boardReceipts");
        let cost = costs
            .iter()
            .find(|r| {
                r["kind"] == "counter"
                    && r["counter"] == "agenda"
                    && r["uid"] == id
                    && r["amount"] == -1
            })
            .expect("visible payment");
        assert_eq!(cost["action"], charge["action"]);
        let payment = journal
            .iter()
            .find(|e| e["eventId"] == cost["event"])
            .expect("the counter payment owns the later suppression");
        assert_eq!(payment["cause"], charge["cause"]);
        assert_eq!(lines[index + 1]["cause"], event(payment));
        let start = runs(&journal, "start")[0];
        let steal = matching(&journal, "steal")[0];
        assert!(steal.get("action").is_none());
        assert_eq!(steal["cause"], event(start));
    }
}

// stealCause:92
#[test]
fn two_paid_runs_on_one_conduit_keep_distinct_actions_across_a_counter_and_hidden_access() {
    let mut t = position(
        json!(["hedge_fund", OFFICE]),
        json!([]),
        json!([]),
        json!(["conduit"]),
    );
    let g = t.game.trusted_game();
    let source = g.rig[0].uid;
    let start = |a: &Action| matches!(a,Action::Ability{uid,..} if *uid==source);
    t.choose(start);
    let id = t.game.trusted_game().uid(source);
    finish_run(&mut t, true);
    assert_ne!(
        history(&t, "runner", "logMessages").len(),
        history(&t, "corp", "logMessages").len()
    );
    let counters = SEATS.map(|s| history(&t, s, "logMessages").last().unwrap()["action"].clone());
    t.choose(start);
    finish_run(&mut t, false);
    for (s, counter) in SEATS.into_iter().zip(counters) {
        let journal = history(&t, s, "events");
        let starts = runs(&journal, "start");
        assert_eq!(starts.len(), 2);
        let first = &starts[0]["action"];
        let second = &starts[1]["action"];
        assert_eq!(counter["uid"], id, "{s} {counter}");
        for action in [first, second] {
            assert_eq!(action["uid"], id);
            assert!(action["key"].is_string());
            assert_ne!(counter["key"], action["key"]);
        }
        assert_ne!(first["key"], second["key"]);
        let lines = history(&t, s, "logMessages");
        assert_eq!(
            lines
                .iter()
                .filter(|l| l["action"]["uid"] == id && l["kind"] == "economy")
                .map(|l| &l["action"])
                .collect::<Vec<_>>(),
            [first, second]
        );
        let access = runs(&journal, "access");
        let seen = access.iter().map(|e| &e["action"]).collect::<Vec<_>>();
        if matches!(s, "runner" | "omni") {
            assert_eq!(seen, [first, second, second])
        } else {
            assert!(seen.is_empty())
        }
        assert_eq!(&matching(&journal, "steal")[0]["action"], second);
    }
}

// stealCause:130
#[test]
fn a_follow_up_breach_belongs_to_virtuoso_between_two_plays_of_one_khusyuk() {
    let t = position(
        json!([OFFICE, OFFICE]),
        json!([OFFICE]),
        json!(["khusyuk", "deja_vu"]),
        json!(["virtuoso"]),
    );
    let mut g = t.game.trusted_game().clone();
    g.runner_state.this_turn.mark = Some("rd".into());
    let ability = g.rig[0].uid;
    let event = g.runner.hand[0].uid;
    let recur = g.runner.hand[1].uid;
    let mut t = Table::new(ManualMatch::opened(g));
    let play = |id| move |a: &Action| matches!(a,Action::Play{uid,..} if *uid==id);
    t.choose(play(event));
    let source = t.game.trusted_game().uid(ability);
    finish_run(&mut t, true);
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|c| c.uid == event)
    );
    // Resolve a legal return from the heap so the play identity has to
    // survive two zone changes and a fresh private hand handle.
    t.choose(play(recur));
    for _ in 0..10 {
        let g = t.game.trusted_game();
        if g.runner.hand.iter().any(|c| c.uid == event) {
            break;
        }
        let menu = t.game.menu(g.side);
        let pick=menu.iter().find(|a|matches!(a,Action::Select(uid)|Action::Runner(trace7_live::manual::RunnerChoice::Pick(uid)) if *uid==event)).cloned();
        t.apply(pick.unwrap_or(Action::Continue));
    }
    t.choose(play(event));
    finish_run(&mut t, true);
    for s in SEATS {
        let journal = history(&t, s, "events");
        let plays = matching(&journal, "play")
            .into_iter()
            .filter(|e| e["id"] == "khusyuk")
            .collect::<Vec<_>>();
        assert_eq!(plays.len(), 2);
        let accesses = runs(&journal, "access");
        let steals = matching(&journal, "steal");
        assert_eq!(accesses.len(), 3, "{s} {accesses:?}");
        let cause = json!({"kind":"card","id":"virtuoso","uid":source});
        let expected = [played(plays[0]), cause.clone(), played(plays[1])];
        assert_eq!(accesses[1]["action"]["uid"], source);
        assert_ne!(plays[0]["action"]["key"], plays[1]["action"]["key"]);
        assert_eq!(
            steals.iter().map(|e| &e["action"]).collect::<Vec<_>>(),
            [
                &plays[0]["action"],
                &accesses[1]["action"],
                &plays[1]["action"]
            ]
        );
        // A standalone breach has a caption and no separate run-start
        // event. Match by invocation and the structured breach message.
        let lines = history(&t, s, "logMessages");
        let breach = lines
            .iter()
            .find(|e| {
                e["kind"] == "run"
                    && e["action"] == accesses[1]["action"]
                    && e.get("eventId").is_none()
            })
            .expect("follow-up breach");
        assert_eq!(breach["cause"], cause, "{s}");
        assert_eq!(
            causes(&runs(&journal, "replacement")),
            [expected[0].clone(), expected[2].clone()]
        );
        assert_eq!(causes(&accesses), expected, "{s}");
        assert_eq!(causes(&steals), expected, "{s}");
        verify_win(&t, s, steals[2]);
    }
}
