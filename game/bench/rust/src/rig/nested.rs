//! Runner installations issued by a paid ability, or by another installation.
//! Keep the interrupted window until every host and replacement choice resolves.
use super::*;

#[derive(Clone, Copy, Debug)]
enum AfterMemory {
    Knickknack(i16),
    Tree(breach_tools::TreeSearch),
    CorpAction,
    Effect(fn(&mut Game) -> Result<(), &'static str>),
    Encounter,
    Upkeep,
}

#[derive(Clone, Copy, Debug)]
enum Choice {
    MarkIce(usize),
    Dragon(usize, bool),
    Bling(usize),
    Knickknack(usize),
    FreeMemory(AfterMemory),
    ReturnCopy(CardId),
    Madani(usize),
    Cafe(usize),
    Brew(usize, i16),
    ChestType,
    Revealed(CardId),
    ChestPick(Kind),
    GachaInstall,
    GachaKeep,
    Share(usize, bool),
    Lilypad(usize),
    Muse(usize, Option<Zone>),
    Recover(usize),
}

#[derive(Clone, Copy, Debug)]
enum Zone {
    Stack,
    Heap,
    Grip,
}

#[derive(Default, Clone, Debug)]
pub(crate) struct State {
    resume: Option<Phase>,
    choice: Option<Choice>,
    gacha: Option<CardId>,
    pub(super) gacha_heap: Option<usize>,
    // These cards are public and set aside, not in the stack or hand.
    pub(crate) aside: Vec<CardId>,
    selected: Vec<usize>,
    // Handle duplicate copies without granting the Corp the card identities.
    held: Vec<(usize, Vec<CardId>)>,
    // Installed Muse children live in the rig in chronological order. A
    // pending child is shown on its host but cannot act before payment.
    links: Vec<(usize, usize)>,
    pub(crate) attaching: Option<usize>,
}

impl State {
    pub(super) fn active(&self) -> bool {
        self.choice.is_some()
    }
    pub(super) fn search_memory(&self) -> bool {
        matches!(self.choice, Some(Choice::FreeMemory(AfterMemory::Tree(_))))
    }
    pub(super) fn resume(&self) -> Option<Phase> {
        self.resume
    }
    pub(super) fn focus_source(&self, g: &Game) -> Option<crate::tensor::focus::Source> {
        use crate::tensor::focus::Source;
        match self.choice? {
            Choice::ReturnCopy(_) => crate::reactions::running_delayed_heap(g).map(Source::Heap),
            Choice::Revealed(_) => Some(Source::Deck),
            Choice::ChestType | Choice::ChestPick(_) | Choice::GachaInstall | Choice::GachaKeep => {
                self.gacha_heap.map(Source::Heap)
            }
            // An install can open another choice while the outer source is
            // still waiting to resume its shuffle selection.
            _ => self.focus().map(Source::Rig),
        }
    }
    pub(super) fn focus(&self) -> Option<usize> {
        match self.choice {
            Some(
                Choice::MarkIce(i)
                | Choice::Dragon(i, _)
                | Choice::Bling(i)
                | Choice::Knickknack(i)
                | Choice::Madani(i)
                | Choice::Brew(i, _)
                | Choice::Share(i, _)
                | Choice::Lilypad(i)
                | Choice::Muse(i, _),
            ) => Some(i),
            _ => None,
        }
    }

    pub(crate) fn children(&self, host: usize) -> impl Iterator<Item = usize> + '_ {
        self.links
            .iter()
            .filter_map(move |&(h, i)| (host == h).then_some(i))
    }

    pub(crate) fn child(&self, host: usize) -> Option<usize> {
        self.links
            .iter()
            .find(|(h, _)| *h == host)
            .map(|&(_, child)| child)
    }

    pub(crate) fn parent(&self, child: usize) -> Option<usize> {
        self.links
            .iter()
            .find(|(_, i)| *i == child)
            .map(|&(host, _)| host)
    }

    pub(super) fn installed(&mut self, i: usize) {
        if let Some(host) = self.attaching.take() {
            self.links.push((host, i));
        }
    }

    pub(super) fn unlink_batch(&mut self, slots: &[usize]) {
        self.links
            .retain(|(host, child)| !slots.contains(host) || !slots.contains(child));
    }

    pub(crate) fn held(&self, i: usize) -> &[CardId] {
        self.held
            .iter()
            .find(|(slot, _)| *slot == i)
            .map_or(&[], |(_, cards)| cards)
    }

    pub(super) fn take(&mut self, i: usize) -> Vec<CardId> {
        self.held
            .iter()
            .position(|(slot, _)| *slot == i)
            .map_or_else(Vec::new, |at| self.held.swap_remove(at).1)
    }

    pub(super) fn remove(&mut self, i: usize) {
        self.links.retain_mut(|(host, child)| {
            if *host == i || *child == i {
                return false;
            }
            *host -= usize::from(*host > i);
            *child -= usize::from(*child > i);
            true
        });
        if let Some(host) = &mut self.attaching {
            *host -= usize::from(*host > i);
        }
        for (slot, _) in &mut self.held {
            *slot -= usize::from(*slot > i);
        }
    }

    pub(crate) fn project_held(&self, rig: &mut Value, public: bool) {
        for (slot, ids) in &self.held {
            rig[*slot]["hosted"] = Value::Array(
                ids.iter()
                    .map(|&id| {
                        if public {
                            json!({"id":null})
                        } else {
                            json!({"id":card(id).id, "facedown":true})
                        }
                    })
                    .collect(),
            );
        }
    }

    // A later attachment can itself be on a program installed on Muse.
    // Fold the subtree from the leaves, independent of installation order.
    pub(super) fn project_children(&self, host: usize, rig: &mut Value) {
        for child in self.children(host) {
            self.project_children(child, rig);
            let nested = rig[child].take();
            if let Some(row) = rig[host]["hosted"].as_array_mut() {
                row.push(nested)
            } else {
                rig[host]["hosted"] = json!([nested]);
            }
        }
    }

    pub(super) fn project_rig(&self, g: &Game, rig: &mut Value) {
        if !self.links.is_empty() {
            // Ice-hosted roots are folded by hosts::attach, which also
            // supplies ice faces shown independently as the prompt focus.
            for (host, p) in g.rig.pieces.iter().enumerate() {
                if p.host.is_none() && self.parent(host).is_none() {
                    self.project_children(host, rig);
                }
            }
        }
        if let (Some(host), Some(id)) = (self.attaching, g.rig.program_id()) {
            let pending = json!({"id":card(id).id});
            if let Some(row) = rig[host]["hosted"].as_array_mut() {
                row.push(pending)
            } else {
                rig[host]["hosted"] = json!([pending]);
            }
        }
    }
}

pub(super) fn knickknack(g: &mut Game, i: usize) {
    if g.rig.pieces.len() > 1 {
        offer(g, Choice::Knickknack(i));
    }
}

fn after_knickknack_trash(g: &mut Game, printed: i16) -> Result<(), &'static str> {
    g.credits[RUNNER] += printed;
    draw::run_start(g)
}

pub(super) fn bling(g: &mut Game, i: usize) {
    offer(g, Choice::Bling(i));
}

fn dragon_targets(g: &Game, i: usize) -> impl Iterator<Item = usize> + '_ {
    let previous = g.rig.nested.parent(i);
    g.rig.pieces.iter().enumerate().filter_map(move |(j, q)| {
        (previous != Some(j)
            && programs::matches(q.id, "icebreaker")
            && !programs::matches(q.id, "ai"))
        .then_some(j)
    })
}

pub(super) fn dragon(g: &mut Game, i: usize, start: bool) {
    if dragon_targets(g, i).next().is_some() {
        offer(g, Choice::Dragon(i, start));
    }
}

pub(super) fn mark_ice(g: &mut Game, i: usize) {
    // Resolving the install with no ice leaves this particular copy unlinked.
    if g.servers.ice_count() > 0 {
        offer(g, Choice::MarkIce(i));
    }
}

pub(super) fn return_copy(g: &mut Game, id: CardId) -> bool {
    if !g.discard[RUNNER].contains(&id) {
        return false;
    }
    offer(g, Choice::ReturnCopy(id));
    true
}

pub(super) fn muse(g: &mut Game, i: usize) {
    offer(g, Choice::Muse(i, None));
}

pub(super) fn share(g: &mut Game, i: usize, start: bool) {
    if !g.deal.runner.hand.is_empty() && g.rig.nested.held(i).len() < 4 {
        offer(g, Choice::Share(i, start));
    }
}

pub(super) fn lilypad(g: &mut Game, i: usize) {
    offer(g, Choice::Lilypad(i));
}

pub(super) fn shuffle_hosted(g: &mut Game, i: usize) {
    let held = g.rig.nested.take(i);
    trash_source(g, i);
    for id in held {
        g.deal.runner.deck.insert(0, id);
    }
    crate::effects::shuffle_stack(g);
}

pub(super) fn recover(g: &mut Game, remaining: usize) {
    if remaining > 0
        && g.discard[RUNNER]
            .iter()
            .any(|&id| card(id).printed.trash_cost)
    {
        offer(g, Choice::Recover(remaining));
    } else {
        // Removing The Back always shuffles, even on a decline or with
        // zero eligible heap cards. There is only one shuffle for the batch.
        crate::effects::shuffle_stack(g);
        g.phase = Phase::Response;
    }
}

fn offer(g: &mut Game, choice: Choice) {
    g.rig.nested.choice = Some(choice);
    g.phase = Phase::RigChoice;
}

pub(super) fn equipment(id: CardId) -> bool {
    matches!(card(id).kind, Kind::Program | Kind::Hardware)
}

pub(super) fn cafe(g: &mut Game, i: usize) {
    offer(g, Choice::Cafe(i));
}

fn finish_chest(g: &mut Game) {
    // Cards are placed on top in the order set aside, then shuffled.
    for id in std::mem::take(&mut g.rig.nested.aside) {
        g.deal.runner.deck.insert(0, id);
    }
    crate::effects::shuffle_stack(g);
    end_paid(g);
}

fn no_targets(g: &Game) -> bool {
    let mut menu = vec![];
    options(g, &mut menu);
    !menu.iter().any(|a| a.kind == "select")
}

