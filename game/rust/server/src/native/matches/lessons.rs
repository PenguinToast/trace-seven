//! Server-owned lesson deals. Scripts only choose from legal offers. The
//! match timeline owns every move, including the opening walkthrough.
mod cues;

use super::{
    ARCHIVE, INVALID, ManualMatch, Match, Point, Result, Side, Timing, plan::Choice,
    timeline::Input,
};
use crate::native::rooms::{course, deck};
use cues::Step;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{LazyLock, OnceLock};
use tokio_postgres::Transaction;

const INVALID_LESSON: &str = "No lesson for this setup";
const INCOMPATIBLE: &str = "This lesson cannot continue with the current rules.";

static LESSONS: LazyLock<Vec<Lesson>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("lessons/course.json")).expect("lesson scripts")
});

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Lesson {
    key: String,
    side: Side,
    chapter: Option<u64>,
    player: String,
    opponent: String,
    seed: String,
    mission: Option<String>,
    setup: Option<Value>,
    swap: Option<Swap>,
    #[serde(default)]
    open_hands: bool,
    steps: Vec<Step>,
    #[serde(skip)]
    verified: OnceLock<bool>,
}
#[derive(Deserialize)]
struct Swap {
    remove: String,
    add: String,
}

pub(in crate::native) struct Deal {
    pub title: &'static str,
    pub player: Value,
    pub opponent: Value,
    pub options: Value,
}

pub(in crate::native) fn select(p: &Value, side: trace7_command::Side) -> Result<Deal> {
    let chapter = p
        .get("chapter")
        .map(|n| n.as_u64().ok_or(INVALID_LESSON))
        .transpose()?;
    let selected = p
        .get("lesson")
        .map(|s| s.as_str().ok_or(INVALID_LESSON))
        .transpose()?;
    let (key, title) = course::exercise(&json!({"runId":"lessons","lesson":selected,
        "chapter":chapter,"campaign":"second-shift","side":side}))
    .ok_or(INVALID_LESSON)?;
    let script = find(key)
        .filter(|l| l.side.name() == side.name() && (chapter.is_none() || l.chapter == chapter))
        .ok_or(INVALID_LESSON)?;
    let player = deck::opponent(&json!(script.player), side)?;
    let mut opponent = deck::opponent(&json!(script.opponent), side.other())?;
    if let Some(swap) = &script.swap {
        let counts = &mut opponent["cards"];
        let n = counts[&swap.remove]
            .as_u64()
            .filter(|n| *n > 1)
            .ok_or(INCOMPATIBLE)?;
        counts[&swap.remove] = (n - 1).into();
        counts[&swap.add] = (counts[&swap.add].as_u64().unwrap_or(0) + 1).into();
        opponent = deck::opponent(&opponent, side.other())?;
    }
    let mut options = json!({"runId":"lessons","lesson":key});
    if let Some(chapter) = script.chapter {
        options["chapter"] = chapter.into();
        options["campaign"] = "second-shift".into();
        options["storyFlags"] = json!({});
    }
    if let Some(mission) = &script.mission {
        options["mission"] = mission.as_str().into();
    }
    if let Some(setup) = &script.setup {
        options["setup"] = setup.clone();
    }
    Ok(Deal {
        title,
        player,
        opponent,
        options,
    })
}

fn find(key: &str) -> Option<&'static Lesson> {
    LESSONS.iter().find(|s| s.key == key)
}

impl Lesson {
    fn game(&self, decks: &[u8]) -> Result<ManualMatch> {
        match &self.mission {
            Some(mission) => {
                ManualMatch::from_mission(&self.seed, decks, mission, self.setup.as_ref())
            }
            None => ManualMatch::from_decks(&self.seed, decks),
        }
    }

