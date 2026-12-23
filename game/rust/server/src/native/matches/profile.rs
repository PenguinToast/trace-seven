//! Resolve a seat's result before producing the display brief. A live
//! Heist stores a private deal and a retained one stores a signed result.
//! Neither of those fields belongs in an account profile.
use super::{ARCHIVE, Match, Result, Side, UNAVAILABLE, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Multiplayer,
    Skirmish,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    Draw,
    Unfinished,
}

pub struct Record {
    pub brief: Value,
    pub opponent: String,
    mode: Mode,
    pub outcome: Outcome,
    pub side: Side,
    pub identity: Option<String>,
    pub totals: Vec<(&'static str, u64)>,
    finish: Option<&'static str>,
}

impl Record {
    pub fn native(data: Value, id: &str, owner: &str) -> Result<Self> {
        let game: Match = serde_json::from_value(data).map_err(|_| ARCHIVE)?;
        if game.id != id {
            return Err(UNAVAILABLE.into());
        }
        let side = game.seat(owner)?;
        game.check_result()?;
        let opponent = game.owner(side.other());
        let mode = if game.is_heist() {
            Mode::Other
        } else {
            mode(opponent, |key| game.option(key))
        };
        Ok(Self {
            mode,
            side,
            outcome: outcome(side, game.winner.map(super::GameResult::name)),
            opponent: rival(opponent, game.option("level")),
            identity: game.deck(side).identity.clone(),
            finish: game.win_condition.as_deref().and_then(finish),
            totals: game
                .scorecard()
                .map(|t| metrics(side, t))
                .unwrap_or_default(),
            brief: game.brief(side),
        })
    }

    /// Old matches only have a validated, seat-filtered archive summary.
    pub fn archived(brief: Value, opponent: String) -> Option<Self> {
        let side = match brief["side"].as_str()? {
            "corp" => Side::Corp,
            "runner" => Side::Runner,
            _ => return None,
        };
        Some(Self {
            mode: mode(&opponent, |key| &brief[key]),
            outcome: outcome(side, brief["winner"].as_str()),
            identity: brief["identities"][side.name()].as_str().map(str::to_owned),
            opponent: rival(&opponent, &brief["level"]),
            finish: brief["winCondition"]
                .as_str()
                .or_else(|| brief["reason"].as_str())
                .and_then(finish),
            totals: metrics(side, &brief["totals"]),
            side,
            brief,
        })
    }

    pub fn counts_for(&self, mode: Mode) -> bool {
        self.mode == mode && self.outcome != Outcome::Unfinished
    }

    pub fn won(&self) -> bool {
        self.outcome == Outcome::Won
    }

    pub fn finish(&self) -> Option<&'static str> {
        self.finish
    }
}

fn mode<'a>(opponent: &str, field: impl Fn(&'static str) -> &'a Value) -> Mode {
    if field("room").is_string() {
        Mode::Multiplayer
    } else if opponent == "AI"
        && ["heist", "puzzle", "chapter", "lesson", "runId"]
            .iter()
            .all(|key| field(key).is_null())
    {
        Mode::Skirmish
    } else {
        Mode::Other
    }
}

fn rival(owner: &str, level: &Value) -> String {
    if owner == "AI" {
        format!("AI:{}", level.as_u64().unwrap_or_default())
    } else {
        owner.to_owned()
    }
}

fn outcome(side: Side, winner: Option<&str>) -> Outcome {
    match winner {
        Some("draw") => Outcome::Draw,
        Some(w) if w == side.name() => Outcome::Won,
        Some("runner" | "corp") => Outcome::Lost,
        _ => Outcome::Unfinished,
    }
}

// Unknown historical captions may contain private free text.
fn finish(condition: &str) -> Option<&'static str> {
    Some(match condition {
        "points" | "Agenda points" => "points",
        "flatline" | "Flatline" => "flatline",
        "exhaustion" | "R&D exhausted" => "exhaustion",
        "concession" | "Concession" => "concession",
        "simultaneousPoints" | "Both players reached the agenda point goal" => "simultaneousPoints",
        "jeitinho" | "Three assassination agendas" => "jeitinho",
        "superdeep_borehole" | "Superdeep Borehole" => "superdeep_borehole",
        _ => return None,
    })
}

/// Missing archive metrics do not count toward coverage, even as zeroes.
fn metrics(side: Side, t: &Value) -> Vec<(&'static str, u64)> {
    let mut values = Vec::new();
    for key in [
        "agendas",
        "spent",
        "nonPool",
        "draws",
        "installs",
        "plays",
        "basicCredit",
        "basicDraw",
    ] {
        if let Some(value) = t[side.name()][key].as_u64() {
            values.push((key, value));
        }
    }
    if let (Some(runs), Some(success)) = (t["runs"].as_u64(), t["successfulRuns"].as_u64()) {
        values.extend([("runs", runs), ("successfulRuns", success)]);
    }
    let key = if side == Side::Corp {
        "fired"
    } else {
        "broken"
    };
    if let Some(value) = t[key].as_u64() {
        values.push((key, value));
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_regular_solo_counts_as_skirmish_before_and_after_raid_retention() {
        let mut data = json!({
            "id":"solo","seed":"private","title":"Solo","revision":1,"branch":0,"head":1,"at":1,
            "seats":{"corp":{"owner":"AI","name":"AI","account":false,"deck":{"format":"standard"}},
            "runner":{"owner":"owner","name":"Runner","account":true,"deck":{"identity":"id","format":"standard"}}},
            "winner":"runner","score":{},"winCondition":"points",
            "scorecard":{"branch":0,"totals":{"runner":{"spent":3},"corp":{"spent":9}}}
        });
        let solo = Record::native(data.clone(), "solo", "owner").unwrap();
        assert!(solo.counts_for(Mode::Skirmish) && solo.won());
        assert_eq!(solo.totals, [("spent", 3)]);
        for (key, private) in [
            ("heistSeed", json!("private-deal")),
            ("heistResult", json!({"package":"private-deal"})),
        ] {
            data[key] = private;
            let raid = Record::native(data.clone(), "solo", "owner").unwrap();
            assert!(!raid.counts_for(Mode::Skirmish));
            assert!(!raid.counts_for(Mode::Multiplayer));
            assert!(!raid.brief.to_string().contains("private-deal"));
            data.as_object_mut().unwrap().remove(key);
        }
    }
}
