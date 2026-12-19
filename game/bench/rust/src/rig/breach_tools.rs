//! Runner-triggered choices before a breach. Keep the selected physical
//! copies in their original zones until a player commits the action.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Owner {
    Installed(usize),
    Trashed(Option<usize>),
}

#[derive(Clone, Debug)]
pub(super) enum Prompt {
    Swap {
        slot: usize,
        first: Option<crate::servers::Site>,
    },
    Archives {
        host: usize,
    },
    Reorder(usize),
    Arrange {
        id: CardId,
        owner: Owner,
        chosen: Vec<usize>,
    },
    Trade(usize),
    Search {
        id: CardId,
        slot: Option<usize>,
        kind: Kind,
    },
}

impl Prompt {
    fn open(self, g: &mut Game) {
        g.rig.tool = Some(self);
        g.side = Side::Runner;
        g.phase = Phase::RigChoice;
    }

    pub(super) fn phase(&self) -> &'static str {
        if matches!(self, Self::Archives { .. }) {
            "breach"
        } else {
            "success"
        }
    }

    pub(super) fn slot(&self) -> Option<usize> {
        match self {
            Self::Archives { host, .. } => Some(*host),
            Self::Reorder(slot) | Self::Trade(slot) | Self::Swap { slot, .. } => Some(*slot),
            Self::Arrange {
                owner: Owner::Installed(i),
                ..
            } => Some(*i),
            Self::Arrange { .. } => None,
            Self::Search { slot, .. } => *slot,
        }
    }

    pub(super) fn id(&self, g: &Game) -> Option<CardId> {
        match self {
            Self::Arrange { id, .. } | Self::Search { id, .. } => Some(*id),
            _ => self.slot().map(|i| g.rig.pieces[i].id),
        }
    }

    pub(super) fn focus(&self, g: &Game) -> Value {
        if let Some(slot) = self.slot() {
            return credits::installed_focus(g, slot);
        }
        self.id(g)
            .map_or(Value::Null, |id| json!({"id":card(id).id}))
    }

    pub(super) fn choices(&self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        match self {
            Self::Swap {
                first: Some(site), ..
            } => hosts::options(g, Some(*site), out),
            Self::Swap { first: None, .. } => {
                let attacked = g.run.as_ref().unwrap().server;
                for s in g.servers.iter().filter(|s| s.id == attacked) {
                    out.extend(s.ice.iter().enumerate().map(|(i, p)| Action {
                        kind: "select",
                        site: Some((s.id, true, i)),
                        id: p.rezzed.then_some(p.id),
                        ..Default::default()
                    }));
                }
                out.push(Action {
                    mode: Some("decline"),
                    ..choice
                });
            }
            Self::Archives { .. } | Self::Reorder(_) => {
                out.extend([true, false].map(|answer| Action {
                    answer: Some(answer),
                    ..choice
                }))
            }
            Self::Arrange { chosen, .. } => {
                for (i, &id) in g.deal.corp.deck.iter().take(4).enumerate() {
                    if !chosen.contains(&i) {
                        out.push(Action {
                            id: Some(id),
                            deck_position: Some(i + 1),
                            ..choice
                        });
                    }
                }
            }
            Self::Trade(slot) => {
                for (i, p) in g.rig.pieces.iter().enumerate() {
                    if i != *slot {
                        out.push(Action {
                            kind: "select",
                            purpose: Some("trash"),
                            rig: Some(i),
                            id: Some(p.id),
                            ..Default::default()
                        });
                    }
                }
                out.push(Action {
                    mode: Some("decline"),
                    purpose: Some("trash"),
                    ..choice
                });
            }
            Self::Search { kind, .. } => {
                for (i, &id) in g.deal.runner.deck.iter().enumerate() {
                    if card(id).kind == *kind && can_install_discount(g, id, 3) {
                        out.push(Action {
                            kind: "select",
                            purpose: Some("install"),
                            id: Some(id),
                            stack_slot: Some(i),
                            credit_cost: Some((price(g, id) - 3).max(0)),
                            ..Default::default()
                        });
                    }
                }
                private_install(out);
            }
        }
    }

    pub(super) fn apply(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut legal = Vec::new();
        self.choices(g, &mut legal);
        if !legal.contains(&a) {
            return Err("Invalid breach tool selection");
        }
        match self {
            Self::Swap { slot, first } => {
                let Some(site) = a.site else {
                    return resume(g);
                };
                let Some(first) = first else {
                    Self::Swap {
                        slot,
                        first: Some(site),
                    }
                    .open(g);
                    return Ok(());
                };
                // Only committing the exchange consumes the counter and
                // turn limit. A declined trigger can be offered on a later run.
                let source = &mut g.rig.pieces[slot];
                source.used = Some(g.serial);
                source.virus = Some(
                    source
                        .virus
                        .and_then(|v| v.checked_sub(1))
                        .ok_or("Missing Cordyceps counter")?,
                );
                crate::approach::swap_ice(g, first, site);
                resume(g)
            }
            Self::Archives { host } => {
                if a.answer != Some(true) {
                    return crate::reactions::resume(g);
                }
                let r = g.run.as_mut().unwrap();
                let index = r
                    .archive_candidate
                    .take()
                    .ok_or("Missing Archives candidate")?;
                let i = r.remaining.remove(index - r.roots.len());
                if !g
                    .reactions
                    .remove_archive(&mut g.archives_public, Some(r), i)
                {
                    return Err("Unsupported facedown Heliamphora host");
                }
                g.rig.pieces[host].extra_hosts.push(g.discard[0].remove(i));
                for k in &mut r.remaining {
                    *k -= usize::from(*k > i);
                }
                r.hosted_from_archives.push(host);
                // A replaced card never became an access. Neither the index
                // nor first-access effects advance when this happens.
                r.total = r.total.saturating_sub(1);
                crate::reactions::resume(g)
            }
            Self::Reorder(slot) => {
                if a.answer != Some(true) {
                    return crate::reactions::resume(g);
                }
                replacement::commit(g)?;
                let id = g.rig.pieces[slot].id;
                let owner = deplete(g, slot)?;
                if g.deal.corp.deck.len() > 1 {
                    Self::Arrange {
                        id,
                        owner,
                        chosen: vec![],
                    }
                    .open(g);
                } else {
                    crate::run::finish(g);
                }
                Ok(())
            }
            Self::Arrange {
                id,
                owner,
                mut chosen,
            } => {
                chosen.push(a.deck_position.unwrap() - 1);
                let count = g.deal.corp.deck.len().min(4);
                if chosen.len() + 1 < count {
                    Self::Arrange { id, owner, chosen }.open(g);
                } else {
                    // The remaining unchosen copy is the final card.
                    chosen.push((0..count).find(|i| !chosen.contains(i)).unwrap());
                    let top = g.deal.corp.deck[..count].to_vec();
                    for (i, j) in chosen.into_iter().enumerate() {
                        g.deal.corp.deck[i] = top[j];
                    }
                    crate::run::finish(g);
                }
                Ok(())
            }
            Self::Trade(slot) => {
                let Some(i) = a.rig else {
                    return resume(g);
                };
                // Snapshot both before removing the host. Its installed children
                // are trashed by the game, possibly including the World Tree
                // whose ability is already resolving. Remaining listeners
                // still check their physical sources when the window resumes.
                let source = &g.rig.pieces[slot];
                let search = TreeSearch {
                    target: source.target(),
                    id: source.id,
                    kind: card(g.rig.pieces[i].id).kind,
                };
                trash_source(g, i);
                if g.rig.memory() > g.rig.max_memory() {
                    return nested::tree_memory(g, search);
                }
                search.resume(g)
            }
            Self::Search { .. } => {
                let picked = a.stack_slot.map(|i| g.deal.runner.deck.remove(i));
                crate::effects::shuffle_stack(g);
                let Some(id) = picked else {
                    return resume(g);
                };
                g.phase = Phase::Trigger;
                begin_install(g, id, InstallRequest::Success, 3)
            }
        }
    }
}

