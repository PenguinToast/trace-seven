//! Archive replacements happen before disclosure and do not count as
//! accesses. An agenda host acts later, on an actual access in any zone.
use super::{Choice, Window, breach, current};
use crate::installation::CardBinding;
use crate::{Effect, Event, Game, Kind, Result, Side, Uid, runner};

/// Older readers count physical IDs. Expiring installation-bound entries
/// on departure keeps that representation lossless across a rolling update.
pub(super) fn save_uses<S: serde::Serializer>(
    uses: &[CardBinding],
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    serializer.collect_seq(uses.iter().copied().map(CardBinding::uid))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Replacement {
    Host,
    Remove(std::num::NonZeroU8),
}

impl Replacement {
    pub(super) fn remaining(self) -> u8 {
        match self {
            Self::Host => 1,
            Self::Remove(n) => n.get(),
        }
    }

    /// An order previews the same next use as the ordinary rules. The
    /// original installation owns the allowance throughout this breach.
    pub(super) fn after(self, uses: usize) -> Option<Self> {
        match self {
            Self::Host => (uses == 0).then_some(self),
            Self::Remove(n) => n
                .get()
                .checked_sub(u8::try_from(uses).ok()?)
                .and_then(std::num::NonZeroU8::new)
                .map(Self::Remove),
        }
    }
}

impl Game {
    pub(super) fn archive_replacements(
        &self,
        target: Uid,
    ) -> impl Iterator<Item = (&crate::Piece, Replacement)> + '_ {
        let breach = self.run.as_ref().filter(|r| {
            !r.breach.single_access
                && !r.visited(target, breach::Area::Discard)
                && r.breach_server() == "archives"
                && self.corp.discard.iter().any(|p| p.uid == target)
        });
        runner::active(self).filter_map(move |source| {
            let run = breach?;
            if !self.matches_trigger(source, Event::BeforeArchivesAccess)
                || self.source_disabled(source)
                || self.declined_in_archives(source.uid, target)
            {
                return None;
            }
            let replacement = trace7_cards::effects_on(
                source.id,
                Event::BeforeArchivesAccess,
                Some(target),
                None,
            )
            .find_map(|effect| match effect {
                Effect::OfferArchiveHost { .. } => Some(Replacement::Host),
                Effect::OfferArchiveRemoval { limit, .. } => {
                    std::num::NonZeroU8::new(limit).map(Replacement::Remove)
                }
                _ => None,
            })?;
            let owner = CardBinding::from(source.installation_id());
            let uses = run
                .breach
                .archive_uses
                .iter()
                .filter(|&&u| u == owner)
                .count();
            Some((source, replacement.after(uses)?))
        })
    }

    pub fn before_archives_access(&self, target: Uid) -> impl Iterator<Item = Uid> + '_ {
        self.archive_replacements(target)
            .map(|(source, _)| source.uid)
            .chain(super::instructions::matching_offer(self, target))
    }

    pub(crate) fn agenda_hosts(&self, target: Uid) -> impl Iterator<Item = Uid> + '_ {
        let agenda = self
            .piece(target)
            .is_some_and(|p| p.id.card().kind == Kind::Agenda);
        runner::active(self).filter_map(move |p| {
            (agenda
                && self.matches_trigger(p, Event::AgendaAccessed)
                && !self.source_disabled(p)
                && !self.declined_in_archives(p.uid, target)
                && self.held_agenda(p.uid).is_none())
            .then_some(p.uid)
        })
    }

    pub(crate) fn can_host_accessed_agenda(&self, source: Uid, target: Uid) -> bool {
        self.accessed_card() == Some(target) && self.agenda_hosts(target).any(|p| p == source)
    }

    pub fn archives_tool_prompt(&self) -> Option<(Uid, Uid)> {
        let prompt = self.prompt.as_ref()?;
        let target = match prompt.effect {
            Effect::OfferArchiveHost { target }
            | Effect::OfferArchiveRemoval { target, .. }
            | Effect::OfferAgendaHost { target } => target,
            _ => return None,
        };
        Some((prompt.source, target))
    }

    pub(crate) fn replace_archive(&mut self, source: Uid, target: Uid) -> Result<()> {
        let (tool, action) = self
            .archive_replacements(target)
            .find(|(p, _)| p.uid == source)
            .ok_or("Archive replacement no longer available")?;
        let owner = tool.installation_id();
        match action {
            Replacement::Host => self.host_corp(target, source)?,
            Replacement::Remove(_) => {
                let p = self.detach(target)?;
                self.corp.removed.push(p);
            }
        }
        current(self)?.breach.archive_uses.push(owner.into());
        Ok(())
    }

    pub(crate) fn host_accessed_agenda(&mut self, source: Uid, target: Uid) -> Result<()> {
        if !self.can_host_accessed_agenda(source, target) {
            return Err("The agenda cannot be hosted");
        }
        // Hosting ends the access without a steal or trash. Capture its
        // original location before detaching the copy.
        let agenda = self.piece(target).ok_or("Missing accessed agenda")?.into();
        let tool = self.piece(source).ok_or("Missing agenda host")?.id;
        breach::prior::begin(self, agenda, Some(tool), 0);
        crate::runner::access_left(self, target)?;
        self.host_corp(target, source)?;
        breach::prior::hosted(self, target);
        // The set-aside continuation closes a moved access itself.
        if self.runner_state.aside.is_some() {
            Ok(())
        } else {
            breach::finish_access(self, target)
        }
    }

    pub(crate) fn held_agenda(&self, source: Uid) -> Option<Uid> {
        self.held_cards(source)
            .find(|p| p.id.card().kind == Kind::Agenda)
            .map(|p| p.uid)
    }

    pub(crate) fn collect_held_agenda(&mut self, source: Uid) -> Result<()> {
        let target = self.held_agenda(source).ok_or("Missing hosted agenda")?;
        let mut piece = self.take(target)?;
        piece.host = None;
        self.add_to_score_area(piece, Side::Runner, false)
    }
}

