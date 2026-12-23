//! A community attempt is bound to its private publication snapshot even
//! after revocation. Looking up the author's current draft would retarget it.
use super::{Match, Result, Transaction, UNSUPPORTED, puzzles::Plan};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tokio_postgres::types::Json;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scripts {
    tie_break: usize,
    scripts: Vec<Value>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
struct Path {
    line: usize,
    next: usize,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
struct Visit {
    occurrence: u32,
    offer: Option<u32>,
    window: Option<u32>,
}

#[derive(Deserialize, PartialEq, Eq)]
struct Progress {
    line: usize,
    next: i32,
    candidates: Option<Vec<Path>>,
    #[serde(default)]
    visits: BTreeMap<String, Visit>,
    used: Option<usize>,
}

#[derive(PartialEq, Eq, Default)]
enum State {
    #[default]
    Initial,
    Delegated,
    Active(Progress),
}

impl State {
    fn read(memory: &Value) -> Result<Self> {
        let memory = if memory.get("adaptive").is_some() {
            &memory["bot"]
        } else {
            memory
        };
        match memory.get("puzzle") {
            None => Ok(Self::Initial),
            Some(Value::Null) => Ok(Self::Delegated),
            Some(value) => Progress::deserialize(value)
                .map(Self::Active)
                .map_err(|_| UNSUPPORTED.into()),
        }
    }

    // The old writer stored the entire state at each decision. Keep only
    // changes, stamped with that decision's original revision. Rewinding
    // native play then drops exactly the instructions on the abandoned suffix.
    fn advance(
        &mut self,
        plan: &mut Plan,
        source: &Scripts,
        revision: i32,
        next: State,
    ) -> Result<()> {
        if *self == next {
            return Ok(());
        }
        let decisions = source.scripts.iter().any(|s| s["decisions"].is_array());
        match &next {
            State::Initial => return Err(UNSUPPORTED.into()),
            State::Delegated if matches!(self, State::Initial) => {
                plan.import_reply(revision, source.tie_break, None)?;
            }
            State::Delegated => return Err(UNSUPPORTED.into()),
            State::Active(p) if !decisions => {
                let expected = match &*self {
                    State::Initial => 1,
                    State::Active(prior) if prior.line == p.line && prior.next > 0 => {
                        prior.next.checked_add(1).ok_or(UNSUPPORTED)?
                    }
                    _ => return Err(UNSUPPORTED.into()),
                };
                let cursor = match p.next {
                    -1 if expected > 1 => None,
                    n if n == expected => Some(n as usize),
                    _ => return Err(UNSUPPORTED.into()),
                };
                plan.import_reply(revision, p.line, cursor)?;
            }
            State::Active(p) => {
                let prior = match &*self {
                    State::Active(prev) => Some(prev),
                    State::Initial => None,
                    State::Delegated => return Err(UNSUPPORTED.into()),
                };
                if let Some(paths) = &p.candidates {
                    if paths.first().is_none_or(|path| {
                        path.line != p.line || usize::try_from(p.next).ok() != Some(path.next)
                    }) {
                        return Err(UNSUPPORTED.into());
                    }
                } else if p.line != source.tie_break || p.next != 0 {
                    return Err(UNSUPPORTED.into());
                }
                if prior.is_some_and(|prev| prev.visits.keys().any(|k| !p.visits.contains_key(k))) {
                    return Err(UNSUPPORTED.into());
                }
                let mut changes = p
                    .visits
                    .iter()
                    .filter(|(k, v)| prior.and_then(|prev| prev.visits.get(*k)) != Some(*v));
                if let Some((key, visit)) = changes.next() {
                    if changes.next().is_some() {
                        return Err(UNSUPPORTED.into());
                    }
                    // The legacy context key excluded occurrence, offer and,
                    // for a physical copy, its old positional display index.
                    let mut at: Value = serde_json::from_str(key).map_err(|_| UNSUPPORTED)?;
                    let fields = at.as_object_mut().ok_or(UNSUPPORTED)?;
                    fields.insert("occurrence".into(), visit.occurrence.into());
                    fields.insert("offer".into(), json!(visit.offer));
                    let candidates = p
                        .candidates
                        .as_ref()
                        .map(|paths| paths.iter().map(|c| (c.line, c.next)).collect());
                    plan.import_visit(revision, &at, visit.window, candidates, p.used)?;
                } else if p.candidates.as_ref() != prior.and_then(|prev| prev.candidates.as_ref()) {
                    // A refusal can clear 'used' without taking a new turn.
                    // The actual path cannot have moved without a matching visit.
                    return Err(UNSUPPORTED.into());
                }
            }
        }
        *self = next;
        Ok(())
    }
}

/// Decode script progress against the same verified memory checkpoints as
/// the bot. The SQL reader has already resolved and checked parent references.
pub(in crate::native::matches::import) struct Puzzle(Option<Transfer>);
struct Transfer {
    source: Scripts,
    state: State,
    plan: Plan,
}

impl Puzzle {
    pub(in crate::native::matches::import) fn new(m: &Match, saved: &Value) -> Result<Self> {
        let Some(raw) = saved.get("puzzlePlan") else {
            return Ok(Self(None));
        };
        if !m.option("puzzle").is_string() {
            return Err(UNSUPPORTED.into());
        }
        let source = Scripts::deserialize(raw).map_err(|_| UNSUPPORTED)?;
        let plan = Plan::load_scripts(
            &m.option("puzzleDefinition")["side"],
            source.scripts.iter(),
            source.tie_break,
        )
        .map_err(|_| UNSUPPORTED)?;
        // A plan can have only implicit delegations. Retain even its empty
        // decision list because the frozen tie-break selects the demo line.
        Ok(Self(Some(Transfer {
            source,
            state: State::Initial,
            plan,
        })))
    }

    pub(in crate::native::matches::import) fn observe(
        &mut self,
        revision: i32,
        memory: &Value,
    ) -> Result<()> {
        if let Some(progress) = &mut self.0 {
            progress
                .state
                .advance(
                    &mut progress.plan,
                    &progress.source,
                    revision,
                    State::read(memory)?,
                )
                .map_err(|_| UNSUPPORTED)?;
        } else if memory.get("puzzle").is_some_and(|cursor| !cursor.is_null()) {
            return Err(UNSUPPORTED.into());
        }
        Ok(())
    }

    pub(in crate::native::matches::import) fn finish(self) -> Option<Plan> {
        self.0.map(|progress| progress.plan)
    }
}

pub(super) async fn prepare(tx: &Transaction<'_>, m: &mut Match) -> Result<()> {
    let id = m.option("puzzle").as_str().ok_or(UNSUPPORTED)?;
    let community = crate::native::puzzles::community(m.option("puzzle")).is_some();
    let (sql, key) = if community {
        (
            "SELECT definition,author FROM puzzle_snapshots WHERE match_id=$1",
            m.id.as_str(),
        )
    } else {
        (
            "SELECT definition,NULL::text FROM puzzle_catalog WHERE id=$1",
            id,
        )
    };
    let row = tx
        .query_opt(sql, &[&key])
        .await
        .map_err(super::super::database)?
        .ok_or(UNSUPPORTED)?;
    let Json(definition): Json<Value> = row.try_get(0).map_err(super::super::database)?;
    if community {
        let author: String = row.try_get(1).map_err(super::super::database)?;
        m.settings.insert("puzzleAuthor".into(), author.into());
    }
    m.settings.insert("puzzleDefinition".into(), definition);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeat_offer_keeps_its_approach_and_does_not_advance_the_cursor_twice() {
        let at = json!({"phase":"action","turn":1,"active":"corp","clicks":3});
        let key = at.to_string();
        let source = Scripts {
            scripts: vec![
                json!({"decisions":[{"at":{"phase":"action","turn":1,"active":"corp","clicks":3,"occurrence":1}}]}),
            ],
            tie_break: 0,
        };
        let mut plan = Plan::load_scripts(&json!("runner"), source.scripts.iter(), 0).unwrap();
        let mut state = State::Initial;
        let mut memory = json!({"puzzle":{"line":0,"next":1,"used":0,
            "candidates":[{"line":0,"next":1}],"visits":{}}});
        memory["puzzle"]["visits"][&key] = json!({"occurrence":1,"window":17});
        state
            .advance(&mut plan, &source, 4, State::read(&memory).unwrap())
            .unwrap();
        state
            .advance(&mut plan, &source, 6, State::read(&memory).unwrap())
            .unwrap();
        memory["puzzle"]["visits"][&key]["offer"] = 2.into();
        memory["puzzle"].as_object_mut().unwrap().remove("used");
        state
            .advance(&mut plan, &source, 8, State::read(&memory).unwrap())
            .unwrap();
        let restored = json!(plan);
        assert_eq!(restored["visits"].as_array().unwrap().len(), 2);
        assert_eq!(restored["visits"][0]["revision"], 4);
        assert_eq!(restored["visits"][1]["revision"], 8);
        assert_eq!(restored["visits"][1]["approach"], 17);
        assert_eq!(restored["visits"][1]["at"]["offer"], 2);
        assert_eq!(restored["visits"][1]["candidates"], json!([[0, 1]]));
        memory["puzzle"]["next"] = 2.into();
        memory["puzzle"]["candidates"][0]["next"] = 2.into();
        assert!(
            state
                .advance(&mut plan, &source, 10, State::read(&memory).unwrap())
                .is_err()
        );
    }
}
