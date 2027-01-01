//! Held cards are attached to a physical host, but are not installed.
//! In particular they do not count against memory or grant static bonuses.
use crate::{Game, Piece, Result, Side, Uid};

/// Capture the old handle before taking a card out of a hand. A batch
/// may shuffle or draw between removing the cards and placing them.
pub(crate) struct Transfer {
    card: Piece,
    hand: Option<crate::Source>,
}

impl Transfer {
    pub(crate) fn store(self, g: &mut Game, host: Uid, faceup: bool) -> Result<()> {
        g.place_on_host(self.card, host, faceup, self.hand)
    }
}

impl Piece {
    pub fn is_condition(&self) -> bool {
        self.condition && self.host.is_some() && self.faceup
    }

    pub fn host_point_modifier(&self) -> Option<i16> {
        if !self.is_condition() {
            return None;
        }
        crate::definition(self.id)?
            .modifiers
            .iter()
            .find_map(|m| match m {
                trace7_cards::Modifier::HostPoints(n) => Some(*n),
                _ => None,
            })
    }
}

impl Game {
    /// Cards set aside before the opening draw stay in that private
    /// group when their identity leaves. Only the attachment to its
    /// active ability ends. Supplies actually hosted use a different rule.
    pub(crate) fn detach_opening_group(&mut self) {
        let owner = &self.runner.identity;
        if !trace7_cards::effects(owner.id, crate::Event::OpeningStack)
            .any(|effect| matches!(effect, crate::Effect::HostOpening { .. }))
        {
            return;
        }
        let source = owner.uid;
        let remaining: Vec<_> = self
            .hosted
            .extract_if(.., |p| p.host == Some(source) && !p.faceup && !p.condition)
            .collect();
        for card in remaining {
            self.reserve_runner_card(source, card);
        }
    }

    /// Place an already dealt holding without a live move, disclosure or
    /// change of handle. Used by authored puzzles and sampled positions.
    pub(crate) fn place_stored(&mut self, mut card: Piece, host: Uid) {
        card.host = Some(host);
        card.condition = false;
        self.hosted.push(card);
    }

    /// Count the cards here, even when the host could no longer take a
    /// new copy. Attached condition counters never fill a card slot.
    pub(crate) fn held_cards(&self, host: Uid) -> impl Iterator<Item = &Piece> + Clone {
        self.hosted
            .iter()
            .filter(move |p| p.host == Some(host) && !p.is_condition())
    }

    /// Use the same policy when quoting, authorizing and resolving a retrieval.
    pub fn stored_cards(&self, host: Uid) -> impl Iterator<Item = &Piece> + Clone {
        let rule = (!self.hosted.is_empty())
            .then(|| self.piece(host))
            .flatten()
            .and_then(|p| Some((p.id, crate::definition(self.ability_print(p))?.storage?)));
        self.held_cards(host)
            .filter(move |p| rule.is_none_or(|(id, storage)| storage.permits(id, p.id, p.faceup)))
    }

    /// An event or operation attaches by its own resolving effect. Storage
    /// has a separate entry point and cannot grant the attached card's text.
    pub fn attach_condition(&mut self, mut card: Piece, host: Uid) -> Result<()> {
        if !matches!(
            card.id.card().kind,
            crate::Kind::Event | crate::Kind::Operation
        ) {
            return Err("Invalid condition");
        }
        card.condition = true;
        self.place_on_host(card, host, true, None)
    }

    pub(crate) fn host_card(&mut self, card: Piece, host: Uid, faceup: bool) -> Result<()> {
        self.place_on_host(card, host, faceup, None)
    }