pub(crate) fn resume(g: &mut Game, target: Uid) -> Result<()> {
    if !super::active(g)?.visited(target, breach::Area::Discard)
        && g.corp.discard.iter().any(|p| p.uid == target)
    {
        return breach::enter_slot(g, Choice::Archives(target), target);
    }
    current(g)?.open(Window::Breach);
    Ok(())
}

#[cfg(test)]
mod tests {
    mod privacy;
    use super::*;
    use crate::{
        Action, id,
        test_support::{install, restore, table},
    };

    #[test]
    fn hosting_precedes_access_and_one_copy_replaces_only_one_slot_per_breach() {
        let mut game = table();
        let host = install(&mut game, "heliamphora");
        game.corp.discard = game.corp.deck.drain(..2).collect();
        for card in &mut game.corp.discard {
            card.id = id("offworld_office").unwrap();
        }
        let target = game.corp.discard[0].uid;
        game.apply(Action::Run("archives".into())).unwrap();
        for _ in 0..15 {
            if game
                .actions()
                .contains(&Action::Encounter(Choice::Archives(target)))
            {
                break;
            }
            game.apply(Action::Continue).unwrap();
        }
        game.apply(Action::Encounter(Choice::Archives(target)))
            .unwrap();
        assert_eq!(game.archives_tool_prompt(), Some((host, target)));
        let mut decline = restore(&game);
        decline.apply(Action::Answer(false)).unwrap();
        assert_eq!(decline.actions(), [Action::Encounter(Choice::Steal)]);
        assert!(decline.hosted.is_empty());

        let last = game.corp.discard[1].uid;
        let pick = Action::Encounter(Choice::Archives(last));
        let mut quick = restore(&game);
        crate::run::configure(&mut quick, [true, false]);
        quick.apply(Action::Answer(true)).unwrap();
        assert!(quick.archives_order());
        assert_eq!(quick.actions(), std::slice::from_ref(&pick));
        // The last physical slot remains legal in either mode. Manual
        // proceeds directly to the steal, while Quick keeps its controls.
        let mut manual = restore(&quick);
        crate::run::configure(&mut manual, [true; 2]);
        assert_eq!(manual.legal_actions(), quick.legal_actions());
        assert_eq!(manual.legal_actions(), std::slice::from_ref(&pick));
        quick.apply(pick).unwrap();
        game.apply(Action::Answer(true)).unwrap();
        for accept in [&game, &quick] {
            assert_eq!(accept.hosted[0].uid, target);
            assert_eq!(accept.hosted[0].host, Some(host));
            assert_eq!(accept.accessed_card(), Some(last));
            assert_eq!(accept.actions(), [Action::Encounter(Choice::Steal)]);
            assert_eq!(accept.run.as_ref().unwrap().breach.index, 1);
            assert!(accept.before_archives_access(last).next().is_none());
        }
    }

