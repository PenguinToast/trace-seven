//! Render a seat's historical game summary without serializing a private
//! seat, deck, seed, message or full recording.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::LazyLock};
use trace7_command::{
    Side,
    replay::{Consent, Mode},
};

struct Rules {
    reopen_window: i64,
    legacy_adaptive_level: i32,
    medium_title: String,
    mirror: String,
    lessons: HashMap<String, String>,
    plans: HashMap<String, Vec<String>>,
}

// Compatibility metadata for games dealt by the TS server. Protocol policy
// and the original lesson deals and division orders affect saved Briefs.
static LEGACY: LazyLock<Rules> = LazyLock::new(|| Rules {
    reopen_window: 30 * 60 * 1000,
    legacy_adaptive_level: 3,
    medium_title: "Skirmish · Operator".into(),
    mirror: "jinteki_restoring_humanity".into(),
    lessons: [
        ("firstRun", "theft-27"),
        ("runnerIntro", "two-barriers-168"),
        ("runnerTerms", "terms-22"),
        ("runnerBreakers", "types-117606"),
        ("runnerTrace", "trace-38"),
        ("runnerGame", "remote-3937"),
        ("corpIntro", "corp-remote-12"),
        ("corpFlatline", "line-457"),
        ("corpGame", "corp-game-281"),
    ]
    .map(|(k, v)| (k.into(), v.into()))
    .into(),
    plans: [
        ("jinteki", "assets damage rush"),
        ("nbn", "blackout paywall"),
        ("weyland", "demolition fortress"),
        ("hb", "skunkworks overwrite"),
        ("au", "damage recall"),
        ("untaian", "rush recall"),
        ("epiphany", "paywall broadcast"),
        ("synapse", "blackout broadcast"),
        ("bangun", "fortress seizure"),
        ("zwicky", "demolition seizure"),
        ("leo", "skunkworks assembly"),
        ("thule", "overwrite assembly"),
    ]
    .map(|(k, v)| (k.into(), v.split_whitespace().map(String::from).collect()))
    .into(),
});

#[derive(PartialEq)]
enum Scope {
    History,
    Finished,
    Profile,
}

struct Keys<'a> {
    id: &'a str,
    corp: &'a str,
    runner: &'a str,
}

#[derive(Deserialize, Serialize)]
struct Pair<T> {
    corp: T,
    runner: T,
}

#[derive(Deserialize)]
struct Seat {
    name: String,
    owner: String,
    account: Option<bool>,
    deck: Option<Deck>,
}

#[derive(Deserialize)]
struct Deck {
    identity: String,
    format: Option<String>,
    cards: Option<LegacyCards>,
}

#[derive(Deserialize)]
struct LegacyCards {
    conduit: Option<i32>,
}

#[derive(Deserialize)]
struct Scorecards {
    branch: i64,
    // Older records can contain only the totals of the requesting seat.
    #[serde(default)]
    corp: Value,
    #[serde(default)]
    runner: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Save {
    id: String,
    seats: Pair<Seat>,
    room: Option<String>,
    title: String,
    at: i64,
    revision: i64,
    branch: i64,
    winner: Option<String>,
    win_condition: Option<String>,
    reason: Option<String>,
    deck_formats: Option<Pair<String>>,
    identities: Option<Pair<String>>,
    printings: Option<HashMap<String, String>>,
    identity_printings: Option<HashMap<String, String>>,
    score: Option<Value>,
    scorecards: Option<Scorecards>,
    guest_expires_at: Option<i64>,
    open_expires_at: Option<i64>,
    replay_expires_at: Option<i64>,
    last_active_at: Option<i64>,
    replay_expired: Option<bool>,
    playback_only: Option<bool>,
    heist: Option<Value>,
    heist_seed: Option<String>,
    heist_abandoned: Option<bool>,
    puzzle: Option<String>,
    solved: Option<bool>,
    puzzle_solved_at: Option<i64>,
    chapter: Option<i32>,
    campaign: Option<String>,
    run_id: Option<String>,
    story_flags: Option<Value>,
    mission: Option<String>,
    full_game: Option<bool>,
    lesson: Option<String>,
    seed: Option<String>,
    older_lesson_deal: Option<bool>,
    level: Option<i32>,
    shares: Vec<Side>,
    votes: Vec<String>,
    granted_view: Option<Side>,
    replay_revealed: Option<bool>,
    swap_sides: Option<bool>,
}

#[derive(Deserialize)]
struct Printing {
    code: String,
}

static CATALOG: LazyLock<HashMap<String, Vec<Printing>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/poolPrintings.json"))
        .expect("invalid card printings")
});

