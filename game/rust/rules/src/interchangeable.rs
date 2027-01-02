//! Smart can present a single control for copies of the same public source.
//! Keep all physical offers in their original order, including signatures.
//! Any difference disqualifies the entire title, not just the odd copy.
use crate::{Action, Event, Game, Phase, Piece, Side, Uid, effects::Task, run, runner};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Place {
    Rig,
    Root(usize),
    Scored,
}

impl Game {
    pub(crate) fn group_sources(&self, side: Side) -> bool {
        self.automation().smart(side) && self.can_group_sources()
    }

    fn can_group_sources(&self) -> bool {
        self.objective.is_none() && self.mission.is_none() && self.heist.is_none()
    }

    // Compare the whole typed state by default. Ignore only copy identity,
    // historical receipts and the install date outside the Corp's turn.
    fn source_state(&self, side: Side, uid: Uid) -> Option<(Place, Piece)> {
        let p = self.piece(uid)?;
        if p.host.is_some() || self.suppressed(uid) || p.used.is_some_and(|t| t >= self.serial) {
            return None;
        }
        let place = if p.faceup && self.player(side).scored.iter().any(|q| q.uid == uid) {
            Place::Scored
        } else if side == Side::Runner && p.faceup && self.rig.iter().any(|q| q.uid == uid) {
            Place::Rig
        } else if side == Side::Corp && p.rezzed {
            Place::Root(self.servers.iter().position(|s| s.in_root(uid))?)
        } else {
            return None;
        };
        if self
            .hosted
            .iter()
            .chain(&self.rig)
            .chain(self.servers.iter().flat_map(crate::Server::children))
            .any(|p| p.host == Some(uid))
            || self.runner_state.distinguishes_copy(uid)
            || self.run.as_ref().is_some_and(|r| r.distinguishes_copy(p))
            || self.selected.contains(&uid)
            || self.exchange.contains(&uid)
            || self.prefix_order.contains(&uid)
            || self.chosen_servers.iter().any(|&(source, _)| source == uid)
            || self.named_cards.iter().any(|&(source, _)| source == uid)
            || self
                .rez_marks
                .iter()
                .any(|&(s, target)| s == uid || target == uid)
            || self.score_locks.iter().any(|lock| lock.target == Some(uid))
            || self
                .turn_effects
                .power_boosts
                .iter()
                .any(|boost| boost.involves(uid))
            || self.waiting_derezzes().any(|d| {
                matches!(
                    &d.target, crate::corp::temporary::DerezTarget::Installation(target)
                        if target.uid == uid && target.handle == p.handle
                )
            })
            || self.pending_target(p)
        {
            return None;
        }
        let mut copy = p.clone();
        copy.uid = 0;
        copy.handle = 0;
        copy.incarnation = 0;
        copy.used = None;
        copy.installed = u32::from(self.active == Side::Corp && p.installed == self.serial);
        if place == Place::Scored {
            copy.scored_turn = None;
            copy.scored_advancement = 0;
            copy.scored_excess = 0;
            copy.advanced = 0;
        }
        Some((place, copy))
    }

    /// A reaction can pause between placement and the follow-up that
    /// attaches a condition, awards a counter or registers an expiry.
    /// The follow-up owns the installation until that handoff.
    fn pending_target(&self, p: &Piece) -> bool {
        use runner::After::{AttachInstalled, ChargeInstalled, ExpireProgram};
        self.offered_runner_group()
            .iter()
            .any(|t| t.target == Some(p.uid))
            || self.queue.iter().any(|task| match task {
                Task::RunnerAfter(
                    AttachInstalled { target, .. }
                    | ChargeInstalled { target, .. }
                    | ExpireProgram { target, .. },
                ) => *target == p.installation_id(),
                _ => {
                    task.runner_observers()
                        .iter()
                        .any(|t| t.target == Some(p.uid))
                        || task
                            .corp_observers()
                            .iter()
                            .any(|t| t.target.is_some_and(|v| v.uid == p.uid))
                }
            })
    }

