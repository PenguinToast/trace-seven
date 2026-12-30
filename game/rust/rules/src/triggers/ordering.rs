//! Shared Smart ordering for simultaneous reactions. Resolve one source,
//! then query the remaining sources again against the updated board.
use crate::{Event, Game, Piece, Uid, definition};
use trace7_cards::reactions::{Change, Facts, Group, Hint, Quote};

struct Context<'a> {
    game: &'a Game,
    source: &'a Piece,
    target: Option<Uid>,
}

impl Facts for Context<'_> {
    fn ran_last_turn(&self) -> bool {
        self.game.ran_last_turn
    }
    fn successful_last_turn(&self) -> bool {
        self.game.successful_last_turn
    }
    fn faceup_points(&self) -> i16 {
        self.game.faceup_points()
    }
    fn successful_here_last_turn(&self) -> bool {
        self.game
            .successful_servers_last_turn
            .servers()
            .iter()
            .any(|id| {
                self.game
                    .server(id)
                    .is_some_and(|s| s.root.iter().any(|p| p.uid == self.source.uid))
            })
    }

    fn visible_transaction(&self) -> bool {
        self.game.corp.discard.iter().any(|p| {
            p.faceup && p.id.card().has_subtype("transaction") && self.game.can_grant_operation(p)
        })
    }
    fn facedown_archive(&self) -> bool {
        self.game.corp.discard.iter().any(|p| !p.faceup)
    }
    fn added_to_archives(&self) -> bool {
        self.game.added_archives
    }
    fn visible_archive_install(&self) -> bool {
        self.game
            .corp
            .discard
            .iter()
            .any(|p| p.faceup && self.game.install_destinations(p).next().is_some())
    }
    fn has_installed_card(&self) -> bool {
        self.game.installed_targets().next().is_some()
    }
    fn has_rezzed_card(&self) -> bool {
        self.game.corp_targets().any(|p| p.rezzed)
    }
    fn has_unrezzed_card(&self) -> bool {
        self.game.corp_targets().any(|p| !p.rezzed)
    }
    fn can_offer_run(&self, target: trace7_cards::Target) -> bool {
        crate::runner::can_offer_run(self.game, target)
    }
    fn has_hq_or_facedown_archive(&self) -> bool {
        !self.game.corp.hand.is_empty() || self.game.corp.discard.iter().any(|p| !p.faceup)
    }

    fn hq_at_limit(&self) -> bool {
        self.game.corp.hand.len() == self.game.hand_limit(crate::Side::Corp)
    }

    fn lost_click_in_run_last_turn(&self) -> bool {
        self.game
            .runner_state
            .lost_click_in_run
            .is_some_and(|turn| turn.checked_add(1) == Some(self.game.serial))
    }
    fn runner_clicks(&self) -> u8 {
        self.game.runner.clicks
    }
    fn runner_credits(&self) -> i16 {
        self.game.runner.credits
    }

    fn credits(&self) -> i16 {
        self.source.credits
    }

    fn virus_program(&self) -> bool {
        crate::runner::virus::programs(self.game).next().is_some()
    }

    fn installed_viruses(&self) -> i16 {
        crate::runner::virus::installed_count(self.game)
    }
    fn local_viruses(&self) -> i16 {
        self.source.virus
    }

    fn viruses(&self) -> i16 {
        self.game.viruses(self.source)
    }

    fn at_designated_server(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| {
            self.game
                .runner_state
                .designated
                .iter()
                .any(|(uid, site)| *uid == self.source.uid && *site == r.server)
        })
    }

    fn power(&self) -> i16 {
        self.source.power
    }

    fn agenda(&self) -> i16 {
        self.source.agenda
    }

    fn agenda_counter_income(&self) -> bool {
        self.game.agenda_counter_income().next().is_some()
    }

    fn can_charge(&self) -> bool {
        self.game.rig.iter().any(|p| p.power > 0)
    }

    fn unused_memory(&self) -> i16 {
        crate::runner::unused_memory(self.game)
    }

    fn can_exchange_ice(&self) -> bool {
        self.game.available_exchange(self.source.uid).is_some()
    }

    fn rezzed_ice_count(&self) -> usize {
        self.game
            .servers
            .iter()
            .flat_map(|site| &site.ice)
            .filter(|p| p.rezzed)
            .count()
    }

    fn in_attacked_root(&self) -> bool {
        self.during_run()
            && self
                .game
                .run
                .as_ref()
                .and_then(|run| self.game.server(&run.server))
                .is_some_and(|site| site.root.iter().any(|p| p.uid == self.source.uid))
    }

    fn has_rezzed_protector(&self) -> bool {
        crate::run::instructions::protectors(self.game)
            .next()
            .is_some()
    }

    fn can_restore_ice(&self) -> bool {
        crate::run::instructions::restore_ice(self.game).is_some()
    }

    fn protecting_ice(&self) -> usize {
        self.game
            .run
            .as_ref()
            .and_then(|r| self.game.server(&r.server))
            .map_or(0, |s| s.ice.len())
    }

    fn ice_passed(&self) -> usize {
        self.game.run.as_ref().map_or(0, |run| run.passed)
    }

    fn archives_flipped(&self) -> usize {
        self.game.archives_revealed.len()
    }

    fn heap_empty(&self) -> bool {
        self.game.runner.discard.is_empty()
    }

    fn archives_empty(&self) -> bool {
        self.game.corp.discard.is_empty()
    }

    fn stolen(&self) -> bool {
        self.game
            .runner
            .scored
            .iter()
            .any(|p| p.uid == self.source.uid)
    }

    fn can_lower_to_zero(&self) -> bool {
        self.game
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .is_some_and(|ice| {
                self.game
                    .piece(ice)
                    .and_then(|p| definition(p.id))
                    .is_some_and(|d| !d.modifiers.contains(&trace7_cards::Modifier::CannotLower))
                    && crate::run::strength(self.game, ice).is_some_and(|n| n > 0)
            })
    }

    fn can_trade(&self) -> bool {
        self.game.trade_targets(self.source.uid).next().is_some()
    }

    fn has_stack(&self) -> bool {
        !self.game.runner.deck.is_empty()
    }

    fn incoming_tags(&self) -> u16 {
        crate::prevention::interrupt::tags(self.game)
    }

    fn first_tag_in_run(&self) -> bool {
        crate::prevention::interrupt::tag_window(self.game)
            .is_some_and(|window| window.first_in_run)
    }

    fn bad_publicity(&self) -> u8 {
        self.game.effective_bad_pub()
    }

    fn run_source(&self) -> Option<crate::PrintId> {
        self.game
            .run
            .as_ref()
            .and_then(|r| self.game.piece(r.source?))
            .map(|p| p.id)
    }

    fn tagged(&self) -> bool {
        self.game.is_tagged()
    }

    fn removable_tags(&self) -> u16 {
        self.game.runner.tags
    }

    fn has_target(&self) -> bool {
        crate::corp_extra::selection::has_target(self.game, self.source)
    }

    fn has_board_target(&self) -> bool {
        crate::runner::targets::available(self.game, self.source.uid)
    }

    fn scored_this_turn(&self) -> bool {
        self.source.scored_turn == Some(self.game.serial)
    }

    fn other_scored_copy(&self) -> bool {
        self.game.other_scored_copy(self.source)
    }

    fn attacked_chosen_server(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| {
            self.game
                .chosen_servers
                .iter()
                .any(|(uid, site)| *uid == self.source.uid && *site == r.server)
        })
    }

    fn unprotected_root(&self) -> bool {
        self.game.in_unprotected_root(self.source.uid)
    }

    fn other_advanceable(&self) -> bool {
        self.game
            .corp_targets()
            .any(|p| p.uid != self.source.uid && self.game.advanceable(p))
    }

    fn target_at_same_server(&self) -> bool {
        self.game.servers.iter().any(|s| {
            s.root.iter().any(|p| p.uid == self.source.uid)
                && s.root
                    .iter()
                    .chain(&s.ice)
                    .any(|p| Some(p.uid) == self.target)
        })
    }

    fn pending_advancement(&self) -> bool {
        self.game.order_occurrences().any(|(uid, event)| {
            event == Event::TurnStarted
                && self
                    .game
                    .piece(uid)
                    .is_some_and(|p| self.game.changes_start_advancement(p, self.source))
        })
    }

    fn can_shift_advancement(&self) -> bool {
        // Only the private pick tests actual eligibility. A public order
        // prompt may not disclose the type of an unrezzed target.
        self.game
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| (!p.rezzed && !p.faceup) || self.game.advanceable(p))
            .any(|target| {
                self.unprotected_root()
                    || self
                        .game
                        .installed()
                        .any(|from| from.advancement > 0 && from.uid != target.uid)
            })
    }

    fn can_move_advancement(&self) -> bool {
        let cards = || {
            self.game
                .servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice))
        };
        cards().take(2).count() == 2 && cards().any(|p| p.advancement > 0)
    }

    fn other_rezzed_ice(&self) -> bool {
        crate::corp_extra::other_ice(self.game).next().is_some()
    }

    fn may_score_installed(&self) -> bool {
        self.game.may_score_installed(self.source)
    }

    fn has_unrezzed_ice(&self) -> bool {
        self.game
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .any(|p| !p.rezzed)
    }

    fn has_resource(&self) -> bool {
        self.game.installed_resource()
    }

    fn own_run(&self) -> bool {
        self.game
            .run
            .as_ref()
            .is_some_and(|run| run.source == Some(self.source.uid))
    }
    fn attempted_stop(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| r.stopped_once)
    }
    fn attacked_root_size(&self) -> usize {
        self.game.attacked_root_size()
    }
    fn unused_in_run(&self) -> bool {
        self.game
            .run
            .as_ref()
            .is_some_and(|run| !run.activated.contains(&self.source.uid))
    }

    fn host_protects_attacked(&self) -> bool {
        self.game
            .run
            .as_ref()
            .and_then(|r| self.game.server(&r.server))
            .is_some_and(|server| server.ice.iter().any(|p| Some(p.uid) == self.source.host))
    }

    fn host_is_ice(&self) -> bool {
        self.source
            .host
            .and_then(|uid| self.game.piece(uid))
            .is_some_and(|p| p.id.card().kind == crate::Kind::Ice)
    }
    fn host_rezzed(&self) -> bool {
        self.source
            .host
            .and_then(|uid| self.game.piece(uid))
            .is_some_and(|p| p.rezzed)
    }

    fn spent_recurring_credit(&self) -> bool {
        self.game.refill_targets().next().is_some()
    }
    fn held_count(&self) -> usize {
        self.game.stored_cards(self.source.uid).count()
    }

    fn has_facedown_held(&self) -> bool {
        self.game.stored_cards(self.source.uid).any(|p| !p.faceup)
    }

    fn has_hosted(&self) -> bool {
        self.game
            .installed()
            .any(|p| p.host == Some(self.source.uid))
    }

    fn can_spend_host(&self, cost: i16) -> bool {
        self.game.can_spend_host(self.source.uid, cost)
    }

    fn distinct_actions(&self, count: usize) -> bool {
        self.game.distinct_actions(count)
    }

    fn operation_played(&self) -> bool {
        self.game.operation_played
    }

    fn attacked(&self, id: &str) -> bool {
        self.game.run.as_ref().is_some_and(|r| r.server == id)
    }

    fn rig_size(&self) -> usize {
        self.game.rig.len()
    }

    fn action_count(&self) -> usize {
        self.game.action_count()
    }

    fn has_mark(&self) -> bool {
        self.game.runner_state.mark.is_some()
    }

    fn runner_has_drawn(&self) -> bool {
        self.game.runner_state.draw_turn == Some(self.game.serial)
    }

    fn earned_this_action(&self) -> bool {
        self.game
            .runner_state
            .action_income
            .contains(&self.source.uid)
    }

    fn grip_size(&self) -> usize {
        self.game.runner.hand.len()
    }

    fn grip_limit(&self) -> usize {
        self.game.hand_limit(crate::Side::Runner)
    }

    fn corp_credits(&self) -> i16 {
        self.game.corp.credits
    }

    fn excess_counters(&self) -> Option<i16> {
        self.source.excess_counters()
    }

    fn advancement(&self) -> i16 {
        self.source.advancement
    }

    fn claimed_first_advance(&self) -> bool {
        self.source.first_advanced == Some(self.game.serial)
    }

    fn rewarded_empty_pool(&self) -> bool {
        self.game.runner_state.empty_pool == Some(self.game.serial)
    }
    fn agenda_op_credit(&self) -> bool {
        self.game.agenda_op_credit
    }

    fn made_prediction(&self) -> bool {
        self.game
            .run
            .as_ref()
            .is_some_and(|r| r.predictions.iter().any(|(uid, _)| *uid == self.source.uid))
    }
    fn rd_size(&self) -> usize {
        self.game.corp.deck.len()
    }
    fn hq_size(&self) -> usize {
        self.game.corp.hand.len()
    }

    fn all_centrals(&self) -> bool {
        self.game.all_centrals()
    }
    fn threat(&self) -> i16 {
        self.game.threat()
    }
    fn corp_ahead(&self) -> bool {
        self.game.corp.points > self.game.runner.points
    }
    fn accessible_heap_len(&self) -> usize {
        if self.game.heap_locked() {
            0
        } else {
            self.game.runner.discard.len()
        }
    }
    fn revealed_in_hand(&self) -> bool {
        self.game.awaiting_cycle.contains(&self.source.handle)
    }

    fn expiring_install(&self) -> bool {
        self.game
            .runner_state
            .expiring_installs
            .iter()
            .any(|&uid| self.game.removal_owner(uid).is_none())
    }

    fn ice_in_hq(&self) -> bool {
        self.game
            .corp
            .hand
            .iter()
            .any(|p| p.id.card().kind == crate::Kind::Ice)
    }

    fn playable_from_heap(&self) -> bool {
        crate::runner::heap_programs(self.game).any(|p| p.uid == self.source.uid)
    }

    fn can_install_from_heap(&self) -> bool {
        crate::runner::heap_installable(self.game, self.source.uid)
    }
    fn access_count(&self) -> usize {
        self.game.run.as_ref().map_or(0, |r| r.actual_accesses)
    }
    fn accessed_this_turn(&self) -> bool {
        self.game.accessed_turn == Some(self.game.serial)
    }

    fn face(&self) -> u8 {
        self.source.face
    }

    fn resolved_subroutine(&self) -> bool {
        self.game
            .run
            .as_ref()
            .is_some_and(|r| r.resolved_subroutine)
    }

    fn breached_target(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| r.breached_target)
    }

    fn unsuccessful_run(&self) -> bool {
        self.game
            .run
            .as_ref()
            .is_some_and(|run| run.unsuccessful(self.game))
    }
    fn during_run(&self) -> bool {
        self.game.active_run().is_some()
    }
    fn broke_subroutine(&self) -> bool {
        self.game
            .run
            .as_ref()
            .and_then(crate::run::Run::attack)
            .is_some_and(|run| run.broke_subroutine)
    }
    fn subject_ice_has_subtype(&self, subtype: &str) -> bool {
        self.target
            .and_then(|uid| self.game.piece(uid))
            .is_some_and(|p| self.game.ice_has_type(p, subtype))
    }
    fn subject_installed_this_turn(&self) -> bool {
        self.target
            .and_then(|uid| self.game.piece(uid))
            .is_some_and(|p| p.installed == self.game.serial)
    }
    fn subject_rez_cost(&self) -> Option<i16> {
        self.game.ice_rez_cost(self.game.piece(self.target?)?)
    }
    fn attacked_server(&self) -> Option<&str> {
        self.game.run.as_ref()?.attacked_server()
    }
    fn successful_run(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| r.successful)
    }
    fn pending_trace(&self) -> i16 {
        crate::trace::pending(self.game).unwrap_or(0)
    }
    fn first_active_copy(&self) -> bool {
        if crate::trace::reducer(self.source) {
            return crate::trace::reduction_copies(self.game, self.source.uid)
                .next()
                .is_some_and(|p| p.uid == self.source.uid);
        }
        crate::runner::active(self.game)
            .find(|p| p.id == self.source.id)
            .is_some_and(|p| p.uid == self.source.uid)
    }
    fn first_of_tag_or_net(&self) -> bool {
        crate::prevention::interrupt::first_threat(self.game)
    }
    fn own_turn(&self) -> bool {
        self.game.active == self.source.id.card().side
    }
    fn successful_hq(&self) -> bool {
        self.game.successful.servers().iter().any(|s| s == "hq")
    }
    fn successful_this_turn(&self) -> bool {
        !self.game.successful.is_empty()
    }
    fn ability_credits(&self) -> i16 {
        crate::pay::ability(self.game, self.source.uid)
    }

    fn fully_broken_by_source(&self) -> bool {
        self.game.run.as_ref().is_some_and(|run| {
            !run.subs.is_empty()
                && run
                    .subs
                    .iter()
                    .all(|s| s.broken && s.by == Some(self.source.uid))
        })
    }

    fn encountering_subtype(&self, subtype: &str) -> bool {
        self.game
            .run
            .as_ref()
            .and_then(|run| run.ice)
            .and_then(|id| self.game.piece(id))
            .is_some_and(|ice| self.game.ice_has_type(ice, subtype))
    }

    fn used(&self) -> bool {
        self.source.used == Some(self.game.serial)
    }

    fn observes(&self, change: Change) -> bool {
        let g = self.game;
        // A reaction's target may only become eligible during resolution.
        // Ask the active definitions, without inspecting any hidden zones.
        let installed = g
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| p.rezzed && !g.suppressed(p.uid));
        let run_event = g
            .run
            .as_ref()
            .and_then(|run| run.source)
            .and_then(|uid| g.runner.resolving.iter().find(|p| p.uid == uid && p.faceup));
        [&g.corp.identity, &g.runner.identity]
            .into_iter()
            .chain(g.corp_agenda_text())
            .chain(installed)
            .chain(g.rig.iter().filter(|p| p.faceup))
            .chain(run_event)
            .any(|source| {
                definition(g.ability_print(source)).is_some_and(|d| {
                    (d.observes)(
                        change,
                        &Context {
                            game: g,
                            source,
                            target: None,
                        },
                    )
                })
            })
    }
}