pub(super) fn reveal(g: &mut Game) -> Result<(), &'static str> {
    let Some(&id) = g.deal.runner.deck.first() else {
        return Ok(());
    };
    g.identity.last_reveal = Some((false, id));
    if equipment(id) && can_install(g, id) {
        g.rig.nested.resume = Some(g.phase);
        offer(g, Choice::Revealed(id));
    }
    Ok(())
}

// The discount is fixed before choosing funding. Resolve the hosted menu
// only after payment, since emptying an account can shift the Cafe's slot.
pub(super) fn brew(g: &mut Game, slot: usize, discount: i16) -> Result<(), &'static str> {
    g.rig.nested.resume = Some(g.phase);
    offer(g, Choice::Brew(slot, discount));
    if no_targets(g) {
        end_paid(g);
    }
    Ok(())
}

pub(super) fn paid(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if g.rig.nested.resume.is_some() || g.rig.offer.is_some() {
        return Err("Unsupported recursive Runner paid install");
    }
    let source = g.rig.pieces[slot].id;
    if card(source).id == "paules_cafe" {
        let discount = if g.active == Side::Runner && g.rig.pieces[slot].used != Some(g.serial) {
            g.rig
                .pieces
                .iter()
                .filter(|p| card(p.id).unique && programs::matches(p.id, "connection"))
                .count() as i16
        } else {
            0
        };
        return credits::Activation::begin(g, slot, credits::Ability::Brew(discount));
    }
    g.rig.nested.resume = Some(g.phase);
    if card(source).id == "the_wizards_chest" {
        if g.resolving.is_some() {
            return Err("Unsupported Wizard's Chest during an event");
        }
        g.rig.nested.gacha_heap = trash_for_prompt(g, slot);
        g.rig.nested.gacha = Some(source);
        offer(g, Choice::ChestType);
        return Ok(());
    }
    if card(g.rig.pieces[slot].id).id == "madani" {
        g.rig.pieces[slot].used = Some(g.serial);
        offer(g, Choice::Madani(slot));
        return Ok(());
    }
    if g.resolving.is_some() && (g.run.is_none() || g.delayed.event_slot.is_none()) {
        return Err("Unsupported Gachapon removal order outside a live run event");
    }
    let id = g.rig.pieces[slot].id;
    g.rig.nested.gacha_heap = trash_for_prompt(g, slot);
    let deck = &mut g.deal.runner.deck;
    g.rig.nested.aside = deck.drain(..deck.len().min(6)).collect();
    g.rig.nested.gacha = Some(id);
    offer(g, Choice::GachaInstall);
    let mut menu = vec![];
    options(g, &mut menu);
    if menu.len() <= 1 {
        offer(g, Choice::GachaKeep);
    }
    Ok(())
}

pub(super) fn focus_id(g: &Game) -> Option<CardId> {
    let n = &g.rig.nested;
    if let Some(Choice::ReturnCopy(id) | Choice::Revealed(id)) = n.choice {
        return Some(id);
    }
    n.focus().map(|i| g.rig.pieces[i].id).or(n.gacha)
}

pub(super) fn focus(g: &Game) -> Value {
    let n = &g.rig.nested;
    if let Some(i) = n.focus() {
        let mut faces = g.rig.projection();
        n.project_held(&mut faces, false);
        return faces[i].take();
    }
    focus_id(g).map_or(Value::Null, |id| json!({"id":card(id).id}))
}

fn other_offset(g: &Game) -> usize {
    // The event retains its original slot between earlier and later
    // removals. Gachapon's set-aside cards follow all of them.
    crate::run::other_cards(g, Side::Runner).count()
}

fn install(g: &Game, id: CardId, discount: i16) -> Option<Action> {
    let pool = credits::money(g, credits::Purpose::Install(id));
    let host = match g.rig.nested.choice {
        Some(Choice::Muse(i, _)) if !programs::matches(id, "trojan") => Some(i),
        _ => None,
    };
    if !plan::affordable(g, id, pool + discount, host, &[], None) {
        return None;
    }
    let review = card(id).id == "principia"
        && g.rig.memory() + card(id).memory.unwrap_or(0) > g.rig.max_memory();
    Some(Action {
        kind: "select",
        id: Some(id),
        purpose: Some("install"),
        credit_cost: (!review).then_some((price(g, id) - discount).max(0)),
        ..Default::default()
    })
}

// CR 10.3.1e. Removing even the smallest program must make the final
// selection insufficient. Each remaining program can be used only once.
fn minimal_completion(
    remaining: &[(usize, u8)],
    slot: usize,
    size: u8,
    need: u8,
    smallest: u8,
) -> bool {
    let ceiling = usize::from(need) + usize::from(smallest.min(size)) - 1;
    if size >= need {
        return usize::from(size) <= ceiling;
    }
    let mut possible = vec![false; ceiling + 1];
    possible[usize::from(size)] = true;
    for &(i, mu) in remaining {
        if i != slot {
            let mu = usize::from(mu);
            for total in (mu..=ceiling).rev() {
                possible[total] |= possible[total - mu];
            }
        }
    }
    possible[usize::from(need)..].iter().any(|&p| p)
}

pub(crate) fn effect_memory(
    g: &mut Game,
    resume: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if g.rig.memory() > g.rig.max_memory() {
        return free_memory(g, AfterMemory::Effect(resume));
    }
    resume(g)
}

pub(super) fn tree_memory(
    g: &mut Game,
    search: breach_tools::TreeSearch,
) -> Result<(), &'static str> {
    free_memory(g, AfterMemory::Tree(search))
}

pub(super) fn corp_memory(g: &mut Game) -> Result<(), &'static str> {
    free_memory(g, AfterMemory::CorpAction)
}

pub(super) fn upkeep_memory(g: &mut Game) -> Result<(), &'static str> {
    if g.rig.nested.resume.is_some() || !super::companions::ending_turn(g) {
        return Err("Unsupported nested upkeep memory selection");
    }
    free_memory(g, AfterMemory::Upkeep)
}

pub(crate) fn encounter_memory(g: &mut Game) -> Result<(), &'static str> {
    if g.rig.nested.resume.is_some() {
        return Err("Unsupported nested encounter memory selection");
    }
    free_memory(g, AfterMemory::Encounter)?;
    g.rig.nested.resume = Some(Phase::EncounterIce);
    Ok(())
}

/// Hold the original instruction until the Runner commits all memory
/// trashes. The game trashes that set, not the Runner or the Corp.
fn free_memory(g: &mut Game, after: AfterMemory) -> Result<(), &'static str> {
    if g.rig.nested.active() || !g.rig.nested.selected.is_empty() {
        return Err("Unsupported interrupted memory selection");
    }
    g.side = Side::Runner;
    offer(g, Choice::FreeMemory(after));
    Ok(())
}

fn memory_choices(g: &Game, out: &mut Vec<Action>) {
    let selected = &g.rig.nested.selected;
    let mut need = g.rig.memory() - g.rig.max_memory();
    let mut smallest = u8::MAX;
    let mut remaining = Vec::new();
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let size = card(p.id).memory.unwrap_or(0);
        if selected.contains(&i) {
            need -= size;
            smallest = smallest.min(size);
        } else if size != 0 {
            remaining.push((i, size));
        }
    }
    for &(i, size) in &remaining {
        if minimal_completion(&remaining, i, size, need, smallest) {
            out.push(Action {
                kind: "select",
                purpose: Some("trash"),
                id: Some(g.rig.pieces[i].id),
                rig: Some(i),
                ..Default::default()
            });
        }
    }
}