fn public_printings(
    identities: Option<&Pair<String>>,
    pins: Option<&HashMap<String, String>>,
) -> Option<Value> {
    let (ids, pins) = (identities?, pins?);
    let mut choices = json!({});
    for card in [&ids.corp, &ids.runner] {
        if let Some(code) = pins.get(card)
            && CATALOG
                .get(card)
                .is_some_and(|choices| choices.iter().any(|p| &p.code == code))
        {
            choices[card] = json!(code);
        }
    }
    choices
        .as_object()
        .is_some_and(|o| !o.is_empty())
        .then_some(choices)
}

// Only legacy campaign saves can lack story flags. Recover them from
// the original decks without returning those decks or their card lists.
fn story_flags(m: &Save, rules: &Rules) -> Option<Value> {
    if let Some(flags) = &m.story_flags {
        return Some(flags.clone());
    }
    let chapter = m.chapter?;
    let conduit = m
        .seats
        .runner
        .deck
        .as_ref()
        .and_then(|d| d.cards.as_ref()?.conduit)
        .unwrap_or(0)
        != 0;
    let mirror = m
        .seats
        .corp
        .deck
        .as_ref()
        .is_some_and(|d| d.identity == rules.mirror);
    let mut flags = json!({});
    if matches!(chapter, 3 | 6 | 7 | 8 | 10) {
        flags["route"] = json!(if conduit { "conduit" } else { "docklands" });
    }
    if matches!(chapter, 5 | 7 | 9 | 10) {
        let decoy = if chapter == 5 { conduit } else { mirror };
        flags["custody"] = json!(if decoy { "decoy" } else { "vault" });
    }
    if chapter == 8 {
        flags["record"] = json!(if mirror { "signed" } else { "inside" });
    }
    if chapter == 10 {
        flags["address"] = json!(if m.seats.corp.owner == "AI" {
            "renew"
        } else {
            "seal"
        });
    }
    Some(flags)
}

fn heist_reveal(m: &Save, rules: &Rules) -> Option<Value> {
    let h = m.heist.as_ref()?;
    let seed = m.heist_seed.as_ref()?;
    if m.winner.is_none()
        || h.get("sites").is_none_or(Value::is_null)
        || h["job"] != "hq"
        || seed.is_empty()
    {
        return None;
    }
    let division = h["division"]
        .as_str()
        .or(h["corp"].as_str())
        .unwrap_or("jinteki");
    let plans = rules.plans.get(division).filter(|v| !v.is_empty())?;
    let draw = Sha256::digest(seed);
    let ice = ["barrier", "code gate", "sentry"];
    Some(
        json!({ "plan": plans[draw[6] as usize % plans.len()], "ice": ice[draw[0] as usize % ice.len()] }),
    )
}

fn owns(sides: &[String], side: &str) -> bool {
    sides.iter().any(|s| s == side)
}

fn both(sides: &[String]) -> bool {
    owns(sides, "corp") && owns(sides, "runner")
}

/// A recording may only use a completed match belonging to the requester.
/// Callers still enforce replay expiry and any cross-seat sharing grants.
pub fn finished_brief(
    data: &str,
    id: &str,
    corp: &str,
    runner: &str,
    owner: &str,
    now: i64,
) -> Option<Value> {
    let keys = Keys { id, corp, runner };
    seat_brief(data, keys, owner, now, &LEGACY, Scope::Finished).map(|r| r.brief)
}

/// Keep the verified owner and sharing decision beside the public response.
/// The browser receives only the brief.
pub struct Recording {
    pub brief: Value,
    pub consent: Consent,
}

/// A retained TypeScript game may still be in progress. Expose only the
/// requesting seat's history metadata, including expiry, even when that
/// game has no native continuation. This is never a playable Match.
pub fn recording(
    data: &str,
    id: &str,
    corp: &str,
    runner: &str,
    owner: &str,
    now: i64,
) -> Option<Recording> {
    let keys = Keys { id, corp, runner };
    let mut row = seat_brief(data, keys, owner, now, &LEGACY, Scope::History)?;
    let game = &mut row.brief;
    let unfinished = game["winner"].is_null();
    let room = game["room"].is_string();
    if unfinished {
        game["readOnly"] = true.into();
        game["shared"] = false.into();
        game["rematched"] = false.into();
    }
    if room {
        // The old room cannot accept votes. Keep the result and verified
        // replay grants, including a side swap both players agreed to.
        game["archivedRoom"] = true.into();
        if game["rematched"] != true {
            game.as_object_mut()?.remove("swapSides");
        }
    }
    if unfinished || room {
        game["share"] = false.into();
        game["rematch"] = false.into();
        if let Some(other) = game.get_mut("opponent") {
            other["share"] = false.into();
            other["rematch"] = false.into();
        }
    }
    Some(row)
}

