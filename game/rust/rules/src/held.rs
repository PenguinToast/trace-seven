//! Held cards are attached to a physical host, but are not installed.
//! In particular they do not count against memory or grant static bonuses.
use crate::{Game, Piece, Result, Side, Uid};

impl Game {
    pub(crate) fn host_card(&mut self, mut card: Piece, host: Uid, faceup: bool) -> Result<()> {
        let Some(target) = self.piece(host).filter(|p| p.uid != card.uid) else {
            return Err("Invalid host");
        };
        let public = faceup && (target.faceup || target.rezzed);
        let host_card = crate::Source::from(target);
        card.host = Some(host);
        card.faceup = faceup;
        card.rezzed = false;
        card.runner_seen = false;
        if !faceup {
            self.rotate(&mut card);
        }
        if faceup {
            self.apply_host_points(host, card.id, 1)?;
        }
        if public {
            self.record_occurrence(crate::Occurrence::HostedFaceup {
                card: crate::Source::from(&card),
                host: host_card,
            });
        }
        self.hosted.push(card);
        Ok(())
    }

    pub(crate) fn host_hidden(&mut self, host: Uid, uid: Uid) -> Result<()> {
        let card = self.take(uid)?;
        self.host_card(card, host, false)
    }

    pub(crate) fn collect_hidden(&mut self, host: Uid, uid: Uid, side: Side) -> Result<()> {
        if !self
            .hosted
            .iter()
            .any(|p| p.uid == uid && !p.faceup && p.host == Some(host) && p.id.card().side == side)
        {
            return Err("Missing facedown card");
        }
        let mut card = self.take(uid)?;
        card.host = None;
        self.rotate(&mut card);
        self.player_mut(side).hand.push(card);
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
    fn a_saved_opening_choice_moves_distinct_held_cards_before_the_mulligan() {
        let mut g = opening("ayla_bios_rahim_simulant_specialist", "starter");
        assert!(g.runner.hand.is_empty());
        assert_eq!(g.hosted.len(), 6);
        let a = g.hosted[0].uid;
        let b = g.hosted[1].uid;
        g.apply(Action::Select(a)).unwrap();
        let mut g = restore(&g);
        assert!(!g.actions().contains(&Action::Select(a)));
        g.apply(Action::Select(b)).unwrap();
        assert_eq!(g.runner.hand.len(), 5);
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
    fn replacement_sees_the_whole_batch_and_only_consumes_a_successful_removal() {
        let mut g = crate::test_support::table();
        g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
        let card = g.runner.hand[0].uid;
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
        g.apply(Action::Answer(false)).unwrap();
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
