//! Legacy saves can identify a lesson by seat and chapter. Use one mapping
//! for the profile count, lobby progression and the archive's lesson title.
use serde_json::Value;

const EXERCISES: [(&str, &str); 9] = [
    ("firstRun", "Steal your first agenda"),
    ("corpIntro", "Protect an agenda"),
    ("runnerIntro", "Get past a barrier"),
    ("runnerBreakers", "Match breakers to ice"),
    ("runnerTerms", "Search the Corp’s deck"),
    ("corpFlatline", "Catch a tagged Runner"),
    ("runnerTrace", "Cover your tracks"),
    ("corpGame", "First Corp game"),
    ("runnerGame", "First Runner game"),
];
pub const COUNT: usize = EXERCISES.len();

pub fn exercise(b: &Value) -> Option<(&'static str, &'static str)> {
    if b["runId"] != "lessons" || (!b["chapter"].is_null() && b["campaign"] != "second-shift") {
        return None;
    }
    let id = match b["lesson"].as_str() {
        Some(key) => key,
        None => match (b["side"].as_str()?, b["chapter"].as_u64()) {
            ("corp", None) => "corpGame",
            ("runner", None) => "runnerGame",
            ("corp", Some(4)) => "corpIntro",
            ("corp", Some(7)) => "corpFlatline",
            ("runner", Some(1)) => "runnerIntro",
            ("runner", Some(2)) => "runnerTerms",
            ("runner", Some(3)) => "runnerTrace",
            _ => return None,
        },
    };
    EXERCISES.iter().copied().find(|(key, _)| *key == id)
}

pub fn completed(b: &Value) -> Option<&'static str> {
    let (id, _) = exercise(b)?;
    let finish = b["winCondition"].as_str().or_else(|| b["reason"].as_str());
    (!b["winner"].is_null()
        && (b["winner"] == b["side"]
            || matches!(id, "corpGame" | "runnerGame")
                && matches!(
                    finish,
                    Some(
                        "points"
                            | "Agenda points"
                            | "flatline"
                            | "Flatline"
                            | "exhaustion"
                            | "R&D exhausted"
                    )
                )))
    .then_some(id)
}

#[cfg(test)]
mod tests;