/// Project the player's own legacy record. Never serialize the second
/// result: the opponent's owner is only a grouping key for head-to-head totals.
pub fn profile_brief(
    data: &str,
    id: &str,
    corp: &str,
    runner: &str,
    owner: &str,
    now: i64,
) -> Option<(Value, String)> {
    let keys = Keys { id, corp, runner };
    let game = seat_brief(data, keys, owner, now, &LEGACY, Scope::Profile)?.brief;
    let opponent = if owner == corp { runner } else { corp };
    Some((game, opponent.to_owned()))
}

fn seat_brief(
    data: &str,
    keys: Keys<'_>,
    owner: &str,
    now: i64,
    rules: &Rules,
    scope: Scope,
) -> Option<Recording> {
    if owner == "AI" || owner.is_empty() {
        return None;
    }
    let mut m: Save = serde_json::from_str(data).ok()?;
    let Pair { corp, runner } = &m.seats;
    if m.id != keys.id
        || corp.owner != keys.corp
        || runner.owner != keys.runner
        || corp.owner == runner.owner
    {
        return None;
    }
    let (actor, opponent) = if corp.owner == owner {
        (Side::Corp, runner)
    } else if runner.owner == owner {
        (Side::Runner, corp)
    } else {
        return None;
    };

    let side = actor.name();
    let rival = actor.other().name();
    let solo = m.room.is_none() && opponent.owner == "AI";
    let winner = m.winner.is_some();
    let open_expired = !winner && m.open_expires_at.is_some_and(|at| at <= now);
    let pruned = m.replay_expired == Some(true);
    let expired = winner && (pruned || m.replay_expires_at.is_some_and(|at| at <= now));
    if m.guest_expires_at.is_some_and(|at| at <= now)
        || (scope == Scope::Finished && !winner)
        || (scope == Scope::Profile
            && open_expired
            && !(m.puzzle.is_some() && m.solved == Some(true)))
    {
        return None;
    }
    if solo && m.level == Some(rules.legacy_adaptive_level) && !winner && !open_expired {
        m.level = Some(1);
        if m.heist.is_none()
            && m.puzzle.is_none()
            && m.chapter.is_none()
            && m.lesson.is_none()
            && m.run_id.is_none()
        {
            m.title.clone_from(&rules.medium_title);
        }
    }
    if let (Some(c), Some(r)) = (&corp.deck, &runner.deck) {
        m.identities = Some(Pair {
            corp: c.identity.clone(),
            runner: r.identity.clone(),
        });
        if let (Some(c), Some(r)) = (&c.format, &r.format)
            && !c.is_empty()
            && !r.is_empty()
        {
            m.deck_formats = Some(Pair {
                corp: c.clone(),
                runner: r.clone(),
            });
        }
    }
    let pins = public_printings(
        m.identities.as_ref(),
        m.printings.as_ref().or(m.identity_printings.as_ref()),
    );
    let older = if pruned {
        m.older_lesson_deal
    } else {
        m.lesson
            .as_ref()
            .is_some_and(|lesson| rules.lessons.get(lesson) != m.seed.as_ref())
            .then_some(true)
    };
    let mode = match &m.heist {
        Some(h) if h["job"] == "hq" => Mode::FinalRaid,
        Some(_) => Mode::Heist,
        None if m.heist_seed.is_some() || m.heist_abandoned == Some(true) => Mode::Heist,
        None => Mode::Ordinary,
    };
    let consent = Consent::for_seat(
        actor,
        &opponent.owner,
        m.room.is_some(),
        mode,
        &m.shares,
        m.granted_view,
    );
    let shared = !expired && consent.shared();

    // Explicit whitelist. The opponent's link is resolved from today's
    // public player card, and only on a history page, never on an open table.
    let mut game = json!({
        "id": m.id, "room": m.room, "title": m.title, "at": m.at, "revision": m.revision,
        "branch": m.branch, "winner": m.winner, "winCondition": m.win_condition, "reason": m.reason,
        "deckFormats": m.deck_formats, "identities": m.identities, "identityPrintings": pins,
        "score": m.score, "guestExpiresAt": m.guest_expires_at, "openExpiresAt": m.open_expires_at,
        "heist": m.heist, "heistAbandoned": m.heist_abandoned, "heistReveal": heist_reveal(&m, rules),
        "puzzle": m.puzzle, "solved": m.solved, "puzzleSolvedAt": m.puzzle_solved_at,
        "chapter": m.chapter, "campaign": m.campaign, "runId": m.run_id, "storyFlags": story_flags(&m, rules),
        "mission": m.mission, "fullGame": m.full_game, "lesson": m.lesson, "olderLessonDeal": older,
        "level": m.level, "side": side, "shared": shared, "share": !expired && m.shares.contains(&actor),
        "rematch": !expired && owns(&m.votes, side), "rematched": both(&m.votes), "swapSides": m.swap_sides,
    });
    if m.room.is_some() {
        let mut other = json!({
            "name": opponent.name,
            "share": !expired && m.shares.contains(&actor.other()),
            "rematch": !expired && owns(&m.votes, rival),
        });
        if let Some(account) = opponent.account {
            other["account"] = json!(account);
        }
        game["opponent"] = other;
    }
    if winner {
        let reopen = if m.playback_only == Some(true) {
            0
        } else {
            m.last_active_at
                .map(|at| at.saturating_add(rules.reopen_window))
                .unwrap_or(0)
        };
        game["reopenExpiresAt"] = json!(reopen);
        // A reconstruction can cross the earlier of these two deadlines.
        // Recheck that same bound on the public brief before returning it.
        game["replayExpiresAt"] = json!(
            m.guest_expires_at
                .into_iter()
                .chain(m.replay_expires_at)
                .min()
        );
        if (expired || scope == Scope::Profile)
            && let Some(scores) = m.scorecards
            && scores.branch == m.branch
        {
            game["totals"] = if side == "corp" {
                scores.corp
            } else {
                scores.runner
            };
        }
        if expired {
            game["replayExpired"] = json!(true);
        } else {
            game["replayRevealed"] = json!(m.replay_revealed);
            game["grantedView"] = json!(consent.granted());
        }
    } else if open_expired && scope == Scope::History {
        game["openExpired"] = json!(true);
    }
    game.as_object_mut()?.retain(|_, v| !v.is_null());
    Some(Recording {
        brief: game,
        consent,
    })
}