    fn place_on_host(
        &mut self,
        mut card: Piece,
        host: Uid,
        faceup: bool,
        hand: Option<crate::Source>,
    ) -> Result<()> {
        let Some(target) = self.piece(host).filter(|p| p.uid != card.uid) else {
            return Err("Invalid host");
        };
        let public = target.faceup || target.rezzed || self.score_owner(host).is_some();
        let host_card = crate::Source::from(target);
        card.host = Some(host);
        card.faceup = faceup;
        card.rezzed = false;
        card.runner_seen = false;
        if !faceup {
            self.rotate(&mut card);
        }
        if let Some(delta) = card.host_point_modifier() {
            self.apply_host_points(host, delta)?;
        }
        if public {
            let card = crate::Source::from(&card);
            self.record_occurrence(if faceup {
                crate::Occurrence::HostedFaceup {
                    card,
                    host: host_card,
                }
            } else {
                crate::Occurrence::HostedFacedown {
                    card,
                    host: host_card,
                    hand,
                }
            });
        }
        self.hosted.push(card);
        Ok(())
    }

    pub(crate) fn host_hidden(&mut self, host: Uid, uid: Uid) -> Result<()> {
        self.take_for_storage(uid)?.store(self, host, false)
    }

    pub(crate) fn take_for_storage(&mut self, uid: Uid) -> Result<Transfer> {
        let from_hand = matches!(self.location_before_move(uid), crate::Location::Hand);
        let card = self.take(uid)?;
        let hand = from_hand.then(|| crate::Source::from(&card));
        Ok(Transfer { card, hand })
    }

    pub(crate) fn collect_hidden(&mut self, host: Uid, uid: Uid, side: Side) -> Result<()> {
        if !self
            .hosted
            .iter()
            .any(|p| p.uid == uid && !p.faceup && p.host == Some(host) && p.id.card().side == side)
        {
            return Err("Missing facedown card");
        }
        self.return_held(uid)
    }

    /// Like an uninstall, a retrieval exposes the departing slot while
    /// only its owner can link it to the new hand copy.
    pub(crate) fn return_held(&mut self, uid: Uid) -> Result<()> {
        let card = self
            .hosted
            .iter()
            .find(|p| p.uid == uid)
            .ok_or("Missing hosted card")?;
        let source = crate::Source::from(card);
        let public = card.faceup;
        let card = self.take(uid)?;
        self.returned_card(card, source, crate::Location::Hosted, public, true);
        Ok(())
    }
}

impl Game {
    pub(crate) fn starting_cards(&self) -> impl Iterator<Item = crate::PrintId> + use<> {
        crate::definition(self.runner.identity.id)
            .into_iter()
            .flat_map(|d| d.starting_rig)
            .filter_map(|print| crate::id(print).ok())
    }

    pub(crate) fn prepare_starting_cards(&mut self) -> Result<()> {
        if let Some(omitted) = self.runner_state.omitted_start.take() {
            for print in self.starting_cards().filter(|id| *id != omitted) {
                let mut card = self.create_copy(print)?;
                card.faceup = true;
                self.runner_state.opening_extras.push(print);
                card.installed = self.serial;
                self.rig.push(card);
            }
        }
        Ok(())
    }