// Memory enforcement can move the source or trash World Tree itself.
// The matched ability still searches for the original target's type.
#[derive(Debug, Clone, Copy)]
pub(super) struct TreeSearch {
    target: RigTarget,
    id: CardId,
    kind: Kind,
}

impl TreeSearch {
    pub(super) fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        let prompt = Prompt::Search {
            id: self.id,
            slot: self.target.slot(g),
            kind: self.kind,
        };
        prompt.open(g);
        Ok(())
    }
}

pub(super) fn resume(g: &mut Game) -> Result<(), &'static str> {
    if !crate::reactions::current(g, "success") {
        return Err("Missing successful run window");
    }
    resume_triggers(g)
}

pub(super) fn world_tree(g: &mut Game, slot: usize) {
    if g.rig.pieces.len() > 1 {
        Prompt::Trade(slot).open(g);
    }
}

pub(super) fn cordyceps(g: &mut Game, slot: usize) {
    if g.rig.pieces[slot].virus.unwrap_or(0) > 0 {
        Prompt::Swap { slot, first: None }.open(g);
    }
}

pub(crate) fn host(g: &mut Game, index: usize) -> Result<bool, &'static str> {
    let r = g.run.as_ref().unwrap();
    if r.access_server() != "archives" || index < r.roots.len() {
        return Ok(false);
    }
    use crate::reactions::{self, BeforeArchivesAccess, Source, Window, triggers};
    let mut w = Window::new("beforeArchivesAccess", Phase::SelectAccess, |g| {
        if let Some(index) = g.run.as_mut().unwrap().archive_candidate.take() {
            crate::run::choose_without_host(g, index)
        } else {
            crate::run::next(g)
        }
    });
    for (i, p) in g.rig.active(g.serial) {
        if triggers(p.id).before_archives == Some(BeforeArchivesAccess::Heliamphora)
            && !r.hosted_from_archives.contains(&i)
        {
            w.push(Source::rig(g, i)?, "beforeArchivesAccess", |g, _| {
                // Remaining matched copies still resolve if an earlier copy
                // hosted the target, but cannot host the card now in its slot.
                if g.run.as_ref().unwrap().archive_candidate.is_none() {
                    return reactions::resume(g);
                }
                let host = reactions::running_rig(g).ok_or("Missing Heliamphora")?;
                Prompt::Archives { host }.open(g);
                Ok(())
            });
        }
    }
    if w.is_empty() {
        return Ok(false);
    }
    g.run.as_mut().unwrap().archive_candidate = Some(index);
    w.start(g)?;
    Ok(true)
}