#[cfg(test)]
mod tests {
    use super::{finished_brief, profile_brief, recording};
    use serde_json::json;

    #[test]
    fn archived_rooms_keep_the_result_and_replay_consent_without_pending_offers() {
        let mut saved = json!({
            "id":"old", "room":"table", "title":"Past game", "at":1, "winner":"runner",
            "seats":{"corp":{"name":"C","owner":"alice"},"runner":{"name":"R","owner":"bob"}},
            "revision":7,"branch":2,"votes":["corp"],"swapSides":true,"shares":["runner"]
        });
        let read = |data: &str, owner| recording(data, "old", "alice", "bob", owner, 10).unwrap();
        for owner in ["alice", "bob"] {
            let row = read(&saved.to_string(), owner);
            let game = row.brief;
            assert_eq!(game["archivedRoom"], true);
            assert_eq!(game["room"], "table");
            for player in [&game, &game["opponent"]] {
                assert_eq!(player["rematch"], false);
                assert_eq!(player["share"], false);
            }
            assert_eq!(game["rematched"], false);
            assert!(game.get("swapSides").is_none());
            assert!(!row.consent.shared() && row.consent.granted().is_none());
        }

        saved["votes"] = json!(["corp", "runner"]);
        saved["grantedView"] = "runner".into();
        let row = read(&saved.to_string(), "alice");
        assert_eq!(row.brief["rematched"], true);
        assert_eq!(row.brief["swapSides"], true);
        assert_eq!(row.brief["grantedView"], "runner");
        assert_eq!(row.consent.granted(), Some(trace7_command::Side::Runner));
        assert!(!row.consent.shared());

        saved["shares"] = json!(["runner", "corp"]);
        let row = read(&saved.to_string(), "bob");
        assert_eq!(row.brief["shared"], true);
        assert!(row.brief.get("grantedView").is_none());
        assert!(row.consent.shared());
    }