    pub(crate) fn install_facedown(&mut self, uid: Uid) -> Result<()> {
        let from = self.location_before_move(uid);
        let mut p = self.take(uid)?;
        let original = crate::Source::from(&p);
        self.rotate(&mut p);
        p.host = None;
        p.faceup = false;
        p.runner_seen = false;
        p.installed = self.serial;
        let installed = crate::Source::from(&p);
        self.rig.push(p);
        self.record_install(installed, original, from, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Deck, Event, Phase, id, test_support::restore, view::view};

    #[test]
    fn scored_storage_keeps_the_condition_and_recovers_the_private_card() {
        let mut g = crate::test_support::table();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.corp.clicks = 5;
        let mut station = g.corp.deck.pop().unwrap();
        station.id = id("glenn_station").unwrap();
        let uid = station.uid;
        g.enter_score_area(station, Side::Corp, false).unwrap();
        let activate = Action::Ability { uid, index: 0 };
        let mut graffiti = g.runner.deck.pop().unwrap();
        graffiti.id = id("political_graffiti").unwrap();
        let event = graffiti.uid;
        g.attach_condition(graffiti, uid).unwrap();
        assert!(g.has_purge_effect());
        let hq = std::mem::take(&mut g.corp.hand);
        assert!(!g.actions().contains(&activate));
        g.corp.hand = hq;
        g.corp.hand[0].id = id("mca_informant").unwrap();
        let original = crate::Source::from(&g.corp.hand[0]);
        let terms = |g: &Game| serde_json::to_vec(&g.offer_terms(&activate)).unwrap();
        let store = terms(&g);
        g.apply(activate.clone()).unwrap();
        assert!(g.actions().contains(&Action::Select(original.uid)));
        for mut g in [restore(&g), g] {
            let menu = g.actions();
            let corp = view(&g, Side::Corp, &menu);
            let runner = view(&g, Side::Runner, &menu);
            let focus = &corp["focus"];
            assert_eq!(focus["uid"], g.uid(uid));
            assert_eq!(focus["hosted"][0]["uid"], g.uid(event));
            assert_eq!(focus["hosted"][0]["hostedCondition"], true);
            assert!(focus["hosted"][0].get("pointsModifier").is_none());
            assert!(focus.get("points").is_none());
            assert_eq!(corp["corp"]["scored"][0]["hosted"][0]["pointsModifier"], -1);
            assert!(runner.get("focus").is_none());
            assert!(corp.get("reaction").is_none() && runner.get("reaction").is_none());
            let observation = g.observe(Side::Corp, &menu).unwrap();
            let source = observation.focus.as_ref().unwrap();
            assert_eq!(source.held[0].uid, g.uid(event));
            assert_eq!(source.score_points, Some(1));
            g.begin_recording();
            g.apply(Action::Select(original.uid)).unwrap();
            let held = g.stored_cards(uid).next().unwrap();
            assert_eq!(held.uid, original.uid);
            assert_ne!(held.handle, original.handle);
            assert!(!held.faceup && !held.is_condition());
            assert!(g.activity().events.iter().any(|e| matches!(e.fact,
                crate::Occurrence::HostedFacedown { card, host, hand: Some(before) }
                    if card == crate::Source::from(held) && host.uid == uid && before == original
            )));
            assert_eq!(g.effective_tags(), 0);
            assert_eq!(g.corp.points, 1);
            assert_eq!(g.piece(event).unwrap().host_point_modifier(), Some(-1));
            let mut g = restore(&g);
            while g.phase == Phase::Response {
                g.apply(Action::Continue).unwrap();
            }
            assert!(g.actions().contains(&activate));
            assert_ne!(terms(&g), store);
            g.apply(activate.clone()).unwrap();
            assert_eq!(g.corp.clicks, 3);
            assert!(
                g.corp
                    .hand
                    .iter()
                    .any(|p| p.uid == original.uid && p.host.is_none())
            );
            assert_eq!(g.corp.points, 1);
            assert!(g.has_purge_effect());
            g.purge().unwrap();
            g.settle().unwrap();
            assert_eq!(g.corp.points, 2);
            assert!(g.hosted.is_empty());
            assert!(!g.has_purge_effect());
        }
    }

    #[test]
    fn a_stored_operation_is_inactive_while_a_played_event_remains_a_condition() {
        use crate::test_support::install;
        let mut g = crate::test_support::table();
        let detente = install(&mut g, "detente");
        let mut informant = g.corp.hand.pop().unwrap();
        informant.id = id("mca_informant").unwrap();
        let uid = informant.uid;
        g.host_card(informant, detente, true).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.effective_tags(), 0);
        assert!(!g.piece(uid).unwrap().is_condition());
        assert!(g.operations_on(detente).next().is_none());
        assert!(
            !g.actions()
                .iter()
                .any(|a| matches!(a, Action::Ability { uid: card, .. } if *card == uid))
        );
        let supplier = install(&mut g, "the_supplier");
        install(&mut g, "telework_contract");
        let print = id("on_the_lam").unwrap();
        g.runner.hand[0].id = print;
        let lam = g.runner.hand[0].uid;
        g.apply(Action::Play {
            uid: lam,
            cost: print.card().cost.unwrap_or_default(),
        })
        .unwrap();
        let mut g = restore(&g);
        g.apply(Action::Select(supplier)).unwrap();
        let g = restore(&g);
        assert!(g.piece(lam).unwrap().is_condition());
        assert!(g.active_condition(g.piece(lam).unwrap()));
        assert!(g.stored_cards(supplier).next().is_none());
        assert_eq!(g.effective_tags(), 0);
    }

