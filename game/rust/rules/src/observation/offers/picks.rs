//! A card selection can be a known copy, an anonymous print, or a
//! position in a deliberately ordered prefix. Searches do not disclose
//! physical positions. An opposing hand or deck never gives up its handles.
use super::*;
use crate::corp_extra::orders;
use trace7_cards::selection::{Aside, Inspection, Instead, RunnerPile};
use trace7_cards::{CorpEffect, Orders, Origin, Selection};

impl Offer {
    pub(super) fn anonymous(&mut self, g: &Game, uid: Uid, purpose: Option<PickPurpose>) {
        self.id = g.piece(uid).map(|p| p.id);
        self.card_pick = true;
        self.pick_purpose = purpose;
        self.kind = if purpose.is_some() {
            OfferKind::Select
        } else {
            OfferKind::Choice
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
            return self.anonymous(g, uid, Some(PickPurpose::DamageTrash));
        }
        // A pick has the same meaning to a player, the AI and a replay.
        // Policy can refine it (e.g. trash from HQ), but private handles,
        // quotes and positions are separate from the purpose.
        let purpose = g.selection_purpose(&Action::Select(uid));
        if g.phase == Phase::Run
            && let Some(r) = &g.run
        {
            match r.phase {
                run::Window::OtherRoot | run::Window::Install | run::Window::SelectTrash => {
                    return self.pick(b, uid, purpose);
                }
                run::Window::Pick(pick) => {
                    self.interaction = Some(Interaction::IcePick(pick));
                    return self.pick(b, uid, purpose);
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
            return self.pick(b, uid, Some(PickPurpose::CopySub));
        }
        if g.phase == Phase::Replace {
            return self.pick(b, uid, purpose);
        }
        let purpose = match g.prompt.map(|p| p.effect) {
            // Every offered card is already visible to the choosing
            // Runner. Its physical deck handle must remain private.
            Some(Effect::Aside(Aside::Pick)) => return self.anonymous(g, uid, purpose),
            Some(Effect::Corp(action)) => self.corp_pick(g, uid, action, purpose),
            Some(Effect::RunnerPile(rule)) => self.runner_pile(g, uid, rule, purpose),
            Some(Effect::OrderStack(_) | Effect::TrashThenOrderStack(_)) => {
                self.deck_position = g.stack_pick_position(uid);
                return self.anonymous(g, uid, purpose);
            }
            Some(Effect::OrderRd { side, .. }) => {
                self.position(&g.corp.deck, uid);
                if side == Side::Runner {
                    return self.anonymous(g, uid, purpose);
                }
                purpose
            }
            Some(Effect::SiftRd { .. }) => {
                self.position(&g.corp.deck, uid);
                purpose
            }
            Some(Effect::ReplaceBreach(Instead::PlaceHq { .. } | Instead::TrashTopRd(_))) => {
                return self.anonymous(g, uid, purpose);
            }
            Some(Effect::Inspect(step)) => match step {
                Inspection::Save { price, .. } => {
                    self.credit_cost = i64::from(price);
                    Some(PickPurpose::PreventTrash)
                }
                _ => {
                    if let Some(pick) = crate::effects::inspect::hand_pick(g, step, uid) {
                        self.kind = pick.kind;
                        self.pick_purpose = pick.purpose;
                        self.id = Some(pick.id);
                        self.card_pick = true;
                        return;
                    }
                    purpose
                }
            },
            Some(Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)) => {
                self.position(&g.runner.deck, uid);
                purpose
            }
            _ => purpose,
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

    fn corp_pick(
        &mut self,
        g: &Game,
        uid: Uid,
        action: CorpEffect,
        purpose: Option<PickPurpose>,
    ) -> Option<PickPurpose> {
        match action {
            CorpEffect::ReplaceHeapTrash => {
                self.kind = OfferKind::Select;
                self.card_pick = true;
                if let Some(target) = g.heap_replacement_target(uid) {
                    self.id = Some(target.id);
                    self.card = target.card;
                }
                None
            }
            CorpEffect::ShuffleFromHand(_) => Some(PickPurpose::ShuffleHq),
            CorpEffect::ShuffleUpToFromHand(_) => Some(PickPurpose::ShuffleOptional),
            CorpEffect::TrashFromHand => Some(PickPurpose::TrashHq),
            CorpEffect::SelectCards(Selection::TopOfDeck) => Some(PickPurpose::TopHq),
            CorpEffect::Orders(Orders::RevealAgenda(Origin::Deck)) => {
                self.anonymous(g, uid, Some(PickPurpose::RevealAgenda));
                None
            }
            CorpEffect::Orders(Orders::RevealAgenda(_)) => Some(PickPurpose::RevealAgenda),
            CorpEffect::ToHq(
                trace7_cards::orders::Search::Deck | trace7_cards::orders::Search::Reveal,
            ) if g.side == crate::Side::Corp => {
                self.interaction = Some(Interaction::Search { first: None });
                self.anonymous(g, uid, Some(PickPurpose::Search));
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
                self.anonymous(g, uid, Some(PickPurpose::Search));
                None
            }
            CorpEffect::Orders(Orders::ClearViruses) => Some(PickPurpose::RemoveVirus),
            CorpEffect::Orders(Orders::ForceAnotherEncounter) => Some(PickPurpose::Encounter),
            CorpEffect::Orders(Orders::AddAgenda(_)) => Some(PickPurpose::AddAgenda),
            CorpEffect::ToHq(
                trace7_cards::orders::Search::Copies { .. }
                | trace7_cards::orders::Search::OptionalArchives,
            ) => Some(PickPurpose::Recover),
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
                purpose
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
                purpose
            }
            CorpEffect::SelectCards(Selection::InstallInOtherRemote(_)) => {
                if g.side.is_corp()
                    && let Some((site, price)) = g.fixed_remote_install(uid)
                {
                    self.interaction =
                        Some(Interaction::InstallSites(vec![(site.to_owned(), price)]));
                }
                purpose
            }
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
                purpose.filter(|_| {
                    g.prompt
                        .is_none_or(|p| orders::install::terms(g, p.source).purpose)
                })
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
                purpose
            }
            CorpEffect::Batch(batch) => {
                if matches!(
                    batch,
                    trace7_cards::orders::Batch::ShuffleHand { max: Some(_), .. }
                ) {
                    self.interaction = Some(Interaction::ShuffleFromHq);
                }
                purpose
            }
            // The grant covers the first click. The operation's
            // price and any additional clicks still apply.
            CorpEffect::SelectCards(Selection::GrantedPlay) => {
                let print = g.piece(uid)?.id;
                self.credit_cost = i64::from(g.operation_cost(print));
                self.click_cost = i64::from(g.play_clicks(print).saturating_sub(1));
                purpose
            }
            CorpEffect::Orders(Orders::OptionalPlaceAnywhere(n) | Orders::PlaceAnywhere(n)) => {
                self.interaction = Some(Interaction::PlaceAdvancement(n));
                purpose
            }
            CorpEffect::SelectCards(Selection::SwapOnAccess) => {
                let can_repeat = g.piece(uid).is_some_and(|p| {
                    trace7_cards::effects(p.id, trace7_cards::Event::AccessedInstalled)
                        .any(|e| e == Effect::Corp(action))
                });
                self.interaction = Some(Interaction::SwapOnAccess { can_repeat });
                None
            }
            CorpEffect::SelectCards(Selection::Transfer { from: None, .. }) => {
                Some(PickPurpose::MoveFrom)
            }
            CorpEffect::RepeatScore { .. } => Some(PickPurpose::RepeatScore),
            CorpEffect::SelectCards(Selection::TrashRevealedGrip) => {
                self.anonymous(g, uid, purpose);
                None
            }
            CorpEffect::SelectCards(Selection::SwapWithRd { chosen: None, .. }) => {
                self.position(&g.corp.deck, uid);
                None
            }
            CorpEffect::SelectCards(Selection::FilterRd(_)) => {
                self.position(&g.corp.deck, uid);
                purpose
            }
            _ => purpose,
        }
    }

    fn runner_pile(
        &mut self,
        g: &Game,
        uid: Uid,
        rule: RunnerPile,
        purpose: Option<PickPurpose>,
    ) -> Option<PickPurpose> {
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
            Trade => g
                .prompt
                .and_then(|p| g.trade(p.source)?.intent())
                .map(PickPurpose::printed),
            VirusOnCorp => Some(PickPurpose::Virus),
            _ => purpose,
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
            assert_eq!(o.pick_purpose, Some(PickPurpose::Trash));
        }
    }
}