    fn same_sources(&self, side: Side, subject: Option<Uid>, ids: &[Uid]) -> bool {
        let Some((&first, others)) = ids.split_first() else {
            return false;
        };
        let Some(reference) = self.source_state(side, first) else {
            return false;
        };
        !others.is_empty()
            && subject.is_none_or(|u| !ids.contains(&u))
            && others.iter().enumerate().all(|(i, uid)| {
                !ids[..=i].contains(uid)
                    && self.source_state(side, *uid).as_ref() == Some(&reference)
            })
    }

    pub(crate) fn equivalent_order(&self, side: Side, subject: Option<Uid>, ids: &[Uid]) -> bool {
        self.automation().smart(side) && self.identical_sources(side, subject, ids)
    }

    /// Compare the copies themselves. Each caller checks the order of
    /// its own pending instructions before combining their replies.
    pub(crate) fn identical_sources(&self, side: Side, subject: Option<Uid>, ids: &[Uid]) -> bool {
        ids.len() >= 2 && self.can_group_sources() && self.same_sources(side, subject, ids)
    }

    /// Only used with the deciding seat's live menu. Replay and observer
    /// projections receive no menu and therefore no source groups.
    pub fn interchangeable(&self, seat: Side, menu: &[Action]) -> Vec<Vec<Uid>> {
        if seat != self.side || menu.len() < 2 || !self.group_sources(seat) {
            return Vec::new();
        }
        if self.phase == Phase::Runner
            && let Some(runner::Pending::ProtectWith(sources)) = &self.runner_pending
        {
            return sources.groups(self);
        }
        match self.phase {
            Phase::Runner
                if menu
                    .iter()
                    .any(|a| matches!(a, Action::Runner(runner::Choice::Order(_)))) =>
            {
                let Some(runner::Pending::Order { remaining }) = &self.runner_pending else {
                    return vec![];
                };
                let mut ready = remaining.iter().filter(|t| !t.deferred);
                let Some(first) = ready.next() else {
                    return vec![];
                };
                if first.event == Event::TurnStarted
                    || ready.any(|t| t.event != first.event || t.target != first.target)
                {
                    return vec![];
                }
                self.groups(
                    first.target,
                    remaining
                        .iter()
                        .filter(|t| !t.deferred)
                        .map(|t| (t.source, ())),
                )
            }
            Phase::Choice if menu.iter().any(|a| matches!(a, Action::Select(_))) => {
                let Some(Task::Triggers { event, subject, .. }) = self.queue.last() else {
                    return vec![];
                };
                if *event == Event::TurnStarted {
                    return vec![];
                }
                // The agenda, scored observers and local upgrades can
                // react to the same score with different event kinds. Only
                // compare bindings within each print in the offered menu.
                self.groups(
                    *subject,
                    menu.iter().filter_map(|action| {
                        let t = self.ordered_instruction(action)?;
                        let target = t.target.map(|target| (target.uid, target.movement));
                        Some((t.source, (t.event, target, t.binding.part())))
                    }),
                )
            }
            Phase::Run => {
                let Some(run) = &self.run else { return vec![] };
                if run.phase == run::Window::Access {
                    return self.groups(
                        run.breach.access,
                        menu.iter().filter_map(|a| {
                            use run::Choice::*;
                            let Action::Encounter(c) = a else { return None };
                            let (uid, cost) = match *c {
                                HostAccess { uid, cost }
                                | RemoveAccess { uid, cost }
                                | TrashWithStealth { uid, cost } => (uid, cost),
                                TrashWithVirus(uid) | FreeTrash(uid) => (uid, 0),
                                TrashWithGrip { uid, count } | TrashToDraw { uid, count } => {
                                    (uid, i16::from(count))
                                }
                                _ => return None,
                            };
                            Some((uid, (std::mem::discriminant(c), cost)))
                        }),
                    );
                }
                if !menu
                    .iter()
                    .any(|a| matches!(a, Action::Encounter(run::Choice::Order(_))))
                    || run.order_key().is_none()
                {
                    return vec![];
                }
                self.groups(run.ice, run.pending_order(self))
            }
            _ => vec![],
        }
    }

