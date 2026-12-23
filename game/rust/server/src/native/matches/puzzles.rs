//! Authored opponent plans are separate from the recorded solver moves.
//! Resolve an authored reply against the current legal menu, or leave
//! unscripted decisions to Architect on its own seat-limited projection.
use super::{ARCHIVE, ManualMatch, Match, Point, Result, Side, plan::Choice as BoardChoice};
use crate::native::puzzles::lines;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::Transaction;
use trace7_live::manual::{Action, Game, PrintId};

#[cfg(test)]
mod attempt;
#[cfg(test)]
pub(in crate::native) use attempt::{sample_position, solved_shortcut};

#[cfg(test)]
pub(in crate::native) fn solver_key(view: &Value, movement: &Value) -> Value {
    let step = solution::Step::deserialize(movement).unwrap();
    let i = step
        .resolve(view)
        .unwrap_or_else(|| panic!("missing move {movement} from {}", view["actions"]));
    view["actions"][i]["key"].clone()
}
mod condition;
mod script;
use condition::Condition;
mod moments;
mod solution;
pub(in crate::native) use solution::{author_play, diagnostic_options};

/// A public address identifies a publication, not a shuffle seed. Only
/// authenticated community snapshots carry an author and a separate seed.
pub(super) fn seed(m: &Match) -> Result<String> {
    let puzzle = m.option("puzzle");
    let original =
        crate::native::commands::identifier(&m.option("puzzleDefinition")["id"]).ok_or(ARCHIVE)?;
    let community = crate::native::puzzles::community(puzzle).is_some();
    if !m.option("room").is_null()
        || community != m.option("puzzleAuthor").is_string()
        || (!community && puzzle != original)
    {
        return Err(ARCHIVE.into());
    }
    Ok(format!("puzzle/{original}"))
}

pub(super) fn solution(m: &Match, side: Side, p: &Value) -> Result<Value> {
    if !m.option("puzzle").is_string() {
        return Err("This table isn’t a puzzle.".into());
    }
    let definition = m.option("puzzleDefinition");
    if seed(m)? != m.seed || definition["side"] != side.name() || m.owner(side.other()) != "AI" {
        return Err(ARCHIVE.into());
    }
    let line = if let Some(plan) = &m.puzzle_plan {
        plan.selected()
    } else {
        m.option("puzzleLine").as_u64().unwrap_or(0) as usize
    };
    let definition = if m.option("puzzleAuthor").is_null() {
        solution::catalog(definition)
    } else {
        definition
    };
    solution::tape(definition, side, line, p)
}

impl Match {
    // Keep the chosen defense for the demonstration. No bot instructions
    // or mutable branch history are needed after the rewind deadline.
    pub(super) fn compact_plan(&mut self) {
        if let Some(plan) = self.puzzle_plan.take() {
            let line = plan.selected();
            self.settings.insert("puzzleLine".into(), json!(line));
        }
    }
}

pub(in crate::native) fn valid_solver_move(side: &Value, movement: &Value) -> bool {
    solution::Step::deserialize(movement).is_ok_and(|m| side == m.actor.name())
}
#[cfg(test)]
pub(in crate::native) fn solver_options(v: &Value) -> Vec<Value> {
    (0..v["actions"].as_array().map_or(0, Vec::len))
        .filter_map(|i| solution::record_action(v, i))
        .collect()
}

pub(in crate::native) fn check_scripts(def: &Value, publish: bool) -> Result<()> {
    let side = Side::deserialize(&def["side"]).map_err(|_| UNAVAILABLE)?;
    script::validate(def, side, publish)?;
    Plan::load(def)?;
    if publish && lines(def).all(|l| l["defense"] == true) {
        return Err(UNAVAILABLE.into());
    }
    for (index, script) in lines(def).enumerate() {
        if index != 0
            && script.as_object().is_none_or(|o| {
                o.keys().any(|k| {
                    !matches!(
                        k.as_str(),
                        "moves" | "defense" | "preferWhen" | "decisions" | "replies"
                    )
                })
            })
        {
            return Err(UNAVAILABLE.into());
        }
        for movement in script["moves"].as_array().ok_or(UNAVAILABLE)? {
            let s = solution::Step::deserialize(movement).map_err(|_| UNAVAILABLE)?;
            if s.actor != side {
                return Err(UNAVAILABLE.into());
            }
        }
        if publish {
            solution::verify(def, side, index)?;
        }
    }
    Ok(())
}