pub(super) fn options(g: &Game, out: &mut Vec<Action>) {
    let n = &g.rig.nested;
    match n.choice.unwrap() {
        Choice::MarkIce(_) => {
            for server in g.servers.iter() {
                for (index, ice) in server.ice.iter().enumerate() {
                    out.push(Action {
                        kind: "select",
                        site: Some((server.id, true, index)),
                        id: ice.rezzed.then_some(ice.id),
                        purpose: Some("markIce"),
                        ..Default::default()
                    });
                }
            }
        }
        Choice::Dragon(i, _) => {
            out.extend(dragon_targets(g, i).map(|slot| Action {
                kind: "select",
                rig: Some(slot),
                id: Some(g.rig.pieces[slot].id),
                ..Default::default()
            }));
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..Default::default()
            });
        }
        choice @ (Choice::Recover(_) | Choice::ReturnCopy(_)) => {
            for (i, &id) in g.discard[RUNNER].iter().enumerate() {
                let eligible = if let Choice::ReturnCopy(source) = choice {
                    id == source
                } else {
                    card(id).printed.trash_cost
                };
                if eligible {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        heap: Some(i),
                        ..Default::default()
                    });
                }
            }
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..Default::default()
            });
        }
        Choice::Muse(_, None) => {
            // Stack / Heap / Grip have no mode in the reference menu.
            // Their public order distinguishes them on the compact wire.
            out.extend([Some(true), Some(false), None].map(|first_option| Action {
                kind: "choice",
                first_option,
                ..Default::default()
            }));
        }
        Choice::Muse(_, Some(zone)) => {
            let cards = match zone {
                Zone::Stack => &g.deal.runner.deck,
                Zone::Heap => &g.discard[RUNNER],
                Zone::Grip => &g.deal.runner.hand,
            };
            for (i, &id) in cards.iter().enumerate() {
                if card(id).kind != Kind::Program || programs::matches(id, "daemon") {
                    continue;
                }
                if let Some(a) = install(g, id, 0) {
                    out.push(Action {
                        hand: matches!(zone, Zone::Grip).then_some(i),
                        heap: matches!(zone, Zone::Heap).then_some(i),
                        stack_slot: matches!(zone, Zone::Stack).then_some(i),
                        ..a
                    });
                }
            }
            if matches!(zone, Zone::Stack) {
                out.sort_by_key(crate::menu::search_key);
                out.push(Action {
                    kind: "choice",
                    purpose: Some("install"),
                    mode: Some("decline"),
                    ..Default::default()
                });
            }
        }
        Choice::Share(..) => {
            for (i, &id) in g.deal.runner.hand.iter().enumerate() {
                out.push(Action {
                    kind: "select",
                    id: Some(id),
                    hand: Some(i),
                    purpose: Some("host"),
                    ..Default::default()
                });
            }
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                purpose: Some("host"),
                ..Default::default()
            });
        }
        Choice::FreeMemory(_) => memory_choices(g, out),
        Choice::Knickknack(source) => {
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if i != source {
                    out.push(Action {
                        kind: "select",
                        purpose: Some("trash"),
                        id: Some(p.id),
                        rig: Some(i),
                        ..Default::default()
                    });
                }
            }
            out.push(Action {
                kind: "choice",
                purpose: Some("trash"),
                mode: Some("decline"),
                ..Default::default()
            });
        }
        Choice::Lilypad(_) | Choice::Bling(_) | Choice::Revealed(_) => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Default::default()
            }));
        }
        Choice::Cafe(_) => {
            for (j, &id) in g.deal.runner.hand.iter().enumerate() {
                if equipment(id) {
                    out.push(Action {
                        kind: "select",
                        hand: Some(j),
                        id: Some(id),
                        purpose: Some("host"),
                        ..Default::default()
                    })
                }
            }
        }
        Choice::Brew(slot, discount) => {
            for (j, &id) in g.rig.pieces[slot].extra_hosts.iter().enumerate() {
                if let Some(a) = install(g, id, discount) {
                    out.push(Action {
                        rig: Some(slot),
                        rig_hosted: Some(j),
                        ..a
                    });
                }
            }
        }
        Choice::ChestType => out.extend((0..3).map(|t| Action {
            kind: "choice",
            runner_type: Some(t),
            ..Default::default()
        })),
        Choice::ChestPick(kind) => {
            for (i, &id) in n.aside.iter().enumerate() {
                if card(id).kind == kind
                    && let Some(a) = install(g, id, 1000)
                {
                    out.push(Action {
                        other: Some(other_offset(g) + i),
                        ..a
                    })
                }
            }
            out.push(Action {
                purpose: Some("install"),
                ..decline()
            });
        }
        Choice::Madani(slot) => {
            for (j, &id) in g.rig.madani.iter().enumerate() {
                if let Some(a) = install(g, id, 0) {
                    out.push(Action {
                        rig: Some(slot),
                        rig_hosted: Some(j),
                        ..a
                    });
                }
            }
        }
        Choice::GachaInstall => {
            let offset = other_offset(g);
            for (i, &id) in n.aside.iter().enumerate() {
                let eligible = card(id).kind == Kind::Program
                    || (card(id).kind == Kind::Resource && programs::matches(id, "virtual"));
                if eligible && let Some(a) = install(g, id, 2) {
                    out.push(Action {
                        other: Some(offset + i),
                        ..a
                    });
                }
            }
            out.push(Action {
                kind: "choice",
                purpose: Some("install"),
                mode: Some("decline"),
                ..Default::default()
            });
        }
        Choice::GachaKeep => {
            let offset = other_offset(g);
            for (i, &id) in n.aside.iter().enumerate() {
                if !n.selected.contains(&i) {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        other: Some(offset + i),
                        ..Default::default()
                    });
                }
            }
        }
    }
}

fn end_paid(g: &mut Game) {
    let state = &mut g.rig.nested;
    state.choice = None;
    state.gacha = None;
    state.gacha_heap = None;
    g.phase = state.resume.take().unwrap();
}

pub(crate) fn after_install(g: &mut Game) -> Result<bool, &'static str> {
    let n = &g.rig.nested;
    if n.active() || !g.rig.installs.is_empty() {
        return Ok(true);
    }
    if n.resume.is_none() || g.winner.is_some() {
        return Ok(g.winner.is_some());
    }
    if matches!(
        g.phase,
        Phase::Trigger | Phase::Effect | Phase::RigChoice | Phase::Damage
    ) {
        return Err("Unsupported simultaneous paid install triggers");
    }
    if n.gacha.is_some_and(|id| card(id).id == "the_wizards_chest") {
        finish_chest(g);
    } else if n.gacha.is_some() && !n.aside.is_empty() {
        offer(g, Choice::GachaKeep);
    } else {
        end_paid(g);
    }
    Ok(true)
}

pub(super) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut menu = vec![];
    options(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid nested Runner choice");
    }
    let choice = g.rig.nested.choice.take().unwrap();
    let (id, discount) = match choice {
        Choice::FreeMemory(after) => {
            let mut selected = std::mem::take(&mut g.rig.nested.selected);
            selected.push(a.rig.unwrap());
            let freed: u8 = selected
                .iter()
                .filter_map(|&i| card(g.rig.pieces[i].id).memory)
                .sum();
            if freed < g.rig.memory() - g.rig.max_memory() {
                g.rig.nested.selected = selected;
                offer(g, choice);
                return Ok(());
            }
            let own = g.rig.trashed_own;
            trash_programs(g, &mut selected);
            g.rig.trashed_own = own;
            return match after {
                AfterMemory::Tree(search) => search.resume(g),
                AfterMemory::Encounter => {
                    g.rig.nested.resume = None;
                    crate::encounter::finish_printed(g)
                }
                AfterMemory::Upkeep => super::companions::resume(g),
                // A forced program trash can release a hosted event. Its
                // window is a child of the removal that caused the MU deficit.
                AfterMemory::Effect(resume) => super::trash::after_removals(g, resume),
                AfterMemory::CorpAction => {
                    // Rotary is a Corp action, with no operation to discard.
                    g.side = Side::Corp;
                    g.phase = Phase::Response;
                    Ok(())
                }
                AfterMemory::Knickknack(printed) => after_knickknack_trash(g, printed),
            };
        }
        Choice::Knickknack(_) => {
            if let Some(i) = a.rig {
                let printed = card(g.rig.pieces[i].id).cost.unwrap_or(0);
                trash_source(g, i);
                if g.rig.memory() > g.rig.max_memory() {
                    offer(g, Choice::FreeMemory(AfterMemory::Knickknack(printed)));
                    return Ok(());
                }
                return after_knickknack_trash(g, printed);
            }
            g.phase = Phase::Initiation;
            return Ok(());
        }
        Choice::Bling(_) => {
            if a.answer == Some(true) {
                g.rig.bling.push(g.deal.runner.deck.remove(0));
            }
            return resume(g, false);
        }
        Choice::Dragon(i, start) => {
            if let Some(host) = a.rig {
                // The menu has already checked the non-AI icebreaker.
                // Its own host, including ice, remains unchanged.
                let links = &mut g.rig.nested;
                links.links.retain(|&(_, child)| child != i);
                links.links.push((host, i));
            }
            return resume(g, start);
        }
        Choice::MarkIce(i) => {
            // Follow the physical ice if it moves, never a replacement in its slot.
            g.rig.pieces[i].boomerang = Some(g.servers.get(a.site.unwrap()).unwrap().instance);
            return resume(g, false);
        }
        Choice::ReturnCopy(_) => {
            if let Some(slot) = a.heap {
                let id = remove_heap(g, slot);
                g.deal.runner.deck.insert(0, id);
                crate::effects::shuffle_stack(g);
            }
            crate::run::finish(g);
            return Ok(());
        }
        Choice::Recover(remaining) => {
            if let Some(slot) = a.heap {
                let id = remove_heap(g, slot);
                g.deal.runner.deck.insert(0, id);
                recover(g, remaining - 1);
            } else {
                recover(g, 0);
            }
            return Ok(());
        }
        Choice::Muse(host, None) => {
            let zone = match a.first_option {
                Some(true) => Zone::Stack,
                Some(false) => Zone::Heap,
                None => Zone::Grip,
            };
            offer(g, Choice::Muse(host, Some(zone)));
            menu.clear();
            options(g, &mut menu);
            if menu.is_empty() {
                g.rig.nested.choice = None;
                return resume(g, false);
            }
            return Ok(());
        }
        Choice::Muse(host, Some(zone)) => {
            let id = match zone {
                Zone::Stack => {
                    // Muse shuffles the entire stack, including the found
                    // physical copy, before installing. Track that exact copy
                    // through Fisher-Yates even if another copy has the same ID.
                    let Some(i) = a.stack_slot else {
                        crate::effects::shuffle_stack(g);
                        return resume(g, false);
                    };
                    let id = std::mem::replace(&mut g.deal.runner.deck[i], 0);
                    crate::effects::shuffle_stack(g);
                    let found = g.deal.runner.deck.iter().position(|&c| c == 0).unwrap();
                    g.deal.runner.deck.remove(found);
                    id
                }
                Zone::Heap => remove_heap(g, a.heap.unwrap()),
                Zone::Grip => g.deal.runner.hand.remove(a.hand.unwrap()),
            };
            if !programs::matches(id, "trojan") {
                g.rig.nested.attaching = Some(host);
            }
            (id, 0)
        }
        Choice::Share(i, start) => {
            if let Some(slot) = a.hand {
                let id = g.deal.runner.hand.remove(slot);
                let held = &mut g.rig.nested.held;
                if let Some((_, ids)) = held.iter_mut().find(|(host, _)| *host == i) {
                    ids.push(id);
                } else {
                    held.push((i, vec![id]));
                }
                if !start && super::install::draw(g)? {
                    return Ok(());
                }
                if start {
                    draw::success(g, 1, 0)?;
                    if g.rig.drawing.is_some() {
                        return Ok(());
                    }
                }
            }
            return resume(g, start);
        }
        Choice::Lilypad(_) => {
            if a.answer == Some(true) && super::install::draw(g)? {
                return Ok(());
            }
            return resume(g, false);
        }
        Choice::Revealed(id) => {
            if a.answer != Some(true) {
                end_paid(g);
                return Ok(());
            }
            if g.deal.runner.deck.first() != Some(&id) {
                return Err("Missing revealed program or hardware");
            }
            (g.deal.runner.deck.remove(0), 0)
        }
        Choice::Cafe(slot) => {
            g.rig.pieces[slot]
                .extra_hosts
                .push(g.deal.runner.hand.remove(a.hand.unwrap()));
            g.phase = Phase::Response;
            return Ok(());
        }
        Choice::Brew(slot, d) => {
            let p = &mut g.rig.pieces[slot];
            p.used = Some(g.serial);
            (p.extra_hosts.remove(a.rig_hosted.unwrap()), d)
        }
        Choice::ChestType => {
            let kind =
                [Kind::Hardware, Kind::Program, Kind::Resource][a.runner_type.unwrap() as usize];
            let mut count = 0;
            while count < 2 && !g.deal.runner.deck.is_empty() {
                let id = g.deal.runner.deck.remove(0);
                g.rig.nested.aside.push(id);
                count += usize::from(card(id).kind == kind);
            }
            offer(g, Choice::ChestPick(kind));
            if no_targets(g) {
                finish_chest(g)
            }
            return Ok(());
        }
        Choice::ChestPick(_) => {
            let Some(j) = a.other else {
                finish_chest(g);
                return Ok(());
            };
            let k = j - other_offset(g);
            (g.rig.nested.aside.remove(k), 1000)
        }
        Choice::Madani(_) => (g.rig.madani.remove(a.rig_hosted.unwrap()), 0),
        Choice::GachaInstall => {
            if let Some(i) = a.other {
                let slot = i - other_offset(g);
                (g.rig.nested.aside.remove(slot), 2)
            } else {
                offer(g, Choice::GachaKeep);
                return Ok(());
            }
        }
        Choice::GachaKeep => {
            let slot = a.other.unwrap() - other_offset(g);
            let n = &mut g.rig.nested;
            n.selected.push(slot);
            if n.selected.len() < n.aside.len().min(3) {
                offer(g, Choice::GachaKeep);
                return Ok(());
            }
            // Each selected card goes to the top, in the chosen order,
            // before the engine's ordinary stack shuffle.
            for &i in &n.selected {
                g.deal.runner.deck.insert(0, n.aside[i]);
            }
            let selected = std::mem::take(&mut n.selected);
            let aside = std::mem::take(&mut n.aside);
            crate::effects::shuffle_stack(g);
            for (i, id) in aside.into_iter().enumerate() {
                if !selected.contains(&i) {
                    g.servers.removed.push(id);
                }
            }
            end_paid(g);
            return Ok(());
        }
    };
    g.phase = Phase::Response;
    begin_install(g, id, InstallRequest::Ability, discount)
}