impl Game {
    /// Check eligibility once, when the triggering event occurs. An earlier
    /// resolution can change the ordering hints without unmatching a trigger.
    pub(crate) fn other_scored_copy(&self, source: &Piece) -> bool {
        let print = self.ability_print(source);
        self.corp
            .scored
            .iter()
            .chain(&self.runner.scored)
            .any(|p| p.uid != source.uid && p.id == print)
    }

    pub(crate) fn matches_trigger(&self, source: &Piece, event: Event) -> bool {
        self.matches_subject(source, event, None)
    }

    pub(crate) fn matches_subject(
        &self,
        source: &Piece,
        event: Event,
        target: Option<Uid>,
    ) -> bool {
        self.can_trigger_from(source.uid, event) && self.matches_occurrence(source, event, target)
    }

    /// A first occurrence belongs to turn history even if the identity is
    /// blank at that instant. Never offer its effect after the fact.
    pub(crate) fn claim_identity_occurrence(
        &mut self,
        owner: crate::Side,
        event: Event,
        target: Option<Uid>,
    ) -> Option<Uid> {
        let source = &self.player(owner).identity;
        if source.used == Some(self.serial) || !self.matches_occurrence(source, event, target) {
            return None;
        }
        let uid = source.uid;
        self.player_mut(owner).identity.used = Some(self.serial);
        self.can_trigger_from(uid, event).then_some(uid)
    }

