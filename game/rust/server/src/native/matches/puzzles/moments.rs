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
    ice: Option<String>,
    copy: Option<String>,
    rezzed: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Count {
    question: Option<String>,
    occurrence: u32,
    offer: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Moment {
    #[serde(flatten)]
    context: Context,
    position: Option<u16>,
    #[serde(flatten)]
    count: Count,
}

// One decision can be addressed by several editions. Only the question
// spelling and its counts differ. Keep the author wire and single-edition
// saves unchanged, and never accept alternative keys from an authored move.
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Addresses {
    at: Moment,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<Count>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Visit {
    revision: i32,
    #[serde(flatten)]
    addresses: Addresses,
    approach: Option<u32>,
    candidates: Vec<(usize, usize)>,
    rule: Option<usize>,
}

impl Moment {
    fn same_context(&self, context: &Context, position: Option<u16>) -> bool {
        self.context == *context && (context.copy.is_some() || self.position == position)
    }
}

impl Addresses {
    fn get(&self, expected: &Moment) -> Option<&Count> {
        self.lookup(
            &expected.context,
            expected.position,
            &expected.count.question,
        )
    }

    fn lookup(
        &self,
        context: &Context,
        position: Option<u16>,
        question: &Option<String>,
    ) -> Option<&Count> {
        if !self.at.same_context(context, position) {
            return None;
        }
        std::iter::once(&self.at.count)
            .chain(&self.aliases)
            .find(|x| x.question == *question)
    }
    pub(super) fn display(&self) -> Value {
        let mut value = json!(self.at);
        super::super::board::omit_nulls(&mut value);
        value
    }
}
impl Decision {
    pub(super) fn matches_condition(&self, g: &trace7_live::manual::Game) -> bool {
        self.when.as_ref().is_none_or(|w| w.matches(g))
    }
    pub(super) fn valid(&self, solver: &Value) -> bool {
        self.at.count.occurrence > 0
            && self.when.as_ref().is_none_or(Condition::valid)
            && self
                .action
                .as_ref()
                .is_none_or(|m| solver != m.actor.name())
    }
    fn here(&self, addresses: &Addresses) -> bool {
        let expected = &self.at.count;
        addresses.get(&self.at).is_some_and(|actual| {
            expected.offer == actual.offer
                && (expected.occurrence == actual.occurrence
                    || self.repeat && expected.occurrence < actual.occurrence)
        })
    }
}

impl Count {
    fn first(question: Option<String>) -> Self {
        Self {
            question,
            occurrence: 1,
            offer: None,
        }
    }
}

impl Plan {
    // A fork can mix recordings. Match each decision only by its own
    // edition, even when another branch addresses the very same question.
    fn addresses(
        &self,
        mut at: Moment,
        seat: &Observation,
        legacy: impl FnOnce() -> Option<String>,
        approach: Option<u32>,
    ) -> Addresses {
        let mut aliases = Vec::new();
        if at.count.question.is_some() {
            let paths = self.paths();
            let questions = || {
                paths
                    .iter()
                    .flat_map(|&(line, _)| &self.scripts[line].decisions)
                    .filter(|d| d.at.same_context(&at.context, at.position))
                    .map(|d| d.at.count.question.as_deref())
            };
            let mut include = |key: Option<String>| {
                if key != at.count.question && questions().any(|q| q == key.as_deref()) {
                    aliases.push(Count::first(key));
                }
            };
            if questions().any(|q| q.is_some_and(|s| s.starts_with(PREVIOUS))) {
                include(previous(seat));
            }
            // Earlier TypeScript recordings used a catalog key. They
            // cannot stand in for either version of a structured address.
            if questions().any(|q| q.is_none_or(|s| !s.starts_with("choice/"))) {
                let key = legacy();
                if key.as_deref().is_none_or(|s| !s.starts_with("choice/")) {
                    include(key);
                }
            }
            if !aliases.is_empty() && !questions().any(|q| q == at.count.question.as_deref()) {
                at.count = aliases.remove(0);
            }
        }
        for count in std::iter::once(&mut at.count).chain(&mut aliases) {
            if let Some((prior, same_approach)) = self.visits.iter().rev().find_map(|v| {
                let prior = v
                    .addresses
                    .lookup(&at.context, at.position, &count.question)?;
                Some((prior, approach.is_some() && approach == v.approach))
            }) {
                if same_approach {
                    count.occurrence = prior.occurrence;
                    count.offer = Some(prior.offer.unwrap_or(1) + 1);
                } else {
                    count.occurrence = prior.occurrence + 1;
                }
            }
        }
        Addresses { at, aliases }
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
    pub(super) fn moment(&self, menu: &Menu<'_>, solver: Side) -> Result<Addresses> {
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
                    .any(|d| d.at.count.question == question)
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
    ) -> Result<Addresses> {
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
            ice: ice.and_then(|c| c.id).map(|id| id.name().to_owned()),
            copy: ice.filter(|_| installed).map(|c| c.uid.clone()),
            rezzed: (installed && ice.is_some_and(|c| c.rezzed)).then_some(true),
        };
        let at = Moment {
            context,
            count: Count::first(question),
            position: run
                .filter(|r| installed && r.position > 0)
                .and_then(|r| r.position.try_into().ok()),
        };
        Ok(self.addresses(at, seat, legacy, approach))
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
        at: Addresses,
        revision: i32,
        editing: bool,
    ) -> Option<Reply> {
        let game = menu.game;
        let g = game.trusted_game();
        let paths = self.paths();
        if !editing
            && !paths.iter().any(|&(line, _)| {
                self.scripts[line]
                    .decisions
                    .iter()
                    .any(|d| at.get(&d.at).is_some())
            })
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
            addresses: at,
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
    fn mixed_forks_count_only_their_own_questions_across_save_and_rewind() {
        let game = super::super::super::fixed_game("mixed editions", "starter");
        let mut menu = Menu::new(&game, game.trusted_game().side).unwrap();
        menu.seat.phase = "choice";
        menu.seat.active = Side::Corp;
        menu.seat.turn = 6;
        menu.seat.offers = [false, true]
            .into_iter()
            .map(|answer| Offer {
                kind: OfferKind::Choice,
                answer: Some(answer),
                ..Default::default()
            })
            .collect();
        let current = "choice/v2/effect/OptionalDraw";
        let prior = "choice/v1/answer";
        let catalog = "Draw {0}?";
        let script = |question: &str, occurrence: u32| {
            json!({"decisions":[{
                "at":{"turn":1,"active":"corp","phase":"choice","occurrence":occurrence,"question":question},
                "move":{"actor":"corp","kind":"choice","answer":true}
            }]})
        };
        let lines = [script(prior, 2), script(current, 3), script(catalog, 2)];
        let mut plan = Plan::load_scripts(&json!("runner"), lines.iter(), 0).unwrap();
        let mut visit = |plan: &mut Plan, n: i32| {
            // The older names both change once while the instruction stays
            // the same. The third visit is the second for each older name.
            menu.seat.ordering = n == 1;
            let at = plan
                .address(
                    &menu.seat,
                    Some(current.into()),
                    None,
                    || (n != 1).then(|| catalog.into()),
                    Side::Runner,
                    None,
                )
                .unwrap();
            plan.visit(&menu, at, n, false)
                .map(|r| r.into_move().index(&game).unwrap())
        };
        assert_eq!(visit(&mut plan, 1), None);
        let old = json!(plan);
        assert!(old["visits"][0].get("aliases").is_none());
        let mut plan = Plan::deserialize(&old).unwrap();
        assert_eq!(visit(&mut plan, 2), None);
        let mixed = json!(plan);
        assert_eq!(mixed["visits"].as_array().unwrap().len(), 2);
        let mut plan = Plan::deserialize(&mixed).unwrap();
        for _ in 0..2 {
            assert_eq!(visit(&mut plan, 3), Some(1));
            assert!((0..3).all(|line| plan.reached(line)));
            plan.retain_visits(2);
        }
        // An eliminated newer line must not take over a surviving one.
        plan.visits
            .last_mut()
            .unwrap()
            .candidates
            .retain(|&(line, _)| line == 0);
        assert_eq!(visit(&mut plan, 3), Some(1));
        assert!(plan.reached(0));
        assert!(!plan.reached(1));
    }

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