pub(super) fn resume(g: &mut Game, start: bool) -> Result<(), &'static str> {
    if start || !g.rig.installs.is_empty() {
        g.phase = Phase::Trigger;
        return resume_triggers(g);
    }
    g.phase = Phase::Response;
    if !after_install(g)? {
        if let Some(offer) = g.rig.offer {
            return offer.complete(g, None);
        }
        if g.resolving.is_some() {
            if event_install(g) {
                return crate::effects::after_run_mode(g);
            }
            finish_event(g)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tensor::focus::Source as Focus;
    use crate::{catalog::id, menu::test_game, tensor::Encoder};

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = vec![];
        g.actions(&mut actions);
        actions
    }

    fn pick(g: &mut Game, test: impl Fn(&Action) -> bool) {
        let a = menu(g).into_iter().find(test).unwrap();
        g.apply(a).unwrap();
    }

    fn install_first(g: &mut Game) {
        pick(g, |a| a.kind == "play" && a.hand == Some(0));
    }

    fn pass(g: &mut Game) {
        pick(g, |a| a.kind == "continue");
    }

    fn input(g: &Game) -> Vec<i16> {
        let mut dst = vec![];
        Encoder::default().encode(g, &[], &menu(g), None, &mut dst);
        dst
    }

    #[test]
    fn rotary_loss_at_capacity_requires_a_runner_trash_before_corp_priority() {
        let mut runner = test_game(
            Side::Runner,
            &["rotary", "stargate", "leech", "stargate"],
            5,
            50,
        );
        for _ in 0..4 {
            install_first(&mut runner);
            if runner.phase == Phase::Program {
                pick(&mut runner, |a| a.mode == Some("decline"));
            }
            pass(&mut runner);
            pass(&mut runner);
        }
        let mut g = test_game(Side::Corp, &[], 3, 2);
        g.rig = runner.rig;
        g.tags = 1;
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 5));
        pick(&mut g, |a| a.kind == "ability" && a.rig == Some(0));
        assert_eq!((g.clicks[0], g.credits[0]), (2, 0));
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 4));
        assert_eq!(g.discard[1], [id("rotary").unwrap()]);
        assert_eq!(focus(&g), Value::Null);
        assert_eq!(menu(&g).len(), 3);
        // Choosing the second Stargate is legal even though one MU would suffice.
        pick(&mut g, |a| a.rig == Some(2) && a.purpose == Some("trash"));
        assert_eq!(g.rig.pieces[1].id, id("leech").unwrap());
        assert_eq!(g.rig.memory(), 3);
        assert_eq!(g.rig.trashed_own, None);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
    }

    fn loaded_share(g: &mut Game) {
        g.deal.runner.hand.clear();
        for name in ["read_write_share", "aniccam", "the_class_act"] {
            place(g, id(name).unwrap(), 0, None).unwrap();
        }
        let held = id("in_the_groove").unwrap();
        g.rig.nested.held.push((0, vec![held]));
        g.deal.runner.deck = vec![id("illumination").unwrap(), id("sure_gamble").unwrap()];
    }

    #[test]
    fn hosted_event_interrupts_the_first_cost_before_paying_for_a_heap_install() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        loaded_share(&mut g);
        let chip = id("simulchip").unwrap();
        place(&mut g, chip, 0, None).unwrap();
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pick(&mut g, |a| a.kind == "ability" && a.id == Some(chip));
        pick(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(0));

        assert_eq!(crate::rig::focus_id(&g), id("the_class_act").ok());
        assert_eq!(focus_source(&g), Some(Focus::Rig(1)));
        assert_eq!(choice_phase(&g), "initiation");
        assert_eq!(g.rig.pieces[2].id, chip);
        assert_eq!(g.discard[RUNNER].len(), 2);
        assert_eq!(menu(&g).len(), 2);
        pick(&mut g, |a| a.deck_position == Some(1));
        assert_eq!(g.deal.runner.hand, [id("sure_gamble").unwrap()]);
        assert_eq!(focus_source(&g), Some(Focus::Heap(2)));
        assert_eq!(g.discard[RUNNER][2], chip);
        pick(&mut g, |a| {
            a.purpose == Some("install") && a.heap == Some(0)
        });
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Initiation));
        assert_eq!(g.rig.pieces[2].id, id("read_write_share").unwrap());
    }

    #[test]
    fn hosted_event_draws_before_paying_for_a_program_replacement() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        loaded_share(&mut g);
        let program = id("propeller").unwrap();
        g.deal.runner.hand.push(program);
        install_first(&mut g);
        pick(&mut g, |a| a.purpose == Some("replace") && a.rig == Some(0));
        assert_eq!(crate::rig::focus_id(&g), id("the_class_act").ok());
        assert_eq!(g.rig.program_id(), Some(program));
        assert_eq!(g.credits[RUNNER], 5);
        assert_eq!(g.rig.memory(), 0);
        pick(&mut g, |a| a.deck_position == Some(1));
        assert_eq!(g.rig.program_id(), None);
        assert_eq!(g.credits[RUNNER], 4);
        assert_eq!(g.rig.memory(), 1);
        assert_eq!(g.rig.pieces[2].power, Some(4));
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn hosted_event_draws_before_the_corp_shuffles_its_returned_host() {
        let mut g = test_game(Side::Corp, &["scapegoat"], 3, 5);
        loaded_share(&mut g);
        install_first(&mut g);
        pick(&mut g, |a| a.first_option == Some(false));
        g.samples = Some(vec![]);
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.side, Side::Runner);
        assert_eq!(crate::rig::focus_id(&g), id("the_class_act").ok());
        assert!(g.samples.as_ref().unwrap().is_empty());
        assert_eq!(g.deal.runner.deck[0], id("read_write_share").unwrap());
        pick(&mut g, |a| a.deck_position == Some(2));
        assert_eq!(g.deal.runner.hand, [id("read_write_share").unwrap()]);
        assert_eq!(g.samples.as_ref().unwrap().len(), 1);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
    }

    #[test]
    fn uninstall_waits_for_memory_before_shuffling_or_offering_a_reinstall() {
        let mut runner = test_game(
            Side::Runner,
            &["dzmz_optimizer", "stargate", "leech", "stargate", "rejig"],
            6,
            50,
        );
        for _ in 0..4 {
            install_first(&mut runner);
            if runner.phase == Phase::Program {
                pick(&mut runner, |a| a.mode == Some("decline"));
            }
            pass(&mut runner);
            pass(&mut runner);
        }
        assert_eq!((runner.rig.memory(), runner.rig.max_memory()), (5, 5));
        let optimizer = id("dzmz_optimizer").unwrap();
        let mut corp = test_game(Side::Corp, &["scapegoat"], 3, 5);
        corp.rig = runner.rig.clone();
        let grip = corp.deal.runner.hand.clone();
        let deck_len = corp.deal.runner.deck.len();
        install_first(&mut corp);
        pick(&mut corp, |a| a.first_option == Some(false));
        corp.samples = Some(vec![]);
        pick(&mut corp, |a| a.rig == Some(0));
        assert_eq!(corp.deal.runner.hand, grip);
        assert_eq!(corp.deal.runner.deck[0], optimizer);
        assert!(corp.samples.as_ref().unwrap().is_empty());
        assert_eq!(corp.resolving, id("scapegoat").ok());
        install_first(&mut runner);
        pick(&mut runner, |a| a.rig == Some(0));
        assert_eq!(runner.deal.runner.hand, [optimizer]);
        for g in [&mut runner, &mut corp] {
            assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
            assert_eq!(menu(g).len(), 3);
            pick(g, |a| {
                a.purpose == Some("trash") && a.id == id("leech").ok()
            });
            assert_eq!(g.discard[1], [id("leech").unwrap()]);
            assert_eq!(g.rig.trashed_own, None);
        }
        assert_eq!(corp.samples.unwrap().len(), deck_len);
        assert_eq!(corp.discard[0], [id("scapegoat").unwrap()]);
        assert_eq!((corp.side, corp.phase), (Side::Corp, Phase::Response));
        assert_eq!(runner.phase, Phase::Effect);
        pick(&mut runner, |a| {
            a.id == Some(optimizer) && a.credit_cost == Some(0)
        });
        assert_eq!(runner.discard[1][1], id("rejig").unwrap());
        assert_eq!(runner.rig.max_memory(), 5);
    }

    #[test]
    fn scapegoat_still_shuffles_if_the_target_is_removed_instead() {
        let mut runner = test_game(Side::Runner, &["nanuq"], 4, 10);
        install_first(&mut runner);
        let mut g = test_game(Side::Corp, &["scapegoat"], 3, 5);
        g.rig = runner.rig;
        let grip = g.deal.runner.hand.clone();
        let deck_len = g.deal.runner.deck.len();
        install_first(&mut g);
        pick(&mut g, |a| a.first_option == Some(false));
        g.samples = Some(vec![]);
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.servers.removed, [id("nanuq").unwrap()]);
        assert_eq!(g.deal.runner.hand, grip);
        assert_eq!(g.deal.runner.deck.len(), deck_len);
        assert_eq!(g.samples.unwrap().len(), deck_len - 1);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
    }

    #[test]
    fn retribution_waits_for_a_minimal_set_then_trashes_the_programs_together() {
        let mut runner = test_game(
            Side::Runner,
            &["supercorridor", "stargate", "leech", "stargate", "leech"],
            6,
            50,
        );
        for _ in 0..5 {
            install_first(&mut runner);
            if runner.phase == Phase::Program {
                pick(&mut runner, |a| a.mode == Some("decline"));
            }
            pass(&mut runner);
            pass(&mut runner);
        }
        let mut g = test_game(Side::Corp, &["retribution"], 3, 1);
        g.rig = runner.rig;
        g.tags = 1;
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (6, 6));
        install_first(&mut g);
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.side, Side::Runner);
        assert_eq!(focus(&g), Value::Null);
        assert_eq!(menu(&g).len(), 4);
        let mut one = g.clone();
        pick(&mut one, |a| a.rig == Some(0));
        assert_eq!(one.phase, Phase::Response);
        assert_eq!(one.rig.memory(), 4);
        pick(&mut g, |a| a.rig == Some(1));
        // A 2 MU program would now make the first trash unnecessary.
        assert_eq!(menu(&g).len(), 1);
        assert_eq!(g.discard[1], [id("supercorridor").unwrap()]);
        assert_eq!(g.resolving, id("retribution").ok());
        pick(&mut g, |a| a.rig == Some(3));
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        assert_eq!(g.discard[0], [id("retribution").unwrap()]);
        assert_eq!(g.discard[1][1..], [id("leech").unwrap(); 2]);
        assert_eq!(g.rig.memory(), 4);
    }

    #[test]
    fn memory_selection_must_admit_a_minimal_completion() {
        let cards = [(0, 1), (1, 2), (2, 3)];
        // A single 1 MU program cannot be completed to exactly 2.
        assert!(!minimal_completion(&cards, 0, 1, 2, u8::MAX));
        assert!(minimal_completion(&cards, 1, 2, 2, u8::MAX));
        assert!(minimal_completion(&cards, 2, 3, 2, u8::MAX));
        // After selecting a 1, overshooting would make it redundant.
        assert!(!minimal_completion(&cards, 2, 3, 2, 1));
        assert!(minimal_completion(&cards, 0, 1, 3, u8::MAX));
    }

    #[test]
    fn dragon_can_attach_to_a_later_install_without_swallowing_its_neighbor() {
        let mut g = test_game(Side::Runner, &["gamedragon_pro", "unity", "mayfly"], 4, 20);
        for _ in 0..3 {
            install_first(&mut g);
            if g.phase == Phase::Program {
                pick(&mut g, |a| a.mode == Some("decline"));
            }
            pass(&mut g);
            pass(&mut g);
        }
        let strength = crate::breakers::strength(&g, 1);
        super::dragon(&mut g, 0, false);
        assert_eq!(menu(&g).len(), 2); // The AI breaker is ineligible.
        pick(&mut g, |a| a.rig == Some(1));
        assert_eq!(crate::breakers::strength(&g, 1), strength + 1);
        assert_eq!(super::hosts::path(&g, 0), "rig.0.hosted.0");
        assert_eq!(
            super::credits::installed_focus(&g, 1)["hosted"][0]["id"],
            "gamedragon_pro"
        );
        let mut detached = g.clone();
        super::hosts::return_to_grip(&mut detached, 0).unwrap();
        assert_eq!(detached.deal.runner.hand, [id("gamedragon_pro").unwrap()]);
        assert!(detached.discard[RUNNER].is_empty());
        assert!(detached.rig.nested.links.is_empty());
        assert_eq!(detached.rig.pieces[0].id, id("unity").unwrap());
        assert_eq!(crate::breakers::strength(&detached, 0), strength);
        assert_eq!(detached.rig.pieces[1].id, id("mayfly").unwrap());
        let mut bounce = g.clone();
        super::hosts::return_to_grip(&mut bounce, 1).unwrap();
        assert_eq!(bounce.deal.runner.hand, [id("unity").unwrap()]);
        assert_eq!(bounce.discard[RUNNER], [id("gamedragon_pro").unwrap()]);
        assert_eq!(bounce.rig.pieces[0].id, id("mayfly").unwrap());
        assert!(bounce.rig.nested.links.is_empty());
        trash_source(&mut g, 1);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.rig.pieces[0].id, id("mayfly").unwrap());
        assert_eq!(
            g.discard[1],
            [id("unity").unwrap(), id("gamedragon_pro").unwrap()]
        );
    }

    #[test]
    fn dragon_moves_to_an_ice_hosted_breaker_without_displacing_the_next_program() {
        let mut g = test_game(Side::Runner, &[], 4, 20);
        let site = ("hq", true, 0);
        g.servers.sites[0].ice.push(crate::servers::Installed {
            instance: 1,
            faceup_agenda: false,
            id: id("palisade").unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        });
        for (name, host) in [
            ("principia", None),
            ("gamedragon_pro", None),
            ("living_mural", Some(site)),
            ("botulus", Some(site)),
        ] {
            place_paid(&mut g, id(name).unwrap(), 0, host).unwrap();
        }
        let principle = crate::breakers::strength(&g, 0);
        let mural = crate::breakers::strength(&g, 2);
        super::dragon(&mut g, 1, false);
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(crate::breakers::strength(&g, 0), principle + 1);
        super::dragon(&mut g, 1, false);
        pick(&mut g, |a| a.rig == Some(2));
        assert_eq!(crate::breakers::strength(&g, 0), principle);
        assert_eq!(hosts::path(&g, 1), "hq.ice.0.hosted.0.hosted.0");
        assert_eq!(hosts::path(&g, 3), "hq.ice.0.hosted.1");
        let focus = crate::encounter::standalone_focus(&g, site);
        assert_eq!(focus["hosted"][0]["hosted"][0]["id"], "gamedragon_pro");
        assert_eq!(focus["hosted"][0]["strength"], mural + 1);
        for side in [Side::Runner, Side::Corp] {
            let mut view = g.clone();
            view.side = side;
            let mut words = input(&view);
            crate::live::enrich(&view, &menu(&view), &mut words).unwrap();
            let board = words[52..52 + 32 * words[0] as usize].as_chunks::<32>().0;
            let ice = board.iter().position(|r| r[1] == 15).unwrap();
            assert_eq!(board[ice][0] != 0, side.is_corp());
            let rows = &board[ice + 1..ice + 4];
            for (row, (name, parent)) in rows.iter().zip([
                ("living_mural", ice),
                ("gamedragon_pro", ice + 1),
                ("botulus", ice),
            ]) {
                assert_eq!(&row[..4], &[id(name).unwrap() as i16, 17, 1, 1]);
                assert_eq!(row[20] as usize, parent + 1);
                assert_eq!(row[21], board[ice][21]);
            }
            assert_eq!(rows[0][12], mural + 1);
        }
        hosts::edit_ice(&mut g, "hq", &[0], None);
        assert_eq!(
            g.discard[RUNNER],
            ["living_mural", "botulus", "gamedragon_pro"].map(|n| id(n).unwrap())
        );
        assert_eq!(g.rig.pieces.len(), 1);
        assert!(g.rig.nested.links.is_empty());
        assert_eq!(g.rig.trashed_own, None);
        assert_eq!(g.rig.trashed_program, Some(g.serial));
    }

    #[test]
    fn removing_muse_follows_an_attachment_installed_before_it() {
        let mut g = test_game(Side::Runner, &[], 4, 20);
        for name in ["gamedragon_pro", "muse", "gauss", "mayfly"] {
            if name == "gauss" {
                g.rig.nested.attaching = Some(1);
            }
            place_paid(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        super::dragon(&mut g, 0, false);
        pick(&mut g, |a| a.rig == Some(2));
        assert_eq!(hosts::path(&g, 0), "rig.0.hosted.0.hosted.0");
        let mut words = input(&g);
        crate::live::enrich(&g, &menu(&g), &mut words).unwrap();
        let board = words[52..52 + 32 * words[0] as usize].as_chunks::<32>().0;
        let muse = board.iter().position(|r| r[1] == 13).unwrap();
        assert_eq!(board[muse + 2][0], id("gamedragon_pro").unwrap() as i16);
        assert_eq!(board[muse + 2][20] as usize, muse + 2);
        trash_source(&mut g, 1);
        assert_eq!(
            g.discard[RUNNER],
            ["muse", "gauss", "gamedragon_pro"].map(|n| id(n).unwrap())
        );
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.rig.pieces[0].id, id("mayfly").unwrap());
        assert!(g.rig.nested.links.is_empty());
    }

    #[test]
    fn the_back_recovers_two_per_power_and_shuffles_once_even_if_declined() {
        let mut g = test_game(Side::Runner, &["the_back"], 4, 12);
        install_first(&mut g);
        pass(&mut g);
        pass(&mut g);
        g.rig.pieces[0].power = Some(1);
        g.deal.runner.deck = ["sure_gamble", "cleaver"].map(|s| id(s).unwrap()).to_vec();
        let heap = ["gachapon", "the_back", "gachapon", "read_write_share"].map(|s| id(s).unwrap());
        g.discard[RUNNER] = heap.to_vec();
        let before = g.deal.chance.counter();
        let mut zero = g.clone();
        zero.rig.pieces[0].power = None;
        pick(&mut zero, |a| a.kind == "ability");
        assert_eq!(zero.phase, Phase::Response);
        assert_eq!(zero.deal.chance.counter(), before + 1);
        pick(&mut g, |a| a.kind == "ability");
        assert_eq!(g.clicks[RUNNER], 2);
        assert_eq!(g.servers.removed, [heap[1]]);
        assert!(g.rig.pieces.is_empty());
        assert_eq!(focus(&g), Value::Null);
        assert_eq!(
            menu(&g).iter().filter_map(|a| a.heap).collect::<Vec<_>>(),
            [0, 2, 3]
        );
        let mut decline = g.clone();
        pick(&mut decline, |a| a.mode == Some("decline"));
        assert_eq!(decline.deal.chance.counter(), before + 1);
        assert_eq!(decline.deal.runner.deck, zero.deal.runner.deck);
        assert_eq!(decline.discard[RUNNER], heap);
        pick(&mut g, |a| a.heap == Some(2));
        assert_eq!(g.deal.chance.counter(), before);
        assert_eq!(g.deal.runner.deck[0], heap[2]);
        pick(&mut g, |a| a.heap == Some(2));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.chance.counter(), before + 3);
        assert_eq!(g.discard[RUNNER], heap[..2]);
        assert_eq!(g.deal.runner.deck.len(), 4);
    }

    #[test]
    fn private_host_hides_identity_but_shows_count_and_shuffles_back_once() {
        let mut g = test_game(Side::Runner, &["read_write_share", "sure_gamble"], 4, 15);
        g.deal.runner.deck = vec![id("cleaver").unwrap()];
        install_first(&mut g);
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.deal.runner.hand, [id("cleaver").unwrap()]);
        assert!(g.deal.runner.deck.is_empty());
        assert_eq!(g.rig.nested.held(0), [id("sure_gamble").unwrap()]);
        let mut swapped = g.clone();
        swapped.rig.nested.held[0].1[0] = id("overclock").unwrap();
        assert_ne!(input(&g), input(&swapped));
        let mut public = g.clone();
        pass(&mut public);
        pass(&mut swapped);
        assert_eq!(public.side, Side::Corp);
        assert_eq!(input(&public), input(&swapped));
        swapped.rig.nested.held.clear();
        assert_ne!(input(&public), input(&swapped));
        let mut faces = public.rig.projection();
        public.rig.nested.project_held(&mut faces, true);
        assert_eq!(faces[0]["hosted"], json!([{"id":null}]));
        pick(&mut g, |a| a.kind == "ability");
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.deal.runner.deck, [id("sure_gamble").unwrap()]);
        assert_eq!(g.discard[RUNNER], [id("read_write_share").unwrap()]);
    }

    #[test]
    fn full_read_write_share_still_orders_with_daily_casts_but_cannot_draw() {
        let mut g = test_game(
            Side::Runner,
            &["muse", "read_write_share", "daily_casts", "sure_gamble"],
            4,
            15,
        );
        install_first(&mut g);
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.hand == Some(1));
        assert_eq!(hosts::path(&g, 1), "rig.0.hosted.0");
        pass(&mut g);
        pass(&mut g);
        install_first(&mut g);
        let before = g.credits[RUNNER];
        for n in 1..=3 {
            g.serial += 2;
            test_runner_start(&mut g).unwrap();
            pick(&mut g, |a| a.rig == Some(1));
            pick(&mut g, |a| a.hand == Some(0));
            assert_eq!(g.rig.nested.held(1).len(), n + 1);
        }
        assert_eq!(g.credits[RUNNER], before + 6);
        let grip = g.deal.runner.hand.clone();
        assert!(!grip.is_empty());
        g.serial += 2;
        test_runner_start(&mut g).unwrap();
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, id("read_write_share").ok());
        assert_eq!(order[1].id, id("daily_casts").ok());
        for first in order {
            assert_eq!(first.trigger, Some("turnStart"));
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            assert_eq!(branch.phase, Phase::Response);
            assert_eq!(branch.credits[RUNNER], before + 8);
            assert_eq!(branch.discard[RUNNER], [id("daily_casts").unwrap()]);
            assert_eq!(branch.deal.runner.hand, grip);
            assert_eq!(branch.rig.nested.held(1).len(), 4);
        }
    }

    #[test]
    fn f2p_returns_only_the_target_when_muse_hosts_an_installed_program() {
        let mut g = test_game(Side::Runner, &["muse", "conduit"], 4, 15);
        install_first(&mut g);
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.rig.nested.child(0), Some(1));
        let mut child = g.clone();
        hosts::return_to_grip(&mut child, 1).unwrap();
        assert_eq!(child.deal.runner.hand, [id("conduit").unwrap()]);
        assert_eq!(child.rig.nested.child(0), None);
        assert!(child.discard[RUNNER].is_empty());
        assert_eq!(child.rig.pieces.len(), 1);
        hosts::return_to_grip(&mut g, 0).unwrap();
        assert_eq!(g.deal.runner.hand, [id("muse").unwrap()]);
        assert_eq!(g.discard[RUNNER], [id("conduit").unwrap()]);
        assert!(g.rig.pieces.is_empty());
    }

    #[test]
    fn corp_trash_shares_priority_with_its_hosted_event_but_waits_for_memory_trash() {
        let mut g = test_game(Side::Corp, &["storgotic_resonator", "retribution"], 3, 8);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        pick(&mut g, |a| a.kind == "rez");
        pass(&mut g);
        pass(&mut g);
        let site = ("remote1", false, 0);
        g.identities[RUNNER] = id("tao_salonga_telepresence_magician").unwrap();
        loaded_share(&mut g);
        for name in ["dzmz_optimizer", "mayfly", "devadatta_drone", "euler"] {
            place_paid(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (6, 6));
        g.tags = 1;
        install_first(&mut g);
        for via_memory in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| a.rig == Some(if via_memory { 3 } else { 0 }));
            if via_memory {
                // The parent matched before the mandatory game trash.
                assert_eq!(b.servers.get(site).unwrap().power, 0);
                assert_eq!((b.rig.memory(), b.rig.max_memory()), (6, 5));
                pick(&mut b, |a| a.rig == Some(0));
            }
            // Only a direct trash has both listeners in the same batch.
            // Corp priority fires first there, but cannot skip a child draw.
            let power = b.servers.get(site).unwrap().power;
            assert_eq!(power, if via_memory { 0 } else { 1 });
            assert_eq!(b.resolving, id("retribution").ok());
            assert_eq!(b.side, Side::Runner);
            assert_eq!(crate::rig::focus_id(&b), id("the_class_act").ok());
            assert!(b.deal.runner.hand.is_empty());
            pick(&mut b, |a| a.deck_position == Some(1));
            assert_eq!(b.deal.runner.hand, [id("sure_gamble").unwrap()]);
            assert_eq!(b.servers.get(site).unwrap().power, 1);
            assert_eq!(b.discard[0], [id("retribution").unwrap()]);
            assert_eq!((b.side, b.phase), (Side::Corp, Phase::Response));
            assert!(!crate::reactions::resolving(&b, "trash"));
        }
    }

    #[test]
    fn operation_memory_waits_for_game_trash_before_listeners_and_continuation() {
        let mut g = test_game(Side::Corp, &["storgotic_resonator", "game_over"], 4, 20);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        pick(&mut g, |a| a.kind == "rez");
        pass(&mut g);
        pass(&mut g);
        let site = ("remote1", false, 0);
        g.identities[RUNNER] = id("zahya_sadeghi_versatile_smuggler").unwrap();
        for name in ["borrowed_goods", "stargate", "leech", "stargate"] {
            place_paid(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 5));
        g.credits[RUNNER] = 0;
        g.rig.stole = true;
        let mut removed = g.clone();
        install_first(&mut g);
        pick(&mut g, |a| a.mode == Some("hardware"));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert_eq!(g.resolving, id("game_over").ok());
        assert_eq!(g.discard[RUNNER], [id("borrowed_goods").unwrap()]);
        assert_eq!(g.servers.first_faction_trash, Some(g.serial));
        assert_eq!(g.servers.get(site).unwrap().power, 0);
        assert_eq!(g.bad_pub, 0);
        assert_eq!(menu(&g).len(), 3);
        pick(&mut g, |a| a.rig == Some(1));
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        assert_eq!(g.servers.get(site).unwrap().power, 1);
        assert_eq!(g.bad_pub, 1);
        assert_eq!(g.discard[0], [id("game_over").unwrap()]);
        assert_eq!(g.rig.memory(), 4);

        // Removing the same chip from the game forces the same choice
        // without a Corp trash or a faction trigger.
        removed.deal.corp.hand = vec![id("scapenet").unwrap()];
        removed.credits[0] = 1;
        removed.success = true;
        install_first(&mut removed);
        pick(&mut removed, |a| a.rig == Some(0));
        assert_eq!(
            (removed.phase, removed.side),
            (Phase::RigChoice, Side::Runner)
        );
        assert_eq!(removed.resolving, id("scapenet").ok());
        assert_eq!(removed.servers.removed, [id("borrowed_goods").unwrap()]);
        pick(&mut removed, |a| a.rig == Some(1));
        assert_eq!(removed.discard[RUNNER], [id("leech").unwrap()]);
        assert_eq!(removed.servers.get(site).unwrap().power, 0);
        assert_eq!(removed.servers.first_faction_trash, None);
        assert_eq!((removed.phase, removed.side), (Phase::Response, Side::Corp));
    }

    #[test]
    fn game_over_trashes_hardware_in_order_and_spares_the_paid_copy() {
        let mut g = test_game(Side::Corp, &["game_over"], 3, 15);
        let targets = ["devil_charm", "bling", "borrowed_goods"].map(|name| id(name).unwrap());
        for target in targets {
            place_paid(&mut g, target, 0, None).unwrap();
        }
        g.rig.stole = true;
        g.credits[RUNNER] = 0;
        install_first(&mut g);
        let mut spare = g.clone();
        spare.credits[RUNNER] = 3;
        pick(&mut spare, |a| a.mode == Some("hardware"));
        pick(&mut spare, |a| a.rig == Some(1));
        assert_eq!(spare.credits[RUNNER], 0);
        assert_eq!(spare.rig.pieces.len(), 1);
        assert_eq!(spare.rig.pieces[0].id, targets[1]);
        assert_eq!(spare.discard[RUNNER], [targets[0], targets[2]]);
        pick(&mut g, |a| a.mode == Some("hardware"));
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.discard[RUNNER], targets);
        for branch in [g, spare] {
            assert_eq!(branch.rig.trashed_own, None);
            assert_eq!(branch.rig.trashed_program, None);
            assert_eq!((branch.bad_pub, branch.phase), (1, Phase::Response));
        }
    }

    #[test]
    fn game_over_loses_held_cards_in_host_order_after_all_direct_targets() {
        let mut g = test_game(Side::Corp, &["game_over"], 3, 15);
        for name in ["bling", "madani"] {
            place_paid(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        g.rig.bling.push(id("sure_gamble").unwrap());
        g.rig.madani.push(id("cleaver").unwrap());
        g.rig.stole = true;
        g.credits[RUNNER] = 0;
        install_first(&mut g);
        pick(&mut g, |a| a.mode == Some("hardware"));
        assert_eq!(
            g.discard[RUNNER],
            ["bling", "madani", "sure_gamble", "cleaver"].map(|name| id(name).unwrap())
        );
        assert!(g.rig.bling.is_empty() && g.rig.madani.is_empty());
        assert_eq!(g.rig.first_event_trash, Some(g.serial));
        assert_eq!(g.rig.trashed_program, None);
    }

    #[test]
    fn game_over_trashes_unsaved_programs_together_then_their_hosted_cards() {
        let mut runner = test_game(Side::Runner, &["muse", "gauss", "cupellation"], 4, 15);
        install_first(&mut runner);
        pick(&mut runner, |a| a.first_option.is_none());
        pick(&mut runner, |a| a.hand == Some(0));
        assert_eq!(runner.rig.nested.child(0), Some(1));
        pass(&mut runner);
        pass(&mut runner);
        install_first(&mut runner);
        pick(&mut runner, |a| a.mode == Some("decline"));
        let wage = id("wage_workers").unwrap();
        runner.rig.pieces[2].cupellation = Some(wage);
        let mut g = test_game(Side::Corp, &["game_over"], 3, 15);
        g.rig = runner.rig;
        g.rig.stole = true;
        g.credits[RUNNER] = 3;
        install_first(&mut g);
        pick(&mut g, |a| a.mode == Some("program"));
        // A hosted icebreaker is safe from direct targeting, but still
        // leaves play with its host if Muse is not saved.
        assert_eq!(
            menu(&g).iter().filter_map(|a| a.rig).collect::<Vec<_>>(),
            [0, 2]
        );
        let mut spare = g.clone();
        pick(&mut spare, |a| a.rig == Some(0));
        assert_eq!(spare.credits[RUNNER], 0);
        assert_eq!(spare.rig.nested.child(0), Some(1));
        assert_eq!(spare.discard[RUNNER], [id("cupellation").unwrap()]);
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.rig.pieces.is_empty() && g.rig.nested.links.is_empty());
        assert_eq!(
            g.discard[RUNNER],
            ["muse", "cupellation", "gauss"].map(|name| id(name).unwrap())
        );
        for branch in [g, spare] {
            assert_eq!(branch.discard[0], [wage, id("game_over").unwrap()]);
            assert_eq!(branch.rig.trashed_own, None);
            assert_eq!(branch.rig.trashed_program, Some(branch.serial));
            assert_eq!((branch.bad_pub, branch.phase), (1, Phase::Response));
        }
    }

    #[test]
    fn simulchip_cost_removes_muse_and_hosted_program_before_the_selected_hardware() {
        let mut g = test_game(
            Side::Runner,
            &["muse", "conduit", "simulchip", "simulchip"],
            4,
            15,
        );
        install_first(&mut g);
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.rig.nested.child(0), Some(1));
        for _ in 0..2 {
            pass(&mut g);
            pass(&mut g);
            install_first(&mut g);
        }
        g.rig.pieces[2].used = Some(g.serial);
        pick(&mut g, |a| a.rig == Some(3) && a.kind == "ability");
        assert!(matches!(focus_source(&g), Some(Focus::Rig(3))));
        pick(&mut g, |a| a.rig == Some(0) && a.purpose == Some("trash"));
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.rig.pieces[0].used, Some(g.serial));
        assert_eq!(
            g.discard[RUNNER],
            ["muse", "conduit", "simulchip"].map(|k| id(k).unwrap())
        );
        assert!(matches!(focus_source(&g), Some(Focus::Heap(2))));
        remove_heap(&mut g, 0);
        assert!(matches!(focus_source(&g), Some(Focus::Heap(1))));
    }

    #[test]
    fn search_focus_is_the_paid_program_even_with_identical_neighbors() {
        let smc = id("self_modifying_code").unwrap();
        let mut g = test_game(Side::Runner, &["self_modifying_code"], 4, 15);
        g.discard[RUNNER].push(smc);
        g.deal.runner.deck = vec![id("propeller").unwrap()];
        install_first(&mut g);
        pick(&mut g, |a| a.kind == "ability");
        g.discard[RUNNER].push(smc);
        assert_eq!(crate::rig::focus_id(&g), Some(smc));
        assert!(matches!(focus_source(&g), Some(Focus::Heap(1))));
        remove_heap(&mut g, 1);
        // Still visible as a prompt, but both remaining copies are different.
        assert_eq!(crate::rig::focus_id(&g), Some(smc));
        assert!(focus_source(&g).is_none());
    }

    #[test]
    fn chest_uses_the_same_trashed_copy_for_type_and_install_prompts() {
        let mut g = test_game(Side::Runner, &["the_wizards_chest"], 4, 15);
        g.deal.runner.deck = vec![id("propeller").unwrap(); 2];
        g.discard[RUNNER].push(id("the_wizards_chest").unwrap());
        install_first(&mut g);
        g.rig.successful_centrals = ALL;
        g.rig.first_success = Some(g.serial);
        pick(&mut g, |a| a.kind == "ability");
        assert!(matches!(focus_source(&g), Some(Focus::Heap(1))));
        pick(&mut g, |a| a.runner_type == Some(1));
        assert!(matches!(focus_source(&g), Some(Focus::Heap(1))));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.rig.nested.gacha_heap.is_none());
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn muse_heap_install_rebases_the_suspended_gachapon_not_the_live_child() {
        let mut g = test_game(Side::Runner, &["gachapon"], 4, 15);
        let gacha = id("gachapon").unwrap();
        g.discard[RUNNER] = vec![gacha, id("propeller").unwrap()];
        g.deal.runner.deck = vec![id("muse").unwrap(), id("sure_gamble").unwrap()];
        install_first(&mut g);
        pick(&mut g, |a| a.kind == "ability");
        assert!(matches!(focus_source(&g), Some(Focus::Heap(2))));
        pick(&mut g, |a| a.other == Some(0));
        assert!(matches!(focus_source(&g), Some(Focus::Rig(0))));
        pick(&mut g, |a| a.first_option == Some(false));
        assert!(matches!(focus_source(&g), Some(Focus::Rig(0))));
        pick(&mut g, |a| a.heap == Some(1));
        assert_eq!(g.discard[RUNNER], [gacha, gacha]);
        assert_eq!(crate::rig::focus_id(&g), Some(gacha));
        assert!(matches!(focus_source(&g), Some(Focus::Heap(1))));
        pick(&mut g, |a| a.other == Some(0));
        assert_eq!(g.phase, Phase::Response);
        assert!(g.rig.nested.gacha_heap.is_none());
    }

    #[test]
    fn arissana_does_not_trash_the_same_program_reinstalled_by_simulchip() {
        let mut g = test_game(Side::Runner, &["simulchip", "mayfly"], 4, 15);
        let identity = id("arissana_rocha_nahu_street_artist").unwrap();
        g.identities[RUNNER] = identity;
        install_first(&mut g);
        pass(&mut g);
        pass(&mut g);
        pick(&mut g, |a| a.kind == "run");
        pick(&mut g, |a| a.id == Some(identity));
        pick(&mut g, |a| a.hand == Some(0));
        let original = g.rig.pieces[1].target();
        pick(&mut g, |a| a.kind == "ability" && a.rig == Some(0));
        pick(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(1));
        pick(&mut g, |a| a.heap == Some(0));
        assert!(original.slot(&g).is_none());
        assert_eq!(g.rig.pieces[0].id, id("mayfly").unwrap());
        let replacement = g.rig.pieces[0].target();
        #[cfg(feature = "listener-audit")]
        {
            g.listener_tape = Some(Vec::new());
        }
        crate::run::finish(&mut g);
        assert_eq!(replacement.slot(&g), Some(0));
        assert_eq!(g.discard[RUNNER], [id("simulchip").unwrap()]);
        #[cfg(feature = "listener-audit")]
        assert!(
            g.listener_tape
                .unwrap()
                .contains(&"fire:runEnd:arissana_rocha_nahu_street_artist".to_string())
        );
    }

    #[test]
    fn arissana_tracks_muse_when_its_child_replaces_an_earlier_program() {
        let mut g = test_game(Side::Runner, &["cupellation", "muse", "propeller"], 4, 15);
        g.identities[RUNNER] = id("arissana_rocha_nahu_street_artist").unwrap();
        install_first(&mut g);
        pass(&mut g);
        pass(&mut g);
        pick(&mut g, |a| a.kind == "run");
        pick(&mut g, |a| a.kind == "ability");
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.mode == Some("decline"));
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(choice_phase(&g), "initiation");
        assert!(g.run.as_ref().unwrap().deferred.is_empty());
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.phase, Phase::Initiation);
        assert!(matches!(g.run.as_ref().unwrap().deferred.as_slice(),
            [run_end::Deferred::Temporary(_, target)] if target.slot(&g) == Some(0)));
        assert_eq!(g.rig.nested.child(0), Some(1));
        crate::run::finish(&mut g);
        assert!(g.rig.pieces.is_empty());
        assert_eq!(
            g.discard[RUNNER],
            ["cupellation", "muse", "propeller"].map(|name| id(name).unwrap())
        );
    }

    #[test]
    fn arissana_never_marks_the_trojan_found_by_muse() {
        let mut g = test_game(Side::Runner, &["muse", "botulus"], 4, 15);
        g.identities[RUNNER] = id("arissana_rocha_nahu_street_artist").unwrap();
        g.servers.sites[0].ice.push(crate::servers::Installed {
            instance: 1,
            faceup_agenda: false,
            id: id("palisade").unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        });
        pick(&mut g, |a| a.kind == "run");
        pick(&mut g, |a| a.kind == "ability");
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        // The trojan's host is the ice. Its program review may remove
        // Muse itself before the identity finishes resolving.
        for remove in [true, false] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                if remove {
                    a.rig == Some(0)
                } else {
                    a.mode == Some("decline")
                }
            });
            assert_eq!(branch.phase, Phase::Initiation);
            assert_eq!(branch.run.as_ref().unwrap().deferred.is_empty(), remove);
            crate::run::finish(&mut branch);
            assert_eq!(branch.discard[RUNNER], [id("muse").unwrap()]);
            assert_eq!(branch.rig.pieces.len(), 1);
            assert_eq!(branch.rig.pieces[0].id, id("botulus").unwrap());
            assert_eq!(branch.rig.pieces[0].host, Some(("hq", true, 0)));
        }
    }

    #[test]
    fn muse_rebases_while_pending_and_trashes_its_installed_child() {
        let mut g = test_game(Side::Runner, &["cupellation", "muse", "propeller"], 4, 15);
        install_first(&mut g);
        pass(&mut g);
        pass(&mut g);
        install_first(&mut g);
        pick(&mut g, |a| a.mode == Some("decline"));
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.phase, Phase::Program);
        assert_eq!(g.rig.pieces.len(), 2);
        assert_eq!(g.rig.other_program(), None);
        assert_eq!(g.rig.nested.attaching, Some(1));
        assert!(!menu(&g).iter().any(|a| a.rig == Some(1)));
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.nested.child(0), Some(1));
        assert_eq!(g.rig.memory(), 2);
        assert_eq!(hosts::path(&g, 1), "rig.0.hosted.0");
        let mut rig = g.rig.projection();
        hosts::projection(&g, &mut Value::Null, &mut rig);
        assert_eq!(rig[0]["hosted"][0]["counters"]["power"], 4);
        trash_source(&mut g, 0);
        assert!(g.rig.pieces.is_empty() && g.rig.nested.links.is_empty());
        assert_eq!(
            g.discard[RUNNER],
            ["cupellation", "muse", "propeller"].map(|name| id(name).unwrap())
        );
    }

    #[test]
    fn gachapon_preserves_the_played_event_between_past_and_new_removals() {
        let mut g = test_game(Side::Runner, &["gachapon", "jailbreak"], 4, 15);
        let earlier = id("devil_charm").unwrap();
        let event = id("jailbreak").unwrap();
        let cards = [
            "sure_gamble",
            "cleaver",
            "muse",
            "propeller",
            "overclock",
            "cupellation",
        ]
        .map(|name| id(name).unwrap());
        g.deal.runner.deck = cards.to_vec();
        g.servers.removed.push(earlier);
        install_first(&mut g);
        pass(&mut g);
        pass(&mut g);
        install_first(&mut g);
        pick(&mut g, |a| a.mode == Some("hq"));
        assert_eq!(g.phase, Phase::Initiation);
        pick(&mut g, |a| a.id == id("gachapon").ok());
        assert!(
            menu(&g)
                .iter()
                .any(|a| a.id == Some(cards[1]) && a.other == Some(3))
        );
        pick(&mut g, |a| a.mode == Some("decline"));
        for i in [2, 4, 6] {
            pick(&mut g, |a| a.other == Some(i));
        }
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(crate::run::event_slot(&g), 1);
        assert_eq!(
            crate::run::other_cards(&g, Side::Runner).collect::<Vec<_>>(),
            [earlier, event, cards[1], cards[3], cards[5]]
        );
    }

    #[test]
    fn gachapon_resumes_shuffle_selection_after_declining_esa_core_damage_trigger() {
        let mut g = test_game(Side::Runner, &["gachapon", "sure_gamble"], 4, 15);
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        g.deal.runner.deck = [
            "begemot",
            "cleaver",
            "sure_gamble",
            "overclock",
            "cupellation",
            "propeller",
        ]
        .map(|name| id(name).unwrap())
        .to_vec();
        install_first(&mut g);
        pick(&mut g, |a| a.kind == "ability");
        pick(&mut g, |a| a.other == Some(0));
        assert_eq!(g.phase, Phase::Damage);
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!(menu(&g).len(), 5);
        for slot in [0, 1, 2] {
            pick(&mut g, |a| a.other == Some(slot));
        }
        assert!(g.rig.nested.aside.is_empty());
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.runner.deck.len(), 3);
    }

    #[test]
    fn gachapon_keeps_three_distinct_physical_copies_and_restores_priority() {
        let mut g = test_game(Side::Runner, &["gachapon"], 4, 15);
        let copies = [
            "sure_gamble",
            "cleaver",
            "sure_gamble",
            "overclock",
            "cupellation",
            "propeller",
            "muse",
        ]
        .map(|name| id(name).unwrap());
        g.deal.runner.deck = copies.to_vec();
        install_first(&mut g);
        let (credits, clicks) = (g.credits[RUNNER], g.clicks[RUNNER]);
        pick(&mut g, |a| a.kind == "ability");
        assert_eq!(g.rig.nested.aside, copies[..6]);
        assert_eq!(g.deal.runner.deck, [copies[6]]);
        pick(&mut g, |a| a.other == Some(1));
        assert_eq!(
            g.credits[RUNNER],
            credits - (card(copies[1]).cost.unwrap() - 2).max(0)
        );
        assert_eq!(g.rig.pieces[0].id, copies[1]);
        pick(&mut g, |a| a.other == Some(0));
        assert!(!menu(&g).iter().any(|a| a.other == Some(0)));
        pick(&mut g, |a| a.other == Some(1));
        pick(&mut g, |a| a.other == Some(3));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.clicks[RUNNER], clicks);
        assert!(g.rig.nested.aside.is_empty());
        assert_eq!(g.servers.removed, [copies[3], copies[5]]);
        let mut expected = [copies[0], copies[2], copies[4], copies[6]];
        expected.sort();
        g.deal.runner.deck.sort();
        assert_eq!(g.deal.runner.deck, expected);
    }

    #[test]
    fn recurring_credits_are_loaded_before_lilypad_without_an_order_prompt() {
        for (name, amount) in [("azimat", 2), ("cezve", 2), ("mantle", 1)] {
            let mut g = test_game(Side::Runner, &["lilypad", name], 4, 10);
            install_first(&mut g);
            pass(&mut g);
            pass(&mut g);
            install_first(&mut g);
            assert_eq!(g.phase, Phase::RigChoice);
            assert_eq!(focus_id(&g), id("lilypad").ok());
            assert_eq!(g.rig.pieces[1].credit, amount);
            pick(&mut g, |a| a.answer == Some(true));
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.rig.pieces[1].credit, amount);
        }
    }

    #[test]
    fn cafe_activation_allocates_run_credit_before_the_hosted_install() {
        let mut g = test_game(Side::Runner, &["paules_cafe", "revolver"], 4, 20);
        install_first(&mut g);
        pass(&mut g);
        pass(&mut g);
        pick(&mut g, |a| a.ability_mode == Some("host"));
        pick(&mut g, |a| a.hand == Some(0));
        pass(&mut g);
        pass(&mut g);
        g.bad_pub = 1;
        g.credits[1] = 4;
        pick(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        pick(&mut g, |a| a.ability_mode == Some("install"));
        assert_eq!(
            menu(&g).iter().map(|a| a.contribution).collect::<Vec<_>>(),
            [Some(1), Some(0)]
        );
        assert_eq!(focus_id(&g), None);
        assert_eq!(focus(&g), Value::Null);
        for n in [1, 0] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.contribution == Some(n));
            assert_eq!(branch.credits[1], 3 + n);
            assert_eq!(branch.run.as_ref().unwrap().credits, 1 - n);
            assert_ne!(branch.rig.pieces[0].used, Some(branch.serial));
            pick(&mut branch, |a| a.rig_hosted == Some(0));
            if n == 0 {
                pick(&mut branch, |a| a.contribution == Some(1));
            }
            assert_eq!(branch.phase, Phase::Initiation);
            assert_eq!(branch.rig.pieces[1].id, id("revolver").unwrap());
            assert_eq!(branch.credits[1], 2);
        }
    }

    #[test]
    fn lilypad_and_simulchip_resume_the_same_run_after_ordered_reactions() {
        let mut g = test_game(Side::Runner, &["lilypad", "simulchip"], 4, 15);
        for _ in 0..2 {
            install_first(&mut g);
            pass(&mut g);
            pass(&mut g);
        }
        g.discard[RUNNER].push(id("fermenter").unwrap());
        g.rig.trashed_program = Some(g.serial);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        pick(&mut g, |a| a.id == id("simulchip").ok());
        pick(&mut g, |a| a.heap == Some(0));
        assert_eq!(g.phase, Phase::Trigger);
        assert_eq!(trigger_phase(&g), "initiation");
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(choice_phase(&g), "initiation");
        assert_eq!(focus_id(&g), id("lilypad").ok());
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.run.unwrap().server, "rd");
        assert_eq!(g.rig.pieces[1].virus, Some(1));
    }

    #[test]
    fn lilypad_may_draw_before_install_trigger_counters_only_on_first_program() {
        let mut g = test_game(
            Side::Runner,
            &["lilypad", "propeller", "cupellation"],
            4,
            20,
        );
        install_first(&mut g);
        pass(&mut g);
        pass(&mut g);
        let cards = g.deal.runner.hand.len();
        install_first(&mut g);
        assert_eq!(g.phase, Phase::Trigger);
        assert_eq!(g.rig.pieces[1].power, None);
        pick(&mut g, |a| a.rig == Some(0));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.deal.runner.hand.len(), cards);
        assert_eq!(g.rig.pieces[1].power, Some(4));
        pass(&mut g);
        pass(&mut g);
        install_first(&mut g);
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.phase, Phase::Response);
    }
}