pub(super) fn reorder(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    Prompt::Reorder(slot).open(g);
    Ok(())
}

fn deplete(g: &mut Game, slot: usize) -> Result<Owner, &'static str> {
    let n = g.rig.pieces[slot]
        .power
        .as_mut()
        .ok_or("Missing Cataloguer counter")?;
    *n = n.checked_sub(1).ok_or("Empty Cataloguer")?;
    if *n == 0 {
        Ok(Owner::Trashed(trash_for_prompt(g, slot)))
    } else {
        Ok(Owner::Installed(slot))
    }
}

pub(super) fn standalone(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if g.run.is_some() || g.rig.successful_centrals & RD == 0 {
        return Err("Invalid Cataloguer breach");
    }
    deplete(g, slot)?;
    g.clicks[RUNNER] -= 1;
    crate::run::standalone_rd(g)
}

/// Purging removes two distinct cards from HQ, in sample order, before
/// uninstalling the program and returning its faceup hosts to Archives.
pub(super) fn purge_heliamphora(g: &mut Game) -> Result<(), &'static str> {
    let mut slots = Vec::with_capacity(2);
    for i in 0..g.deal.corp.hand.len().min(2) {
        let n = g.deal.corp.hand.len() - i;
        if let Some(trace) = &mut g.samples {
            trace.push(n);
        }
        let chosen = g.deal.chance.random(n);
        // The second sample indexes a shrinking hand, but trash receives
        // both original addresses and moves them as one instruction.
        slots.push(chosen + usize::from(slots.first().is_some_and(|&s| s <= chosen)));
    }
    crate::reactions::hq::trash(g, &slots, false, |g| {
        if let Some(i) = crate::reactions::running_rig(g) {
            trash_source(g, i);
        }
        crate::reactions::resume(g)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tensor::focus::Source as Focus;
    use crate::{catalog::id, menu::test_game};

    fn pick(g: &mut Game, p: impl Fn(&Action) -> bool) {
        let mut rows = vec![];
        g.actions(&mut rows);
        let a = *rows
            .iter()
            .find(|a| p(a))
            .unwrap_or_else(|| panic!("Missing action at {:?}", g.phase));
        g.apply(a).unwrap();
    }

    fn pass(g: &mut Game) {
        pick(g, |a| a.kind == "continue");
    }

    fn play(g: &mut Game) {
        pick(g, |a| a.kind == "play" && a.hand == Some(0));
        if g.phase == Phase::Program {
            pick(g, |a| a.mode == Some("decline"));
        }
        for _ in 0..2 {
            pass(g);
        }
        assert_eq!(g.phase, Phase::Action);
    }

    fn run(g: &mut Game, server: &str) {
        pick(g, |a| a.kind == "run" && a.server == Some(server));
        for _ in 0..7 {
            pass(g);
        }
    }

    #[test]
    fn cordyceps_only_spends_on_an_exchange_and_conceals_unrezzed_targets() {
        let mut g = test_game(Side::Runner, &["cordyceps"], 4, 10);
        play(&mut g);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        for (i, name) in ["palisade", "whitespace"].into_iter().enumerate() {
            g.servers.sites[i].ice.push(crate::servers::Installed {
                id: id(name).unwrap(),
                instance: i as u32 + 1,
                faceup_agenda: false,
                rezzed: false,
                advancement: 0,
                credit: 0,
                power: 0,
                extra: Default::default(),
                serial: 1,
                seen: false,
            });
        }
        let success = |g: &mut Game| {
            g.phase = Phase::ApproachServer;
            g.run = Some(Default::default());
            g.run.as_mut().unwrap().server = "hq";
            crate::run::breach(g).unwrap();
        };
        success(&mut g);
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].site, rows[0].id), (Some(("hq", true, 0)), None));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.rig.pieces[0].virus, Some(2));
        success(&mut g);
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        pick(&mut g, |a| {
            a.site == Some(("rd", true, 0)) && a.id.is_none()
        });
        assert_eq!(g.servers.sites[0].ice[0].instance, 2);
        assert_eq!(g.servers.sites[1].ice[0].instance, 1);
        assert_eq!(g.rig.pieces[0].virus, Some(1));
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        assert!(!g.rig.limit_used(&g.rig.pieces[0], g.serial + 1));
        success(&mut g);
        assert_eq!(g.phase, Phase::Access);
    }

    #[test]
    fn only_hosting_the_limiting_flagship_reopens_pending_accesses() {
        let mut g = test_game(Side::Corp, &["flagship"; 3], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.credits[1] = 10;
        g.deal.runner.hand = ["cupellation", "docklands_pass"]
            .map(|s| id(s).unwrap())
            .into();
        play(&mut g);
        play(&mut g);
        run(&mut g, "hq");
        assert!(!g.success);
        let mut central = g.clone();
        pick(&mut central, |a| {
            a.purpose == Some("access") && a.site.is_none()
        });
        let mut copy = central.clone();
        // Both hidden cards have the same print as the exempt root.
        pick(&mut copy, |a| a.purpose == Some("host"));
        assert!(copy.run.as_ref().unwrap().root);
        pick(&mut copy, |a| a.access == Some("leave"));
        assert!(copy.run.is_none());

        pick(&mut central, |a| a.access == Some("leave"));
        assert!(central.run.as_ref().unwrap().root);
        pick(&mut g, |a| a.site == Some(("hq", false, 0)));
        for mut branch in [g, central] {
            let first = branch.run.as_ref().unwrap().index;
            assert!(!branch.run.as_ref().unwrap().counted_access(&branch));
            let mut trash = branch.clone();
            pick(&mut trash, |a| a.access == Some("trash"));
            if first == 1 {
                pick(&mut trash, |a| a.access == Some("leave"));
            }
            assert!(trash.run.is_none());

            pick(&mut branch, |a| a.purpose == Some("host"));
            for index in first + 1..=3 {
                let r = branch.run.as_ref().unwrap();
                assert!(r.counted_access(&branch));
                assert_eq!((r.index, r.total), (index, 3));
                pick(&mut branch, |a| a.access == Some("leave"));
            }
            assert!(branch.run.is_none());
            assert!(!branch.success);
        }
    }

    #[test]
    fn sds_releases_only_unvisited_cupellation_cards_back_into_the_access_menu() {
        let grid = id("mahkota_langit_grid").unwrap();
        let hedge = id("hedge_fund").unwrap();
        for (prior, root) in [(true, false), (false, true), (false, false)] {
            let mut g = test_game(Side::Runner, &["cupellation"], 4, 10);
            play(&mut g);
            if root {
                g.servers.sites[2].root.push(crate::servers::Installed {
                    id: grid,
                    instance: 1,
                    faceup_agenda: false,
                    rezzed: false,
                    advancement: 0,
                    credit: 0,
                    power: 0,
                    extra: Default::default(),
                    serial: 1,
                    seen: false,
                });
            } else {
                g.archive(grid, false);
            }
            if prior {
                run(&mut g, "archives");
                pick(&mut g, |a| a.purpose == Some("host"));
                pass(&mut g);
                pass(&mut g);
            }
            g.archive(id("sds_drone_deployment").unwrap(), false);
            g.archive(grid, false);
            g.archive(hedge, false);
            run(&mut g, "archives");
            if !prior {
                pick(&mut g, |a| {
                    if root {
                        a.site == Some(("archives", false, 0))
                    } else {
                        a.archives == Some(0)
                    }
                });
                pick(&mut g, |a| a.purpose == Some("host"));
            }
            pick(&mut g, |a| a.archives == Some(0));
            pick(&mut g, |a| a.access == Some("steal"));
            pick(&mut g, |a| a.rig == Some(0) && a.purpose == Some("trash"));
            assert_eq!(g.discard[0], [grid, hedge, grid]);
            let mut menu = vec![];
            g.actions(&mut menu);
            let count = if prior || root { 3 } else { 2 };
            assert_eq!(
                menu.iter().map(|a| a.archives).collect::<Vec<_>>(),
                (0..count).map(Some).collect::<Vec<_>>()
            );
            pick(&mut g, |a| a.archives == Some(count - 1));
            let r = g.run.as_ref().unwrap();
            assert_eq!(r.total, r.index + count - 1);
        }
    }

    #[test]
    fn identical_hosted_cards_keep_their_visit_status_through_rebasing_and_batch_removal() {
        let mut g = test_game(Side::Runner, &["cupellation"; 2], 4, 10);
        play(&mut g);
        play(&mut g);
        let hedge = id("hedge_fund").unwrap();
        g.archive(hedge, false);
        run(&mut g, "archives");
        pick(&mut g, |a| {
            a.purpose == Some("host") && a.access_rig == Some(0)
        });
        pass(&mut g);
        pass(&mut g);
        for name in ["hedge_fund", "ping", "palisade"] {
            g.archive(id(name).unwrap(), false);
        }
        run(&mut g, "archives");
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| {
            a.purpose == Some("host") && a.access_rig == Some(1)
        });

        // Trash the newly used host first in the batch. Only the older
        // host's copy (now slot 3) should be offered in Archives.
        let mut batch = g.clone();
        crate::rig::lose_programs_to_corp(&mut batch, vec![1, 0]).unwrap();
        assert_eq!(&batch.discard[0][2..], &[hedge; 2]);
        assert_eq!(batch.run.unwrap().remaining, [0, 1, 3]);

        // Remove the older one alone, then the host shifted into its slot.
        crate::rig::trash_source(&mut g, 0);
        crate::rig::trash_source(&mut g, 0);
        assert_eq!(&g.discard[0][2..], &[hedge; 2]);
        assert_eq!(g.run.unwrap().remaining, [0, 1, 2]);
    }

    #[test]
    fn archives_host_replaces_one_access_then_returns_after_two_hidden_purge_trashes() {
        let mut g = test_game(Side::Runner, &["heliamphora"], 4, 10);
        play(&mut g);
        let hedge = id("hedge_fund").unwrap();
        let ping = id("ping").unwrap();
        g.archive(hedge, false);
        g.archive(ping, true);
        let before = g.deal.corp.hand.len();
        run(&mut g, "archives");
        pick(&mut g, |a| a.archives == Some(0));
        let mut decline = g.clone();
        pick(&mut decline, |a| a.answer == Some(false));
        assert_eq!(decline.run.as_ref().unwrap().focused(&decline), Some(hedge));
        assert!(decline.rig.pieces[0].extra_hosts.is_empty());

        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.discard[0], vec![ping]);
        assert_eq!(g.rig.pieces[0].extra_hosts, vec![hedge]);
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.focused(&g)), (1, 1, Some(ping)));
        pick(&mut g, |a| a.access == Some("leave"));
        crate::rig::hosts::purge(&mut g).unwrap();
        assert_eq!(g.deal.corp.hand.len() + 2, before);
        assert_eq!(g.archives_public, vec![true, false, false, true]);
        assert_eq!(g.discard[0].last(), Some(&hedge));
        assert!(g.rig.pieces.is_empty());
    }

    #[test]
    fn archives_purge_offers_fresh_trash_but_not_the_card_just_hosted() {
        let mut g = test_game(Side::Runner, &["heliamphora"], 4, 10);
        play(&mut g);
        let hedge = id("hedge_fund").unwrap();
        // One copy carried over from an earlier breach, one hosted now,
        // and two identical copies about to move from HQ facedown.
        g.archive(hedge, true);
        run(&mut g, "archives");
        pick(&mut g, |a| a.answer == Some(true));
        pass(&mut g);
        pass(&mut g);
        g.archive(hedge, true);
        g.archive(id("mavirus").unwrap(), false);
        g.deal.corp.hand = vec![hedge; 2];
        run(&mut g, "archives");
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.rig.pieces[0].extra_hosts, [hedge; 2]);
        let mut declined = g.clone();
        pick(&mut declined, |a| a.answer == Some(false));
        pick(&mut declined, |a| a.access == Some("leave"));
        assert!(declined.run.is_none());

        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.archives_public, [true, false, false, true, true]);
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total), (1, 1));
        pick(&mut g, |a| a.access == Some("leave"));
        let mut menu = vec![];
        g.actions(&mut menu);
        let cards: Vec<_> = menu.iter().map(|a| (a.archives, a.id)).collect();
        assert_eq!(
            cards,
            [(Some(1), None), (Some(2), None), (Some(3), Some(hedge))]
        );
        pick(&mut g, |a| a.archives == Some(2));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.slot), (2, 4, Some(2)));
        assert!(!g.archives_public[2]);
    }

    #[test]
    fn purge_waits_for_the_whole_hq_trash_before_uninstalling_the_selected_copy() {
        let mut g = test_game(Side::Runner, &["heliamphora"; 2], 4, 10);
        play(&mut g);
        play(&mut g);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        g.deal.corp.hand = vec![id("vaporframe_fabricator").unwrap(); 2];
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.clicks[0] = 3;
        let first = g.rig.pieces[0].instance;
        pick(&mut g, |a| a.kind == "purge");
        pick(&mut g, |a| a.rig == Some(1));
        assert_eq!(g.rig.pieces.len(), 2);
        assert!(g.deal.corp.hand.is_empty());
        assert!(crate::reactions::current(&g, "trash"));
        pick(&mut g, |a| a.archives == Some(1));
        assert_eq!(g.servers.clone_power, 0);
        assert_eq!(g.rig.pieces[0].instance, first);
        pick(&mut g, |a| a.archives == Some(0));
        assert_eq!(g.servers.clone_power, 1);
        assert!(g.rig.pieces.is_empty());
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
        assert_eq!(g.discard[1], vec![id("heliamphora").unwrap(); 2]);
        assert!(!crate::reactions::resolving(&g, "purge"));
    }

    #[test]
    fn heliamphoras_offer_each_copy_once_per_card_and_host_once_per_breach() {
        let mut g = test_game(Side::Runner, &["heliamphora"; 3], 4, 10);
        let [hedge, ping, spin] = ["hedge_fund", "ping", "spin_doctor"].map(|s| id(s).unwrap());
        for card in [hedge, ping, spin] {
            play(&mut g);
            g.archive(card, false);
        }
        run(&mut g, "archives");
        let order = |g: &Game| {
            let mut rows = Vec::new();
            g.actions(&mut rows);
            rows.iter()
                .filter(|a| a.trigger == Some("beforeArchivesAccess"))
                .filter_map(|a| a.rig)
                .collect::<Vec<_>>()
        };
        pick(&mut g, |a| a.archives == Some(0));
        assert_eq!(order(&g), [0, 1, 2]);
        pick(&mut g, |a| a.rig == Some(1));
        assert!(matches!(focus_source(&g), Some(Focus::Rig(1))));
        let mut decline = g.clone();
        pick(&mut decline, |a| a.answer == Some(false));
        assert_eq!(order(&decline), [0, 2]);
        pick(&mut decline, |a| a.rig == Some(2));
        assert!(matches!(focus_source(&decline), Some(Focus::Rig(2))));
        for _ in 0..2 {
            pick(&mut decline, |a| a.answer == Some(false));
        }
        assert_eq!(decline.run.as_ref().unwrap().focused(&decline), Some(hedge));
        pick(&mut decline, |a| a.access == Some("leave"));
        pick(&mut decline, |a| a.archives == Some(1));
        assert_eq!(order(&decline), [0, 1, 2]);

        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.rig.pieces[1].extra_hosts, [hedge]);
        assert_eq!(order(&g), [0, 2]);
        // The two remaining triggers cannot take a card that already left
        // Archives. Both copies are still offered on the next card.
        pick(&mut g, |a| a.rig == Some(0));
        pick(&mut g, |a| a.archives == Some(0));
        assert_eq!(order(&g), [0, 2]);
        pick(&mut g, |a| a.rig == Some(2));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.rig.pieces[2].extra_hosts, [ping]);
        pick(&mut g, |a| a.answer == Some(false));
        let run = g.run.as_ref().unwrap();
        assert_eq!((run.index, run.total, run.focused(&g)), (1, 1, Some(spin)));
    }

    #[test]
    fn cataloguers_offer_each_copy_once_until_one_replaces_the_breach() {
        let mut g = test_game(Side::Runner, &["cataloguer"; 3], 4, 20);
        let [a, b] = ["hedge_fund", "ping"].map(|s| id(s).unwrap());
        g.deal.corp.deck = vec![a, b];
        for _ in 0..3 {
            play(&mut g);
        }
        run(&mut g, "rd");
        let order = |g: &Game| {
            let mut rows = Vec::new();
            g.actions(&mut rows);
            rows.iter()
                .filter(|a| a.trigger == Some("replaceBreach"))
                .filter_map(|a| a.rig)
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&g), [0, 1, 2]);
        pick(&mut g, |a| a.rig == Some(1));
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!(order(&g), [0, 2]);
        pick(&mut g, |a| a.rig == Some(2));
        let mut all_decline = g.clone();
        for _ in 0..2 {
            pick(&mut all_decline, |a| a.answer == Some(false));
        }
        assert_eq!(
            all_decline.run.as_ref().unwrap().focused(&all_decline),
            Some(a)
        );
        assert!(all_decline.rig.pieces.iter().all(|p| p.power == Some(2)));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.deck_position == Some(2));
        assert_eq!(g.deal.corp.deck, [b, a]);
        assert!(g.run.is_none());
        assert_eq!(
            g.rig
                .pieces
                .iter()
                .filter_map(|p| p.power)
                .collect::<Vec<_>>(),
            [2, 2, 1]
        );
    }

    #[test]
    fn depleted_cataloguer_keeps_its_own_heap_address_through_reordering() {
        let mut g = test_game(Side::Runner, &["cataloguer"], 4, 10);
        let tool = id("cataloguer").unwrap();
        g.discard[1].push(tool);
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 4];
        play(&mut g);
        g.rig.pieces[0].power = Some(1);
        run(&mut g, "rd");
        pick(&mut g, |a| a.answer == Some(true));
        assert!(matches!(focus_source(&g), Some(Focus::Heap(1))));
        pick(&mut g, |a| a.deck_position == Some(3));
        assert!(matches!(focus_source(&g), Some(Focus::Heap(1))));
        remove_heap(&mut g, 0);
        assert!(matches!(focus_source(&g), Some(Focus::Heap(0))));
        remove_heap(&mut g, 0);
        g.discard[1].push(tool);
        assert!(focus_source(&g).is_none());
    }

    #[test]
    fn cataloguer_tracks_duplicate_positions_and_last_counter_breaches_without_running() {
        let mut g = test_game(Side::Runner, &["cataloguer"], 4, 10);
        let [a, b, c] = ["hedge_fund", "ping", "palisade"].map(|s| id(s).unwrap());
        g.deal.corp.deck = vec![a, b, c, c, a];
        play(&mut g);
        run(&mut g, "rd");
        pick(&mut g, |x| x.answer == Some(true));
        for i in [3, 1, 4] {
            pick(&mut g, |x| x.deck_position == Some(i));
        }
        assert_eq!(g.deal.corp.deck, vec![c, a, c, b, a]);
        assert!(g.run.is_none() && g.success);
        assert_eq!(g.rig.pieces[0].power, Some(1));
        pass(&mut g);
        pass(&mut g);
        let clicks = g.clicks[1];
        pick(&mut g, |x| x.kind == "ability");
        assert_eq!(g.clicks[1], clicks - 1);
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.discard[1], vec![id("cataloguer").unwrap()]);
        let r = g.run.as_ref().unwrap();
        assert_eq!(r.access_server(), "rd");
        assert_eq!(r.focused(&g), Some(c));
        pick(&mut g, |x| x.access == Some("leave"));
        assert!(g.run.is_none());
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn world_tree_keeps_the_search_private_before_access_even_without_a_match() {
        let mut g = test_game(Side::Runner, &["telework_contract", "world_tree"], 4, 20);
        play(&mut g);
        play(&mut g);
        g.deal.runner.deck = vec![id("mayfly").unwrap(); 2];
        g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
        run(&mut g, "rd");
        g.samples = Some(vec![]);
        pick(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(0));
        let mut actions = vec![];
        g.actions(&mut actions);
        assert_eq!(choice_phase(&g), "success");
        assert_eq!(actions.len(), 1);
        assert_eq!(
            (actions[0].purpose, actions[0].mode),
            (Some("install"), Some("decline"))
        );
        assert!(g.samples.as_ref().unwrap().is_empty());
        g.apply(actions[0]).unwrap();
        assert_eq!(g.samples.as_ref().unwrap(), &[2]);
        assert_eq!(g.phase, Phase::Access);
    }

    #[test]
    fn world_tree_rebases_after_trashing_and_installs_a_matching_type_at_discount() {
        let mut g = test_game(Side::Runner, &["telework_contract", "world_tree"], 4, 20);
        play(&mut g);
        play(&mut g);
        let daily = id("daily_casts").unwrap();
        let mayfly = id("mayfly").unwrap();
        g.deal.runner.deck = vec![daily, daily, mayfly];
        run(&mut g, "archives");
        pick(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(0));
        let mut options = vec![];
        g.actions(&mut options);
        assert_eq!(options.len(), 3);
        assert_eq!(options[1].credit_cost, Some(0));
        assert_eq!(options[1].stack_slot, Some(1));
        assert!(!options.iter().any(|a| a.id == Some(mayfly)));
        let money = g.credits[1];
        g.apply(options[1]).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.credits[1], money);
        assert_eq!(g.discard[1], vec![id("telework_contract").unwrap()]);
        assert_eq!(g.deal.runner.deck.len(), 2);
        assert_eq!(g.rig.pieces[1].id, daily);
        assert_eq!(g.rig.pieces[1].credit, 8);
    }

    #[test]
    fn world_tree_waits_for_memory_even_when_its_source_is_trashed() {
        let tree = id("world_tree").unwrap();
        let diamond = id("t400_memory_diamond").unwrap();
        let mut g = test_game(Side::Runner, &["t400_memory_diamond", "world_tree"], 4, 20);
        play(&mut g);
        play(&mut g);
        for _ in 0..3 {
            crate::rig::place(&mut g, id("revolver").unwrap(), 0, None).unwrap();
        }
        g.deal.runner.deck = vec![diamond, tree];
        run(&mut g, "archives");
        pick(&mut g, |a| a.rig == Some(0) && a.purpose == Some("trash"));
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 4));
        assert_eq!(choice_phase(&g), "success");
        for slot in [0, 2] {
            let mut b = g.clone();
            pick(&mut b, |a| {
                a.rig == Some(slot) && a.purpose == Some("trash")
            });
            assert_eq!(focus_id(&b), Some(tree));
            assert_eq!(
                b.rig.tool.as_ref().unwrap().slot(),
                (slot != 0).then_some(0)
            );
            if slot == 0 {
                assert!(matches!(focus_source(&b), Some(Focus::Heap(1))));
            } else {
                assert!(matches!(focus_source(&b), Some(Focus::Rig(0))));
            }
            let mut menu = vec![];
            b.actions(&mut menu);
            assert_eq!(menu.len(), 2);
            assert_eq!(menu[0].id, Some(diamond));
            b.apply(menu[0]).unwrap();
            assert_eq!(b.rig.max_memory(), 5);
            assert!(b.success && b.run.is_none() && b.rig.installs.is_empty());
        }
    }

    #[test]
    fn world_tree_can_trash_its_own_host_before_the_next_success_listener() {
        let mut g = test_game(Side::Runner, &["leech", "muse", "world_tree"], 4, 20);
        let [muse, tree, replacement] = ["muse", "world_tree", "propeller"].map(|n| id(n).unwrap());
        play(&mut g);
        pick(&mut g, |a| a.kind == "play" && a.id == Some(muse));
        pick(&mut g, |a| a.mode == Some("decline"));
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.id == Some(tree));
        pick(&mut g, |a| a.mode == Some("decline"));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.rig.nested.child(1), Some(2));
        g.deal.runner.deck = vec![replacement, id("daily_casts").unwrap()];
        g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
        run(&mut g, "rd");
        pick(&mut g, |a| {
            a.trigger == Some("success") && a.id == Some(tree)
        });
        pick(&mut g, |a| a.purpose == Some("trash") && a.id == Some(muse));
        assert_eq!(g.discard[1], [muse, tree]);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.rig.pieces[0].virus, None);
        assert_eq!(focus_id(&g), Some(tree));
        assert_eq!(g.rig.tool.as_ref().unwrap().slot(), None);
        assert!(matches!(focus_source(&g), Some(Focus::Heap(1))));
        let mut moved = g.clone();
        assert_eq!(remove_heap(&mut moved, 0), muse);
        assert!(matches!(focus_source(&moved), Some(Focus::Heap(0))));
        moved.discard[RUNNER].push(tree);
        assert_eq!(remove_heap(&mut moved, 0), tree);
        assert!(focus_source(&moved).is_none());
        for accept in [false, true] {
            let mut branch = g.clone();
            let mut menu = Vec::new();
            branch.actions(&mut menu);
            assert_eq!(menu.len(), 2);
            pick(&mut branch, |a| a.id == accept.then_some(replacement));
            if accept {
                pick(&mut branch, |a| a.mode == Some("decline"));
                assert_eq!(branch.rig.pieces[1].id, replacement);
                assert_eq!(branch.rig.nested.parent(1), None);
            }
            assert_eq!(branch.rig.pieces[0].virus, Some(1));
            assert_eq!(branch.phase, Phase::Access);
        }
    }

    #[test]
    fn a_tag_during_a_replacement_install_precedes_the_remaining_success_listeners() {
        let mut g = test_game(Side::Runner, &["leech", "simulchip", "world_tree"], 4, 20);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        for _ in 0..3 {
            play(&mut g);
        }
        g.deal.runner.deck = vec![id("borrowed_goods").unwrap()];
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 3];
        run(&mut g, "rd");
        pick(&mut g, |a| {
            a.trigger == Some("success") && a.id == id("world_tree").ok()
        });
        pick(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(1));
        pick(&mut g, |a| a.stack_slot == Some(0));
        assert_eq!((g.tags, g.side, g.phase), (1, Side::Corp, Phase::Identity));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "success"
        );
        assert_eq!(g.rig.pieces[0].virus.unwrap_or(0), 0);
        for mode in ["gain", "draw"] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.mode == Some(mode));
            assert_eq!(branch.rig.pieces[0].virus, Some(1));
            assert_eq!(
                branch.deal.corp.deck.len(),
                if mode == "gain" { 3 } else { 1 }
            );
            assert!(branch.rig.installs.is_empty());
            assert!(!crate::reactions::resolving(&branch, "success"));
            assert_eq!((branch.side, branch.phase), (Side::Runner, Phase::Access));
        }
    }

    #[test]
    fn world_tree_finishes_muse_and_its_hosted_install_before_access() {
        let mut g = test_game(Side::Runner, &["mayfly", "world_tree"], 4, 20);
        play(&mut g);
        play(&mut g);
        let muse = id("muse").unwrap();
        let propeller = id("propeller").unwrap();
        g.deal.runner.deck = vec![muse, propeller];
        g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
        run(&mut g, "rd");
        pick(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(0));
        pick(&mut g, |a| a.id == Some(muse));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(!g.rig.installs.is_empty() && g.rig.nested.active());
        for search in [false, true] {
            let mut branch = g.clone();
            // Empty grip or install an actual program from the stack.
            pick(&mut branch, |a| a.first_option == search.then_some(true));
            if search {
                pick(&mut branch, |a| a.id == Some(propeller));
                pick(&mut branch, |a| a.mode == Some("decline"));
                assert_eq!(branch.rig.nested.child(1), Some(2));
                assert_eq!(branch.rig.pieces[2].power, Some(4));
            }
            assert!(branch.rig.installs.is_empty() && !branch.rig.nested.active());
            assert_eq!(branch.phase, Phase::Access);
            pick(&mut branch, |a| a.access == Some("leave"));
            assert!(branch.success && branch.run.is_none());
        }
    }

    #[test]
    fn rotary_tag_lets_reality_plus_replenish_hq_before_counting_accesses() {
        let mut g = test_game(Side::Runner, &["rotary"], 4, 10);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![hedge];
        g.deal.corp.deck = vec![hedge; 8];
        play(&mut g);
        run(&mut g, "hq");
        assert_eq!(g.tags, 0);
        pick(&mut g, |a| {
            a.purpose == Some("accessLimit") && a.answer == Some(true)
        });
        assert_eq!(g.tags, 1);
        pick(&mut g, |a| a.mode == Some("draw"));
        assert_eq!(g.run.as_ref().unwrap().total, 2);
        for _ in 0..2 {
            pick(&mut g, |a| a.access == Some("leave"));
        }
        assert!(g.run.is_none());
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.phase = Phase::Action;
        g.clicks[0] = 3;
        g.credits[0] = 2;
        pick(&mut g, |a| a.kind == "ability" && a.rig == Some(0));
        assert_eq!((g.clicks[0], g.credits[0]), (2, 0));
        assert_eq!(g.discard[1], vec![id("rotary").unwrap()]);
    }

    #[test]
    fn aniccam_draws_on_the_first_completed_event_only() {
        let mut g = test_game(
            Side::Runner,
            &["aniccam", "sure_gamble", "sure_gamble"],
            4,
            12,
        );
        let daily = id("daily_casts").unwrap();
        g.deal.runner.deck = vec![daily; 4];
        play(&mut g);
        play(&mut g);
        assert_eq!(g.deal.runner.deck.len(), 3);
        play(&mut g);
        assert_eq!(g.deal.runner.hand, vec![daily]);
        assert_eq!(g.discard[1], vec![id("sure_gamble").unwrap(); 2]);
    }

    #[test]
    fn fire_trashes_itself_before_damage_and_blanks_only_the_chosen_remote() {
        let mut g = test_game(Side::Corp, &["regolith_mining_license"], 3, 10);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        let fire = id("light_the_fire").unwrap();
        let spare = id("sure_gamble").unwrap();
        g.deal.runner.hand = vec![fire, spare];
        play(&mut g);
        pick(&mut g, |a| a.kind == "ability");
        assert_eq!(g.core, 1);
        assert_eq!(g.discard[1], vec![fire, spare]);
        // The toll happens after the trash and damage, before the run.
        // Another copy in the heap must not become the paid ability source.
        let mut toll = g.clone();
        toll.identities[0] = id("earth_station_sea_headquarters").unwrap();
        toll.identity.flipped = true;
        toll.discard[1].push(fire);
        pick(&mut toll, |a| a.mode == Some("remote1"));
        assert_eq!(toll.phase, Phase::Effect);
        assert_eq!(
            crate::effects::focus_source(&toll),
            Some(crate::tensor::focus::Source::Heap(0))
        );
        remove_heap(&mut toll, 0);
        assert_eq!(crate::effects::focus_source(&toll), None);
        pick(&mut g, |a| a.mode == Some("remote1"));
        assert_eq!(g.clicks[1], 2);
        assert!(crate::rig::fire::blank(&g, "remote1"));
        assert!(!crate::rig::fire::blank(&g, "hq"));
        for _ in 0..7 {
            pass(&mut g);
        }
        assert_eq!(g.discard[0], vec![id("regolith_mining_license").unwrap()]);
        assert!(g.run.is_none());
        assert!(!crate::rig::fire::blank(&g, "remote1"));
    }
}
