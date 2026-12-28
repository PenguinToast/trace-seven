//! A card selection can be a known copy, an anonymous print, or a
//! position in a deliberately ordered prefix. Searches do not disclose
//! physical positions. An opposing hand or deck never gives up its handles.
use super::*;
use crate::corp_extra::orders;
use trace7_cards::selection::{Aside, Inspection, Instead, RunnerPile, Sift};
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
        if g.side.is_corp()
            && g.prevention.as_ref().is_some_and(|p| {
                matches!(p.inspection, Some(crate::prevention::Inspection::Choose))
            })
        {
            // Only this selector can see the opposing grip. Expose the
            // offered prints, never a cross-seat handle to one of them.
            return self.anonymous(g, uid, Some("damageTrash"));
        }
        if g.phase == Phase::Run
            && let Some(r) = &g.run
        {
            match r.phase {
                run::Window::OtherRoot => return self.pick(b, uid, Some("access")),
                run::Window::Install => return self.pick(b, uid, Some("install")),
                run::Window::SelectTrash => return self.pick(b, uid, Some("trash")),
                run::Window::Pick(pick) => {
                    self.interaction = Some(Interaction::IcePick(pick));
                    return self.pick(b, uid, pick.pick_purpose());
                }
                _ => {}
            }
        }
        self.unselect = g.selected.contains(&uid);
        self.prevention_cost = g.prevention.as_ref().and_then(|p| p.selection_cost(g, uid));
        if g.phase == Phase::Run
            && g.run
                .as_ref()
                .is_some_and(|r| matches!(r.phase, run::Window::CopyIce(_)))
        {
            return self.pick(b, uid, Some("copySub"));
        }
        if g.phase == Phase::Replace {
            return self.pick(b, uid, Some("replace"));
        }
        let purpose = match g.prompt.map(|p| p.effect) {
            // Every offered card is already visible to the choosing
            // Runner. Its physical deck handle must remain private.
            Some(Effect::Aside(Aside::Pick)) => return self.anonymous(g, uid, Some("access")),
            Some(Effect::AdvancePrevious(_)) => Some("advance"),
            Some(Effect::TrashProgramOrHardware) => Some("trash"),
            Some(Effect::Forfeit(_)) => Some("forfeit"),
            Some(Effect::Corp(action)) => self.corp_pick(g, uid, action),
            Some(Effect::RunnerPile(rule)) => self.runner_pile(g, uid, rule),
            Some(Effect::StackFromGrip(_) | Effect::ChooseReplacement) => Some("order"),
            Some(Effect::OrderStack(_) | Effect::TrashThenOrderStack(_)) => {
                self.deck_position = g.stack_pick_position(uid);
                return self.anonymous(g, uid, None);
            }
            Some(Effect::OrderRd { side, .. }) => {
                self.position(&g.corp.deck, uid);
                if side == Side::Runner {
                    return self.anonymous(g, uid, Some("order"));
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
                Inspection::AdvanceThenName { .. } | Inspection::PlacePaid(_) => Some("advance"),
                Inspection::Save { price, .. } => {
                    self.credit_cost = i64::from(price);
                    Some("preventTrash")
                }
                _ => {
                    if let Some(pick) = crate::effects::inspect::hand_pick(g, step, uid) {
                        self.kind = pick.kind;
                        self.pick_purpose = pick.purpose;
                        self.id = Some(pick.id);
                        self.card_pick = true;
                        return;
                    }
                    None
                }
            },
            Some(Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)) => {
                self.position(&g.runner.deck, uid);
                Some("discard")
            }
            _ => None,
        };
        if !self.card_pick {
            self.pick(b, uid, purpose);
            // Searching one's own deck reveals the offered print, never
            // a trackable handle or deck offset. Number only tied offers
            // in Observation::number_anonymous_copies, just as for a sample.
            if self.deck_position.is_none()
                && self.card.is_some()
                && g.player(b.seat).deck.iter().any(|p| p.uid == uid)
            {
                self.card = None;
            }
        }
    }

    fn corp_pick(&mut self, g: &Game, uid: Uid, action: CorpEffect) -> Option<&'static str> {
        match action {
            CorpEffect::ResolveDividend(benefit) => benefit.pick_purpose(),
            CorpEffect::ReplaceHeapTrash => {
                self.kind = "select";
                self.card_pick = true;
                if let Some(target) = g.heap_replacement_target(uid) {
                    self.id = Some(target.id);
                    self.card = target.card;
                }
                None
            }
            CorpEffect::ShuffleFromHand(_) => Some("shuffleHQ"),
            CorpEffect::ShuffleUpToFromHand(_) => Some("shuffleOptional"),
            CorpEffect::TrashFromHand => Some("trashHQ"),
            CorpEffect::SelectCards(Selection::TopOfDeck) => Some("topHQ"),
            CorpEffect::Orders(Orders::RevealAgenda(Origin::Deck)) => {
                self.anonymous(g, uid, Some("revealAgenda"));
                None
            }
            CorpEffect::Orders(Orders::RevealAgenda(_)) => Some("revealAgenda"),
            CorpEffect::ToHq(
                trace7_cards::orders::Search::Deck | trace7_cards::orders::Search::Reveal,
            ) if g.side == crate::Side::Corp => {
                self.interaction = Some(Interaction::Search { first: None });
                self.anonymous(g, uid, Some("search"));
                None
            }
            CorpEffect::ToHq(trace7_cards::orders::Search::Many { .. })
                if g.side == crate::Side::Corp =>
            {
                self.interaction = Some(Interaction::Search {
                    first: g
                        .selected
                        .first()
                        .and_then(|uid| g.piece(*uid))
                        .map(|p| p.id),
                });
                self.anonymous(g, uid, Some("search"));
                None
            }
            CorpEffect::Orders(Orders::ClearViruses) => Some("removeVirus"),
            CorpEffect::Orders(Orders::ForceAnotherEncounter) => Some("encounter"),
            CorpEffect::Orders(Orders::AddAgenda(_)) => Some("addAgenda"),
            CorpEffect::ToHq(
                trace7_cards::orders::Search::Copies { .. }
                | trace7_cards::orders::Search::OptionalArchives,
            ) => Some("recover"),
            CorpEffect::Build(step) => {
                if matches!(step, trace7_cards::orders::Build::Search(_))
                    && g.side.is_corp()
                    && let Some(p) = g.prompt
                {
                    self.interaction = Some(Interaction::InstallSites(
                        orders::install::quoted_sites(g, p.source, uid, None).collect(),
                    ));
                }
                if let trace7_cards::orders::Build::Top(top) = step {
                    self.deck_position = top
                        .into_iter()
                        .flatten()
                        .position(|id| id == uid)
                        .map(|i| i + 1);
                }
                Some("install")
            }
            CorpEffect::InstallAtSubject(target) => {
                if g.side.is_corp()
                    && let Some(p) = g.prompt
                    && let Some(site) = crate::corp_extra::subject_server(g, target)
                    && let Some(quote) = orders::install::quoted_sites(g, p.source, uid, None)
                        .find(|(name, _)| name == site)
                {
                    self.interaction = Some(Interaction::InstallSites(vec![quote]));
                }
                Some("install")
            }
            CorpEffect::SelectCards(Selection::InstallInOtherRemote(_)) => {
                if g.side.is_corp()
                    && let Some((site, price)) = g.fixed_remote_install(uid)
                {
                    self.interaction =
                        Some(Interaction::InstallSites(vec![(site.to_owned(), price)]));
                }
                Some("install")
            }
            CorpEffect::Orders(
                Orders::PlayOrInstallAtThreat(_) | Orders::Recover(_) | Orders::InstallPair { .. },
            ) => Some("install"),
            CorpEffect::Orders(
                Orders::InstallFrom(origin) | Orders::InstallSeveral { origin, .. },
            ) => {
                let top = matches!(origin, Origin::Top(_));
                if top {
                    self.position(&g.corp.deck, uid);
                }
                // Use the same prices as the site picker for an offered
                // look, ice or install sequence. Never quote unseen cards.
                let hand = origin == Origin::Hand;
                let sequence =
                    hand && matches!(action, CorpEffect::Orders(Orders::InstallSeveral { .. }));
                if g.side.is_corp()
                    && let Some(p) = g.prompt
                    && (sequence || {
                        let spec = orders::install::terms(g, p.source);
                        // When the picker grants an ordinary install,
                        // compare its complete destinations with passing.
                        // Preserve dedicated plans for extra effects such
                        // as advancement and compulsory rez.
                        let ordinary = g.active.is_corp()
                            && matches!(origin, Origin::Hand | Origin::Archives)
                            && spec.purpose
                            && (spec.quote || spec.repeat)
                            && spec.after_rez.is_none()
                            && spec.after.is_none_or(|after| {
                                after(orders::install::context(g, p.source)).is_none()
                            });
                        ordinary
                            || spec.quote
                                && (top
                                    || (origin == Origin::HandOrArchives && g.active.is_corp())
                                    || hand
                                        && matches!(spec.filter, trace7_cards::orders::Filter::Ice))
                    })
                {
                    self.interaction = Some(Interaction::InstallSites(
                        orders::install::quoted_sites(g, p.source, uid, None).collect(),
                    ));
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
                if matches!(
                    batch,
                    trace7_cards::orders::Batch::ShuffleHand { max: Some(_), .. }
                ) {
                    self.interaction = Some(Interaction::ShuffleFromHq);
                }
                g.batch_terms(batch).purpose
            }
            // The grant covers the first click. The operation's
            // price and any additional clicks still apply.
            CorpEffect::SelectCards(Selection::GrantedPlay) => {
                let print = g.piece(uid)?.id;
                self.credit_cost = i64::from(g.operation_cost(print));
                self.click_cost = i64::from(g.play_clicks(print).saturating_sub(1));
                None
            }
            CorpEffect::SelectCards(Selection::Installed { .. }) => {
                let target = crate::corp_extra::selection::target(g, g.prompt?.source)?;
                (!target.purpose.is_empty()).then_some(target.purpose)
            }
            CorpEffect::SelectCards(Selection::TrashOrReveal)
            | CorpEffect::TrashPrograms(_)
            | CorpEffect::Orders(
                Orders::TrashIceForSlot | Orders::TrashInstalled(_) | Orders::ProtectPrinted,
            ) => Some("trash"),
            CorpEffect::SelectCards(
                Selection::OfferAdvancement
                | Selection::AwardAdvancement { .. }
                | Selection::ChooseTransferDestination
                | Selection::Transfer {
                    from: Some(_),
                    to: None,
                },
            )
            | CorpEffect::Orders(
                Orders::AdvanceLocal
                | Orders::Place(_)
                | Orders::PlaceOn { .. }
                | Orders::MoveAllAdvancements
                | Orders::PlaceIndividually(_)
                | Orders::Distribute(_),
            ) => Some("advance"),
            CorpEffect::Orders(Orders::OptionalPlaceAnywhere(n) | Orders::PlaceAnywhere(n)) => {
                self.interaction = Some(Interaction::PlaceAdvancement(n));
                g.placement_offer().purpose
            }
            CorpEffect::SelectCards(Selection::SwapOnAccess) => {
                let can_repeat = g.piece(uid).is_some_and(|p| {
                    trace7_cards::effects(p.id, trace7_cards::Event::AccessedInstalled)
                        .any(|e| e == Effect::Corp(action))
                });
                self.interaction = Some(Interaction::SwapOnAccess { can_repeat });
                None
            }
            CorpEffect::SelectCards(Selection::Transfer { from: None, .. }) => Some("moveFrom"),
            CorpEffect::RepeatScore { .. } => Some("repeatScore"),
            CorpEffect::DiscardAny => Some("trash"),
            CorpEffect::Recycle(_) | CorpEffect::RecycleIfChosen(_) => Some("recycle"),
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
            CorpEffect::SelectCards(step) => crate::corp_extra::selection::pick_purpose(step),
            _ => None,
        }
    }

    fn runner_pile(&mut self, g: &Game, uid: Uid, rule: RunnerPile) -> Option<&'static str> {
        use RunnerPile::*;
        if matches!(rule, ShuffleHeld(_) | TakeHeld | PlayHeld) {
            self.question = Some(trace7_cards::TurnQuestion::Instruction(Effect::RunnerPile(
                rule,
            )));
        }
        if matches!(
            rule,
            TrashPrefix(_) | TakeProgram(_) | OrderPrefix { .. } | Look(_)
        ) {
            self.position(&g.runner.deck, uid);
        }
        match rule {
            SwapStolen(stolen) => {
                self.interaction = g
                    .runner
                    .scored
                    .iter()
                    .find(|p| p.uid == stolen)
                    .map(|p| Interaction::ExchangeStolen(g.handle(p)));
                None
            }
            InstallProgramFree(_) | ReserveProgram(_) | ReserveInstall { .. } => Some("install"),
            Storage(step) => g
                .prompt
                .and_then(|p| g.storage_choice(p.source, step))
                .map(|c| c.purpose)
                .filter(|p| !p.is_empty()),
            MoveCards { movement, .. } => movement.purpose(),
            OrderPrefix { .. } => Some("order"),
            Look(_) | BottomProgram => Some("discard"),
            Trade => g.prompt.and_then(|p| g.trade(p.source)?.intent()),
            VirusOnCorp => Some("virus"),
            RecoverOne | RecycleDifferent(_) | ReserveRecycle { .. } => Some("recover"),
            TrashPrefix(_)
            | TrashConnection
            | TrashAsCost(_)
            | ChallengeIce { .. }
            | TrashCorp(_)
            | TrashForPrice(_)
            | TrashNewIce
            | TrashOne
            | TrashGrip(_)
            | TrashBeforeRun(_)
            | RunToll(_)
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
    fn stack_order_positions_follow_the_private_prefix_each_seat_sees() {
        for (side, source) in [(Runner, "rolodex"), (Side::Corp, "data_hound")] {
            let mut g = table();
            let source = crate::test_support::install(&mut g, source);
            g.ask(side, side, source, Effect::OrderStack(5)).unwrap();
            let mut remaining = g.runner.deck[..5].iter().map(|p| p.uid).collect::<Vec<_>>();
            for picked in 0..4 {
                let menu = g.actions();
                let observed = g.observe(side, &menu).unwrap();
                assert_eq!(observed.offers.len(), remaining.len());
                for (i, &uid) in remaining.iter().enumerate() {
                    let action = Action::Select(uid);
                    let index = menu.iter().position(|a| a == &action).unwrap();
                    let offer = &observed.offers[index];
                    let position = if side == Runner {
                        i + 1
                    } else {
                        picked + i + 1
                    };
                    assert_eq!(offer.deck_position, Some(position));
                    assert!(offer.card_pick && offer.card.is_none());
                    assert_eq!(crate::view::action(&g, &action)["deckPosition"], position);
                }
                let fixed = remaining.remove(1);
                g.apply(Action::Select(fixed)).unwrap();
                assert_eq!(g.runner.deck[picked].uid, fixed);
                assert_eq!(g.stack_pick_position(fixed), None);
                g = restore(&g);
            }
            assert_eq!(g.runner.deck[4].uid, remaining[0]);
        }
    }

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
