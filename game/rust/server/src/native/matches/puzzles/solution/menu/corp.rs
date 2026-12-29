//! Normalize portable puzzle choice purposes against the live typed decision.
use trace7_live::manual::{
    Action, CorpChoice, Game, Phase, RunChoice, RunnerChoice,
    cards::{
        CorpEffect, Effect, Orders, Selection,
        orders::{Rule, Search, modes::Count},
    },
    observation::Offer,
};

pub(super) fn purpose(g: &Game, action: &Action, o: &Offer) -> Option<&'static str> {
    let pending = g.prompt.map(|p| p.effect);
    let definition = || {
        let uid = g
            .prompt
            .map(|p| p.source)
            .or_else(|| g.start_question().map(|q| q.source))?;
        g.instruction_text(uid)
    };
    match action {
        Action::Answer(_)
            if o.mode.is_some()
                && matches!(
                    pending,
                    Some(Effect::Resolve(_) | Effect::GainOrDraw { .. })
                ) =>
        {
            Some("mode")
        }
        Action::CorpChoice(CorpChoice::Gain(_) | CorpChoice::Different | CorpChoice::Decline) => {
            Some("mode")
        }
        Action::CorpChoice(CorpChoice::Mode(_)) if o.mode.is_some() => {
            let Rule::Modes(menu) = definition()?.order_rule? else {
                return None;
            };
            (!matches!(menu.count, Count::One(_))).then_some("mode")
        }
        Action::Answer(false) if g.phase == Phase::Replace => Some("replace"),
        Action::Answer(false)
            if matches!(
                pending,
                Some(Effect::Corp(CorpEffect::Orders(
                    Orders::InstallFrom(_) | Orders::InstallSeveral { .. }
                )))
            ) =>
        {
            let uid = g.prompt?.source;
            let in_archives = g.corp.discard.iter().any(|p| p.uid == uid);
            definition()?
                .install_order(in_archives)?
                .purpose
                .then_some("install")
        }
        Action::Answer(false)
            if matches!(
                pending,
                Some(Effect::Corp(
                    CorpEffect::OptionalRecover | CorpEffect::ToHq(Search::OptionalArchives)
                ))
            ) =>
        {
            Some("recover")
        }
        Action::Answer(false)
            if matches!(
                pending,
                Some(Effect::Corp(CorpEffect::SelectCards(
                    Selection::OptionalFireIce
                )))
            ) =>
        {
            Some("fireSub")
        }
        Action::CorpChoice(CorpChoice::Subroutine(_)) => Some("fireSub"),
        Action::Select(_) if o.trigger => Some("order"),
        Action::Encounter(RunChoice::Order(_) | RunChoice::OrderPart(..))
        | Action::CorpChoice(CorpChoice::OrderPart(..))
        | Action::Runner(RunnerChoice::Order(_) | RunnerChoice::OrderPart(..)) => Some("order"),
        _ => None,
    }
}

pub(super) fn augment(
    g: &Game,
    action: &Action,
    o: &Offer,
    tag: &mut Option<String>,
    reply: &mut Option<bool>,
) {
    match action {
        Action::Answer(_) if purpose(g, action, o) == Some("mode") => *reply = None,
        Action::Answer(false) if matches!(purpose(g, action, o), Some("fireSub" | "replace")) => {
            *tag = Some("decline".into());
            *reply = None;
        }
        _ => {}
    }
}
