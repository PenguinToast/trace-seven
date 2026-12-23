//! Server-owned lesson deals. Scripts only choose from legal offers. The
//! match timeline owns every move, including the opening walkthrough.
mod cues;

use super::{
    ARCHIVE, INVALID, ManualMatch, Match, Point, Result, Side, Timing, board::SignedMenu,
    plan::Choice, timeline::Input,
};
use crate::native::rooms::{course, deck};
use cues::Step;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{LazyLock, OnceLock};
use tokio_postgres::Transaction;
use trace7_live::manual::observation::Observation;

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
    #[serde(skip)]
    signature: OnceLock<String>,
}
#[derive(Deserialize)]
struct Swap {
    remove: String,
    add: String,
}

pub(in crate::native) struct Deal {
    pub title: &'static str,
    pub player: deck::Admitted,
    pub opponent: deck::Admitted,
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
    let player = deck::resolve(&json!(script.player), side)?;
    let mut opponent = deck::resolve(&json!(script.opponent), side.other())?;
    if let Some(swap) = &script.swap {
        let counts = &mut opponent.wire["cards"];
        let n = counts[&swap.remove]
            .as_u64()
            .filter(|n| *n > 1)
            .ok_or(INCOMPATIBLE)?;
        counts[&swap.remove] = (n - 1).into();
        counts[&swap.add] = (counts[&swap.add].as_u64().unwrap_or(0) + 1).into();
        opponent = deck::resolve(&opponent.wire, side.other())?;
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
    /// Within a pinned exercise each cue has a permanent address, even
    /// when a later edition inserts the same instruction twice.
    fn signature(&self) -> &str {
        self.signature.get_or_init(|| {
            use sha2::{Digest, Sha256};
            let mut hasher = Sha256::new();
            for step in &self.steps {
                serde_json::to_writer(&mut hasher, &step.contract()).expect("lesson cue");
            }
            format!("{:x}", hasher.finalize())
        })
    }

    fn game(&self, decks: trace7_live::manual::Pair) -> Result<ManualMatch> {
        match &self.mission {
            Some(mission) => ManualMatch::mission(&self.seed, decks, mission, self.setup.as_ref()),
            None => ManualMatch::from_pair(&self.seed, decks),
        }
    }

    // Check each seeded exercise once per binary. A new card definition can
    // make a registration legal before all of its scripted moves are legal.
    fn verify(&self, mut game: ManualMatch) -> Result<()> {
        let mut timing = Timing::smart();
        for (n, step) in self.steps.iter().enumerate() {
            let side = step.side(self.side);
            let v = game.observation(side)?;
            let i = step.target(&v).ok_or_else(|| {
                format!(
                    "{} step {} no selection at {} ({:?})",
                    self.key,
                    n + 1,
                    v.phase,
                    v.offers.iter().map(|a| (a.kind, a.id)).collect::<Vec<_>>()
                )
            })?;
            let option = game.menu(side).get(i).ok_or(INCOMPATIBLE)?;
            let choice = if step.keep.is_empty() {
                Choice::from(i)
            } else {
                let mut keep = step.keep.clone();
                let count = game
                    .trusted_game()
                    .discard_count(option)
                    .ok_or(INCOMPATIBLE)?;
                let mut ids = vec![];
                for f in &v.hand {
                    if let Some(i) = keep
                        .iter()
                        .position(|id| f.id.is_some_and(|print| print.name() == id))
                    {
                        keep.remove(i);
                    } else if ids.len() < count {
                        ids.push(f.uid.clone());
                    }
                }
                if !keep.is_empty() {
                    return Err(INCOMPATIBLE.into());
                }
                Choice::with_discards(i, ids)
            };
            timing.configure(&mut game);
            choice.apply(&mut game, side)?;
            timing.settle(&mut game)?;
        }
        let continues = matches!(self.key.as_str(), "corpGame" | "runnerGame" | "runnerTerms");
        if game.trusted_game().result() != (!continues).then_some(self.side.into()) {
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
    fn pick(&self, v: &Observation) -> Result<usize> {
        let step = self.step().ok_or(INCOMPATIBLE)?;
        if v.side != step.side(self.lesson.side) {
            return Err(INCOMPATIBLE.into());
        }
        step.target(v).ok_or_else(|| INCOMPATIBLE.into())
    }
}

impl Match {
    /// Translate TypeScript's cue count to actual revisions on the retained
    /// branch. A repeated break or an abandoned branch advanced no cue.
    pub(super) fn import_guide(&mut self, revisions: &[i32]) -> Result<()> {
        let pos = self
            .settings
            .remove("lessonPos")
            .map(usize::deserialize)
            .transpose()
            .map_err(|_| ARCHIVE)?
            .unwrap_or(0);
        let repeats = self
            .settings
            .remove("lessonRepeats")
            .map(Vec::<i32>::deserialize)
            .transpose()
            .map_err(|_| ARCHIVE)?
            .unwrap_or_default();
        if self.retired_chapter() || self.option("unguided") == true {
            return Ok(());
        }
        let Some(script) = self
            .option("lesson")
            .as_str()
            .and_then(find)
            .filter(|script| {
                self.seed == script.seed
                    && self.owner(script.side.other()) == "AI"
                    && self.option("mission").as_str() == script.mission.as_deref()
                    && self.settings.get("setup") == script.setup.as_ref()
            })
        else {
            // The original server also stopped guiding deals from older courses.
            self.leave_guide();
            return Ok(());
        };
        let mut completed: Vec<i32> = revisions
            .iter()
            .copied()
            .skip(1)
            .filter(|rev| !repeats.contains(rev))
            .collect();
        if completed.len() + repeats.len() + 1 != revisions.len()
            || (completed.len() != pos && pos < script.steps.len())
            || pos > completed.len()
        {
            return Err(INCOMPATIBLE.into());
        }
        // The tutorial can end while the same match continues in free play.
        completed.truncate(script.steps.len());
        self.settings.insert("lessonSteps".into(), json!(completed));
        self.settings
            .insert("lessonScript".into(), script.signature().into());
        Ok(())
    }

    pub(super) fn open_lesson(&mut self, decks: trace7_live::manual::Pair) -> Result<ManualMatch> {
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
        self.settings
            .insert("lessonScript".into(), script.signature().into());
        Ok(game)
    }

    fn guide(&self) -> Option<Guide> {
        // Before lessons became a separate mode, a campaign could carry
        // its own signed guide. Keep its cues without opening either hand.
        if self.retired_chapter()
            || self.option("unguided") == true
            || !self.option("room").is_null()
        {
            return None;
        }
        let lesson = find(self.option("lesson").as_str()?)?;
        let pos = self.option("lessonSteps").as_array().map_or(0, Vec::len);
        (self.seed == lesson.seed
            && self.option("lessonScript") == lesson.signature()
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

    pub(super) fn guided_bot(&self, v: &Observation) -> Result<Option<usize>> {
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
            let view = game.observation(side)?;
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
        let v = game.observation(side)?;
        let index = guide.pick(&v)?;
        let option = v.offers.get(choice.index).ok_or(INVALID)?;
        let allowed = step.accepts(&v, option);
        if choice.index != index && !allowed {
            if side != guide.lesson.side {
                return Err(INCOMPATIBLE.into());
            }
            self.leave_guide();
            return Ok(Progress::Unchanged);
        }
        if allowed && option.break_quote.is_some() && choice.break_subs().is_none() {
            return Err("Select subroutines to break".into());
        }
        if !step.keep.is_empty() {
            let discards = choice.discards().ok_or(INVALID)?;
            let mut needed = step.keep.clone();
            for card in &v.hand {
                if !discards.contains(&card.uid)
                    && let Some(id) = card.id
                    && let Some(i) = needed.iter().position(|name| name == id.name())
                {
                    needed.swap_remove(i);
                }
            }
            if !needed.is_empty() {
                return Err("Keep at least one of each breaker named in this lesson".into());
            }
        }
        if step.repeat_on.iter().any(|k| option.kind == k) {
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

    /// Only a validated guided AI exercise can disclose the other hand.
    pub(super) fn open_lesson_hand(&self, side: Side) -> bool {
        self.winner.is_none()
            && self.option("runId") == "lessons"
            && self
                .guide()
                .is_some_and(|g| g.lesson.side == side && g.lesson.open_hands)
    }

    pub(super) fn instructions(
        &self,
        out: &mut Value,
        game: &ManualMatch,
        point: &Point,
        side: Side,
    ) {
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
        let open = self.open_lesson_hand(side);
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
            && let Ok(observation) = game.observation(side)
            && self.winner.is_none()
        {
            let signed = SignedMenu::new(self, game, side);
            let visible = point
                .timing
                .player_indices(game, side)
                .map(|i| (i, signed.key(i)));
            if let Some(instruction) =
                step.instruction(&observation, visible, &guide.lesson.steps, guide.pos)
            {
                out["instruction"] = instruction;
            }
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "replay-audit"))]
pub(super) fn restore_placement(m: &mut Match) {
    if let Some(layout) = m
        .option("lesson")
        .as_str()
        .and_then(find)
        .filter(|script| script.seed == m.seed)
        .and_then(|script| script.setup.as_ref())
    {
        m.settings.insert("setup".into(), layout.clone());
    }
}
