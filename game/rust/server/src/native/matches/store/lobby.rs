//! Newest first. Beyond the first archive page only send actionable rooms,
//! ongoing games, and evidence needed by the home screen and progression.
use super::{Entry, PAGE};
use crate::native::rooms::course;
#[cfg(test)]
use serde_json::Value;
use std::collections::HashSet;

#[derive(Default)]
struct Progress {
    wins: [bool; 2],
    heist: bool,
    solo: bool,
    chapters: HashSet<u64>,
    lessons: HashSet<&'static str>,
    attempts: HashSet<String>,
    solves: HashSet<String>,
}

impl Progress {
    fn retain(&mut self, entry: &Entry, now: u64) -> bool {
        if entry.is_heist() {
            return !std::mem::replace(&mut self.heist, true);
        }
        let g = &entry.brief;
        if let Some(puzzle) = g["puzzle"].as_str() {
            let attempt = self.attempts.insert(puzzle.into());
            let solve = g["solved"] == true && self.solves.insert(puzzle.into());
            return attempt || solve;
        }
        if g["winner"].is_null() {
            return false;
        }
        let replay =
            g["replayExpired"] != true && g["replayExpiresAt"].as_u64().is_none_or(|t| t > now);
        let skirmish = replay
            && g["room"].is_null()
            && g["chapter"].is_null()
            && g["lesson"].is_null()
            && g["runId"].is_null()
            && !std::mem::replace(&mut self.solo, true);
        let offer = replay
            && g["room"].is_string()
            && g["rematched"] != true
            && (g["rematch"] == true || g["opponent"]["rematch"] == true);
        let win = g["winner"] == g["side"]
            && !std::mem::replace(&mut self.wins[usize::from(g["side"] == "runner")], true);
        let lesson = course::completed(g).is_some_and(|id| self.lessons.insert(id));
        let chapter = g["campaign"] == "second-shift"
            && g["runId"]
                .as_str()
                .is_some_and(|s| !matches!(s, "lessons" | "practice" | ""))
            && g["chapter"]
                .as_u64()
                .is_some_and(|n| self.chapters.insert(n));
        skirmish || offer || win || lesson || chapter
    }
}

pub(super) fn select(games: Vec<Entry>, now: u64) -> Vec<Entry> {
    let mut seen = Progress::default();
    // Only the latest job anchors an abandoned attempt. Never revive an
    // older completed prep when a later entry expires.
    let mut heist_seen = false;
    games
        .into_iter()
        .filter(|entry| {
            let g = &entry.brief;
            let latest = entry.is_heist() && !std::mem::replace(&mut heist_seen, true);
            g["openExpired"] != true || latest || (g["puzzle"].is_string() && g["solved"] == true)
        })
        .enumerate()
        .filter_map(|(i, entry)| {
            // Observe the whole first page before deciding which older games
            // still add evidence. A game can complete a lesson and be a win.
            let milestone = seen.retain(&entry, now);
            (i < PAGE || entry.brief["winner"].is_null() || milestone).then_some(entry)
        })
        .collect()
}

#[test]
fn an_expired_solo_does_not_mask_a_playable_rematch_or_older_course_progress() {
    use serde_json::json;
    let row = |brief| Entry::projected(brief, String::new());
    let mut games = (0..PAGE)
        .map(|_| row(json!({"room":"table","side":"corp","winner":"runner"})))
        .collect::<Vec<_>>();
    games.extend([
        row(json!({"id":"expired","side":"corp","winner":"runner","replayExpiresAt":90})),
        row(json!({"id":"last","side":"corp","winner":"runner"})),
        row(json!({"id":"old","side":"corp","winner":"runner"})),
        row(json!({"id":"lesson","runId":"lessons","lesson":"corpGame","side":"corp","winner":"runner","reason":"Agenda points"})),
        row(json!({"id":"offer","room":"table","side":"corp","winner":"runner","rematch":true})),
        row(json!({"id":"accepted","room":"table","side":"corp","winner":"runner","rematch":true,"rematched":true})),
    ]);
    let lobby = select(games, 100);
    let remaining: Vec<_> = lobby[PAGE..]
        .iter()
        .map(|g| g.brief["id"].as_str().unwrap())
        .collect();
    assert_eq!(remaining, ["last", "lesson", "offer"]);
}

#[cfg(test)]
mod progression;
