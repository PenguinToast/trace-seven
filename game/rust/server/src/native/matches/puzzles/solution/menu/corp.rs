//! Normalize portable puzzle choice purposes against the live typed decision.
use trace7_live::manual::{
    Action, CorpChoice, Game, Phase, RunChoice, RunWindow, RunnerChoice,
    cards::{
        self, CorpEffect, Dividend, Effect, Orders, Selection,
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
        cards::definition(g.ability_print(g.piece(uid)?))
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
        Action::CorpChoice(CorpChoice::MoveTo(_)) => match pending {
            Some(
                Effect::MoveAndTrashIce
                | Effect::MoveIceOutermost
                | Effect::Corp(CorpEffect::Orders(
                    Orders::MoveFromHere | Orders::RedirectAndTaxExit | Orders::ChooseIceToOrder,
                )),
            ) => None,
            _ => Some("moveUpgrade"),
        },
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
        Action::Select(_) => match pending {
            Some(Effect::Order(_)) => Some("order"),
            Some(Effect::Corp(CorpEffect::SelectCards(Selection::Installed { .. }))) => {
                let purpose = definition()?.target()?.purpose;
                (!purpose.is_empty()).then_some(purpose)
            }
            Some(Effect::Corp(effect)) => target_purpose(effect),
            Some(Effect::AdvancePrevious(_)) => Some("advance"),
            Some(Effect::TrashAsCost(_) | Effect::TrashProgramOrHardware) => Some("trash"),
            None => match g.run.as_ref().map(|r| r.phase) {
                Some(RunWindow::Pick(cards::ice::Pick::Advance)) => Some("advance"),
                Some(
                    RunWindow::Pick(cards::ice::Pick::TrashGrip)
                    | RunWindow::CostCards
                    | RunWindow::SelectTrash,
                ) => Some("trash"),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

fn target_purpose(effect: CorpEffect) -> Option<&'static str> {
    use CorpEffect::*;
    Some(match effect {
        OptionalRecover
        | ToHq(Search::OptionalArchives | Search::FromArchives | Search::Recover) => "recover",
        ForfeitCost | Forfeit { count: 1, .. } => "forfeit",
        Orders(cards::Orders::PlayNonterminal)
        | SelectCards(Selection::GrantedPlay | Selection::PaidTransaction) => "playOperation",
        SelectCards(Selection::AwardAdvancement { .. }) => "advance",
        Orders(
            cards::Orders::AdvanceThenAccess { .. }
            | cards::Orders::AdvanceLocal
            | cards::Orders::BuyAdvancement(_)
            | cards::Orders::Place(_)
            | cards::Orders::PlaceOn { .. }
            | cards::Orders::Distribute(_),
        )
        | SelectCards(
            Selection::OfferAdvancement
            | Selection::AdvanceRoot
            | Selection::AdvanceProtectingIce
            | Selection::OfferFirstAdvancement,
        )
        | OptionalAdvance { .. }
        | OptionalPaidAdvance(_)
        | MatchAdvancementOnOtherIce
        | AdvanceIce(_)
        | ResolveDividend(Dividend::Advance(_)) => "advance",
        Orders(
            cards::Orders::TrashInstalled(_)
            | cards::Orders::ProtectPrinted
            | cards::Orders::TrashIceForSlot,
        )
        | SelectCards(
            Selection::PayTrash
            | Selection::TrashKinds { .. }
            | Selection::TrashInstalledRunner
            | Selection::TrashRunnerUpTo(_)
            | Selection::TrashEquipment(_)
            | Selection::TrashFromHq,
        )
        | TrashForEncounter(_)
        | AlternateTrash { .. }
        | TrashResourceOrLose(_)
        | OptionalTrashResource
        | OptionalTrashTrojan
        | TrashFromHand => "trash",
        _ => return None,
    })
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
        Action::CorpChoice(CorpChoice::MoveTo(site))
            if purpose(g, action, o) == Some("moveUpgrade") =>
        {
            *tag = Some(site.clone());
        }
        _ => {}
    }
}