    #[test]
    fn recorded_consent_requires_the_exact_donor_and_protects_prep_raids() {
        let mut saved = json!({
            "id":"room", "room":"table", "at":1, "title":"Past game", "winner":"runner",
            "seats":{"corp":{"name":"C","owner":"alice"},"runner":{"name":"R","owner":"bob"}},
            "revision":3,"branch":0,"votes":[],"shares":["runner"],"grantedView":"corp"
        });
        let read = |data: &str, corp| recording(data, "room", corp, "bob", "bob", 10).unwrap();
        for shares in [json!(["runner"]), json!([]), json!(["corp", "corp"])] {
            saved["shares"] = shares;
            let row = read(&saved.to_string(), "alice");
            assert!(row.brief.get("grantedView").is_none());
            assert!(!row.consent.shared() && row.consent.granted().is_none());
        }
        saved["shares"] = json!(["corp"]);
        let row = read(&saved.to_string(), "alice");
        assert_eq!(row.brief["grantedView"], "corp");
        assert_eq!(row.consent.granted(), Some(trace7_command::Side::Corp));
        assert!(!row.consent.shared());
        saved["room"] = json!(null);
        let row = read(&saved.to_string(), "alice");
        assert!(!row.consent.shared() && row.consent.granted().is_none());
        saved["seats"]["corp"]["owner"] = "AI".into();
        let solo = read(&saved.to_string(), "AI");
        assert!(solo.consent.solo());
        assert!(solo.brief.get("archivedRoom").is_none());
        saved["heist"] = json!({"job":"archives"});
        let row = read(&saved.to_string(), "AI");
        assert!(row.brief.get("grantedView").is_none());
        assert!(!row.consent.shared() && row.consent.granted().is_none());
        saved["heist"] = json!({"job":"hq"});
        let row = read(&saved.to_string(), "AI");
        assert!(row.consent.solo());
        assert!(row.brief.get("grantedView").is_none());
    }

    #[test]
    fn an_archived_replay_cannot_outlast_either_deadline() {
        let mut saved = json!({
            "id":"solo","title":"Guest","at":1,"winner":"runner","branch":0,"revision":2,
            "votes":[],"shares":[],"seats":{"corp":{"name":"C","owner":"AI"},
            "runner":{"name":"R","owner":"guest"}}
        });
        for (guest, replay) in [(30, 60), (60, 30)] {
            saved["guestExpiresAt"] = json!(guest);
            saved["replayExpiresAt"] = json!(replay);
            let data = saved.to_string();
            let read = |now| recording(&data, "solo", "AI", "guest", "guest", now);
            assert_eq!(read(29).unwrap().brief["replayExpiresAt"], 30);
            if guest == 30 {
                assert!(read(30).is_none());
            } else {
                assert_eq!(read(30).unwrap().brief["replayExpired"], true);
            }
        }
    }

    #[test]
    fn legacy_seats_require_consistent_ownership_and_current_scorecards() {
        let mut saved = json!({
            "id":"known", "room":"table", "at":10, "title":"Test", "winner":"runner",
            "seats":{"corp":{"name":"A","owner":"alice"}, "runner":{"name":"B","owner":"bob"}},
            "revision":4,"branch":1,"votes":[],"shares":[],"seed":"private",
            "scorecards":{"branch":1,"corp":{"basicDraw":2},"runner":{"basicDraw":1}},
        });
        let brief = |data: &str, name| finished_brief(data, "known", "alice", "bob", name, 90);
        let profile = |data: &str| profile_brief(data, "known", "alice", "bob", "bob", 90);
        let text = saved.to_string();
        let (game, opponent) = profile(&text).unwrap();
        assert_eq!(opponent, "alice");
        assert_eq!(game["totals"], json!({"basicDraw":1}));
        assert!(!game.to_string().contains("private"));
        assert!(brief(&text, "outsider").is_none());
        assert!(brief(&text, "bob").unwrap().get("totals").is_none());
        saved["scorecards"].as_object_mut().unwrap().remove("corp");
        let one_seat = saved.to_string();
        assert_eq!(profile(&one_seat).unwrap().0["totals"], game["totals"]);
        let (other, _) = profile_brief(&one_seat, "known", "alice", "bob", "alice", 90).unwrap();
        assert!(other.get("totals").is_none());
        saved["branch"] = json!(2);
        assert!(
            profile(&saved.to_string())
                .unwrap()
                .0
                .get("totals")
                .is_none()
        );
        saved["seats"]["corp"]["owner"] = json!("other");
        assert!(profile(&saved.to_string()).is_none());
        assert!(brief(&saved.to_string(), "bob").is_none());
    }
}
