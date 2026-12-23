//! The board and the rules use identical contributions, including effects
//! whose amounts change as a card leaves the grip or loses counters.
use crate::{Game, Piece, PrintId, Side, definition};
use trace7_cards::{
    Modifier,
    bonuses::{Bonuses, Changes, Facts},
};

pub(crate) fn printed(p: &Piece) -> Bonuses {
    definition(p.id).map_or(Bonuses::NONE, |d| d.bonuses)
}

impl Piece {
    pub(crate) fn reverse_identity(&self) -> Option<(i16, &'static [&'static str])> {
        if self.face == 0 {
            return None;
        }
        printed(self).reverse_identity
    }

    pub(crate) fn identity_has_subtype(&self, subtype: &str) -> bool {
        self.reverse_identity().map_or_else(
            || self.id.card().has_subtype(subtype),
            |(_, subtypes)| subtypes.contains(&subtype),
        )
    }
}

/// Dynamic recurring credits are measured when the card becomes active
/// and when the controller refills, never midway through a payment.
pub(crate) fn refill(game: &Game, source: &Piece, amount: trace7_cards::bonuses::Balance) -> i16 {
    use trace7_cards::bonuses::Balance;
    match amount {
        Balance::Fixed(n) => n,
        Balance::Virus => game.viruses(source),
        Balance::PerRunnerPoints(points) => game.runner.points.max(0) / i16::from(points.get()),
        Balance::RunnerLink => crate::runner::link(game),
        Balance::Remotes => game.servers.len().saturating_sub(3) as i16,
        Balance::IceProtecting(site) => game
            .servers
            .iter()
            .find(|s| s.id == site.id())
            .map_or(0, |s| s.ice.len() as i16),
    }
}

impl Game {
    pub fn runner_sources(&self, grip: usize) -> impl Iterator<Item = (&Piece, Changes)> {
        self.runner_sources_in(grip, self.rig.iter())
    }

