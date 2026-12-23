//! Address an opponent decision by its observable context and occurrence.
//! A physical ice identifier survives reordering. Its position is then
//! useful to the editor only. Store visits only to authored contexts.
use super::{
    Condition, Game, Plan, Result, Side, UNAVAILABLE,
    solution::{Step, current_ice},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
    at: Moment,
    #[serde(default)]
    repeat: bool,
    when: Option<Condition>,
    #[serde(rename = "move")]
    action: Option<Step>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct Context {
    turn: i64,
    active: Side,
    phase: String,
    clicks: Option<u8>,
    window: Option<String>,
    server: Option<String>,
    focus: Option<String>,
    question: Option<String>,
    ice: Option<String>,
    copy: Option<String>,
    rezzed: Option<bool>,
}
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Moment {
    #[serde(flatten)]
    context: Context,
    position: Option<u16>,
    occurrence: u32,
    offer: Option<u32>,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Visit {
    revision: i32,
    at: Moment,
    approach: Option<String>,
    candidates: Vec<(usize, usize)>,
    rule: Option<usize>,
}
impl Moment {
    fn same(&self, b: &Self) -> bool {
        self.context == b.context && (self.context.copy.is_some() || self.position == b.position)
    }
    pub(super) fn display(&self) -> Value {
        let mut value = json!(self);
        super::super::board::omit_nulls(&mut value);
        value
    }
}
impl Decision {
    pub(super) fn valid(&self, solver: &Value) -> bool {
        self.at.occurrence > 0
            && self
                .action
                .as_ref()
                .is_none_or(|m| solver != m.actor.name())
    }
    fn here(&self, at: &Moment) -> bool {
        self.at.same(at)
            && self.at.offer == at.offer
            && (self.at.occurrence == at.occurrence
                || self.repeat && self.at.occurrence < at.occurrence)
    }
}

impl Plan {
    pub(super) fn used(&self, revision: i32) -> Option<usize> {
        self.visits
            .last()
            .filter(|v| v.revision == revision)
            .and_then(|v| v.rule)
            .or_else(|| {
                self.history
                    .last()
                    .filter(|c| c.revision == revision)?
                    .next?
                    .checked_sub(1)
            })
    }
    pub(super) fn reached(&self, line: usize) -> bool {
        let Some(s) = self.scripts.get(line) else {
            return false;
        };
        if s.replies.is_empty() {
            self.visits.last().map_or(s.decisions.is_empty(), |v| {
                v.candidates.contains(&(line, s.decisions.len()))
            })
        } else {
            self.history
                .last()
                .is_some_and(|c| c.line == line && c.next == Some(s.replies.len()))
        }
    }
    pub(super) fn moment(&self, v: &Value, solver: Side) -> Result<Moment> {
        let active = Side::deserialize(&v["active"]).map_err(|_| UNAVAILABLE)?;
        let phase = v["phase"].as_str().ok_or(UNAVAILABLE)?;
        let run = &v["run"];
        let ice = current_ice(v)
            .or_else(|| run.get("temporaryIce"))
            .unwrap_or(&Value::Null);
        let installed = !ice.is_null() && run["temporaryIce"].is_null();
        let string = |s: &Value| s.as_str().map(str::to_owned);
        let context = Context {
            turn: super::super::puzzle_turn(v, solver.name())?,
            active,
            phase: phase.into(),
            clicks: if phase == "action" {
                v[active.name()]["clicks"]
                    .as_u64()
                    .and_then(|n| n.try_into().ok())
            } else {
                None
            },
            window: if phase != "action" {
                string(&v["window"])
            } else {
                None
            },
            server: string(&run["server"]),
            focus: string(&v["focus"]["id"]),
            question: if phase == "choice" {
                string(&v["promptMessage"]["key"])
            } else {
                None
            },
            ice: string(&ice["id"]),
            copy: if installed { string(&ice["uid"]) } else { None },
            rezzed: (installed && ice["rezzed"] == true).then_some(true),
        };
        let mut at = Moment {
            context,
            occurrence: 1,
            offer: None,
            position: run["position"]
                .as_u64()
                .filter(|n| installed && *n > 0)
                .and_then(|n| n.try_into().ok()),
        };
        if let Some(last) = self.visits.iter().rev().find(|x| x.at.same(&at)) {
            if last.approach.is_some() && last.approach.as_deref() == v["puzzleApproach"].as_str() {
                at.occurrence = last.at.occurrence;
                at.offer = Some(last.at.offer.unwrap_or(1) + 1);
            } else {
                at.occurrence = last.at.occurrence + 1;
            }
        }
        Ok(at)
    }
    pub(super) fn choose(
        &mut self,
        game: &super::ManualMatch,
        v: &Value,
        revision: i32,
    ) -> Result<Option<usize>> {
        let g = game.trusted_game();
        if !self.scripts.iter().any(|s| !s.decisions.is_empty()) {
            return Ok(self.reply(g, game.menu(g.side), revision));
        }
        let solver = if g.side.is_corp() {
            Side::Runner
        } else {
            Side::Corp
        };
        let at = self.moment(v, solver)?;
        Ok(self.visit(g, v, at, revision, false))
    }
    pub(super) fn visit(
        &mut self,
        g: &Game,
        v: &Value,
        at: Moment,
        revision: i32,
        editing: bool,
    ) -> Option<usize> {
        let paths = if let Some(prior) = self.visits.last() {
            prior.candidates.clone()
        } else {
            let mut paths = (0..self.scripts.len())
                .map(|i| ((i + self.tie_break) % self.scripts.len(), 0))
                .collect::<Vec<_>>();
            paths.sort_by_key(|&(line, _)| self.scripts[line].defense);
            paths
        };
        if !editing
            && !paths
                .iter()
                .any(|&(line, _)| self.scripts[line].decisions.iter().any(|d| d.at.same(&at)))
        {
            return None;
        }
        let mut choices = vec![];
        for &(line, next) in &paths {
            let ds = &self.scripts[line].decisions;
            let picked = (0..=next).rev().find_map(|i| {
                let d = ds.get(i)?;
                if i != next && !d.repeat
                    || !d.here(&at)
                    || !(editing && i == next) && d.when.as_ref().is_some_and(|w| !w.matches(g))
                {
                    return None;
                }
                let action = match &d.action {
                    Some(m) => Some(m.resolve(v)?),
                    None => None,
                };
                Some((i, action, d.when.is_some()))
            });
            if let Some((i, action, conditional)) = picked {
                choices.push((
                    line,
                    next + usize::from(i == next),
                    Some(i),
                    action,
                    conditional,
                ));
            } else if !ds.get(next).is_some_and(|d| d.here(&at)) {
                choices.push((line, next, None, None, false));
            }
        }
        let delegate = choices.iter().any(|c| c.2.is_some() && c.3.is_none());
        let picked = choices
            .iter()
            .find(|c| c.4)
            .or_else(|| choices.iter().find(|c| c.2.is_some() || delegate));
        let action = picked.and_then(|c| c.3);
        let rule = picked.and_then(|c| c.2);
        let candidates = if picked.is_some() {
            choices
                .iter()
                .filter(|c| c.3 == action)
                .map(|c| (c.0, c.1))
                .collect()
        } else {
            paths
        };
        self.visits.push(Visit {
            at,
            revision,
            approach: v["puzzleApproach"].as_str().map(str::to_owned),
            rule,
            candidates,
        });
        action
    }
    pub(super) fn recorded_line(&self) -> Option<usize> {
        self.visits.last()?.candidates.first().map(|p| p.0)
    }
    pub(super) fn retain_visits(&mut self, to: i32) {
        self.visits.retain(|v| v.revision <= to);
    }
}
