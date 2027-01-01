//! A prediction belongs to a single physical source. Only the selected
//! number or class survives the decision. A card is never looked at early.
use super::{Action, Effect, Event, Game, Result, Runner, Uid, runner};
use trace7_cards::{
    Class,
    selection::Prediction::{self, *},
};

pub const CLASSES: [Class; 3] = [Class::Sentry, Class::CodeGate, Class::Barrier];
const INVALID: &str = "Invalid prediction";

fn candidates(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(|p| !p.rezzed)
        .map(|p| p.uid)
}

pub(crate) fn check_access(g: &mut Game, source: Uid, uid: Uid, n: i16) -> Result<()> {
    let id = g.piece(uid).ok_or(INVALID)?.id;
    g.reveal_by_corp(id);
    if id.card().advancement.or(id.card().cost) == Some(n) {
        g.trigger(source, Event::PredictionMatched)?;
    }
    Ok(())
}

pub(super) fn begin(g: &mut Game, source: Uid, rule: Prediction) -> Result<()> {
    match rule {
        CheckAccess(uid) => {
            let Some(run) = g.run.as_mut() else {
                return Ok(());
            };
            let Some(i) = run
                .run_effects()
                .predictions
                .iter()
                .position(|(s, _)| *s == source)
            else {
                return Ok(());
            };
            let (_, n) = run.run_effects_mut().predictions.remove(i);
            check_access(g, source, uid, n)
        }
        ReturnMatch(uid, class) => {
            if let Some(card) = g.servers.iter().flat_map(|s| &s.ice).find(|p| p.uid == uid)
                && class.subtype().is_some_and(|ty| g.ice_has_type(card, ty))
            {
                g.return_to_hand(uid)?;
            }
            Ok(())
        }
        Expose(_) if candidates(g).next().is_none() => Ok(()),
        _ => g.ask(Runner, Runner, source, Effect::Predict(rule)),
    }
}

pub(super) fn options(g: &Game, rule: Prediction, out: &mut Vec<Action>) {
    let amount = |n| Action::Runner(runner::Choice::Amount(n));
    match rule {
        Number(max) => {
            out.extend((0..=i16::from(max)).map(amount));
            out.push(Action::Answer(false));
        }
        NameClass => out.extend(runner::class_choices(&CLASSES)),
        Expose(_) => out.extend(candidates(g).map(Action::Select)),
        _ => {}
    }
}

pub(super) fn answer(g: &mut Game, source: Uid, rule: Prediction, a: Action) -> Result<()> {
    use runner::Choice::Amount;
    match (rule, a) {
        (Number(_), Action::Answer(false)) => Ok(()),
        (Number(max), Action::Runner(Amount(n))) if (0..=i16::from(max)).contains(&n) => {
            g.run
                .as_mut()
                .ok_or(INVALID)?
                .run_effects_mut()
                .predictions
                .push((source, n));
            Ok(())
        }
        (NameClass, Action::Runner(choice)) => {
            let class = runner::chosen_class(&CLASSES, &choice)?;
            begin(g, source, Expose(class))
        }
        (Expose(class), Action::Select(uid)) if candidates(g).any(|q| q == uid) => {
            if g.piece(uid).is_some_and(|p| g.can_expose(p)) {
                // Only a successful expose can lead to an uninstall. Resolve
                // any reactions before checking the current subtype.
                g.attempt_exposure(uid, runner::Exposure::Return(source, class))?;
            }
            Ok(())
        }
        _ => Err(INVALID),
    }
}