    pub(crate) fn runner_sources_in<'a>(
        &'a self,
        grip: usize,
        rig: impl Iterator<Item = &'a Piece>,
    ) -> impl Iterator<Item = (&'a Piece, Changes)> {
        crate::runner::active_in(self, rig).filter_map(move |p| {
            let d = definition(p.id)?;
            if d.system.is_some() && self.heist.is_none() {
                return None;
            }
            let mut changes = d.bonuses.changes.map_or_else(Changes::default, |f| {
                f(Facts {
                    grip: grip as i16,
                    power: p.power,
                    credits: self.runner.credits,
                })
            });
            if let Some((types, amount)) = d.program_host.and_then(|r| r.hand_bonus)
                && types.iter().all(|kind| {
                    self.rig
                        .iter()
                        .any(|q| q.faceup && q.host == Some(p.uid) && q.id.card().has_subtype(kind))
                })
            {
                changes.hand += amount;
            }
            for m in d.modifiers {
                match *m {
                    Modifier::FirstActionRunTrashDiscount(n)
                        if self.first_action_open
                            && self.run.as_ref().is_some_and(|run| !run.off_run()) =>
                    {
                        changes.trash_cost -= n
                    }
                    Modifier::Memory(n) => changes.memory += n,
                    Modifier::MaxHand(n) => changes.hand += n,
                    Modifier::MemoryPerPoint => changes.memory += self.runner.points.max(0),
                    Modifier::HandPerPoint => changes.hand += self.runner.points.max(0),
                    Modifier::HandPerTag => {
                        changes.hand = changes.hand.saturating_add_unsigned(self.effective_tags())
                    }
                    Modifier::HandPerCopy(n) => {
                        let copies = self.rig.iter().filter(|q| q.faceup && q.id == p.id).count();
                        changes.hand += n * copies as i16;
                    }
                    Modifier::Link(n) => changes.link += n,
                    _ => (),
                }
            }
            Some((p, changes))
        })
    }

    pub fn heap_locked(&self) -> bool {
        self.corp_sources()
            .any(|p| definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::LockHeap)))
    }

    /// Rezzed root cards can change hand limits and trash prices. Keep that
    /// walk separate from the much hotter memory and link calculations.
    pub(crate) fn corp_sources(&self) -> impl Iterator<Item = &Piece> {
        std::iter::once(&self.corp.identity)
            .filter(|p| !self.suppressed(p.uid))
            .chain(self.scored_agendas(Side::Corp))
            .chain(self.currents())
            .chain(self.lockdown())
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter(|p| p.rezzed && !self.suppressed(p.uid)),
            )
    }

    pub fn corp_hand_sources(&self) -> impl Iterator<Item = (&Piece, i16)> {
        self.corp_sources()
            .filter_map(|p| {
                let hand = definition(self.ability_print(p))?
                    .modifiers
                    .iter()
                    .filter_map(|m| match m {
                        Modifier::MaxHand(n) => Some(*n),
                        Modifier::CorpHandPerBadPublicity(n) => {
                            Some(n.saturating_mul(i16::from(self.effective_bad_pub())))
                        }
                        Modifier::BaseHandFromCredits => Some(self.corp.credits - 5),
                        Modifier::MaxHandWhileTagged(n) if self.is_tagged() => Some(*n),
                        _ => None,
                    })
                    .sum();
                (hand != 0).then_some((p, hand))
            })
            .chain(
                self.rig
                    .iter()
                    .filter(|p| p.faceup && !self.suppressed(p.uid))
                    .filter_map(|p| {
                        definition(p.id)?.modifiers.iter().find_map(|m| match m {
                            Modifier::MaxCorpHand(n) => Some((p, *n)),
                            _ => None,
                        })
                    }),
            )
    }

    pub fn runner_hand_sources(&self) -> impl Iterator<Item = (&Piece, i16)> {
        self.runner_sources(self.runner.hand.len())
            .map(|(p, b)| (p, b.hand))
            .chain(self.corp_sources().filter_map(|p| {
                let hand = definition(p.id)?
                    .modifiers
                    .iter()
                    .filter_map(|m| match m {
                        Modifier::MaxRunnerHand(n) => Some(*n),
                        Modifier::MaxRunnerHandPerPower(n) => Some(n.saturating_mul(p.power)),
                        _ => None,
                    })
                    .sum();
                Some((p, hand))
            }))
            .filter(|(_, n)| *n != 0)
    }

    pub(crate) fn runner_bonuses(&self) -> impl Iterator<Item = Changes> {
        self.runner_sources(self.runner.hand.len()).map(|(_, b)| b)
    }

    pub fn trash_cost(&self, target: &Piece) -> Option<i16> {
        let mut printed = target.id.card().trash?;
        if target.id.card().kind == crate::Kind::Asset
            && let Some(run) = &self.run
        {
            printed += run.asset_trash_tax;
        }
        let mut total = printed + self.runner_bonuses().map(|b| b.trash_cost).sum::<i16>();
        let asset = target.id.card().kind == crate::Kind::Asset;
        for modifier in self.local_modifiers(target, false) {
            match modifier {
                Modifier::RootTrashCostHere(n) => total += n,
                Modifier::AssetTrashCostHere(n) if asset => total += n,
                _ => {}
            }
        }
        if asset && let Some(run) = &self.run {
            for (site, source) in &run.lingering {
                if self
                    .server(site)
                    .is_some_and(|s| s.root.iter().any(|p| p.uid == target.uid))
                    && let Some(d) = crate::definition(source.print)
                {
                    for &modifier in d.modifiers {
                        if let Modifier::AssetTrashCostHere(n) = modifier {
                            total += n;
                        }
                    }
                }
            }
        }
        let installed = self.installed().any(|p| p.uid == target.uid);
        for p in self.corp_sources() {
            for m in definition(p.id).into_iter().flat_map(|d| d.modifiers) {
                match *m {
                    Modifier::InstalledTrashCost(n) if installed => total += n,
                    Modifier::TrashPerHosted(n) if p.uid == target.uid => {
                        total +=
                            n * self.installed().filter(|q| q.host == Some(p.uid)).count() as i16;
                    }
                    Modifier::TrashCostPerFacedownArchive(n) => {
                        total += n * self.corp.discard.iter().filter(|p| !p.faceup).count() as i16;
                    }
                    _ => {}
                }
            }
        }
        Some(total.max(0))
    }

    pub fn access_trash_cost(&self, expected: PrintId) -> Option<i16> {
        let p = crate::run::viewed_access(self, Side::Runner)?;
        if p.id != expected {
            return None;
        }
        self.trash_cost(p)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Action, Event, Game,
        Side::Runner,
        id, pay, runner,
        test_support::{install, restore, table},
        view,
    };

    #[test]
    fn opening_size_applies_to_both_deals_but_starting_bad_publicity_only_once() {
        let open = |corp, runner| {
            let deck = |name, card| crate::Deck {
                identity: id(name).unwrap(),
                format: "starter".into(),
                copies: vec![id(card).unwrap(); 16],
            };
            let mut g = Game::new(
                "production-rules",
                [deck(corp, "hedge_fund"), deck(runner, "sure_gamble")],
            )
            .unwrap();
            g.apply(Action::Keep).unwrap();
            g
        };
        let base = "the_syndicate_profit_over_principle";
        let mut g = open(base, "andromeda_dispossessed_ristie");
        assert_eq!(g.runner.hand.len(), 9);
        g.apply(Action::Mulligan).unwrap();
        assert_eq!(g.runner.hand.len(), 9);
        assert_eq!(runner::link(&g), 1);
        let valencia = "valencia_estevez_the_angel_of_cayambe";
        let mut g = open(base, valencia);
        assert_eq!(g.bad_pub, 0);
        g.apply(Action::Mulligan).unwrap();
        assert_eq!(restore(&g).bad_pub, 1);
        for (identity, credits) in [
            ("grndl_power_unleashed", 10),
            ("reboot_grndl_power_unleashed", 12),
        ] {
            let mut g = open(identity, valencia);
            assert_eq!((g.corp.credits, g.bad_pub), (5, 0));
            g.apply(Action::Mulligan).unwrap();
            let g = restore(&g);
            assert_eq!((g.corp.credits, g.bad_pub), (credits, 2));
        }
    }

    #[test]
    fn rezzed_continuous_effects_reach_installed_cards_but_not_copies_in_hq() {
        let mut g = table();
        install(&mut g, "skulljack");
        let court = install(&mut g, "cybernetics_court");
        let encryption = install(&mut g, "encryption_protocol");
        g.corp.hand[0].id = id("cybernetics_court").unwrap();
        assert_eq!(g.hand_limit(crate::Side::Corp), 9);
        assert_eq!(g.trash_cost(g.piece(court).unwrap()), Some(5));
        assert_eq!(g.trash_cost(&g.corp.hand[0]), Some(4));
        g.piece_mut(encryption).unwrap().rezzed = false;
        g.piece_mut(court).unwrap().rezzed = false;
        assert_eq!(g.trash_cost(g.piece(court).unwrap()), Some(4));
        assert_eq!(g.hand_limit(crate::Side::Corp), 5);
        let board = view::view(&g, Runner, &g.actions());
        assert!(board["corp"].get("handSizeSources").is_none());
    }

    #[test]
    fn credit_based_hand_limit_applies_all_modifiers_before_clamping() {
        let mut g = table();
        g.corp.identity.id = id("cerebral_imaging_infinite_frontiers").unwrap();
        let court = install(&mut g, "cybernetics_court");
        g.corp.credits = i16::MAX;
        assert_eq!(g.hand_limit(crate::Side::Corp), i16::MAX as usize);
        g.corp.credits -= 6;
        assert_eq!(g.hand_limit(crate::Side::Corp), (i16::MAX - 2) as usize);
        g.piece_mut(court).unwrap().rezzed = false;
        assert_eq!(g.hand_limit(crate::Side::Corp), (i16::MAX - 6) as usize);
    }

    #[test]
    fn installed_counters_and_core_damage_change_the_actual_and_visible_hand_limit() {
        let mut g = table();
        let implant = install(&mut g, "hippocampic_mechanocytes");
        g.trigger(implant, Event::Installed).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.hand.len(), 4);
        assert_eq!(g.hand_limit(Runner), 7);
        g.piece_mut(implant).unwrap().power += 1;
        let gland = install(&mut g, "basilar_synthgland_2kvj");
        g.trigger(gland, Event::Installed).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.core, 2);
        assert_eq!(g.hand_limit(Runner), 6);
        let mut g = restore(&g);
        let board = view::view(&g, Runner, &g.actions());
        assert_eq!(board["runner"]["handSizeSources"][0]["amount"], 3);
        assert_eq!(g.runner.clicks, 4);
        g.begin_turn(Runner).unwrap();
        assert_eq!(g.runner.clicks, 5);
    }

    #[test]
    fn quotes_exclude_the_program_leaving_the_grip_exactly_once() {
        let mut g = table();
        install(&mut g, "ekomind");
        g.runner.hand.truncate(1);
        g.runner.hand[0].id = id("cleaver").unwrap();
        let uid = g.runner.hand[0].uid;
        let action = Action::Install {
            uid,
            cost: 3,
            server: None,
        };
        assert_eq!(runner::max_memory(&g), 1);
        assert!(!g.actions().contains(&action));
        g.draw(Runner, 1).unwrap();
        assert!(g.actions().contains(&action));
        g.apply(action).unwrap();
        assert_eq!((runner::memory(&g), runner::max_memory(&g)), (1, 1));
    }

    #[test]
    fn recurring_funds_follow_the_target_for_offer_payment_and_refill() {
        let mut g = table();
        let feeder = install(&mut g, "cyberfeeder");
        g.runner.identity.id = id("whizzard_master_gamer").unwrap();
        g.runner.credits = 0;
        runner::start(&mut g).unwrap();
        let virus = id("leech").unwrap();
        g.runner.hand[0].id = virus;
        assert_eq!(pay::trash(&g), 3);
        assert_eq!(pay::install(&g, virus), 1);
        assert_eq!(pay::install(&g, id("cleaver").unwrap()), 0);
        let mut g = restore(&g);
        let action = Action::Install {
            uid: g.runner.hand[0].uid,
            server: None,
            cost: 1,
        };
        assert!(g.actions().contains(&action));
        g.apply(action).unwrap();
        assert_eq!(g.piece(feeder).unwrap().credits, 0);
        let board = view::view(&restore(&g), crate::Side::Corp, &[]);
        assert_eq!(board["runner"]["identity"]["recurringCredit"], true);
        assert_eq!(board["rig"][0]["recurringCredit"], true);
        assert_eq!(board["rig"][0]["counters"]["credit"], 0);
        pay::trash_pay(&mut g, 2).unwrap();
        assert_eq!(g.runner.identity.credits, 1);
        runner::start(&mut g).unwrap();
        assert_eq!(g.runner.identity.credits, 3);
        assert_eq!(g.piece(feeder).unwrap().credits, 1);
    }

    #[test]
    fn replacing_programs_cannot_borrow_credits_from_a_trashed_source() {
        let mut g = table();
        let software = install(&mut g, "sahasrara");
        let hardware = install(&mut g, "cybsoft_macrodrive");
        let other = install(&mut g, "leech");
        g.manual_funding[Runner as usize] = true;
        g.runner.credits = 0;
        runner::start(&mut g).unwrap();
        g.runner.hand[0].id = id("cleaver").unwrap();
        let incoming = g.runner.hand[0].uid;
        let action = Action::Install {
            uid: incoming,
            cost: 3,
            server: None,
        };
        let replace = Action::Runner(runner::Choice::Replace(software));
        let mut short = g.clone();
        short.apply(action.clone()).unwrap();
        assert!(!short.actions().contains(&replace));
        assert!(
            short
                .actions()
                .contains(&Action::Runner(runner::Choice::Replace(other)))
        );

        // There are now enough credits to pay without the program. Only
        // the hardware and unspent pool should appear in the saved split.
        g.runner.credits = 3;
        g.apply(action).unwrap();
        g.apply(replace).unwrap();
        g.apply(Action::Runner(runner::Choice::Keep)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.actions(), [Action::Funding(1), Action::Funding(0)]);
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!(g.runner.credits, 1);
        assert_eq!(g.piece(hardware).unwrap().credits, 0);
        assert!(g.rig.iter().any(|p| p.uid == incoming));
        assert!(g.runner.discard.iter().any(|p| p.uid == software));
    }

    #[test]
    fn resolving_simultaneous_install_triggers_keeps_the_virus_as_the_subject() {
        let mut g = table();
        let source = install(&mut g, "grimoire");
        let cookbook = install(&mut g, "cookbook");
        g.runner.hand[0].id = id("leech").unwrap();
        let incoming = g.runner.hand[0].uid;
        g.apply(Action::Install {
            uid: incoming,
            cost: 1,
            server: None,
        })
        .unwrap();
        g.apply(Action::Runner(runner::Choice::Order(cookbook)))
            .unwrap();
        let mut g = restore(&g);
        g.apply(Action::Runner(runner::Choice::Confirm(true)))
            .unwrap();
        assert_eq!(g.piece(incoming).unwrap().virus, 2);
        assert_eq!(g.piece(source).unwrap().virus, 0);
    }

    #[test]
    fn recurring_balances_are_present_before_an_install_draw_and_survive_both_answers() {
        for (name, amount) in [("mantle", 1), ("azimat", 2), ("scrubber", 2)] {
            let mut g = table();
            g.manual_windows[Runner as usize] = false;
            let hardware = install(&mut g, "lilypad");
            let resource = install(&mut g, "paladin_poemu");
            let print = id(name).unwrap();
            g.runner.hand[0].id = print;
            let uid = g.runner.hand[0].uid;
            g.begin_recording();
            let install = g
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Install { uid: card, .. } if *card == uid))
                .unwrap();
            g.apply(install).unwrap();
            assert_eq!(g.piece(uid).unwrap().credits, amount);
            let events = &g.activity().events;
            let parent = events.iter().find(|e| {
                matches!(e.fact, crate::Occurrence::Installed { card, .. } if card.uid == uid)
            }).unwrap();
            assert_eq!(
                events
                    .iter()
                    .filter(|e| e.initializes_balance_on(parent))
                    .count(),
                1
            );
            let draw = print.card().kind == crate::Kind::Program;
            assert_eq!(g.actions().contains(&Action::Answer(false)), draw);
            for accept in [false, true] {
                let mut fork = restore(&g);
                if draw {
                    fork.apply(Action::Answer(accept)).unwrap();
                }
                assert_eq!(fork.piece(uid).unwrap().credits, amount);
                fork.runner.credits = 0;
                if name == "mantle" {
                    assert_eq!(pay::stealth(&fork, uid), 1);
                    assert_eq!(pay::ability(&fork, hardware), 1);
                    assert_eq!(pay::ability(&fork, resource), 0);
                    assert_eq!(pay::trash(&fork), 0);
                    pay::stealth_pay(&mut fork, hardware, 1).unwrap();
                } else {
                    assert_eq!(pay::ability(&fork, hardware), 0);
                    assert_eq!(pay::trash(&fork), amount);
                    pay::trash_pay(&mut fork, amount).unwrap();
                }
                assert_eq!(fork.piece(uid).unwrap().credits, 0);
                runner::start(&mut fork).unwrap();
                assert_eq!(fork.piece(uid).unwrap().credits, amount);
            }
        }
    }

    #[test]
    fn declining_the_first_program_draw_does_not_defer_it_to_a_later_install() {
        let mut g = table();
        g.manual_windows[Runner as usize] = false;
        install(&mut g, "lilypad");
        for n in 0..2 {
            g.runner.hand[0].id = id("leech").unwrap();
            g.apply(Action::Install {
                uid: g.runner.hand[0].uid,
                cost: 1,
                server: None,
            })
            .unwrap();
            if n == 0 {
                g.apply(Action::Answer(false)).unwrap();
                g.apply(Action::Continue).unwrap();
                g.apply(Action::Continue).unwrap();
            }
        }
        assert_eq!(g.phase, crate::Phase::Response);
        assert_eq!(g.runner.hand.len(), 3);
    }

    #[test]
    fn stealth_requires_a_matching_breaker_and_regular_credits_cannot_substitute() {
        let mut g = table();
        let decoder = install(&mut g, "unity");
        let fracter = install(&mut g, "cleaver");
        install(&mut g, "lockpick");
        install(&mut g, "the_toolbox");
        g.runner.identity.id = id("ele_smoke_scovak_cynosure_of_the_net").unwrap();
        g.runner.credits = 0;
        runner::start(&mut g).unwrap();
        assert_eq!(pay::stealth(&g, decoder), 2);
        assert_eq!(pay::stealth(&g, fracter), 1);
        assert_eq!(pay::ability(&g, decoder), 4);
        pay::stealth_pay(&mut g, fracter, 1).unwrap();
        assert_eq!(pay::stealth(&g, fracter), 0);
        assert_eq!(pay::ability(&g, fracter), 2);
        assert_eq!(pay::stealth(&g, decoder), 1);
    }
    #[test]
    fn the_first_ice_rez_observers_follow_the_occurrence_and_not_the_physical_copy() {
        for (identity, credit_gain, tax) in [
            ("reina_roja_freedom_fighter", 0, 1),
            ("los_data_hijacker", 2, 0),
        ] {
            let mut g = table();
            g.runner.identity.id = id(identity).unwrap();
            let ice = install(&mut g, "ice_wall");
            g.piece_mut(ice).unwrap().rezzed = false;
            let credits = g.runner.credits;
            assert_eq!(g.ice_rez_tax(g.piece(ice).unwrap()), tax);
            g.rez(ice, 0).unwrap();
            g.settle().unwrap();
            assert_eq!(g.runner.credits, credits + credit_gain);
            let mut g = restore(&g);
            g.piece_mut(ice).unwrap().rezzed = false;
            assert_eq!(g.ice_rez_tax(g.piece(ice).unwrap()), 0);
            g.rez(ice, 0).unwrap();
            g.settle().unwrap();
            assert_eq!(g.runner.credits, credits + credit_gain);
            g.begin_turn(crate::Side::Corp).unwrap();
            assert_eq!(g.ice_rez_tax(g.piece(ice).unwrap()), tax);
        }
    }
}