    fn opening(runner: &str, format: &str) -> Game {
        deal(runner, format, format)
    }

    fn deal(runner: &str, corp_format: &str, runner_format: &str) -> Game {
        let deck = |identity: &str, print: &str, format: &str| Deck {
            identity: id(identity).unwrap(),
            format: format.into(),
            copies: vec![id(print).unwrap(); 12],
        };
        Game::new(
            "production-rules",
            [
                deck(
                    "the_syndicate_profit_over_principle",
                    "hedge_fund",
                    corp_format,
                ),
                deck(runner, "sure_gamble", runner_format),
            ],
        )
        .unwrap()
    }

    #[test]
    fn restored_agreed_edition_limits_names_and_defenses_but_mixed_decks_keep_their_pools_private()
    {
        let format = "history:standard-rebellion_without_rehearsal:standard_ban_list_24_12";
        let runner = "the_catalyst_convention_breaker";
        let agreed = opening(runner, format);
        let restored = restore(&agreed);
        let scope = restored.pool_scope().unwrap();
        let banned = id("corporate_grant").unwrap();
        assert_eq!(scope.format(), Some(format));
        assert!(scope.has(id("hedge_fund").unwrap()));
        assert!(!scope.has(banned));
        assert!(!scope.defense(banned, id("weyland_consortium_built_to_last").unwrap()));
        assert_eq!(
            scope.public_prints(),
            agreed.pool_scope().unwrap().public_prints()
        );

        let mixed = deal(runner, "system_gateway", format);
        let scope = restore(&mixed).pool_scope().unwrap();
        assert_eq!(scope.format(), Some("unlimited"));
        let public = trace7_catalog::Scope::new(scope.version(), Some("unlimited")).unwrap();
        assert_eq!(scope.public_prints(), public.public_prints());
    }