const UNAVAILABLE: &str = "This puzzle's opponent plan is unavailable.";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Plan {
    scripts: Vec<Script>,
    tie_break: usize,
    // At most one entry per published reply. Rewind drops only the
    // entries from the abandoned branch, never the opening tie-break.
    history: Vec<Cursor>,
    #[serde(default)]
    visits: Vec<moments::Visit>,
}

#[derive(Serialize, Deserialize, Copy, Clone)]
struct Cursor {
    revision: i32,
    line: usize,
    next: Option<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Script {
    #[serde(default)]
    replies: Vec<LegacyReply>,
    #[serde(default)]
    decisions: Vec<moments::Decision>,
    prefer_when: Option<Condition>,
    #[serde(default)]
    defense: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyReply {
    turn: u32,
    clicks: u8,
    #[serde(rename = "move")]
    action: Recorded,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Print {
    id: PrintId,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Recorded {
    Purge {
        actor: Side,
    },
    Run {
        actor: Side,
        server: String,
    },
    Play {
        actor: Side,
        card: Print,
        credits: i16,
    },
    Install {
        actor: Side,
        card: Print,
        credits: i16,
    },
    Advance {
        actor: Side,
        card: Print,
        credits: i16,
    },
}

impl Recorded {
    fn actor(&self) -> Side {
        match self {
            Self::Purge { actor }
            | Self::Run { actor, .. }
            | Self::Play { actor, .. }
            | Self::Install { actor, .. }
            | Self::Advance { actor, .. } => *actor,
        }
    }
    fn resolve(&self, g: &Game, menu: &[Action]) -> Option<usize> {
        if self.actor() != g.side {
            return None;
        }
        let printed = |uid, card: &Print| g.piece(uid).is_some_and(|piece| piece.id == card.id);
        let mut candidates = menu
            .iter()
            .enumerate()
            .filter(|(_, action)| match (self, action) {
                (Self::Purge { .. }, Action::Purge) => true,
                (Self::Run { server, .. }, Action::Run(id)) => server == id,
                (Self::Play { card, credits, .. }, Action::Play { uid, cost })
                | (
                    Self::Install { card, credits, .. },
                    Action::Install {
                        uid,
                        server: None,
                        cost,
                    },
                ) => cost == credits && printed(*uid, card),
                (
                    Self::Advance {
                        card, credits: 1, ..
                    },
                    Action::Advance(uid),
                ) => printed(*uid, card),
                _ => false,
            });
        let (index, _) = candidates.next()?;
        candidates.next().is_none().then_some(index)
    }
}

impl Plan {
    fn load(def: &Value) -> Result<Option<Self>> {
        let plan = Self::load_scripts(&def["side"], lines(def), 0)?;
        Ok(plan
            .scripts
            .iter()
            .any(|s| !s.replies.is_empty() || !s.decisions.is_empty())
            .then_some(plan))
    }

    // During a transfer the frozen scripts are authoritative, including
    // which winning line was selected when the solver last restarted.
    pub(super) fn load_scripts<'a>(
        solver: &Value,
        lines: impl Iterator<Item = &'a Value>,
        tie_break: usize,
    ) -> Result<Self> {
        let mut scripts = vec![];
        for item in lines {
            let script = Script::deserialize(item).map_err(|_| UNAVAILABLE)?;
            if script.prefer_when.as_ref().is_some_and(|w| !w.valid())
                || !script.decisions.iter().all(|d| d.valid(solver))
                || script
                    .replies
                    .iter()
                    .any(|r| solver == r.action.actor().name())
            {
                return Err(UNAVAILABLE.into());
            }
            scripts.push(script);
        }
        let decisions = scripts.iter().any(|s| !s.decisions.is_empty());
        let replies = scripts.iter().any(|s| !s.replies.is_empty());
        if tie_break >= scripts.len() || (decisions && replies) {
            return Err(UNAVAILABLE.into());
        }
        Ok(Self {
            scripts,
            tie_break,
            history: Vec::new(),
            visits: Vec::new(),
        })
    }

    pub(super) fn import_reply(
        &mut self,
        revision: i32,
        line: usize,
        next: Option<usize>,
    ) -> Result<()> {
        let script = self.scripts.get(line).ok_or(UNAVAILABLE)?;
        if self.scripts.iter().any(|s| !s.decisions.is_empty())
            || next.is_some_and(|n| n > script.replies.len())
        {
            return Err(UNAVAILABLE.into());
        }
        self.history.push(Cursor {
            revision,
            line,
            next,
        });
        Ok(())
    }

    fn selected(&self) -> usize {
        self.recorded_line()
            .unwrap_or_else(|| self.history.last().map_or(self.tie_break, |step| step.line))
    }
    fn select(&self, g: &Game, menu: &[Action]) -> Option<(usize, usize)> {
        let mut fallback = None;
        for defense in [false, true] {
            for n in 0..self.scripts.len() {
                let line = (self.tie_break + n) % self.scripts.len();
                let script = &self.scripts[line];
                if script.defense != defense {
                    continue;
                }
                let Some(index) = script
                    .replies
                    .first()
                    .and_then(|r| r.action.resolve(g, menu))
                else {
                    continue;
                };
                if let Some(condition) = &script.prefer_when {
                    if condition.matches(g) {
                        return Some((line, index));
                    }
                    if defense {
                        continue;
                    }
                }
                fallback.get_or_insert((line, index));
            }
        }
        fallback
    }
    fn reply(&mut self, g: &Game, menu: &[Action], revision: i32) -> Option<usize> {
        if g.active != g.side || g.phase_name() != "action" {
            return None;
        }
        let pending = self.history.last();
        let reply = match pending {
            Some(c) => self.scripts.get(c.line)?.replies.get(c.next?)?,
            None => self.scripts.iter().find_map(|s| s.replies.first())?,
        };
        // Turn 5 is the solver's first turn. The intervening AI Corp
        // turn counts towards the preceding Runner turn.
        let turn = g.turn.checked_sub(5)? + u32::from(!g.side.is_corp());
        if reply.turn != turn || reply.clicks != g.player(g.side).clicks {
            return None;
        }
        let (line, n, index) = if let Some(cursor) = pending {
            (cursor.line, cursor.next?, reply.action.resolve(g, menu))
        } else {
            let selected = self.select(g, menu);
            (
                selected.map_or(self.tie_break, |c| c.0),
                0,
                selected.map(|c| c.1),
            )
        };
        self.history.push(Cursor {
            line,
            next: index.map(|_| n + 1),
            revision,
        });
        index
    }
    fn rewind(&mut self, to: i32, restart: bool) {
        if restart && to == 0 {
            self.tie_break = (self.selected() + 1) % self.scripts.len();
        }
        self.history.retain(|step| step.revision <= to);
        self.retain_visits(to);
    }
}

pub(super) fn init(m: &mut Match) -> Result<()> {
    if let Some(mut plan) = Plan::load(m.option("puzzleDefinition"))? {
        if plan.scripts.len() > 1 {
            let mut bytes = [0; 4];
            getrandom::fill(&mut bytes).map_err(|_| UNAVAILABLE)?;
            plan.tie_break = u32::from_ne_bytes(bytes) as usize % plan.scripts.len();
        }
        m.puzzle_plan = Some(plan);
    }
    Ok(())
}

/// A scripted timing control consumes a recorded instruction but never
/// selects an action, advances policy memory or spends a game resource.
#[derive(PartialEq, Eq)]
pub(super) enum Reply {
    Move(BoardChoice),
    Control(Control),
}

impl From<usize> for Reply {
    fn from(index: usize) -> Self {
        Self::Move(index.into())
    }
}

#[cfg(test)]
impl Reply {
    fn into_move(self) -> BoardChoice {
        match self {
            Self::Move(choice) => choice,
            Self::Control(_) => panic!("expected a gameplay choice"),
        }
    }
}

#[derive(PartialEq, Eq)]
pub(super) enum Control {
    Preference { key: String, enabled: Option<bool> },
    CancelOrder,
}

impl Control {
    pub(super) fn validate(&self, timing: &super::Timing, actor: Side) -> Result<()> {
        if let Self::Preference { key, enabled } = self {
            if let Some(desired) = enabled {
                if timing.paused(actor, key).ok_or(UNAVAILABLE)? == *desired {
                    return Err(UNAVAILABLE.into());
                }
            } else if timing.paused(actor, "windows") == Some(true) {
                return Err(UNAVAILABLE.into());
            }
        }
        Ok(())
    }

    fn apply(self, game: &mut ManualMatch, timing: &mut super::Timing) -> Result<()> {
        let actor = game.trusted_game().side;
        self.validate(timing, actor)?;
        match self {
            Self::CancelOrder => game.cancel_order(actor).map_err(Into::into),
            Self::Preference { key, .. } => {
                timing.update(actor, &key)?;
                timing.reconfigure(game, actor, &key)
            }
        }
    }
}

impl Match {
    pub(super) fn puzzle_reply(&mut self, game: &ManualMatch) -> Result<Option<Reply>> {
        let Some(plan) = &mut self.puzzle_plan else {
            return Ok(None);
        };
        let revision = self.revision.checked_add(1).ok_or(ARCHIVE)?;
        plan.choose(game, revision)
    }
    pub(super) fn puzzle_branch(&mut self, to: i32, restart: bool) -> Result<()> {
        if self.option("puzzle").is_null() {
            return Ok(());
        }
        if let Some(plan) = &mut self.puzzle_plan {
            plan.rewind(to, restart);
        }
        if self
            .option("puzzleOpeningThrough")
            .as_i64()
            .is_some_and(|r| r > to.into())
        {
            self.settings
                .insert("puzzleOpeningThrough".into(), to.into());
        }
        let key = if restart && to == 0 {
            "puzzleRestarts"
        } else {
            "puzzleRewinds"
        };
        let n = self
            .option(key)
            .as_u64()
            .unwrap_or_default()
            .checked_add(1)
            .ok_or(ARCHIVE)?;
        self.settings.insert(key.into(), n.into());
        Ok(())
    }
    pub(super) async fn puzzle_undo(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        head: &Point,
    ) -> Result<i32> {
        let mut current = head;
        let mut previous;
        while let Some(d) = &current.decision {
            if d.by == side {
                return Ok(current.parent);
            }
            previous = self.historical_point(tx, current.parent).await?;
            current = &previous;
        }
        Err("No puzzle decision to take back".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditional_defense_is_chosen_once_and_restored_before_the_fork() {
        let definition = json!({"side":"runner","replies":[{"turn":1,"clicks":3,
            "move":{"kind":"purge","actor":"corp"}}],
            "alternatives":[{"defense": true, "preferWhen":{"zone":"rig","card":"fermenter","equals":0},
                "replies":[{"turn":1,"clicks":3,"move":{"kind":"play","actor":"corp","card":{"id":"hedge_fund"},"credits":5}}]}]});
        let mut plan = Plan::load(&definition).unwrap().unwrap();
        let mut g = super::super::fixed_game("conditional", "starter")
            .trusted_game()
            .clone();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = trace7_live::manual::Phase::Action;
        g.turn = 5;
        g.corp.clicks = 3;
        let mut card = g.corp.hand[0].clone();
        card.id = "hedge_fund".parse().unwrap();
        g.corp.hand[0] = card.clone();
        let menu = [
            Action::Purge,
            Action::Play {
                uid: card.uid,
                cost: 5,
            },
        ];
        // This opening Corp turn is before the first solver turn.
        assert_eq!(plan.reply(&g, &menu, 1), None);
        assert!(plan.history.is_empty());
        g.turn = 6;
        assert_eq!(plan.reply(&g, &menu, 3), Some(1));
        assert_eq!(plan.selected(), 1);
        assert_eq!(plan.reply(&g, &menu, 4), None);
        plan.rewind(2, false);
        let mut fermenter = g.runner.hand.remove(0);
        fermenter.id = "fermenter".parse().unwrap();
        g.rig.push(fermenter);
        assert_eq!(plan.reply(&g, &menu, 5), Some(0));
        assert_eq!(plan.selected(), 0);
    }

    #[test]
    fn authored_replies_do_not_prescribe_solver_actions() {
        let mut scripted = vec![];
        for book in [
            include_str!("../../../../../puzzles/catalog.json"),
            include_str!("../../../../../puzzles/expansion.json"),
        ] {
            let defs: Vec<Value> = serde_json::from_str(book).unwrap();
            for p in defs {
                let Some(plan) = Plan::load(&p).unwrap_or_else(|e| panic!("{}: {e}", p["id"]))
                else {
                    continue;
                };
                let wire = json!(plan);
                assert!(!wire.to_string().contains("moves"));
                let mut loaded = Plan::deserialize(&wire).unwrap();
                scripted.push(p["id"].as_str().unwrap().to_owned());
                assert_eq!(loaded.selected(), 0);
                if loaded.scripts.len() > 1 {
                    loaded.history.push(Cursor {
                        revision: 5,
                        line: 1,
                        next: Some(1),
                    });
                    loaded.rewind(5, false);
                    assert_eq!(loaded.selected(), 1);
                    loaded.rewind(0, false);
                    assert_eq!(loaded.selected(), 0);
                    loaded.rewind(0, true);
                    assert_eq!(loaded.selected(), 1);
                }
            }
        }
        assert_eq!(
            scripted,
            [
                "incubation",
                "musical-chairs",
                "match-point",
                "branch-office"
            ]
        );
    }
}