    // Check each seeded exercise once per binary. A new card definition can
    // make a registration legal before all of its scripted moves are legal.
    fn verify(&self, mut game: ManualMatch) -> Result<()> {
        let mut timing = Timing::smart();
        for (n, step) in self.steps.iter().enumerate() {
            let side = step.side(self.side);
            let v = game.acting_view(side).ok_or_else(|| {
                format!(
                    "{} step {} expected {side:?}, got {:?} {}",
                    self.key,
                    n + 1,
                    game.trusted_game().side,
                    game.trusted_game().phase_name()
                )
            })?;
            let i = step.target(&v).ok_or_else(|| {
                format!(
                    "{} step {} no selection at {} ({})",
                    self.key,
                    n + 1,
                    v["phase"],
                    v["actions"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|a| format!("{} {}", a["kind"], a["id"]))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?;
            let action = &v["actions"][i];
            let choice = if step.keep.is_empty() {
                Choice::from(i)
            } else {
                let mut keep = step.keep.clone();
                let count = action["discardCount"].as_u64().ok_or(INCOMPATIBLE)? as usize;
                let mut ids = vec![];
                for f in v[side.name()]["hand"].as_array().ok_or(INCOMPATIBLE)? {
                    if let Some(i) = keep.iter().position(|id| f["id"] == *id) {
                        keep.remove(i);
                    } else if ids.len() < count {
                        ids.push(f["uid"].as_str().ok_or(INCOMPATIBLE)?.to_owned());
                    }
                }
                if !keep.is_empty() {
                    return Err(INCOMPATIBLE.into());
                }
                Choice::with_discards(i, ids)
            };
            timing.configure(&mut game);
            choice.apply(&mut game, side, action)?;
            timing.settle(&mut game)?;
        }
        let continues = matches!(self.key.as_str(), "corpGame" | "runnerGame" | "runnerTerms");
        if game.trusted_game().winner != (!continues).then_some(self.side) {
            return Err(format!("{} ended with unexpected outcome", self.key));
        }
        Ok(())
    }
}

struct Guide {
    lesson: &'static Lesson,
    pos: usize,
}

pub(super) enum Progress {
    Unchanged,
    Complete,
    PracticeBreak,
}

impl Guide {
    fn step(&self) -> Option<&'static Step> {
        self.lesson.steps.get(self.pos)
    }
    fn pick(&self, v: &Value) -> Result<usize> {
        let step = self.step().ok_or(INCOMPATIBLE)?;
        if v["side"] != step.side(self.lesson.side).name() {
            return Err(INCOMPATIBLE.into());
        }
        step.target(v).ok_or_else(|| INCOMPATIBLE.into())
    }
}

impl Match {
    pub(super) fn open_lesson(&mut self, decks: &[u8]) -> Result<ManualMatch> {
        let script = self
            .option("lesson")
            .as_str()
            .and_then(find)
            .ok_or(INVALID_LESSON)?;
        if self.option("runId") != "lessons"
            || self.owner(script.side.other()) != "AI"
            || !self.option("room").is_null()
        {
            return Err(INVALID_LESSON.into());
        }
        let game = script.game(decks)?;
        if !script
            .verified
            .get_or_init(|| script.verify(game.clone()).is_ok())
        {
            return Err("This lesson is unavailable with the current rules.".into());
        }
        self.seed = script.seed.clone();
        Ok(game)
    }

    fn guide(&self) -> Option<Guide> {
        if self.option("runId") != "lessons"
            || self.option("unguided") == true
            || !self.option("room").is_null()
        {
            return None;
        }
        let lesson = find(self.option("lesson").as_str()?)?;
        let pos = self.option("lessonSteps").as_array().map_or(0, Vec::len);
        (self.seed == lesson.seed
            && self.owner(lesson.side.other()) == "AI"
            && (pos < lesson.steps.len() || self.winner.is_some() && lesson.open_hands))
            .then_some(Guide { lesson, pos })
    }

    pub(super) fn leave_guide(&mut self) {
        self.settings.insert("unguided".into(), true.into());
    }

    pub(super) fn rewind_guide(&mut self, target: i32) {
        if let Some(list) = self
            .settings
            .get_mut("lessonSteps")
            .and_then(Value::as_array_mut)
        {
            list.retain(|rev| rev.as_i64().is_some_and(|r| r <= target.into()));
        }
    }

    pub(super) fn guided_bot(&self, v: &Value) -> Result<Option<usize>> {
        self.guide().map(|guide| guide.pick(v)).transpose()
    }

    pub(super) async fn prelude(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        point: &mut Point,
    ) -> Result<()> {
        while let Some(guide) = self.guide() {
            let Some(step) = guide.step().filter(|s| s.prelude) else {
                break;
            };
            let side = step.side(guide.lesson.side);
            let view = game.acting_view(side).ok_or(INCOMPATIBLE)?;
            let i = guide.pick(&view)?;
            *point = self
                .advance(tx, game, point, side, Input::Move(i.into()))
                .await?;
        }
        Ok(())
    }

    pub(super) fn follow(
        &mut self,
        game: &ManualMatch,
        side: Side,
        choice: &Choice,
    ) -> Result<Progress> {
        let Some(guide) = self.guide() else {
            return Ok(Progress::Unchanged);
        };
        let step = guide.step().ok_or(INCOMPATIBLE)?;
        let v = game.acting_view(side).ok_or(INVALID)?;
        let index = guide.pick(&v)?;
        let option = &v["actions"][choice.index];
        let allowed = step.accepts(&v, option);
        if choice.index != index && !allowed {
            if side != guide.lesson.side {
                return Err(INCOMPATIBLE.into());
            }
            self.leave_guide();
            return Ok(Progress::Unchanged);
        }
        if allowed && !option["breakQuote"].is_null() && choice.break_subs().is_none() {
            return Err("Select subroutines to break".into());
        }
        if !step.keep.is_empty() {
            let remaining = |name: &str| {
                choice.discards().is_some_and(|ids| {
                    v[side.name()]["hand"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|face| face["id"] == name && !ids.iter().any(|i| face["uid"] == *i))
                })
            };
            if !step.keep.iter().all(|id| remaining(id)) {
                return Err("Keep at least one of each breaker named in this lesson".into());
            }
        }
        if step.repeat_on.iter().any(|k| option["kind"] == *k) {
            return Ok(Progress::Unchanged);
        }
        if step.practice == Some(true) && choice.break_subs().is_some() {
            return Ok(Progress::PracticeBreak);
        }
        Ok(Progress::Complete)
    }

    /// Record the revision of each completed cue. A retry doesn't append a
    /// revision and rewinding a branch drops only its later completions.
    pub(super) fn completed(&mut self, progress: Progress, game: &ManualMatch) -> Result<()> {
        let advance = match progress {
            Progress::Unchanged => false,
            Progress::Complete => true,
            Progress::PracticeBreak => !game
                .trusted_game()
                .run
                .as_ref()
                .is_some_and(|run| run.phase.paid() == Some("encounter-ice")),
        };
        if advance {
            self.settings
                .entry("lessonSteps")
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .ok_or(ARCHIVE)?
                .push(self.revision.checked_add(1).ok_or(ARCHIVE)?.into());
        }
        Ok(())
    }

    pub(super) fn instructions(&self, out: &mut Value, point: &Point, side: Side) {
        if self.option("lesson").is_null() {
            return;
        }
        let Some(guide) = self.guide() else {
            out["independent"] = true.into();
            return;
        };
        if side != guide.lesson.side {
            return;
        }
        let step = guide.step();
        out["independent"] = false.into();
        let open = guide.lesson.open_hands && self.winner.is_none();
        out["openHands"] = open.into();
        if guide.lesson.open_hands {
            out["lessonBoard"] = guide
                .lesson
                .steps
                .iter()
                .take(guide.pos + 1)
                .flat_map(|s| s.reveal.iter().map(|r| json!(r)))
                .collect();
        }
        if open {
            let other = side.other();
            out["view"][other.name()]["hand"] =
                point.views[other as usize][other.name()]["hand"].clone();
            if out["view"]["decision"] == other.name()
                && let Some(note) = step.and_then(|s| s.watch.as_deref())
            {
                let last = guide
                    .pos
                    .checked_sub(1)
                    .and_then(|i| guide.lesson.steps[i].watch.as_deref());
                if out["opponentSteps"] != "paused" || last != Some(note) {
                    out["lessonWatch"] = note.into();
                }
            }
        }
        if let Some(step) = step
            && step.side(side) == side
            && let Some(instruction) =
                step.instruction(&out["view"], &guide.lesson.steps, guide.pos)
        {
            out["instruction"] = instruction;
        }
    }
}

#[cfg(test)]
mod tests;
