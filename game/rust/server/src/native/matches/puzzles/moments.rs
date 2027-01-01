//! Address an opponent decision by its observable context and occurrence.
//! A physical ice identifier survives reordering. Its position is then
//! useful to the editor only. Store visits only to authored contexts.
use super::{
    Condition, ManualMatch, Plan, Reply, Result, Side, UNAVAILABLE,
    solution::{Step, menu::Menu},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use trace7_live::manual::observation::{Observation, Offer};

const PREVIOUS: &str = "choice/v1/";

/// Only old recordings derive an address from the available answers.
fn previous(seat: &Observation) -> Option<String> {
    (seat.phase == "choice").then(|| {
        let role = if seat.ordering {
            "order"
        } else if seat.psi.is_some() {
            "psi"
        } else if seat.trace.is_some() {
            "trace"
        } else {
            purpose(&seat.offers)
        };
        format!("{PREVIOUS}{role}")
    })
}

fn purpose(offers: &[Offer]) -> &'static str {
    if offers.iter().any(|o| o.trigger) {
        "trigger"
    } else if let Some(pick) = offers.iter().filter_map(|o| o.pick_purpose).min() {
        pick.key()
    } else if offers.iter().any(|o| o.card_pick) {
        "card"
    } else if offers.iter().any(|o| o.amount.is_some()) {
        "amount"
    } else if offers.iter().any(|o| o.answer.is_some()) {
        "answer"
    } else if offers.iter().any(|o| o.mode.is_some()) {
        "mode"
    } else {
        "option"
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
    at: Moment,
    #[serde(default)]
    repeat: bool,
    when: Option<Condition>,
    #[serde(rename = "move")]
    pub(super) action: Option<Step>,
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
    approach: Option<u32>,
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
    pub(super) fn matches_condition(&self, g: &trace7_live::manual::Game) -> bool {
        self.when.as_ref().is_none_or(|w| w.matches(g))
    }
    pub(super) fn valid(&self, solver: &Value) -> bool {
        self.at.occurrence > 0
            && self.when.as_ref().is_none_or(Condition::valid)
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
    /// Keep the original spelling only for an existing address. Once the
    /// moment matches, the recorded answer still needs its own legal offer.
    fn match_legacy_question(
        &self,
        at: &mut Moment,
        seat: &Observation,
        legacy: impl FnOnce() -> Option<String>,
    ) {
        if at.context.question.is_none() {
            return;
        }
        let decisions = || self.scripts.iter().flat_map(|s| &s.decisions);
        if decisions().any(|d| d.at.same(at)) {
            return;
        }
        if decisions().any(|d| {
            d.at.context
                .question
                .as_deref()
                .is_some_and(|q| q.starts_with(PREVIOUS))
        }) {
            let current = std::mem::replace(&mut at.context.question, previous(seat));
            if decisions().any(|d| d.at.same(at)) {
                return;
            }
            at.context.question = current;
        }
        if !decisions().any(|d| {
            d.at.context.phase == "choice"
                && d.at
                    .context
                    .question
                    .as_deref()
                    .is_none_or(|q| !q.starts_with("choice/"))
        }) {
            return;
        }
        // TypeScript recordings used an untranslated catalog key.
        let old = legacy();
        if old.as_deref().is_some_and(|q| q.starts_with("choice/")) {
            return;
        }
        let native = std::mem::replace(&mut at.context.question, old);
        if !decisions().any(|d| d.at.same(at)) {
            at.context.question = native;
        }
    }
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
    pub(super) fn moment(&self, menu: &Menu<'_>, solver: Side) -> Result<Moment> {
        let g = menu.game.trusted_game();
        let mut question = None;
        if menu.seat.phase == "choice" {
            let (owner, stage) = g.puzzle_question().ok_or(UNAVAILABLE)?;
            question = Some(format!("choice/v2/{owner}/{stage}"));
            if !menu.write_instructions
                && !self
                    .scripts
                    .iter()
                    .flat_map(|s| &s.decisions)
                    .any(|d| d.at.context.question == question)
            {
                question = previous(&menu.seat);
            }
        }
        self.address(
            &menu.seat,
            question,
            g.decision_window(),
            || super::solution::legacy_question(menu.game),
            solver,
            g.puzzle_approach(g.side),
        )
    }

    fn address(
        &self,
        seat: &Observation,
        question: Option<String>,
        window: Option<&str>,
        legacy: impl FnOnce() -> Option<String>,
        solver: Side,
        approach: Option<u32>,
    ) -> Result<Moment> {
        let active = seat.active;
        let run = seat.run.as_ref();
        let ice = run.and_then(|r| r.ice.as_ref());
        let installed = run.is_some_and(|r| !r.temporary) && ice.is_some();
        let phase = seat.phase;
        let context = Context {
            turn: super::super::solver_turn(i64::from(seat.turn), solver, active),
            active,
            phase: phase.into(),
            clicks: if phase == "action" {
                let clicks = if active == Side::Corp {
                    seat.corp.clicks
                } else {
                    seat.runner.clicks
                };
                Some(clicks.try_into().map_err(|_| UNAVAILABLE)?)
            } else {
                None
            },
            window: window.filter(|_| phase != "action").map(str::to_owned),
            server: run.map(|r| r.server.clone()),
            focus: seat
                .focus
                .as_ref()
                .and_then(|c| c.id)
                .map(|id| id.name().to_owned()),
            question,
            ice: ice.and_then(|c| c.id).map(|id| id.name().to_owned()),
            copy: ice.filter(|_| installed).map(|c| c.uid.clone()),
            rezzed: (installed && ice.is_some_and(|c| c.rezzed)).then_some(true),
        };
        let mut at = Moment {
            context,
            occurrence: 1,
            offer: None,
            position: run
                .filter(|r| installed && r.position > 0)
                .and_then(|r| r.position.try_into().ok()),
        };
        self.match_legacy_question(&mut at, seat, legacy);
        if let Some(last) = self.visits.iter().rev().find(|x| x.at.same(&at)) {
            if last.approach.is_some() && last.approach == approach {
                at.occurrence = last.at.occurrence;
                at.offer = Some(last.at.offer.unwrap_or(1) + 1);
            } else {
                at.occurrence = last.at.occurrence + 1;
            }
        }
        Ok(at)
    }
    pub(super) fn choose(&mut self, game: &ManualMatch, revision: i32) -> Result<Option<Reply>> {
        let g = game.trusted_game();
        if !self.scripts.iter().any(|s| !s.decisions.is_empty()) {
            return self
                .reply(g, game.menu(g.side), revision)
                .map(|i| super::BoardChoice::single(game, g.side, i).map(Reply::Move))
                .transpose();
        }
        let solver = if g.side.is_corp() {
            Side::Runner
        } else {
            Side::Corp
        };
        let menu = Menu::new(game, g.side).ok_or(UNAVAILABLE)?;
        let at = self.moment(&menu, solver)?;
        Ok(self.visit(&menu, at, revision, false))
    }
    fn paths(&self) -> Vec<(usize, usize)> {
        if let Some(prior) = self.visits.last() {
            return prior.candidates.clone();
        }
        let mut paths = (0..self.scripts.len())
            .map(|i| ((i + self.tie_break) % self.scripts.len(), 0))
            .collect::<Vec<_>>();
        paths.sort_by_key(|&(line, _)| self.scripts[line].defense);
        paths
    }

    pub(super) fn visit(
        &mut self,
        menu: &Menu<'_>,
        at: Moment,
        revision: i32,
        editing: bool,
    ) -> Option<Reply> {
        let game = menu.game;
        let g = game.trusted_game();
        let paths = self.paths();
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
                    Some(m) => Some(if let Some(c) = m.control(game).ok()? {
                        Reply::Control(c)
                    } else {
                        let choice = m.offered(menu).ok()?;
                        choice.check_scripted(game, g.side).ok()?;
                        Reply::Move(choice)
                    }),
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
            .position(|c| c.4)
            .or_else(|| choices.iter().position(|c| c.2.is_some() || delegate));
        let (action, rule, candidates) = if let Some(i) = picked {
            // Two lines can agree on the end-turn action but discard different copies.
            let compatible = choices
                .iter()
                .filter(|c| match (&c.3, &choices[i].3) {
                    (Some(Reply::Move(a)), Some(Reply::Move(b))) => a == b,
                    (Some(Reply::Control(a)), Some(Reply::Control(b))) => a == b,
                    (None, None) => true,
                    _ => false,
                })
                .map(|c| (c.0, c.1))
                .collect();
            (choices[i].3.take(), choices[i].2, compatible)
        } else {
            (None, None, paths)
        };
        self.visits.push(Visit {
            at,
            revision,
            approach: g.puzzle_approach(g.side),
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

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_live::manual::observation::OfferKind;

    #[test]
    fn recorded_choices_survive_rewording_and_only_old_scripts_consult_message_keys() {
        let game = super::super::super::fixed_game("recorded choice", "starter");
        let g = game.trusted_game();
        let mut menu = Menu::new(&game, g.side).unwrap();
        let seat = &mut menu.seat;
        seat.phase = "choice";
        seat.active = Side::Corp;
        seat.turn = 6;
        seat.window = None;
        seat.offers = [false, true]
            .into_iter()
            .map(|answer| Offer {
                kind: OfferKind::Choice,
                answer: Some(answer),
                ..Default::default()
            })
            .collect();
        let mut view = json!({"side":"corp", "prompt":"Use this ability?",
            "promptMessage":{"key":"Use {0}?"}, "actions":[
               {"kind":"choice","answer":false,"label":"No"},
               {"kind":"choice","answer":true,"label":"Yes"}]});
        let resolve =
            |menu: &Menu<'_>, recorded: &str, view: &Value| {
                let mut plan = Plan::load(&json!({"side":"runner", "decisions":[{
                "at":{"turn":1,"active":"corp","phase":"choice","occurrence":1,"question":recorded},
                "move":{"actor":"corp","kind":"choice","answer":true}
            }]})).unwrap().unwrap();
                let at = plan
                    .address(
                        &menu.seat,
                        previous(&menu.seat),
                        menu.seat.window,
                        || view["promptMessage"]["key"].as_str().map(str::to_owned),
                        Side::Runner,
                        None,
                    )
                    .unwrap();
                plan.visit(menu, at, 1, false)
                    .map(|c| c.into_move().index(menu.game).unwrap())
            };

        let fresh = previous(&menu.seat).unwrap();
        assert_eq!(resolve(&menu, &fresh, &view), Some(1));
        view["prompt"] = json!("Activate?");
        view["actions"][1]["label"] = json!("Activate");
        view["actions"].as_array_mut().unwrap().reverse();
        menu.seat.offers.reverse();
        assert_eq!(resolve(&menu, "Use {0}?", &view), Some(0));
        view["promptMessage"] = json!({"key":"Activate {0}?"});
        assert_eq!(resolve(&menu, "Use {0}?", &view), None);
        assert_eq!(resolve(&menu, &fresh, &view), Some(0));
        view["promptMessage"] = Value::Null;
        assert_eq!(resolve(&menu, &fresh, &view), Some(0));
        menu.seat.ordering = true;
        assert_eq!(resolve(&menu, &fresh, &view), None);
    }
}
