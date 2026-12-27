//! Staged choices. A pick only records a physical copy. The final answer
//! commits the group, so reactions cannot change the remaining options.
use super::*;

impl Game {
    pub(crate) fn free_rez_targets(&self) -> impl Iterator<Item = Uid> + '_ {
        self.servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .filter(|p| {
                !p.rezzed
                    && !p.faceup
                    && p.id.card().kind != crate::Kind::Agenda
                    && !self.rez_locked(p.uid)
                    && self.rez_restriction(p.id).is_none()
            })
            .map(|p| p.uid)
    }

    pub(super) fn free_ice_targets(&self) -> impl Iterator<Item = Uid> + '_ {
        self.servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| {
                !p.rezzed
                    && !p.faceup
                    && !self.selected.contains(&p.uid)
                    && self.ice_rez_available(self.selected.len())
                    && !self.rez_locked(p.uid)
                    && self.rez_restriction(p.id).is_none()
            })
            .map(|p| p.uid)
    }

    /// Maximum additional selections for the current staged pick. A client
    /// can submit a prefix only if the prompt permits declining the rest.
    pub fn picks_remaining(&self) -> Option<usize> {
        use cards::selection::RunnerPile;

        match self.prompt?.effect {
            Effect::RunInstruction(cards::selection::RunInstruction::InstallFacedown(n)) => {
                usize::from(n)
                    .min(self.runner.discard.len())
                    .checked_sub(self.selected.len())
            }
            Effect::RunInstruction(cards::selection::RunInstruction::DivideHand) => {
                self.corp.hand.len().checked_sub(self.selected.len() + 1)
            }
            Effect::RunInstruction(
                cards::selection::RunInstruction::PayWithRig { count, .. }
                | cards::selection::RunInstruction::PickFromHeap(count),
            ) => count.checked_sub(self.selected.len()),
            Effect::Inspect(cards::selection::Inspection::TrashGrip(limit)) => {
                inspect::trashable(self)
                    .count()
                    .min(usize::from(limit))
                    .checked_sub(self.selected.len())
            }
            Effect::Inspect(cards::selection::Inspection::ShuffleHq(limit)) => self
                .corp
                .hand
                .len()
                .min(usize::from(limit))
                .checked_sub(self.selected.len()),
            Effect::OrderRd { count, .. }
            | Effect::Corp(cards::CorpEffect::Orders(cards::Orders::Arrange(count)))
            | Effect::SiftRd {
                count,
                step: cards::selection::Sift::Arrange { .. },
            } => usize::from(count)
                .min(self.corp.deck.len())
                .checked_sub(self.selected.len()),
            Effect::ReplaceBreach(cards::selection::Instead::RevealToMill(_)) => {
                Some(run::replacement::copies(self).count())
            }
            Effect::ReplaceBreach(cards::selection::Instead::OrderHand) => {
                self.corp.hand.len().checked_sub(self.selected.len())
            }
            Effect::ReplaceBreach(cards::selection::Instead::RestoreAndTrash(count)) => {
                usize::from(count).checked_sub(self.selected.len())
            }
            Effect::DiscardExcessGrip => self
                .runner
                .hand
                .len()
                .saturating_sub(self.hand_limit(Side::Runner))
                .checked_sub(self.selected.len()),
            Effect::StackFromGrip(n) => usize::from(n)
                .min(self.runner.hand.len())
                .checked_sub(self.selected.len()),
            Effect::ToGrip(rule) => grip::remaining(self, rule),
            Effect::Forfeit(request) if request.count() > 1 => {
                Some(forfeit::remaining(self, request))
            }
            // Each choice moves a card immediately. The selected IDs record
            // progress and cannot be populated by a staged prefix.
            Effect::RunnerPile(RunnerPile::Storage(_) | RunnerPile::RecycleTrash(_)) => None,
            Effect::RunnerPile(rule) => pile::remaining(self, rule),
            Effect::SelectRezIce(limit) | Effect::RequireRezIce(limit) => {
                let left = usize::from(limit).checked_sub(self.selected.len())?;
                let available = self
                    .run
                    .as_ref()
                    .and_then(|r| r.ice_rezzes_left)
                    .map_or(left, |n| {
                        left.min(usize::from(n).saturating_sub(self.selected.len()))
                    });
                Some(self.free_ice_targets().take(available).count())
            }
            Effect::Corp(effect) => corp_extra::group_limit(self, self.prompt?.source, effect)?
                .checked_sub(self.selected.len()),
            _ => None,
        }
    }

    /// The last reply commits the whole group. A short list explicitly
    /// stops after its prefix, if that ordinary answer is then available.
    fn pick_plan(&self, mut picks: Vec<Uid>) -> Result<(Action, crate::turns::Batch)> {
        const INVALID: &str = "Invalid card selection";
        let remaining = self.picks_remaining().ok_or(INVALID)?;
        if picks.is_empty() || picks.len() > remaining {
            return Err(INVALID);
        }
        let offered = self.actions();
        for (index, &uid) in picks.iter().enumerate() {
            if !offered.contains(&Action::Select(uid)) || picks[..index].contains(&uid) {
                return Err(INVALID);
            }
        }
        let commit = if picks.len() == remaining {
            Action::Select(picks.pop().ok_or(INVALID)?)
        } else {
            Action::Answer(false)
        };
        Ok((commit, crate::turns::Batch::Picks(picks)))
    }

    /// A script can still identify every card after the required count
    /// changes. Check the final reply before consuming its script entry.
    pub fn check_picks(&self, picks: &[Uid]) -> Result<()> {
        let (commit, batch) = self.pick_plan(picks.to_vec())?;
        self.candidate(&commit, &batch).map(drop)
    }

    pub fn apply_picks(&mut self, picks: Vec<Uid>) -> Result<Vec<Action>> {
        let (commit, batch) = self.pick_plan(picks)?;
        self.perform(commit, batch)
    }

    pub(super) fn select_rez_ice(
        &mut self,
        owner: Side,
        source: Uid,
        limit: u16,
        again: Effect,
        action: Action,
    ) -> Result<()> {
        match action {
            Action::Select(uid) if self.free_ice_targets().any(|id| id == uid) => {
                self.selected.push(uid);
                if self.selected.len() < usize::from(limit)
                    && self.free_ice_targets().next().is_some()
                {
                    return self.ask(Corp, owner, source, again);
                }
            }
            Action::Answer(false) => {}
            _ => return Err("Invalid ice selection"),
        }

        let chosen = std::mem::take(&mut self.selected);
        self.rez_ice_group(chosen)
    }

    pub(crate) fn rez_ice_group(&mut self, chosen: Vec<Uid>) -> Result<()> {
        // Free group rezzes waive credits and additional costs. Flip all
        // copies in selection order before observing the first rez.
        let first = chosen
            .first()
            .copied()
            .filter(|_| !self.runner_state.ice_rezzed);
        let mut rezzed = Vec::with_capacity(chosen.len());
        for id in chosen {
            let (_, receipt) = self.activate(id, 0)?;
            rezzed.push((id, receipt));
        }
        // The queue is LIFO. Keep all of the active player's reactions
        // ahead of the other player's, with one occurrence for each rez.
        for seat in [self.active.other(), self.active] {
            for &(id, receipt) in rezzed.iter().rev() {
                if seat == Runner {
                    runner::ice_rezzed(self, id, first == Some(id))?;
                } else if self.piece(id).is_some_and(|p| p.rezzed) {
                    self.during_event(receipt, |g| g.rez_triggers(id, first == Some(id)))?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, restore, table};
    use crate::view::view;

    fn operation(print: &str) -> (Game, Action) {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        g.corp.credits = 10;
        let print = id(print).unwrap();
        g.corp.hand[0].id = print;
        let action = Action::Play {
            uid: g.corp.hand[0].uid,
            cost: print.card().cost.unwrap_or_default(),
        };
        (g, action)
    }

    #[test]
    fn repeated_hosting_commits_each_card_before_the_next_question() {
        let mut g = table();
        let host = install(&mut g, "madani");
        let [a, b] = ["cleaver", "unity"].map(|print| {
            let mut p = g.runner.deck.pop().unwrap();
            p.id = id(print).unwrap();
            let uid = p.uid;
            g.runner.hand.push(p);
            uid
        });
        g.apply(Action::Ability {
            uid: host,
            index: 0,
        })
        .unwrap();
        let own = view(&g, Runner, &g.actions());
        assert_eq!(own["pickProgress"]["limit"], 2);
        assert!(own.get("pickGroup").is_none());
        assert!(g.apply_picks(vec![a]).is_err());
        assert!(g.apply_picks(vec![a, b]).is_err());
        assert!(g.runner.hand.iter().any(|p| p.uid == a));
        assert!(g.runner.hand.iter().any(|p| p.uid == b));

        g.apply(Action::Select(a)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.piece(a).unwrap().host, Some(host));
        assert_eq!(
            view(&g, Runner, &g.actions())["pickProgress"]["picked"][0],
            g.uid(a)
        );
        assert!(view(&g, Corp, &[]).get("pickProgress").is_none());
        assert!(g.apply_picks(vec![b]).is_err());
        let mut stop = g.clone();
        stop.apply(Action::Answer(false)).unwrap();
        assert_eq!(stop.piece(a).unwrap().host, Some(host));
        assert!(stop.runner.hand.iter().any(|p| p.uid == b));
        g.apply(Action::Select(b)).unwrap();
        assert_eq!(g.piece(b).unwrap().host, Some(host));
        assert!(g.selected.is_empty());
        assert_eq!(g.runner.clicks, 3);
    }

    #[test]
    fn repeated_heap_returns_cannot_count_unmoved_cards_in_a_shuffle() {
        let mut g = table();
        let uid = install(&mut g, "the_back");
        g.piece_mut(uid).unwrap().power = 1;
        let [a, b] = ["clone_chip", "simulchip"].map(|print| {
            let mut p = g.runner.deck.pop().unwrap();
            p.id = id(print).unwrap();
            p.faceup = true;
            let uid = p.uid;
            g.runner.discard.push(p);
            uid
        });
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        let cursor = g.random_index;
        assert!(g.apply_picks(vec![a]).is_err());
        assert!(g.apply_picks(vec![a, b]).is_err());
        assert_eq!(g.random_index, cursor);
        g.apply(Action::Select(a)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.runner.deck[0].uid, a);
        assert_eq!(g.random_index, cursor);
        g.apply(Action::Select(b)).unwrap();
        assert!(g.runner.discard.is_empty());
        assert!(g.random_index > cursor);
        for uid in [a, b] {
            assert_eq!(g.runner.deck.iter().filter(|p| p.uid == uid).count(), 1);
        }
    }

    #[test]
    fn a_sift_returns_only_the_surviving_prefix_at_the_final_pick() {
        let (mut g, play) = operation("cultivate");
        let [trash, take, first, second, third] = std::array::from_fn(|i| g.corp.deck[i].uid);
        let buried = g.corp.deck[5].clone();
        g.apply(play).unwrap();
        g.apply(Action::Select(trash)).unwrap();
        g.apply(Action::Select(take)).unwrap();
        let handles = g.next_handle();
        let epoch = g.observed.corp_shuffles;
        // The deck starts with identical prints. A title comparison cannot
        // distinguish a genuine reorder from a choice to leave it unchanged.
        for order in [[first, second, third], [third, first, second]] {
            let mut batch = g.clone();
            batch.apply_picks(order.to_vec()).unwrap();
            let mut partial = g.clone();
            partial.apply(Action::Select(order[0])).unwrap();
            assert_eq!(partial.corp.deck, g.corp.deck);
            assert_eq!(partial.next_handle(), handles);
            assert_eq!(partial.observed.corp_shuffles, epoch);
            let mut resumed = restore(&partial);
            resumed.apply_picks(order[1..].to_vec()).unwrap();
            for done in [batch, resumed] {
                assert_eq!(done.next_handle(), handles + 3);
                assert_eq!(done.observed.corp_shuffles, epoch + 1);
                for (i, uid) in order.into_iter().enumerate() {
                    let card = &done.corp.deck[i];
                    assert_eq!((card.uid, card.handle), (uid, handles + 2 - i as u64));
                }
                assert_eq!(done.corp.deck[3], buried);
            }
        }
    }

    fn scored(g: &mut Game, print: &str) -> Uid {
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id(print).unwrap();
        agenda.faceup = true;
        let uid = agenda.uid;
        g.corp.points += agenda.score_points(Corp).unwrap();
        g.corp.scored.push(agenda);
        uid
    }

    #[test]
    fn original_forfeit_is_a_cost_and_repeats_only_the_surviving_ability() {
        let (mut g, play) = operation("24_7_news_cycle");
        g.manual_windows = [false; 2];
        assert!(!g.actions().contains(&play));
        let sacrifice = scored(&mut g, "bifrost_array");
        let survivor = scored(&mut g, "hostile_takeover");
        g.apply(play).unwrap();
        assert_eq!(g.picks_remaining(), None);
        let mut g = restore(&g);
        let credits = g.corp.credits;
        g.apply(Action::Select(sacrifice)).unwrap();
        assert_eq!(g.corp.scored.len(), 1);
        assert_eq!(g.corp.scored[0].uid, survivor);
        assert_eq!(g.corp.points, 1);
        assert_eq!(g.corp.credits, credits + 7);
        assert!(!g.scored_this_turn);
    }

    #[test]
    fn a_scored_penalty_cannot_pay_a_forfeit_or_repeat_its_installed_reaction() {
        for print in ["24_7_news_cycle", "sacrifice", "success"] {
            let (mut g, play) = operation(print);
            let penalty = install(&mut g, "word_on_the_street");
            g.resolve_card(
                crate::Side::Runner,
                penalty,
                crate::Event::BeforeScore,
                None,
            )
            .unwrap();
            assert_eq!(g.corp.points, -1);
            assert!(!g.actions().contains(&play));

            let paid = scored(&mut g, "breaking_news");
            let survivor = scored(&mut g, "breaking_news");
            let beale = scored(&mut g, "project_beale");
            g.apply(play).unwrap();
            let mut g = restore(&g);
            assert_eq!(g.actions(), [paid, survivor, beale].map(Action::Select));
            assert!(g.apply(Action::Select(penalty)).is_err());
            if print != "24_7_news_cycle" {
                continue;
            }

            g.apply(Action::Select(paid)).unwrap();
            let mut g = restore(&g);
            assert_eq!(g.actions(), [survivor, beale].map(Action::Select));
            assert!(g.apply(Action::Select(penalty)).is_err());
            for (target, tags) in [(beale, 0), (survivor, 2)] {
                let mut branch = restore(&g);
                branch.apply(Action::Select(target)).unwrap();
                assert_eq!(branch.runner.tags, tags);
                assert_eq!(branch.corp.points, 2);
                assert!(branch.corp.removed.iter().any(|p| p.uid == paid));
                assert!(branch.corp.scored.iter().any(|p| p.uid == penalty));
            }
        }
    }

    #[test]
    fn reboot_forfeits_available_cards_and_resumes_a_partial_order_before_repeating() {
        for n in [0, 2, 4] {
            let (mut g, play) = operation("reboot_24_7_news_cycle");
            g.manual_windows = [false; 2];
            let ids: Vec<_> = (0..n)
                .map(|i| {
                    scored(
                        &mut g,
                        if i + 1 == n {
                            "reboot_breaking_news"
                        } else {
                            "domestic_sleepers"
                        },
                    )
                })
                .collect();
            g.apply(play).unwrap();
            if n == 2 {
                assert_eq!(g.picks_remaining(), Some(2));
                g.apply_picks(ids).unwrap();
            } else if n == 4 {
                assert_eq!(g.picks_remaining(), Some(3));
                assert!(g.apply_picks(ids[..2].to_vec()).is_err());
                g.apply(Action::Select(ids[0])).unwrap();
                g = restore(&g);
                assert_eq!(g.corp.scored.len(), n);
                assert_eq!(g.picks_remaining(), Some(2));
                g.apply_picks(ids[1..3].to_vec()).unwrap();
                assert_eq!(g.corp.scored[0].uid, ids[3]);
            }
            assert_eq!(g.corp.removed.len(), n.min(3));
            assert_eq!(g.corp.scored.len(), usize::from(n == 4));
            assert_eq!(g.runner.tags, u16::from(n == 4));
            assert!(!g.scored_this_turn);
        }
    }

    fn free_rez() -> (Game, [Uid; 3]) {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.phase = Phase::Response;
        g.corp.credits = 0;
        g.goal = 7;
        let copies = ["ice_wall", "ice_wall", "enigma"].map(|print| {
            let uid = install(&mut g, print);
            g.piece_mut(uid).unwrap().rezzed = false;
            uid
        });
        install(&mut g, "reboot_collective_consciousness");
        let id = install(&mut g, "reboot_priority_requisition");
        let p = g.piece_mut(id).unwrap();
        p.advancement = 5;
        p.rezzed = false;
        g.apply(Action::Score(id)).unwrap();
        (g, copies)
    }

    #[test]
    fn restore_a_private_selection_before_rezzing_both_copies_and_triggering_draws() {
        let (mut g, [a, b, c]) = free_rez();
        let size = g.runner.hand.len();
        g.apply(Action::Select(b)).unwrap();
        assert!(!g.piece(b).unwrap().rezzed);
        assert_eq!(g.runner.hand.len(), size);
        let mut g = restore(&g);
        assert!(!g.actions().contains(&Action::Select(b)));
        let own = view(&g, Corp, &g.actions());
        assert_eq!(own["pickGroup"]["commitMessage"]["key"], "Rez");
        assert_eq!(own["pickProgress"]["limit"], 2);
        assert_eq!(own["pickProgress"]["picked"][0], g.uid(b));
        let other = view(&g, Runner, &[]);
        assert!(other.get("pickProgress").is_none());
        assert!(other.get("pickGroup").is_none());
        g.apply(Action::Select(a)).unwrap();
        assert!(g.piece(a).unwrap().rezzed && g.piece(b).unwrap().rezzed);
        assert!(!g.piece(c).unwrap().rezzed);
        assert_eq!(g.corp.credits, 0);
        assert_eq!(g.runner.hand.len(), size + 4);
        assert!(g.selected.is_empty());
    }

    #[test]
    fn batch_validates_before_committing_and_can_decline_the_remainder() {
        let (mut g, [a, b, c]) = free_rez();
        let before = g.generation;
        for invalid in [
            vec![],
            vec![a, a],
            vec![a, b, c],
            vec![b, g.corp.identity.uid],
        ] {
            assert!(g.apply_picks(invalid).is_err());
            assert_eq!(g.generation, before);
            assert!(!g.piece(a).unwrap().rezzed);
        }
        let mut decline = g.clone();
        decline.apply(Action::Answer(false)).unwrap();
        assert!(!decline.piece(a).unwrap().rezzed);
        let mut short = g.clone();
        short.check_picks(&[c]).unwrap();
        short.apply_picks(vec![c]).unwrap();
        assert!(short.piece(c).unwrap().rezzed);
        assert!(!short.piece(a).unwrap().rezzed);
        assert_eq!(short.picks_remaining(), None);
        g.apply_picks(vec![a, b]).unwrap();
        assert_eq!(g.generation, before + 1);
        assert!(g.piece(a).unwrap().rezzed && g.piece(b).unwrap().rezzed);
        assert!(!g.piece(c).unwrap().rezzed);
    }

    #[test]
    fn private_stack_selection_restores_the_first_pick_without_advancing_the_stack() {
        let mut g = table();
        let print = id("reboot_express_delivery").unwrap();
        g.runner.hand[0].id = print;
        let [first, second, outside] = [4, 1, 6].map(|i| g.runner.deck[i].uid);
        g.runner.deck[4].id = id("corroder").unwrap();
        g.apply(Action::Play {
            uid: g.runner.hand[0].uid,
            cost: print.card().cost.unwrap_or_default(),
        })
        .unwrap();
        assert_eq!(g.picks_remaining(), Some(2));
        assert_eq!(g.actions().len(), 6);
        assert!(g.apply_picks(vec![second, outside]).is_err());
        let random = g.random_index;
        let hand = g.runner.hand.len();
        g.apply(Action::Select(first)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.runner.hand.len(), hand);
        assert_eq!(g.runner.deck[4].uid, first);
        assert_eq!(g.random_index, random);
        assert!(!g.actions().contains(&Action::Select(outside)));
        assert!(!g.actions().contains(&Action::Select(first)));
        let own = view(&g, Runner, &g.actions());
        assert_eq!(own["pickProgress"]["picked"][0], g.uid(first));
        let other = view(&g, Corp, &[]);
        assert!(other.get("pickProgress").is_none());
        assert!(!other.to_string().contains("corroder"));
        g.apply_picks(vec![second]).unwrap();
        assert_eq!(g.runner.hand.len(), hand + 2);
        assert_eq!(g.runner.hand[hand].id.name(), "corroder");
        assert!(g.random_index > random);
        assert!(g.selected.is_empty());
    }

    #[test]
    fn mandatory_search_cannot_submit_a_prefix_and_private_copies_stay_distinct() {
        let (mut g, action) = operation("reboot_aggressive_negotiation");
        assert!(!g.actions().contains(&action));
        g.scored_this_turn = true;
        g.apply(action).unwrap();
        assert_eq!(g.picks_remaining(), Some(2));
        let a = g.corp.deck[0].uid;
        let b = g.corp.deck[1].uid;
        let random = g.random_index;
        let generation = g.generation;
        assert!(g.check_picks(&[b]).is_err());
        assert!(g.apply_picks(vec![b]).is_err());
        assert_eq!(g.generation, generation);
        assert_eq!(g.random_index, random);
        g.check_picks(&[b, a]).unwrap();
        g.apply_picks(vec![b, a]).unwrap();
        assert!(g.corp.hand.iter().any(|p| p.uid == a));
        assert!(g.corp.hand.iter().any(|p| p.uid == b));
        assert!(g.random_index > random);
        assert_eq!(g.picks_remaining(), None);
    }

    #[test]
    fn returning_archives_to_the_bottom_keeps_the_order_without_shuffling() {
        for (print, count) in [("hades_fragment", 1), ("reboot_hades_fragment", 2)] {
            let mut g = table();
            g.active = Corp;
            g.side = Corp;
            g.phase = Phase::Response;
            let mut agenda = g.corp.deck.pop().unwrap();
            agenda.id = id(print).unwrap();
            agenda.faceup = true;
            g.corp.scored.push(agenda);
            let mut a = g.corp.deck.pop().unwrap();
            let b = g.corp.deck.pop().unwrap();
            let picks = [b.uid, a.uid];
            a.faceup = true;
            g.corp.discard.extend([a, b]);
            let top = g.corp.deck[0].uid;
            let random = g.random_index;
            g.corp_start_triggers().unwrap();
            g.settle().unwrap();
            if count == 1 {
                assert_eq!(g.picks_remaining(), None);
                g.apply(Action::Select(picks[0])).unwrap();
            } else {
                g.apply_picks(picks.to_vec()).unwrap();
            }
            let bottom = &g.corp.deck[g.corp.deck.len() - count..];
            assert!(bottom.iter().all(|p| !p.faceup));
            assert!(
                bottom
                    .iter()
                    .map(|p| p.uid)
                    .eq(picks[..count].iter().copied())
            );
            assert_eq!(g.corp.deck[0].uid, top);
            assert_eq!(g.random_index, random);
            assert_eq!(g.corp.discard.len(), 2 - count);
        }
    }
}