    #[test]
    fn opening_before_the_fourth_directive_provides_just_the_three_available_prints() {
        let mut g = opening(
            "adam_compulsive_hacker",
            "history:standard-data_and_destiny:",
        );
        assert!(!g.pool_scope().unwrap().has(id("find_the_truth").unwrap()));
        g.apply(Action::Keep).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Keep).unwrap();
        let mut rig = g.rig.iter().map(|p| p.id.name()).collect::<Vec<_>>();
        rig.sort_unstable();
        assert_eq!(
            rig,
            [
                "always_be_running",
                "neutralize_all_threats",
                "safety_first"
            ]
        );
    }

    #[test]
    fn the_previous_identity_keeps_its_set_aside_group_private_across_reopen() {
        let mut g = opening(
            "ayla_bios_rahim_simulant_specialist",
            "history:standard-reign_and_reverie:",
        );
        let source = g.runner.identity.uid;
        let original = g.hosted.iter().map(|p| p.uid).collect::<Vec<_>>();
        for &uid in &original[..2] {
            g.apply(Action::Select(uid)).unwrap();
        }
        g.apply(Action::Keep).unwrap();
        g.apply(Action::Keep).unwrap();
        g.phase = Phase::Action;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.runner.clicks = 4;
        g.runner.hand[0].id = id("rebirth").unwrap();
        let event = g.runner.hand[0].uid;
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == event))
            .unwrap();
        g.apply(play).unwrap();
        let next = id("ele_smoke_scovak_cynosure_of_the_net").unwrap();
        let choose = Action::Name(next);
        assert!(g.actions().contains(&choose));
        for mut branch in [g.clone(), restore(&g)] {
            branch.apply(choose.clone()).unwrap();
            let branch = restore(&branch);
            assert_eq!(branch.runner.identity.id, next);
            assert!(branch.piece(source).is_none());
            assert!(
                branch
                    .stored_cards(branch.runner.identity.uid)
                    .next()
                    .is_none()
            );
            assert_eq!(branch.checked_inventory(&g), g.checked_inventory(&g));
            let aside = original[2..]
                .iter()
                .map(|&uid| (source, uid))
                .collect::<Vec<_>>();
            assert_eq!(branch.runner_state.reserved, aside);
            for &(_, uid) in &aside {
                let p = branch.piece(uid).unwrap();
                assert!(branch.is_set_aside(uid) && !p.faceup && p.host.is_none());
                assert!(branch.public_piece(uid).is_none());
            }
            let own = view(&branch, Side::Runner, &[]);
            let peer = view(&branch, Side::Corp, &[]);
            let cards = |v: &serde_json::Value| {
                v["runner"]["other"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|p| p["otherZone"] == "aside")
                    .cloned()
                    .collect::<Vec<_>>()
            };
            assert_eq!(cards(&own).len(), 4);
            assert!(cards(&own).iter().all(|p| p["id"] == "sure_gamble"));
            assert_eq!(cards(&peer).len(), 4);
            assert!(cards(&peer).iter().all(|p| p.get("id").is_none()));
            assert!(!peer.to_string().contains("sure_gamble"));
            assert!(!branch.actions().contains(&choose));
            let mut next_turn = branch.clone();
            crate::runner::turn_end(&mut next_turn).unwrap();
            assert_eq!(restore(&next_turn).runner_state.reserved, aside);
        }
    }

    #[test]
    fn a_saved_opening_choice_moves_distinct_held_cards_before_the_mulligan() {
        let mut g = opening("ayla_bios_rahim_simulant_specialist", "starter");
        assert!(g.runner.hand.is_empty());
        assert_eq!(g.hosted.len(), 6);
        let a = g.hosted[0].uid;
        let b = g.hosted[1].uid;
        let original = [g.uid(a), g.uid(b)];
        // Each return becomes hidden before the entire stack is shuffled.
        // Both transitions issue handles before the first opening draw.
        let stack_size = g.runner.deck.len() as u64 + 2;
        let first_draw = g.public_handle(g.next_handle() + 2 + stack_size);
        g.apply(Action::Select(a)).unwrap();
        let mut g = restore(&g);
        assert!(!g.actions().contains(&Action::Select(a)));
        g.apply(Action::Select(b)).unwrap();
        assert_eq!(g.runner.hand.len(), 5);
        assert_eq!(g.handle(&g.runner.hand[0]), first_draw);
        for uid in [a, b] {
            assert!(!original.contains(&g.uid(uid)));
            assert!(g.piece(uid).unwrap().host.is_none());
        }
        assert_eq!(g.phase, Phase::Mulligan);
        assert_eq!(g.hosted.len(), 4);
        assert!(g.hosted.iter().all(|p| !p.faceup
            && p.uid != a
            && p.uid != b
            && p.host == Some(g.runner.identity.uid)));
        let held = g.hosted.iter().map(|p| p.uid).collect::<Vec<_>>();
        g.apply(Action::Keep).unwrap();
        g.apply(Action::Mulligan).unwrap();
        assert_eq!(g.hosted.iter().map(|p| p.uid).collect::<Vec<_>>(), held);
    }

    #[test]
    fn a_pending_replacement_cannot_count_the_departing_program_in_the_heap() {
        use crate::test_support::{install, table};
        let mut g = table();
        g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
        let target = install(&mut g, "rising_tide");
        let base = crate::run::strength(&g, target).unwrap();
        g.trash_by(Side::Corp, target).unwrap();
        g.settle().unwrap();
        let pending = restore(&g);
        let seen = pending.observe(Side::Corp, &pending.actions()).unwrap();
        assert_eq!(seen.rig[0].strength, Some(i64::from(base)));
        for seat in [Side::Runner, Side::Corp] {
            let board = view(&pending, seat, &[]);
            assert_eq!(board["rig"][0]["strength"], base);
            assert!(board["runner"]["discard"].as_array().unwrap().is_empty());
        }
        for remove in [false, true] {
            let mut branch = restore(&pending);
            branch
                .apply(if remove {
                    Action::Select(target)
                } else {
                    Action::Answer(false)
                })
                .unwrap();
            let next = install(&mut branch, "rising_tide");
            assert_eq!(
                crate::run::strength(&branch, next),
                Some(base + i16::from(!remove))
            );
        }
    }

    #[test]
    fn restoring_a_grip_loss_checks_the_exact_batch_and_its_replacement_decision() {
        use trace7_cards::behavior::Damage;

        for damage in [false, true] {
            let mut g = crate::test_support::table();
            g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
            let first = g.runner.hand[0].uid;
            let other = g.runner.hand[1].uid;
            let spared = g.runner.hand[2].uid;
            let created = g.create_event(id("easy_mark").unwrap()).unwrap();
            g.begin_recording();
            if damage {
                g.suffer_damage_with(2, Damage::Net, &[first, other], None, Side::Corp)
                    .unwrap();
            } else {
                g.trash_grip_cost(&[first, created, other]).unwrap();
            }
            g.settle().unwrap();
            let g = restore(&g);
            assert_eq!(
                g.actions(),
                [
                    Action::Select(first),
                    Action::Select(other),
                    Action::Answer(false)
                ]
            );
            let reject = |mut stale: Game| {
                assert!(stale.bind("production-rules", ["starter"; 2]).is_err());
                assert!(stale.runner.hand.iter().any(|card| card.uid == spared));
                assert!(stale.runner.discard.is_empty());
            };
            // Old readers still require a copy of the eligible rows. Only
            // the checkpoint carries that projection, never the live game.
            assert!(g.runner_state.staged_heap.is_empty());
            let saved = serde_json::to_value(&g).unwrap();
            let targets = &saved["runner_state"]["heap_targets"];
            assert_eq!(targets[0]["uid"], first);
            assert_eq!(targets[1]["uid"], other);
            let mut stale = saved.clone();
            let batch = if damage {
                "DamageLosses"
            } else {
                "GripPayment"
            };
            let frame = stale["queue"]["pending"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap();
            frame["task"][batch]["losses"][0] = spared.into();
            assert!(serde_json::from_value::<Game>(stale).is_err());
            let mut stale = saved.clone();
            stale["runner_state"]["heap_targets"]
                .as_array_mut()
                .unwrap()
                .swap(0, 1);
            assert!(serde_json::from_value::<Game>(stale).is_err());
            let mut stale = g.clone();
            stale.prompt.as_mut().unwrap().source = stale.runner.identity.uid;
            reject(stale);
            let mut stale = g.clone();
            stale.queue.clear();
            reject(stale);
            if damage {
                let mut stale = saved;
                let parent = &mut stale["runner_state"]["heap_targets"][0]["parent"];
                assert!(!parent.take().is_null());
                assert!(serde_json::from_value::<Game>(stale).is_err());
            }

            let mut accepted = g.clone();
            accepted.respond(Action::Select(other)).unwrap();
            let mut stale = accepted.clone();
            stale.corp.identity.used = None;
            reject(stale);
            let mut accepted = restore(&accepted);
            accepted.settle().unwrap();
            let mut declined = g;
            declined.respond(Action::Answer(false)).unwrap();
            let mut declined = restore(&declined);
            declined.settle().unwrap();
            assert!(declined.prompt.is_none());
            for (end, removed) in [(accepted, true), (declined, false)] {
                let end = restore(&end);
                assert!(end.runner.hand.iter().any(|p| p.uid == spared));
                assert!(end.runner.discard.iter().any(|p| p.uid == first));
                assert_eq!(end.runner.removed.iter().any(|p| p.uid == other), removed);
                assert_eq!(end.runner.discard.iter().any(|p| p.uid == other), !removed);
                assert_eq!(end.runner.removed.iter().any(|p| p.uid == created), !damage);
            }
        }
    }

    #[test]
    fn replacement_sees_the_whole_batch_and_only_consumes_a_successful_removal() {
        let mut g = crate::test_support::table();
        g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
        let card = g.runner.hand[0].uid;
        let grip = g.runner.hand.len();
        g.trash_grip_cost(&[card]).unwrap();
        g.settle().unwrap();
        assert!(g.actions().contains(&Action::Select(card)));
        let check_heap = |g: &Game, expected: usize| {
            for seat in [Side::Corp, Side::Runner] {
                let board = view(g, seat, &[]);
                assert_eq!(
                    board["runner"]["discard"].as_array().unwrap().len(),
                    expected
                );
            }
        };
        check_heap(&g, 0);
        let mut accepted = restore(&g);
        assert_eq!(accepted.runner.hand[0].uid, card);
        assert_eq!(
            accepted
                .observe(Side::Corp, &accepted.actions())
                .unwrap()
                .runner
                .hand_size,
            grip
        );
        accepted.apply(Action::Select(card)).unwrap();
        assert_eq!(accepted.runner.hand.len(), grip - 1);
        assert_eq!(accepted.runner.removed.last().unwrap().uid, card);
        check_heap(&accepted, 0);
        let mut g = restore(&g);
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(g.runner.hand.len(), grip - 1);
        check_heap(&g, 1);
        assert!(g.runner.discard.iter().any(|p| p.uid == card));
        let host = crate::test_support::install(&mut g, "cleaver");
        let child = g.runner.hand[0].uid;
        g.host_hidden(host, child).unwrap();
        g.trash_as_cost(host).unwrap();
        g.settle().unwrap();
        let mut g = restore(&g);
        assert_eq!(g.side, Side::Corp);
        assert!(g.actions().contains(&Action::Select(host)));
        assert!(g.actions().contains(&Action::Select(child)));
        check_heap(&g, 1);
        g.apply(Action::Select(child)).unwrap();
        check_heap(&g, 2);
        assert!(g.runner.discard.iter().any(|p| p.uid == host));
        assert!(g.runner.removed.iter().any(|p| p.uid == child));
        let next = g.runner.hand[0].uid;
        g.trash_grip_cost(&[next]).unwrap();
        g.settle().unwrap();
        assert!(!g.actions().contains(&Action::Select(next)));
    }

    #[test]
    fn earned_sabotage_events_are_unique_hidden_and_removed_after_play() {
        let mut g = opening(
            "reboot_mako_shuusei_black_sheep",
            "history:reboot-new_normal:",
        );
        let event = id("reboot_market_disruption").unwrap();
        let others: Vec<_> = g
            .actions()
            .into_iter()
            .filter(|a| matches!(a,Action::Name(id) if *id != event))
            .take(4)
            .collect();
        assert_eq!(others.len(), 4);
        g.apply(Action::Name(event)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.hosted[0].host, Some(g.runner.identity.uid));
        let inventory = g.checked_inventory(&g);
        assert_eq!(inventory, restore(&g).checked_inventory(&g));
        assert!(!g.actions().contains(&Action::Name(event)));
        for other in others {
            g.apply(other).unwrap();
        }
        assert_eq!(g.hosted.len(), 5);
        assert_eq!(g.phase, Phase::Mulligan);
        assert!(
            !view(&g, Side::Corp, &g.actions())
                .to_string()
                .contains(event.name())
        );
        let uid = g.hosted.iter().find(|p| p.id == event).unwrap().uid;
        g.phase = Phase::Action;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.runner.identity.virus = 3;
        let corp = g.corp.credits;
        let runner = g.runner.credits;
        g.trigger(g.runner.identity.uid, Event::SuccessfulCentralEnded)
            .unwrap();
        g.settle().unwrap();
        g.apply(Action::Select(uid)).unwrap();
        assert_eq!(g.runner.identity.virus, 0);
        assert_eq!((g.corp.credits, g.runner.credits), (corp - 2, runner + 2));
        assert!(!g.runner.discard.iter().any(|p| p.uid == uid));
        assert!(g.runner.removed.iter().any(|p| p.uid == uid));
        assert_eq!(g.hosted.len(), 4);
    }
}
