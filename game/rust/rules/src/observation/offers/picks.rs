//! A card selection can be a known copy, an anonymous print, or a
//! position in a deliberately ordered prefix. Searches do not disclose
//! physical positions. An opposing hand or deck never gives up its handles.
use super::*;
use crate::corp_extra::orders;
use trace7_cards::selection::{Inspection, Instead, RunnerPile, Sift};
use trace7_cards::{CorpEffect, Orders, Origin, Selection};

impl Offer {
    pub(super) fn anonymous(&mut self, g: &Game, uid: Uid, purpose: Option<&'static str>) {
        self.id = g.piece(uid).map(|p| p.id);
        self.card_pick = true;
        self.pick_purpose = purpose;
        self.kind = if purpose.is_some() {
            "select"
        } else {
            "choice"
        };
    }

    pub(super) fn position(&mut self, cards: &[Piece], uid: Uid) {
        self.deck_position = cards.iter().position(|p| p.uid == uid).map(|i| i + 1);
    }

    pub(super) fn select(&mut self, b: &Board<'_>, uid: Uid) {
        let g = b.g;
        if g.phase == Phase::Replace {
            return self.pick(b, uid, Some("replace"));
        }
        let purpose = match g.prompt.map(|p| p.effect) {
            Some(Effect::AdvancePrevious(_)) => Some("advance"),
            Some(Effect::TrashProgramOrHardware) => Some("trash"),
            Some(Effect::Corp(action)) => self.corp_pick(g, uid, action),
            Some(Effect::RunnerPile(rule)) => self.runner_pile(g, uid, rule),
            Some(Effect::StackFromGrip(_)) => Some("order"),
            Some(Effect::OrderStack(_) | Effect::TrashThenOrderStack(_)) => {
                self.position(&g.runner.deck, uid);
                return self.anonymous(g, uid, None);
            }
            Some(Effect::OrderRd { side, .. }) => {
                self.position(&g.corp.deck, uid);
                if side == Side::Runner {
                    return self.anonymous(g, uid, None);
                }
                Some("order")
            }
            Some(Effect::SiftRd { step, .. }) => {
                self.position(&g.corp.deck, uid);
                Some(match step {
                    Sift::Trash => "trash",
                    Sift::Recover(_) => "recover",
                    Sift::Arrange { .. } => "order",
                })
            }
            Some(Effect::ReplaceBreach(rule)) => match rule {
                Instead::PlaceHq { .. } => return self.anonymous(g, uid, None),
                Instead::TrashTopRd(_) => return self.anonymous(g, uid, Some("trash")),
                Instead::HeapProgram => Some("install"),
                Instead::OrderHand => Some("order"),
                _ => None,
            },
            Some(Effect::Inspect(step)) => match step {
                Inspection::ShuffleGrip { .. } => return self.anonymous(g, uid, None),
                Inspection::AdvanceThenName { .. } | Inspection::PlacePaid(_) => Some("advance"),
                Inspection::TrashNamed(_) | Inspection::TrashGrip(_) => Some("trash"),
                _ => None,
            },
            Some(Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)) => {
                self.position(&g.runner.deck, uid);
                Some("discard")
            }
            _ => None,
        };
        if !self.card_pick {
            self.pick(b, uid, purpose);
        }
    }

    fn corp_pick(&mut self, g: &Game, uid: Uid, action: CorpEffect) -> Option<&'static str> {
        match action {
            CorpEffect::Build(step) => {
                if let trace7_cards::orders::Build::Top(top) = step {
                    self.deck_position = top
                        .into_iter()
                        .flatten()
                        .position(|id| id == uid)
                        .map(|i| i + 1);
                }
                Some("install")
            }
            CorpEffect::InstallAtSubject(_)
            | CorpEffect::Orders(
                Orders::PlayOrInstallAtThreat(_) | Orders::Recover(_) | Orders::InstallPair { .. },
            )
            | CorpEffect::SelectCards(Selection::InstallInOtherRemote(_)) => Some("install"),
            CorpEffect::Orders(
                Orders::InstallFrom(origin) | Orders::InstallSeveral { origin, .. },
            ) => {
                if matches!(origin, Origin::Top(_)) {
                    self.position(&g.corp.deck, uid);
                }
                g.prompt
                    .is_none_or(|p| orders::install::terms(g, p.source).purpose)
                    .then_some("install")
            }
            CorpEffect::Orders(Orders::PlayTopOperations(_)) => {
                self.deck_position = g
                    .piece(uid)
                    .and_then(|p| orders::top::position(g, p.handle))
                    .map(|i| i + 1);
                None
            }
            CorpEffect::Orders(Orders::Arrange(_)) => {
                self.position(&g.corp.deck, uid);
                Some("order")
            }
            CorpEffect::Batch(batch) => {
                let key = batch.purpose();
                (!key.is_empty()).then_some(key)
            }
            CorpEffect::TrashPrograms(_)
            | CorpEffect::Orders(
                Orders::TrashIceForSlot | Orders::TrashInstalled(_) | Orders::ProtectPrinted,
            ) => Some("trash"),
            CorpEffect::SelectCards(Selection::OfferAdvancement) => Some("advance"),
            CorpEffect::SelectCards(Selection::TrashRevealedGrip) => {
                self.anonymous(g, uid, None);
                None
            }
            CorpEffect::SelectCards(Selection::SwapWithRd { chosen: None, .. }) => {
                self.position(&g.corp.deck, uid);
                None
            }
            CorpEffect::SelectCards(Selection::FilterRd(_)) => {
                self.position(&g.corp.deck, uid);
                Some("trash")
            }
            _ => None,
        }
    }

    fn runner_pile(&mut self, g: &Game, uid: Uid, rule: RunnerPile) -> Option<&'static str> {
        use RunnerPile::*;
        if matches!(
            rule,
            TrashPrefix(_) | TakeProgram(_) | OrderPrefix { .. } | Look(_)
        ) {
            self.position(&g.runner.deck, uid);
        }
        match rule {
            InstallProgramFree(_) | ReserveProgram(_) | ReserveInstall { .. } => Some("install"),
            HostFromStack | HostEquipment | HostPrograms => Some("host"),
            BottomAndDraw | OrderPrefix { .. } => Some("order"),
            Look(_) | BottomProgram => Some("discard"),
            RecoverOne | RecycleDifferent(_) => Some("recover"),
            CounterForfeit(_) | ForfeitForPoints(_) | Forfeit => Some("forfeit"),
            TrashEquipmentForDraw { .. }
            | TrashOtherForAccess(_)
            | TrashPrefix(_)
            | TrashConnection
            | TrashAsCost(_)
            | TrashHardwareToStore(_)
            | TrashCopies(_)
            | ChallengeIce { .. }
            | TrashCorp(_)
            | TrashForPrice(_)
            | TrashNewIce
            | TrashOne
            | TrashGrip(_)
            | TrashBeforeRun(_)
            | RunToll(_)
            | TrashPrograms { .. }
            | TrashToWeakenIce(_) => Some("trash"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Side::Runner,
        test_support::{restore, table},
    };

    #[test]
    fn an_ordered_rd_prefix_and_an_anonymous_trash_give_different_information() {
        let mut g = table();
        g.corp.deck[1].id = g.corp.deck[0].id;
        let top = g.corp.deck[0].id;
        let mut unordered = g.clone();
        g.ask(
            Runner,
            Runner,
            g.runner.identity.uid,
            Effect::OrderRd {
                side: Runner,
                count: 2,
            },
        )
        .unwrap();
        let g = restore(&g);
        let observed = g.observe(Runner, &g.actions()).unwrap();
        let mut positions = observed
            .offers
            .iter()
            .map(|o| {
                assert_eq!(o.id, Some(top));
                assert!(o.card_pick && o.card.is_none());
                o.deck_position.unwrap()
            })
            .collect::<Vec<_>>();
        positions.sort_unstable();
        assert_eq!(positions, [1, 2]);

        unordered
            .ask(
                Runner,
                Runner,
                unordered.runner.identity.uid,
                Effect::ReplaceBreach(Instead::TrashTopRd(2)),
            )
            .unwrap();
        let observed = unordered.observe(Runner, &unordered.actions()).unwrap();
        assert_eq!(observed.offers.len(), 2);
        for o in observed.offers {
            assert_eq!(o.id, Some(top));
            assert!(o.card_pick && o.card.is_none() && o.deck_position.is_none());
            assert_eq!(o.pick_purpose, Some("trash"));
        }
    }
}
