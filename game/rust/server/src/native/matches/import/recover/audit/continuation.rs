//! The old move format names some deck choices only by print. A later
//! retained answer can prove which pending instruction was actually used.
//! Probe at most the answer and its immediate destination. The real replay
//! still commits and verifies each step in order, using its own bindings.
use super::*;
use search::Witness;
use trace7_rules::{
    Effect, Game,
    cards::{CorpEffect, Orders, orders::Build},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    Destination,
    Placement,
    Confirm,
    Trigger,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Question {
    kind: Pending,
    print: PrintId,
}

impl Question {
    fn identify(g: &Game, command: &Value) -> Option<Self> {
        use Pending::*;
        let prompt = g.prompt?;
        if g.side != Side::Corp || prompt.owner != g.side || command["actor"] != "corp" {
            return None;
        }
        let source = prompt.source;
        let print = g.piece(source)?.id;
        if matches!(
            prompt.effect,
            Effect::Corp(CorpEffect::Build(Build::OfferSearch(_)))
        ) {
            let [target] = command["targets"].as_array()?.as_slice() else {
                return None;
            };
            return (command["kind"] == "select"
                && command["purpose"] == "order"
                && target["id"] == print.name()
                && target["uid"] == g.uid(source))
            .then_some(Self {
                kind: Trigger,
                print,
            });
        }
        let p = g.corp.deck.iter().find(|p| p.uid == source)?;
        if search::selection(command)? != print.name() {
            return None;
        }
        let kind = match prompt.effect {
            Effect::Corp(CorpEffect::Orders(Orders::PlaceRevealed)) => Placement,
            Effect::Corp(CorpEffect::ConfirmFreeInstall) => Confirm,
            _ if g.install_destination(p).is_some() => Destination,
            _ => return None,
        };
        Some(Self { kind, print })
    }

    fn steps(self, answer: &Value) -> Option<usize> {
        use Pending::*;
        if answer["actor"] != "corp" {
            return None;
        }
        if self.kind == Destination {
            return self.install(answer).then_some(1);
        }
        if answer["kind"] != "choice" || answer["source"]["id"] != self.print.name() {
            return None;
        }
        match self.kind {
            Placement => Some(1),
            Confirm if answer["answer"] == false => Some(1),
            Confirm | Trigger if answer["answer"] == true => Some(2),
            _ => None,
        }
    }

    fn install(self, answer: &Value) -> bool {
        answer["actor"] == "corp"
            && answer["kind"] == "install"
            && answer["server"].is_string()
            && search::selection(answer) == Some(self.print.name())
    }

    fn second(self, prior: &Game, game: &Game, menu: &[Action], answer: &Value) -> Check<bool> {
        let prompt = game.prompt.ok_or("ambiguous")?;
        if prior.prompt.is_none_or(|p| p.source != prompt.source)
            || game.side != Side::Corp
            || answer["actor"] != "corp"
        {
            return Err("ambiguous");
        }
        match (self.kind, prompt.effect) {
            (Pending::Trigger, Effect::Corp(CorpEffect::Build(Build::Search(_))))
                if answer["kind"] == "install" && answer.get("server").is_none() =>
            {
                let print = search::selection(answer).ok_or("ambiguous")?;
                Ok(menu.iter().any(|a| {
                    let Action::Select(uid) = a else { return false };
                    game.corp
                        .deck
                        .iter()
                        .any(|p| p.uid == *uid && p.id.name() == print)
                }))
            }
            (Pending::Confirm, Effect::Corp(CorpEffect::FreeInstall)) if self.install(answer) => {
                Ok(true)
            }
            _ => Err("ambiguous"),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Probe {
    Decision,
    Destination,
}

const CONTRADICTION: &str = "continuation contradiction";

impl Probe {
    pub(super) fn rejection(self, reason: &'static str) -> &'static str {
        match (self, reason) {
            // A prepared or review option may have left the wrong pending
            // question. All three fields are retained at this boundary.
            (_, "actor" | "phase" | "turn") => CONTRADICTION,
            // Only after the final placement is the full remaining order
            // evidence of which of several identical prints was selected.
            (Self::Destination, "deck order") => CONTRADICTION,
            _ => reason,
        }
    }
}

/// A failed trial only rules out a path if there is an actual contradiction
/// with its typed pending decision. A failed decode, missing continuation,
/// unrelated disagreement or second ambiguity cannot select a winner.
fn consistent(
    m: &Match,
    policy: &Timing,
    step: StepRef<'_>,
    question: Question,
    game: &ManualMatch,
    links: &Bindings,
) -> Check<bool> {
    let first = step.future.first().ok_or("ambiguous")?;
    let count = question.steps(&actor_move(first)?.1).ok_or("ambiguous")?;
    let mut parent = step.position.revision();
    let mut links = links.clone();
    let mut trial = game.clone();
    for i in 0..count {
        let position = *step.future.get(i).ok_or("ambiguous")?;
        if position.parent() != parent {
            return Err("continuation parent");
        }
        parent = position.revision();
        let (actor, answer) = actor_move(position)?;
        if actor != Side::Corp {
            return Err("ambiguous");
        }
        trial.set_manual_funding([false; 2]);
        release_boundary(&mut trial);
        let g = trial.trusted_game();
        if i == 1 && !question.second(game.trusted_game(), g, trial.menu(Side::Corp), &answer)? {
            return Ok(false);
        }
        let boundary = Boundary::read(position, step.future.get(i + 1).copied())?;
        let probe = StepRef {
            position,
            future: &[],
            probe: Some(if question.kind != Pending::Trigger && i + 1 == count {
                Probe::Destination
            } else {
                Probe::Decision
            }),
            ..step
        };
        let orders = search::orders(Some(g), &answer, &boundary.board, boundary.orders(false)?);
        let chance = probe.selection(&boundary, &links, &trial)?;
        let result = scoped(orders, chance, || {
            transition(m, &trial, policy, probe, &boundary, &mut links, false)
        });
        match result {
            Ok((next, _)) => trial = next,
            Err(CONTRADICTION) => return Ok(false),
            Err(_) => return Err("ambiguous"),
        }
    }
    Ok(true)
}

pub(super) fn narrow(
    m: &Match,
    policy: &Timing,
    step: StepRef<'_>,
    command: &Value,
    states: &mut Vec<(ManualMatch, Bindings)>,
) -> Check<Witness> {
    if step.future.is_empty() {
        return Ok(Witness::Exact);
    }
    let Some(question) = Question::identify(states[0].0.trusted_game(), command) else {
        return Ok(Witness::Exact);
    };
    // No recursive branching. Only an actual answer to this same pending
    // question may constrain the candidates.
    if states.len() > 8
        || states
            .iter()
            .any(|(state, _)| Question::identify(state.trusted_game(), command) != Some(question))
    {
        return Err("ambiguous");
    }
    let mut survivors = vec![];
    let mut shuffled = false;
    for (state, links) in states.drain(..) {
        shuffled |= verify(state.trusted_game())?[Side::Corp as usize];
        if consistent(m, policy, step, question, &state, &links)? {
            survivors.push((state, links));
        }
    }
    if survivors.is_empty() {
        return Err("ambiguous");
    }
    *states = survivors;
    // A shuffle lost its seed. Even a unique surviving recorded suffix
    // cannot certify the original pre-shuffle physical copy.
    Ok(if shuffled {
        Witness::Search
    } else {
        Witness::Continuation
    })
}

#[test]
fn repeated_trigger_requires_the_same_source_and_an_actually_offered_followup() {
    use trace7_rules::{Side::Corp, id};
    let mut initial = bindings::duplicate_deal();
    initial.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    initial.corp.deck[0].id = id("ice_wall").unwrap();
    initial.corp.deck[1].id = id("enigma").unwrap();
    let source = initial.corp.identity.uid;
    let address = json!({"id":initial.corp.identity.id.name(),"uid":initial.uid(source)});
    let command = json!({"kind":"select","purpose":"order","actor":"corp","targets":[address]});
    let take = json!({"kind":"choice","actor":"corp","source":address,"answer":true});
    let pick = json!({"kind":"install","actor":"corp","card":{"id":"ice_wall"}});
    for (price, valid) in [(1, true), (3, false)] {
        let mut game = initial.clone();
        game.ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::Build(Build::OfferSearch(price))),
        )
        .unwrap();
        let prior = game.clone();
        let question = Question::identify(&game, &command).unwrap();
        assert_eq!(question.steps(&take), Some(2));
        game.apply(Action::Answer(true)).unwrap();
        let menu = game.actions();
        assert_eq!(question.second(&prior, &game, &menu, &pick), Ok(valid));
        let mut wrong = prior.clone();
        wrong.prompt.as_mut().unwrap().source = initial.corp.deck[1].uid;
        assert_eq!(
            question.second(&wrong, &game, &menu, &pick),
            Err("ambiguous")
        );
        assert!(Question::identify(&wrong, &command).is_none());
    }
}