    #[test]
    fn archives_shortcuts_follow_current_preferences_on_every_pool_after_restore() {
        for (version, manual) in [(5, false), (6, false), (7, false), (10, true), (10, false)] {
            let mut g = table();
            g.pool_version = version;
            crate::run::configure(&mut g, [false, manual]);
            let tool = install(&mut g, "archives_interface");
            g.corp.discard = g.corp.deck.drain(..3).collect();
            for card in &mut g.corp.discard {
                card.id = id("hedge_fund").unwrap();
                card.faceup = true;
            }
            let cards: Vec<_> = g.corp.discard.iter().map(|p| p.uid).collect();
            let skip = Action::Encounter(Choice::SkipFaceup(tool));
            g.apply(Action::Run("archives".into())).unwrap();
            let mut answers = Vec::new();
            let mut picks = Vec::new();
            let mut checked = false;
            for _ in 0..30 {
                if g.run.is_none() {
                    break;
                }
                let menu = g.actions();
                if manual {
                    assert!(!menu.contains(&skip));
                }
                if let Some((source, target)) = g.archives_tool_prompt() {
                    assert_eq!(source, tool);
                    assert!(!answers.contains(&target));
                    answers.push(target);
                    g.apply(Action::Answer(false)).unwrap();
                } else if let Some(Action::Encounter(Choice::Archives(uid))) = menu
                    .iter()
                    .find(|a| matches!(a, Action::Encounter(Choice::Archives(_))))
                {
                    if !checked {
                        g = restore(&g);
                        g.begin_recording();
                        assert_eq!(menu.contains(&skip), !manual);
                        assert!(!g.legal_actions().contains(&skip));
                        assert_eq!(g.archives_order(), !manual);
                        for uid in &cards {
                            assert_eq!(g.archives_offer(*uid).is_some(), !manual);
                        }
                        checked = true;
                    }
                    picks.push(*uid);
                    g.apply(Action::Encounter(Choice::Archives(*uid))).unwrap();
                } else if menu.contains(&Action::Encounter(Choice::Leave)) {
                    g.apply(Action::Encounter(Choice::Leave)).unwrap();
                } else {
                    g.apply(Action::Continue).unwrap();
                }
            }
            assert!(checked && g.run.is_none());
            // The final target is unique, but the replacement is still
            // optional. Both modes must ask about every physical copy.
            assert_eq!(picks, cards[..if manual { 2 } else { 3 }]);
            assert_eq!(answers, cards);
            let accesses = g
                .activity()
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        &e.fact, crate::Occurrence::Accessed { from, .. } if from == "archives"
                    )
                })
                .count();
            assert_eq!(accesses, 3);
        }
    }

    #[test]
    fn older_archives_also_offers_the_final_pick_before_replacement_after_restore() {
        for version in [9, 10] {
            let mut g = table();
            g.pool_version = version;
            crate::run::configure(&mut g, [false; 2]);
            let tool = install(&mut g, "archives_interface");
            g.corp.discard = g.corp.deck.drain(..2).collect();
            g.corp.discard[0].id = id("offworld_office").unwrap();
            g.corp.discard[1].id = id("hedge_fund").unwrap();
            let agenda = g.corp.discard[0].uid;
            let last = g.corp.discard[1].uid;
            let pick = Action::Encounter(Choice::Archives(agenda));
            g.apply(Action::Run("archives".into())).unwrap();
            for _ in 0..15 {
                if g.actions().contains(&pick) {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            assert!(g.actions().contains(&pick));
            let mut saved = restore(&g);
            for state in [&mut g, &mut saved] {
                state.apply(pick.clone()).unwrap();
                state.apply(Action::Answer(false)).unwrap();
                state.apply(Action::Encounter(Choice::Steal)).unwrap();
                assert!(state.archives_order());
                state
                    .apply(Action::Encounter(Choice::Archives(last)))
                    .unwrap();
                assert!(!state.archives_order());
                assert_eq!(state.archives_tool_prompt(), Some((tool, last)));
                assert!(state.actions().contains(&Action::Answer(true)));
            }
            assert_eq!(saved.actions(), g.actions());
        }
    }

    #[test]
    fn the_first_agenda_pauses_for_damage_but_later_steals_have_no_such_instruction() {
        let mut g = table();
        crate::run::configure(&mut g, [false; 2]);
        install(&mut g, "archives_interface");
        let watcher = install(&mut g, "phat_gioan_baotixita");
        g.piece_mut(watcher).unwrap().power = 3;
        g.corp.discard = g.corp.deck.drain(..3).collect();
        for card in &mut g.corp.discard {
            card.id = id("project_atlas").unwrap();
            card.faceup = true;
        }
        let grip = g.runner.hand.len();
        let picks: Vec<_> = g.corp.discard.iter().map(|p| p.uid).collect();
        g.apply(Action::Run("archives".into())).unwrap();
        for _ in 0..15 {
            if g.archives_order() {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        for (index, &uid) in picks[..2].iter().enumerate() {
            let offer = g.archives_offer(uid).unwrap();
            assert_eq!((offer.safe, offer.steal), (index == 1, index == 1));
            g.apply(Action::Encounter(Choice::Archives(uid))).unwrap();
            g.apply(Action::Answer(false)).unwrap();
            g.apply(Action::Encounter(Choice::Steal)).unwrap();
            if index == 0 {
                assert_eq!(g.side, Side::Corp);
                g = restore(&g);
                g.apply(Action::CorpChoice(
                    crate::corp_extra::orders::Choice::Amount(2),
                ))
                .unwrap();
            }
            assert_eq!(g.side, Side::Runner);
            assert_eq!(g.runner.scored[index].uid, uid);
            assert_eq!(g.runner.hand.len(), grip - 3);
            assert_eq!(g.piece(watcher).unwrap().power, 1);
        }
    }

    #[test]
    fn removal_is_limited_per_printed_copy_and_precedes_disclosure() {
        for (print, limit) in [("archives_interface", 1), ("reboot_archives_interface", 3)] {
            let mut g = table();
            let hardware = install(&mut g, print);
            g.corp.discard = g.corp.deck.drain(..4).collect();
            for p in &mut g.corp.discard {
                p.id = id("offworld_office").unwrap();
            }
            g.apply(Action::Run("archives".into())).unwrap();
            for _ in 0..15 {
                if g.actions()
                    .iter()
                    .any(|a| matches!(a, Action::Encounter(Choice::Archives(_))))
                {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            for _ in 0..limit {
                let uid = g.corp.discard[1].uid;
                g.apply(Action::Encounter(Choice::Archives(uid))).unwrap();
                assert_eq!(g.archives_tool_prompt(), Some((hardware, uid)));
                g = restore(&g);
                g.apply(Action::Answer(true)).unwrap();
                assert_eq!(g.corp.removed.last().unwrap().uid, uid);
            }
            let remaining = g.corp.discard[0].uid;
            assert!(g.before_archives_access(remaining).next().is_none());
            assert!(
                !g.run
                    .as_ref()
                    .unwrap()
                    .breach
                    .visited
                    .iter()
                    .any(|(uid, _)| g.corp.removed.iter().any(|p| p.uid == *uid))
            );
            assert_eq!(g.corp.removed.len(), limit);
            assert!(!g.this_turn.stole);
        }
    }

    #[test]
    fn a_condition_does_not_fill_or_leave_with_the_critics_agenda() {
        let mut g = table();
        let host = install(&mut g, "film_critic");
        let mut op = g.corp.deck.pop().unwrap();
        op.id = id("mca_informant").unwrap();
        let condition = op.uid;
        g.attach_condition(op, host).unwrap();
        for card in &mut g.corp.deck[..2] {
            card.id = id("offworld_office").unwrap();
        }
        let agenda = g.corp.deck[0].uid;
        let other = g.corp.deck[1].uid;
        g.apply(Action::Run("rd".into())).unwrap();
        for _ in 0..15 {
            if g.archives_tool_prompt().is_some()
                || g.actions().contains(&Action::Encounter(Choice::Steal))
            {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.archives_tool_prompt(), Some((host, agenda)));
        let mut decline = restore(&g);
        decline.apply(Action::Answer(false)).unwrap();
        assert_eq!(decline.actions(), [Action::Encounter(Choice::Steal)]);
        g.apply(Action::Answer(true)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.held_agenda(host), Some(agenda));
        assert!(g.agenda_hosts(other).next().is_none());
        let collect = Action::Ability {
            uid: host,
            index: 0,
        };
        for _ in 0..15 {
            if g.actions().contains(&collect) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let clicks = g.runner.clicks;
        g.apply(collect).unwrap();
        assert_eq!(g.runner.clicks, clicks - 2);
        assert_eq!(g.runner.scored[0].uid, agenda);
        assert_eq!(g.agenda_hosts(other).collect::<Vec<_>>(), [host]);
        assert_eq!(g.hosted.len(), 1);
        assert_eq!(g.hosted[0].uid, condition);
        assert!(g.hosted[0].is_condition());
    }

    #[test]
    fn a_held_agenda_is_collected_only_as_a_two_click_action_without_stealing() {
        let mut g = table();
        let resource = install(&mut g, "film_critic");
        let collect = Action::Ability {
            uid: resource,
            index: 0,
        };
        assert!(!g.actions().contains(&collect));
        let target = g.corp.deck[0].uid;
        g.corp.deck[0].id = id("offworld_office").unwrap();
        g.apply(Action::Run("rd".into())).unwrap();
        for _ in 0..15 {
            if g.archives_tool_prompt().is_some() {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.archives_tool_prompt(), Some((resource, target)));
        let mut decline = restore(&g);
        decline.apply(Action::Answer(false)).unwrap();
        assert_eq!(decline.actions(), [Action::Encounter(Choice::Steal)]);

        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.held_agenda(resource), Some(target));
        assert_eq!(g.runner.points, 0);
        g = restore(&g);
        for _ in 0..15 {
            if g.actions().contains(&collect) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let clicks = g.runner.clicks;
        g.apply(collect).unwrap();
        assert_eq!(g.runner.clicks, clicks - 2);
        assert_eq!(g.runner.scored[0].uid, target);
        assert_eq!(g.runner.scored[0].host, None);
        assert_eq!(g.runner.points, 2);
        assert!(g.hosted.is_empty());
        assert_eq!(g.this_turn.stolen_points, 0);
        assert!(!g.this_turn.stole);
    }

    #[test]
    fn an_archives_event_keeps_its_spent_replacement_when_a_tool_is_reinstalled() {
        let mut game = table();
        let first = install(&mut game, "ice_wall");
        install(&mut game, "ice_wall");
        let event = game.runner.hand[0].uid;
        game.runner.hand[0].id = id("immolation_script").unwrap();
        game.corp.discard = game.corp.deck.drain(..3).collect();
        for (p, name) in
            game.corp
                .discard
                .iter_mut()
                .zip(["ice_wall", "ice_wall", "offworld_office"])
        {
            p.id = id(name).unwrap();
            p.faceup = true;
        }
        let target = game.corp.discard[0].uid;
        let next = game.corp.discard[1].uid;
        let play = game
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == event))
            .unwrap();
        game.apply(play).unwrap();
        let pick = Action::Encounter(Choice::Archives(target));
        for _ in 0..15 {
            if game.actions().contains(&pick) {
                break;
            }
            game.apply(Action::Continue).unwrap();
        }
        assert_eq!(
            game.before_archives_access(next).collect::<Vec<_>>(),
            [event]
        );
        game.apply(pick).unwrap();
        game.apply(Action::Select(first)).unwrap();
        assert!(game.corp.discard.iter().any(|p| p.uid == first));
        let tool = install(&mut game, "archives_interface");
        for mut g in [restore(&game), game] {
            g.return_to_hand(tool).unwrap();
            let mut piece = g.take(tool).unwrap();
            piece.faceup = true;
            g.rig.push(piece);
            assert_eq!(
                restore(&g).before_archives_access(next).collect::<Vec<_>>(),
                [tool]
            );
        }
    }

    #[test]
    fn an_archives_allowance_survives_rehosting_but_not_a_new_installation() {
        for print in ["heliamphora", "archives_interface"] {
            let mut g = table();
            crate::run::configure(&mut g, [false; 2]);
            let tool = install(&mut g, print);
            let host = install(&mut g, "leprechaun");
            g.corp.discard = g.corp.deck.drain(..4).collect();
            for card in &mut g.corp.discard {
                card.id = id("offworld_office").unwrap();
            }
            let first = g.corp.discard[0].uid;
            let next = g.corp.discard[1].uid;
            let last = g.corp.discard[2].uid;
            let pick = |uid| Action::Encounter(Choice::Archives(uid));
            g.apply(Action::Run("archives".into())).unwrap();
            for _ in 0..15 {
                if g.actions().contains(&pick(first)) {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            let original_offer = g.archives_offer(next).unwrap();
            g.apply(pick(first)).unwrap();
            g.apply(Action::Answer(true)).unwrap();
            if print == "heliamphora" {
                g.piece_mut(tool).unwrap().host = Some(host);
            }
            let old = g.piece(tool).unwrap().installation_id();
            for (legacy, mut branch) in [(true, restore(&g)), (false, g)] {
                assert!(!branch.before_archives_access(next).any(|uid| uid == tool));
                branch.return_to_hand(tool).unwrap();
                if legacy {
                    // Previous readers kept the use after departure.
                    current(&mut branch).unwrap().breach.archive_uses =
                        vec![CardBinding::Copy(tool)];
                    branch = restore(&branch);
                }
                let mut piece = branch.take(tool).unwrap();
                piece.faceup = true;
                branch.rig.push(piece);
                assert_ne!(branch.piece(tool).unwrap().installation_id(), old);
                assert!(branch.before_archives_access(next).any(|uid| uid == tool));
                let restored_offer = branch.archives_offer(next).unwrap();
                assert_eq!(restored_offer.tools[0].uid(), original_offer.tools[0].uid());
                assert_ne!(restored_offer, original_offer);
                let mut resumed = restore(&branch);
                resumed.apply(pick(next)).unwrap();
                assert_eq!(resumed.archives_tool_prompt(), Some((tool, next)));
                resumed.apply(Action::Answer(true)).unwrap();
                assert!(
                    !restore(&resumed)
                        .before_archives_access(last)
                        .any(|uid| uid == tool)
                );
            }
        }
    }

    #[test]
    fn purge_trashes_distinct_random_hq_cards_facedown_then_loses_the_host() {
        let mut g = table();
        let host = install(&mut g, "heliamphora");
        g.corp.hand.truncate(2);
        g.purge().unwrap();
        g.settle().unwrap();
        assert!(g.corp.hand.is_empty());
        assert_eq!(g.corp.discard.len(), 2);
        assert!(g.corp.discard.iter().all(|p| !p.faceup));
        assert!(g.runner.discard.iter().any(|p| p.uid == host));
    }
}