    pub(crate) fn groups<T: Eq>(
        &self,
        subject: Option<Uid>,
        offers: impl Iterator<Item = (Uid, T)>,
    ) -> Vec<Vec<Uid>> {
        let mut by_print = Vec::<(crate::PrintId, T, bool, Vec<Uid>)>::new();
        for (uid, terms) in offers {
            let Some(p) = self.piece(uid).filter(|p| p.faceup || p.rezzed) else {
                return vec![];
            };
            if let Some((_, first, same, ids)) = by_print.iter_mut().find(|(id, ..)| *id == p.id) {
                *same &= *first == terms;
                ids.push(uid);
            } else {
                by_print.push((p.id, terms, true, vec![uid]));
            }
        }
        by_print
            .into_iter()
            .filter_map(|(_, _, same, ids)| {
                (same && ids.len() > 1 && self.same_sources(self.side, subject, &ids))
                    .then_some(ids)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Side::{Corp, Runner},
        test_support::{install, restore, table},
        view::view,
    };
    use run::Choice::{Archives, BypassPower, HostAccess, Order};

    fn advance(g: &mut Game, to: &str) {
        g.apply(Action::Run(to.into())).unwrap();
        continue_until_choice(g);
    }

    fn continue_until_choice(g: &mut Game) {
        for _ in 0..40 {
            let actions = g.actions();
            if !actions.contains(&Action::Continue) {
                return;
            }
            g.apply(Action::Continue).unwrap();
        }
        panic!("run did not reach a choice");
    }

    fn leased_bypass(run_end: bool, manual: bool, reverse: bool) -> (Game, Uid, Uid) {
        use crate::runner::Choice::{Keep, Pick};
        let mut g = table();
        g.manual_windows = [manual; 2];
        g.runner.identity.id = crate::id(if run_end {
            "arissana_rocha_nahu_street_artist"
        } else {
            "kabonesa_wu_netspace_thrillseeker"
        })
        .unwrap();
        install(&mut g, "palisade");
        let print = crate::id("malandragem").unwrap();
        g.runner.hand[0].id = print;
        let permanent = g.runner.hand[0].uid;
        let card = if run_end {
            &mut g.runner.hand[1]
        } else {
            &mut g.runner.deck[0]
        };
        card.id = print;
        let leased = card.uid;
        let temporary_first = reverse && !run_end;
        for grant in [temporary_first, !temporary_first] {
            if grant {
                if run_end {
                    g.apply(Action::Run("hq".into())).unwrap();
                }
                let activation = Action::Ability {
                    uid: g.runner.identity.uid,
                    index: 0,
                };
                for _ in 0..8 {
                    if g.actions().contains(&activation) {
                        break;
                    }
                    g.apply(Action::Continue).unwrap();
                }
                g.apply(activation).unwrap();
                g.apply(Action::Runner(Pick(leased))).unwrap();
            } else {
                let install = g
                    .actions()
                    .into_iter()
                    .find(|a| matches!(a, Action::Install{uid,..} if *uid == permanent))
                    .unwrap();
                g.apply(install).unwrap();
            }
            if !run_end || !grant {
                continue_until_choice(&mut g);
            }
            if g.actions().contains(&Action::Runner(Keep)) {
                g.apply(Action::Runner(Keep)).unwrap();
            }
            if !run_end || !grant {
                continue_until_choice(&mut g);
            }
        }
        // Arissana installs during the attack, so reverse the rig before
        // the encounter. Wu can actually install in either order.
        if run_end && reverse {
            g.rig.reverse();
        }
        assert_eq!(g.rig.iter().map(|p| p.power).collect::<Vec<_>>(), [2, 2]);
        if run_end {
            continue_until_choice(&mut g)
        } else {
            advance(&mut g, "hq")
        }
        (g, permanent, leased)
    }

    fn finish_lease(g: &mut Game, leased: Uid) {
        for _ in 0..50 {
            if !g.rig.iter().any(|p| p.uid == leased) {
                return;
            }
            let m = g.actions();
            let action = [
                Action::Select(leased),
                Action::Encounter(run::Choice::JackOut),
                Action::Encounter(run::Choice::Leave),
                Action::Continue,
                Action::EndTurn,
                Action::Credit,
            ]
            .into_iter()
            .find(|a| m.contains(a))
            .unwrap_or_else(|| panic!("{m:?}"));
            g.apply(action).unwrap();
        }
        panic!("program did not leave")
    }

    #[test]
    fn bypass_keeps_the_choice_of_a_leased_program_across_both_expiry_windows() {
        for run_end in [false, true] {
            for manual in [false, true] {
                for reverse in [false, true] {
                    let (branch, permanent, leased) = leased_bypass(run_end, manual, reverse);
                    let menu = branch.actions();
                    assert!(branch.interchangeable(Runner, &menu).is_empty());
                    for chosen in [leased, permanent] {
                        let mut h = restore(&branch);
                        let order = Action::Encounter(Order(chosen));
                        assert!(
                            menu.contains(&order),
                            "{run_end} {manual} {reverse} {menu:?}"
                        );
                        h.apply(order).unwrap();
                        let mut h = restore(&h);
                        let no = h
                            .actions()
                            .into_iter()
                            .find(|a| {
                                matches!(
                                    a,
                                    Action::Answer(false)
                                        | Action::Encounter(run::Choice::BypassDecline)
                                )
                            })
                            .expect("can decline just this copy");
                        let mut declined = h.clone();
                        declined.apply(no).unwrap();
                        assert!(declined.rig.iter().all(|p| p.power == 2));
                        assert!(declined.actions().contains(&Action::Encounter(BypassPower)));
                        if !manual {
                            let mut all = restore(&h);
                            all.apply(Action::Encounter(run::Choice::SkipBypasses(chosen)))
                                .unwrap();
                            assert_eq!(all.run.as_ref().unwrap().phase, run::Window::EncounterIce);
                            assert!(all.rig.iter().all(|p| p.power == 2));
                        }
                        h.apply(Action::Encounter(BypassPower)).unwrap();
                        finish_lease(&mut h, leased);
                        let destination = if run_end {
                            &h.runner.discard
                        } else {
                            &h.runner.removed
                        };
                        assert!(destination.iter().any(|p| p.uid == leased));
                        assert_eq!(h.rig.len(), 1);
                        assert_eq!(
                            (h.rig[0].uid, h.rig[0].power),
                            (permanent, if chosen == leased { 2 } else { 1 })
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn interchangeable_bypasses_preserve_the_original_physical_choice_after_restore() {
        let mut g = table();
        g.manual_windows = [false; 2];
        let old = install(&mut g, "malandragem");
        let other = install(&mut g, "curupira");
        let new = install(&mut g, "malandragem");
        install(&mut g, "palisade");
        g.rig[0].power = 2;
        g.rig[1].power = 3;
        g.rig[2].power = 2;
        g.rig[2].installed = g.serial;
        g.rig[2].incarnation = 2;
        advance(&mut g, "hq");
        let actions = g.actions();
        assert_eq!(
            actions[..3],
            [old, other, new].map(|uid| Action::Encounter(Order(uid)))
        );
        let shown = view(&g, Runner, &actions);
        assert_eq!(
            shown["interchangeable"],
            serde_json::json!([[g.uid(old), g.uid(new)]])
        );
        assert_eq!(shown["actions"][3]["mode"], "skip-encounter");
        assert!(view(&g, Corp, &actions).get("interchangeable").is_none());
        assert!(view(&g, Runner, &[]).get("interchangeable").is_none());
        g.manual_windows[Runner as usize] = true;
        assert!(g.interchangeable(Runner, &actions).is_empty());
        g.manual_windows[Runner as usize] = false;
        let mut g = restore(&g);
        g.apply(Action::Encounter(Order(new))).unwrap();
        g.apply(Action::Encounter(BypassPower)).unwrap();
        assert_eq!([g.rig[0].power, g.rig[2].power], [2, 1]);
    }

    #[test]
    fn a_temporary_or_differently_charged_copy_separates_the_whole_title() {
        for temporary in [false, true] {
            let mut g = table();
            g.manual_windows = [false; 2];
            for _ in 0..3 {
                install(&mut g, "malandragem");
            }
            install(&mut g, "palisade");
            for p in &mut g.rig {
                p.power = 2;
            }
            if temporary {
                g.runner_state
                    .return_programs
                    .push((g.runner.identity.uid, g.rig[2].uid));
            } else {
                g.rig[2].power = 1;
            }
            advance(&mut g, "hq");
            let menu = g.actions();
            assert_eq!(
                menu.iter()
                    .filter(|a| matches!(a, Action::Encounter(Order(_))))
                    .count(),
                3
            );
            assert!(g.interchangeable(Runner, &menu).is_empty());
            let skip = menu
                .into_iter()
                .find(|a| matches!(a, Action::Encounter(run::Choice::SkipBypasses(_))))
                .unwrap();
            g.apply(skip).unwrap();
            assert_eq!(g.run.as_ref().unwrap().phase, run::Window::EncounterIce);
        }
    }

    #[test]
    fn equivalent_run_reactions_skip_only_the_order_and_keep_independent_consent() {
        for (manual, different) in [(false, false), (false, true), (true, false)] {
            let mut g = table();
            g.manual_windows = [manual; 2];
            let first = install(&mut g, "conduit");
            let second = install(&mut g, "conduit");
            g.rig[1].virus = i16::from(different);
            advance(&mut g, "rd");
            if g.actions().contains(&Action::Encounter(run::Choice::Leave)) {
                g.apply(Action::Encounter(run::Choice::Leave)).unwrap();
            }
            if different || manual {
                let choices = g.actions();
                for uid in [first, second] {
                    assert!(
                        choices.contains(&Action::Encounter(Order(uid))),
                        "{choices:?}"
                    );
                }
                continue;
            }
            assert_eq!(g.prompt.unwrap().source, first);
            g = restore(&g);
            g.apply(Action::Answer(true)).unwrap();
            assert_eq!(g.piece(first).unwrap().virus, 1);
            assert_eq!(g.prompt.unwrap().source, second);
            g = restore(&g);
            g.apply(Action::Answer(false)).unwrap();
            assert_eq!(g.piece(second).unwrap().virus, 0);
            assert!(g.run.is_none());
        }
    }

    #[test]
    fn archives_interchangeable_hosts_distinguish_loaded_copies_and_one_joint_decline() {
        for (name, loaded) in [
            ("cupellation", false),
            ("heliamphora", false),
            ("heliamphora", true),
        ] {
            let mut g = table();
            g.manual_windows = [false; 2];
            let first = install(&mut g, name);
            let second = install(&mut g, name);
            if loaded {
                let mut held = g.corp.deck.pop().unwrap();
                held.host = Some(first);
                held.faceup = true;
                g.hosted.push(held);
            }
            let mut card = g.corp.deck.pop().unwrap();
            card.faceup = true;
            let target = card.uid;
            g.corp.discard.push(card);
            advance(&mut g, "archives");
            if g.actions().contains(&Action::Encounter(Archives(target))) {
                g.apply(Action::Encounter(Archives(target))).unwrap();
            }
            let menu = g.actions();
            let host = if name == "cupellation" {
                assert_eq!(g.interchangeable(Runner, &menu), vec![vec![first, second]]);
                g.apply(Action::Encounter(HostAccess {
                    uid: second,
                    cost: 1,
                }))
                .unwrap();
                second
            } else {
                if loaded {
                    assert!(g.interchangeable(Runner, &menu).is_empty());
                    g.apply(Action::Runner(runner::Choice::Order(second)))
                        .unwrap();
                    assert_eq!(
                        view(&g, Runner, &g.actions())["actions"][1]["answer"],
                        false
                    );
                } else {
                    assert_eq!(g.archives_tool_prompt(), Some((first, target)));
                    assert_eq!(view(&g, Runner, &menu)["actions"][1]["mode"], "skip-card");
                    let mut declined = restore(&g);
                    let no = menu
                        .iter()
                        .position(|a| a == &Action::Answer(false))
                        .unwrap();
                    let offers = declined.observe(Runner, &menu).unwrap().offers;
                    assert_eq!(
                        offers[no].decline_scope(),
                        Some(crate::terms::DeclineScope::Card)
                    );
                    assert_eq!(offers[no].mode.as_deref(), Some("skip-card"));
                    declined.apply(Action::Answer(false)).unwrap();
                    assert!(declined.archives_tool_prompt().is_none());
                }
                g.apply(Action::Answer(true)).unwrap();
                if loaded { second } else { first }
            };
            assert!(
                g.hosted
                    .iter()
                    .any(|p| p.host == Some(host) && p.uid == target)
            );
        }
    }
}
