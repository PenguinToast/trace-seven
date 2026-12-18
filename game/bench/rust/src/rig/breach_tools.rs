//! Runner-triggered choices before a breach. Keep the selected physical
//! copies in their original zones until a player commits the action.
use super::*;

#[derive(Clone, Debug)]
pub(super) enum Prompt {
    Swap {
        slot: usize,
        first: Option<crate::servers::Site>,
    },
    Archives {
        host: usize,
        index: usize,
        remaining: Vec<usize>,
    },
    ArchivesOrder {
        index: Option<usize>,
        slots: Vec<usize>,
    },
    Order(Vec<usize>),
    Reorder {
        slot: usize,
        remaining: Vec<usize>,
    },
    Arrange {
        id: CardId,
        slot: Option<usize>,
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
        if matches!(self, Self::Archives { .. } | Self::ArchivesOrder { .. }) {
            "breach"
        } else {
            "success"
        }
    }

    fn slot(&self) -> Option<usize> {
        match self {
            Self::Archives { host, .. } => Some(*host),
            Self::Order(_) | Self::ArchivesOrder { .. } => None,
            Self::Reorder { slot, .. } | Self::Trade(slot) | Self::Swap { slot, .. } => Some(*slot),
            Self::Arrange { slot, .. } | Self::Search { slot, .. } => *slot,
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
            Self::Order(slots) | Self::ArchivesOrder { slots, .. } => {
                let trigger = if matches!(self, Self::Order(_)) {
                    "replaceBreach"
                } else {
                    "beforeArchivesAccess"
                };
                out.extend(slots.iter().map(|&i| Action {
                    id: Some(g.rig.pieces[i].id),
                    rig: Some(i),
                    purpose: Some("order"),
                    trigger: Some(trigger),
                    ..choice
                }));
            }
            Self::Archives { .. } | Self::Reorder { .. } => {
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
                // Search order is alphabetical by print. stack_slot is private
                // and is never a feature, including for duplicate prints.
                out.sort_by_key(|a| a.id);
                if !out.is_empty() {
                    out.push(Action {
                        mode: Some("decline"),
                        purpose: Some("install"),
                        ..choice
                    });
                }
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
            Self::ArchivesOrder { index, mut slots } => {
                let host = a.rig.unwrap();
                slots.retain(|&i| i != host);
                if let Some(index) = index {
                    Self::Archives {
                        host,
                        index,
                        remaining: slots,
                    }
                    .open(g);
                    return Ok(());
                }
                offer_archives(g, None, slots)
            }
            Self::Archives {
                host,
                index,
                remaining,
            } => {
                if a.answer != Some(true) {
                    return offer_archives(g, Some(index), remaining);
                }
                let r = g.run.as_mut().unwrap();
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
                r.helia_used.push(host);
                // A replaced card never became an access. Neither the index
                // nor first-access effects advance when this happens.
                r.total = r.total.saturating_sub(1);
                offer_archives(g, None, remaining)
            }
            Self::Order(mut remaining) => {
                let slot = a.rig.unwrap();
                remaining.retain(|&i| i != slot);
                Self::Reorder { slot, remaining }.open(g);
                Ok(())
            }
            Self::Reorder { slot, remaining } => {
                if a.answer != Some(true) {
                    return offer_cataloguers(g, remaining);
                }
                let id = g.rig.pieces[slot].id;
                let slot = deplete(g, slot)?;
                if g.deal.corp.deck.len() > 1 {
                    Self::Arrange {
                        id,
                        slot,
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
                slot,
                mut chosen,
            } => {
                chosen.push(a.deck_position.unwrap() - 1);
                let count = g.deal.corp.deck.len().min(4);
                if chosen.len() + 1 < count {
                    Self::Arrange { id, slot, chosen }.open(g);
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
                if g.rig.nested.child(i).is_some() || g.rig.nested.child(slot).is_some() {
                    return Err("Unsupported World Tree simultaneous hosted trash");
                }
                let source = &g.rig.pieces[slot];
                let search = TreeSearch {
                    instance: source.instance,
                    id: source.id,
                    kind: card(g.rig.pieces[i].id).kind,
                };
                trash_source(g, i);
                if g.rig.memory() > g.rig.max_memory() {
                    g.rig.tree_install = true;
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
                if matches!(
                    card(id).id.as_str(),
                    "boomerang"
                        | "read_write_share"
                        | "borrowed_goods"
                        | "valentina_ferreira_carvalho"
                ) {
                    return Err("Unsupported nested World Tree install prompt");
                }
                g.rig.tree_install = true;
                g.phase = Phase::Trigger;
                begin_install(g, id, None, 3)
            }
        }
    }
}

// Memory enforcement can move the source or trash World Tree itself.
// The matched ability still searches for the original target's type.
#[derive(Debug, Clone, Copy)]
pub(super) struct TreeSearch {
    instance: u32,
    id: CardId,
    kind: Kind,
}

impl TreeSearch {
    pub(super) fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        let prompt = Prompt::Search {
            id: self.id,
            slot: g
                .rig
                .pieces
                .iter()
                .position(|p| p.instance == self.instance),
            kind: self.kind,
        };
        let mut options = vec![];
        prompt.choices(g, &mut options);
        if options.is_empty() {
            crate::effects::shuffle_stack(g);
            return resume(g);
        }
        prompt.open(g);
        Ok(())
    }
}

pub(super) fn resume(g: &mut Game) -> Result<(), &'static str> {
    g.rig.tree_install = false;
    g.phase = Phase::Trigger;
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
    let slots: Vec<_> = g
        .rig
        .pieces
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            (card(p.id).id == "heliamphora" && !r.helia_used.contains(&i)).then_some(i)
        })
        .collect();
    if slots.is_empty() {
        return Ok(false);
    }
    if r.flagship.is_some() {
        return Err("Unsupported Heliamphora with Flagship");
    }
    offer_archives(g, Some(index), slots)?;
    Ok(true)
}

// Manual timing still orders the remaining matched copies after one hosts
// the target. Their instructions no longer apply once it leaves Archives.
fn offer_archives(
    g: &mut Game,
    index: Option<usize>,
    slots: Vec<usize>,
) -> Result<(), &'static str> {
    match (index, slots.as_slice()) {
        (Some(index), []) => return crate::run::choose_without_host(g, index),
        (Some(index), &[host]) => Prompt::Archives {
            host,
            index,
            remaining: Vec::new(),
        },
        (None, [] | [_]) => return crate::run::next(g),
        _ => Prompt::ArchivesOrder { index, slots },
    }
    .open(g);
    Ok(())
}