    pub(super) fn matches_occurrence(
        &self,
        source: &Piece,
        event: Event,
        target: Option<Uid>,
    ) -> bool {
        definition(self.ability_print(source)).is_some_and(|d| {
            d.triggers.iter().any(|t| t.on == event)
                && (!d.hand_events.contains(&event)
                    || self.corp.hand.iter().any(|p| p.uid == source.uid))
                && (d.archives_event != Some(event)
                    || self.corp.discard.iter().any(|p| p.uid == source.uid))
                && d.reaction(event).is_none_or(|rule| {
                    rule.eligible(&Context {
                        game: self,
                        source,
                        target,
                    })
                })
        })
    }

    /// An order can outlive the identity that granted a temporary install.
    /// Only the public face and original handle are needed to display and
    /// validate that slot. Never put the old identity back on the board.
    pub fn order_piece(&self, uid: Uid) -> Option<std::borrow::Cow<'_, Piece>> {
        use std::borrow::Cow;
        if let Some(card) = self.piece(uid) {
            return Some(Cow::Borrowed(card));
        }
        let source = self.removal_source(uid)?;
        if source.print.card().kind != crate::Kind::Identity {
            return None;
        }
        let mut identity = Piece::issued(uid, source.print);
        identity.handle = source.handle;
        Some(Cow::Owned(identity))
    }

    pub(crate) fn trigger_available(&self, uid: Uid, event: Event) -> bool {
        if event == Event::DelayedTurnEnd && self.removal_source(uid).is_some() {
            return true;
        }
        self.piece(uid).is_some_and(|source| {
            definition(self.ability_print(source))
                .and_then(|d| d.reaction(event))
                .is_none_or(|rule| {
                    (rule.available)(&Context {
                        game: self,
                        source,
                        target: None,
                    })
                })
        })
    }

    pub(crate) fn changes_start_advancement(&self, source: &Piece, target: &Piece) -> bool {
        definition(self.ability_print(source))
            .and_then(|d| d.timing.changes_advancement_at_start)
            .is_some_and(|eligible| {
                eligible(&Context {
                    game: self,
                    source,
                    target: Some(target.uid),
                })
            })
    }

    pub(crate) fn order_hint(&self, uid: Uid, event: Event) -> Option<Hint> {
        let source = self.piece(uid)?;
        let rule = definition(self.ability_print(source))?.reaction(event)?;
        (rule.hint)(&Context {
            game: self,
            source,
            target: None,
        })
    }

    pub fn order_quote(&self, source: &Piece, event: Event) -> Option<Quote> {
        let rule = definition(self.ability_print(source))?.reaction(event)?;
        let facts = Context {
            game: self,
            source,
            target: None,
        };
        if !(rule.available)(&facts) {
            return Some(Quote::text("Can’t use this ability right now."));
        }
        Some((rule.quote?)(&facts))
    }

    /// Independent instructions can resolve alongside one compatible group.
    /// Count all required draws together to avoid choosing who decks out.
    /// Keep the occurrence attached to its hint. Two instructions from
    /// the same card may have different targets in the same window.
    pub(crate) fn automatic_first<T: Copy>(
        &self,
        hints: impl Iterator<Item = (T, Uid, Option<Hint>)>,
    ) -> Option<T> {
        let mut earliest = None;
        let mut group = None;
        let mut draws = 0;
        let mut first_fixed = None;
        let mut no_targets = false;
        let mut needs_choice = false;
        let mut movers = Vec::new();
        for (occurrence, uid, hint) in hints {
            earliest.get_or_insert(occurrence);
            let Some(hint) = hint else {
                needs_choice = true;
                continue;
            };
            if let Some(next) = hint.group {
                if next == Group::Inert {
                    return Some(occurrence);
                }
                if next == Group::NoTargets {
                    no_targets = true;
                    first_fixed.get_or_insert(occurrence);
                    continue;
                }
                // Assignment prompts and movement prompts commute unless
                // one movement can take a later destination off the board.
                let next = if next == Group::MoveRoot {
                    movers.push(uid);
                    Group::Assignment
                } else {
                    next
                };
                if group.is_some_and(|current| current != next || next == Group::SingleChoice) {
                    needs_choice = true;
                }
                group = Some(next);
            } else {
                first_fixed.get_or_insert(occurrence);
            }
            draws += usize::from(hint.corp_draws);
        }
        // A missing target is a fact about this instant. Keep ordering
        // explicit if another effect could change the board or reveal a card.
        if no_targets && !matches!(group, None | Some(Group::Mark | Group::Assignment)) {
            return None;
        }
        if movers.len() > 1
            && self.servers.iter().any(|s| {
                !crate::run::central(&s.id)
                    && s.ice.is_empty()
                    && s.root_cards().all(|p| movers.contains(&p.uid))
            })
        {
            return None;
        }
        let first = if matches!(
            group,
            Some(Group::SingleChoice | Group::OptionalCorpDraw | Group::Assignment)
        ) {
            first_fixed.or(earliest)
        } else {
            earliest
        };
        first.filter(|_| !needs_choice && self.corp.deck.len() >= draws)
    }
}

impl Game {
    pub(crate) fn split_start(&self, source: &Piece) -> &'static [trace7_cards::reactions::Part] {
        self.ability_text(source)
            .and_then(|d| d.split_start)
            .filter(|s| {
                (s.when)(&Context {
                    game: self,
                    source,
                    target: None,
                })
            })
            .map_or(&[], |s| s.parts)
    }
    pub fn order_part(
        &self,
        source: &Piece,
        event: Event,
    ) -> Option<(&'static trace7_cards::reactions::Part, bool)> {
        let part = self
            .ability_text(source)?
            .split_start?
            .parts
            .iter()
            .find(|p| p.event == event)?;
        Some((
            part,
            (part.effective_now)(&Context {
                game: self,
                source,
                target: None,
            }),
        ))
    }
}

impl Game {
    pub fn ability_warning(
        &self,
        source: &Piece,
        ability: &trace7_cards::Ability,
    ) -> Option<&'static str> {
        (ability.warning?)(&Context {
            game: self,
            source,
            target: None,
        })
    }
}
