//! Pile selections and installed-card questions share eligibility, payment,
//! and the same continuation, including early answers at turn start.
use super::{Choice, Pending};
use crate::{Action, Effect, Game, Piece, Result, Side::Runner, Source, Uid};
use serde::Serialize;
use std::borrow::Cow;
use trace7_cards::selection::{
    RunnerPile,
    trade::{Area, Payment, Trade},
};

#[derive(Serialize)]
pub(crate) struct TradeTerms<S = Source> {
    source: S,
    target: S,
    area: Area,
    payment: Payment,
    effects: Cow<'static, [Effect]>,
}

impl Game {
    pub fn trade(&self, source: Uid) -> Option<&'static Trade> {
        self.ability_text(self.piece(source)?)?.trade
    }

    /// Bind the same physical source, payment and benefit to a private
    /// selection and an advance answer to the corresponding turn question.
    pub(crate) fn trade_offer(&self, action: &Action) -> Option<TradeTerms> {
        let (source, target) = match action {
            Action::Select(uid) => {
                let prompt = self.prompt?;
                if prompt.effect != Effect::RunnerPile(RunnerPile::Trade) {
                    return None;
                }
                (prompt.source, *uid)
            }
            Action::Runner(Choice::Pick(uid)) => {
                let source = match self.runner_pending.as_ref() {
                    Some(Pending::TradeRig { source }) => *source,
                    None => match self.legal_start_question()?.runner_pending()? {
                        Pending::TradeRig { source } => source,
                        _ => return None,
                    },
                    _ => return None,
                };
                (source, *uid)
            }
            _ => return None,
        };
        self.trade_terms(source, target)
    }

    pub(crate) fn trade_targets(&self, source: Uid) -> impl Iterator<Item = &Piece> {
        let rule = self.trade(source);
        let candidates = match rule.map(|rule| rule.area) {
            Some(Area::Grip) => self.runner.hand.as_slice(),
            Some(Area::OtherInstalled) => self.rig.as_slice(),
            None => &[],
        };
        candidates
            .iter()
            .filter(move |p| p.uid != source && rule.is_some_and(|rule| (rule.accepts)(p.id)))
    }

    pub(crate) fn trade_terms(&self, source: Uid, target: Uid) -> Option<TradeTerms> {
        let rule = self.trade(source)?;
        let selected = self.trade_targets(source).find(|p| p.uid == target)?;
        if matches!(rule.payment, Payment::TrashBothAsCost)
            && !self.rig.iter().any(|p| p.uid == source)
        {
            return None;
        }
        Some(TradeTerms {
            source: Source::from(self.piece(source)?),
            target: Source::from(selected),
            area: rule.area,
            payment: rule.payment,
            effects: rule.benefit.effects(Some(target))?,
        })
    }
}

impl TradeTerms {
    pub(crate) fn portable<P>(
        mut self,
        visible: impl Fn(Uid) -> Option<P>,
    ) -> Option<TradeTerms<P>> {
        // The only computed trade step reads the price of this very
        // target. Its visible coordinate replaces the physical operand.
        if let Cow::Owned(steps) = &mut self.effects {
            let Effect::GainPrintedCost(uid) = steps.first_mut()? else {
                return None;
            };
            if *uid != self.target.uid {
                return None;
            }
            *uid = 0;
        }
        Some(TradeTerms {
            source: visible(self.source.uid)?,
            target: visible(self.target.uid)?,
            area: self.area,
            payment: self.payment,
            effects: self.effects,
        })
    }

    pub(crate) fn resolve(self, g: &mut Game) -> Result<()> {
        let source = self.source.uid;
        let target = self.target.uid;
        // The task stack runs cost reactions before the card's next step.
        g.effects(Runner, source, &self.effects)?;
        match self.payment {
            Payment::Trash => g.trash_by(Runner, target),
            Payment::TrashAsCost => g.trash_as_cost(target),
            Payment::TrashBothAsCost => g.trash_for_ability_with(source, target),
            Payment::ReturnToGrip => g.return_to_hand(target).map(|_| ()),
        }
    }
}