pub(crate) fn replace(g: &mut Game) -> Result<bool, &'static str> {
    if g.run.as_ref().unwrap().server != "rd" {
        return Ok(false);
    }
    let slots: Vec<_> = g
        .rig
        .pieces
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            (card(p.id).id == "cataloguer" && p.power.unwrap_or(0) > 0).then_some(i)
        })
        .collect();
    if slots.is_empty() {
        return Ok(false);
    }
    if g.rig
        .run_source
        .is_some_and(|j| card(g.rig.pieces[j].id).id == "stargate")
        || g.resolving
            .is_some_and(|id| matches!(card(id).id.as_str(), "khusyuk" | "pinhole_threading"))
    {
        return Err("Unsupported simultaneous Cataloguer replacement choices");
    }
    offer_cataloguers(g, slots)?;
    Ok(true)
}

// Declining consumes one physical copy's offer. Once any copy replaces the
// breach, the remaining copies are no longer eligible, even if it trashed itself.
fn offer_cataloguers(g: &mut Game, slots: Vec<usize>) -> Result<(), &'static str> {
    match slots.as_slice() {
        [] => return crate::run::after_cataloguer(g),
        &[slot] => Prompt::Reorder {
            slot,
            remaining: Vec::new(),
        },
        _ => Prompt::Order(slots),
    }
    .open(g);
    Ok(())
}

fn deplete(g: &mut Game, slot: usize) -> Result<Option<usize>, &'static str> {
    let n = g.rig.pieces[slot]
        .power
        .as_mut()
        .ok_or("Missing Cataloguer counter")?;
    *n = n.checked_sub(1).ok_or("Empty Cataloguer")?;
    if *n == 0 {
        trash_source(g, slot);
        Ok(None)
    } else {
        Ok(Some(slot))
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
        let mut decline = g.clone();
        pick(&mut decline, |a| a.answer == Some(false));
        assert_eq!(order(&decline), [0, 2]);
        pick(&mut decline, |a| a.rig == Some(2));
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
            let mut menu = vec![];
            b.actions(&mut menu);
            assert_eq!(menu.len(), 2);
            assert_eq!(menu[0].id, Some(diamond));
            b.apply(menu[0]).unwrap();
            assert_eq!(b.rig.max_memory(), 5);
            assert!(b.success && b.run.is_none() && !b.rig.tree_install);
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
        assert!(g.rig.tree_install && g.rig.nested.active());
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
            assert!(!branch.rig.tree_install && !branch.rig.nested.active());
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
