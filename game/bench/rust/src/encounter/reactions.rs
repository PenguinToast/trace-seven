//! Damage suspends the caller until all resulting choices have resolved.
//! The heap indices refer to cards actually trashed by this damage instance.
use super::*;
use crate::reactions::{DamageListener, Source, Trash, Window, resume, triggers};

const ESA: &str = "esa_afontov_eco_insurrectionist";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Resume {
    LightTheFire,
    RunStart,
    #[cfg(test)]
    Unsupported,
    #[cfg(test)]
    Install,
    InstallQueue(&'static str),
    Reaction(&'static str),
    Event,
    Operation,
    CompleteImage(CardId),
    Fired,
    Detached(Phase),
    EncounterPriority,
    StickAndPoke {
        detached: bool,
    },
    ThenTag(u8),
    Karuna,
    Diviner(bool),
    Saisentan(bool),
    CorpTurn,
    Score(Phase),
    CorpAction,
    SacrificeZone,
    Argus,
    Phat(Phase),
    Ambush,
    Bangun,
    IceRez(Phase),
    Access,
    Thule,
    Stolen(CardId),
    Upkeep,
    Audrey(Phase),
    Shelter(&'static str),
    Methuselah(usize),
    Carnivore(usize),
    Eye,
    Abaasy,
    Moshing,
    Price,
}

#[derive(Clone, Debug)]
enum Prompt {
    FirstDraw {
        selection: crate::rig::draw::Selection,
        sabotage: bool,
    },
    Receipts,
    Prevent(prevention::Prevention),
    Buffer {
        slot: usize,
        start: usize,
    },
    Offer(Option<usize>),
    Sabotage(Vec<usize>),
}

#[derive(Clone, Debug)]
pub(crate) struct Reaction {
    resume: Resume,
    prompt: Prompt,
    heap_start: usize,
    suspended: bool,
    // A damage listener can itself deal damage. Allocate only when a child
    // actually suspends its parent for another response.
    parent: Option<Box<Reaction>>,
}

impl Reaction {
    fn new(resume: Resume, prompt: Prompt) -> Self {
        Self {
            resume,
            prompt,
            heap_start: 0,
            suspended: false,
            parent: None,
        }
    }

    pub(crate) fn run_phase(&self) -> &'static str {
        match self.resume {
            Resume::Fired
            | Resume::EncounterPriority
            | Resume::StickAndPoke { .. }
            | Resume::ThenTag(_)
            | Resume::Diviner(_)
            | Resume::Saisentan(_)
            | Resume::Karuna
            | Resume::Abaasy => "encounter-ice",
            Resume::IceRez(Phase::Agenda) => "breach",
            Resume::IceRez(phase) | Resume::Detached(phase) => phase.name(),
            Resume::Methuselah(_) | Resume::RunStart => "initiation",
            Resume::SacrificeZone | Resume::Argus => "success",
            Resume::Access
            | Resume::Thule
            | Resume::Stolen(_)
            | Resume::Ambush
            | Resume::Bangun
            | Resume::Phat(_)
            | Resume::Carnivore(_)
            | Resume::Eye => "breach",
            Resume::Audrey(phase) => phase.name(),
            Resume::InstallQueue(phase) | Resume::Reaction(phase) | Resume::Shelter(phase) => phase,
            _ => unreachable!(),
        }
    }

    fn open(self, g: &mut Game) {
        g.phase = Phase::Damage;
        g.side = match self.prompt {
            Prompt::Sabotage(_) => Side::Corp,
            Prompt::Prevent(window) => window.side(),
            _ => Side::Runner,
        };
        g.damage = Some(self);
    }

    fn next_receipt(mut self, g: &mut Game) -> Result<(), &'static str> {
        self.prompt = Prompt::Receipts;
        g.damage = Some(self);
        resume(g)
    }

    fn advance(self, g: &mut Game) -> Result<(), &'static str> {
        g.side = Side::Runner;
        if let Some(parent) = self.parent {
            return parent.next_receipt(g);
        }
        match self.resume {
            #[cfg(test)]
            Resume::Unsupported => return Err("Unsupported suspended damage"),
            Resume::RunStart => g.phase = Phase::Initiation,
            #[cfg(test)]
            Resume::Install => {
                g.phase = Phase::Response;
                crate::rig::resume_paid_install(g)?;
            }
            Resume::InstallQueue(_) => {
                g.phase = Phase::Trigger;
                return crate::rig::resume_triggers(g);
            }
            Resume::Reaction(_) => return crate::reactions::resume(g),
            Resume::LightTheFire => crate::rig::fire::after_damage(g),
            Resume::Event => {
                let name = card(g.resolving.ok_or("Missing damage event")?).id.as_str();
                return crate::effects::after_cost(g, name);
            }
            Resume::Operation => return crate::effects::after_operation_damage(g),
            Resume::CompleteImage(_) => {
                // A matching hit repeats the name choice with the operation
                // still in play. Nonmatches were converted to Operation.
                g.side = Side::Corp;
                g.phase = Phase::Effect;
            }
            Resume::StickAndPoke { detached } => return super::row::draw_after_damage(g, detached),
            Resume::Detached(phase) => return crate::servers::roots::detached::finish(g, phase),
            Resume::Fired | Resume::ThenTag(_) => {
                g.phase = Phase::EncounterIce;
                if let Resume::ThenTag(n) = self.resume
                    && crate::identity::take_tags(g, n)?
                {
                    return Ok(());
                }
                return super::resolve(g);
            }
            Resume::EncounterPriority => return super::priority(g),
            Resume::Karuna => g.phase = Phase::EncounterChoice,
            Resume::Saisentan(matched) => {
                g.phase = Phase::EncounterIce;
                if matched && take(g, 1, false, Side::Corp, Resume::Fired)? {
                    return Ok(());
                }
                return super::resolve(g);
            }
            Resume::Diviner(odd) => {
                g.phase = Phase::EncounterIce;
                if !odd {
                    return super::resolve(g);
                }
                return crate::rig::Stop::Fire.attempt(g);
            }
            Resume::Score(phase) => {
                g.phase = phase;
                g.side = Side::Corp;
                return crate::identity::after_score(g);
            }
            Resume::CorpAction => {
                // A paid damage ability still gets its normal response window,
                // including when it spent the last click of the turn.
                g.side = Side::Corp;
                g.phase = Phase::Response;
            }
            Resume::Argus | Resume::SacrificeZone => return crate::reactions::resume(g),
            Resume::CorpTurn => {
                g.phase = Phase::Start;
                g.side = Side::Corp;
                return crate::reactions::resume(g);
            }
            Resume::Phat(phase) => {
                g.phase = phase;
                g.side = Side::Corp;
                return crate::servers::roots::after_phat(g, phase);
            }
            Resume::Ambush | Resume::Bangun => {
                g.phase = Phase::Access;
                if matches!(self.resume, Resume::Bangun) {
                    return crate::run::breach_cards::tags(g, 1);
                }
            }
            Resume::IceRez(_) => return crate::approach::finish_ice_prompt(g),
            Resume::Access => return crate::run::next(g),
            Resume::Thule | Resume::Stolen(_) => {
                return crate::reactions::resume(g);
            }
            Resume::Upkeep => return crate::rig::companions::resume(g),
            Resume::Audrey(_) => return crate::rig::audrey_paid(g),
            Resume::Shelter(_) => return crate::rig::resources::after_mill(g),
            Resume::Methuselah(i) => return crate::rig::resources::store(g, i),
            Resume::Carnivore(slot) => return crate::run::finish_carnivore(g, slot),
            Resume::Eye => return crate::run::finish_eye(g),
            Resume::Abaasy => {
                return crate::rig::draw::then(g, 1, Phase::EncounterIce, crate::reactions::resume);
            }
            Resume::Moshing => return crate::rig::economy::after_moshing(g),
            Resume::Price => crate::effects::after_price(g),
        }
        Ok(())
    }
}

// Every trash target has a receipt. Its own ability precedes identity and
// installed listeners, then the single damage receipt follows the whole batch.
// Match first-use flags before any player can recover a copy or draw a card.
fn receipts(
    g: &mut Game,
    start: usize,
    source: Side,
    parent: Resume,
    core: Option<bool>,
) -> Result<bool, &'static str> {
    let event = if core.is_some() { "damage" } else { "trash" };
    let mut w = Window::nested(g, event, Phase::Damage, finish_receipts);
    let buffer = crate::rig::heap::first_trash(g);
    let hiram = source == Side::Runner
        && crate::identity::text(g, Side::Runner) == "hiram_0mission_svensson_shadow_of_the_past";
    for (i, &id) in g.discard[1].iter().enumerate().skip(start) {
        if crate::reactions::triggers(id).trash {
            w.push(Source::heap(g, i)?, "trash", offer);
        }
        if hiram && card(id).kind == Kind::Hardware {
            w.push_for(
                Source::identity(g, Side::Runner),
                "trash",
                Some(crate::game::TriggerSubject::Heap(i)),
                |g, _| {
                    // The private look resolves without a decision or a change to R&D.
                    resume(g)
                },
            );
        }
        let first_event = card(id).kind == Kind::Event
            && g.rig.first_event_trash.replace(g.serial) != Some(g.serial);
        if first_event || (i == start && buffer.is_some()) {
            for (slot, piece) in g.rig.pieces.iter().enumerate() {
                if triggers(piece.id).on_trash.is_none() {
                    continue;
                }
                if i == start && buffer == Some(slot) {
                    w.push(Source::rig(g, slot)?, "trash", recover);
                } else if first_event && triggers(piece.id).on_trash == Some(Trash::Aniccam) {
                    w.push(Source::rig(g, slot)?, "trash", aniccam);
                }
            }
        }
    }
    if source == Side::Corp {
        // Paid and printed rows have separate rules. Only the added damage
        // row can match this nonrecursive listener, on its original ice.
        let sentry = if matches!(parent, Resume::StickAndPoke { detached: false })
            && triggers(current(g).ice).on_trash == Some(Trash::Saisentan)
            && printed::hit(g)
        {
            Some(current(g).site)
        } else {
            None
        };
        let resonator = crate::servers::roots::utility::storgotic(g, start);
        if sentry.is_some() || resonator.is_some() {
            // Match.appendServerCards visits ice then roots in each server.
            for server in g.servers.iter() {
                if let Some(site) = sentry.filter(|s| s.0 == server.id) {
                    w.push(Source::installed(g, site)?, "trash", bonus_damage);
                }
                if let Some(site) = resonator.filter(|s| s.0 == server.id) {
                    w.push(Source::installed(g, site)?, "trash", |g, a| {
                        crate::servers::roots::utility::charge_storgotic(g, a.site.unwrap())?;
                        resume(g)
                    });
                }
            }
        }
    }
    if let Some(core) = core {
        if core
            && !g.delayed.esa
            && triggers(g.identities[1]).on_damage == Some(DamageListener::Esa)
        {
            // A first occurrence still counts during Direct Access, but
            // a blank identity cannot participate in the reaction order.
            g.delayed.esa = true;
            if let Some(esa) = Source::active_identity(g, Side::Runner) {
                w.push(esa, "damage", offer);
            }
        }
        if source == Side::Corp
            && triggers(g.identities[0]).on_damage == Some(DamageListener::Clones)
            && let Some(clones) = Source::active_identity(g, Side::Corp)
        {
            w.push(clones, "damage", |g, _| {
                g.servers.clone_power = g.servers.clone_power.saturating_add(1);
                resume(g)
            });
        }
    }
    if w.is_empty() {
        return Ok(false);
    }
    let mut state = Reaction::new(parent, Prompt::Receipts);
    state.heap_start = start;
    g.damage = Some(state);
    w.start(g)?;
    if g.winner.is_some() {
        // A matched ability can itself inflict lethal damage. Its caller
        // must stop even when neither damage packet opened a prompt.
        return Ok(true);
    }
    // A synchronous batch returns to the calling instruction. Only a prompt
    // transfers responsibility for its continuation to the window.
    let Some(state) = &mut g.damage else {
        return Ok(false);
    };
    #[cfg(test)]
    if matches!(parent, Resume::Unsupported) {
        return Err("Unsupported damage reaction continuation");
    }
    if let Resume::Stolen(id) = parent {
        g.run.as_mut().unwrap().stolen_focus = Some(id);
    }
    // An immediate listener may already have opened its own child prompt.
    // Suspend the receipt that belongs to this caller in that case.
    let mut outer = state;
    while let Some(ref mut parent) = outer.parent {
        outer = parent;
    }
    outer.suspended = true;
    Ok(true)
}

fn bonus_damage(g: &mut Game, _: Action) -> Result<(), &'static str> {
    let parent = g.damage.take().ok_or("Missing parent damage")?;
    if take(g, 1, false, Side::Corp, Resume::Reaction("encounter-ice"))? {
        if g.winner.is_none() {
            g.damage.as_mut().ok_or("Missing child damage")?.parent = Some(Box::new(parent));
        }
        return Ok(());
    }
    parent.next_receipt(g)
}

fn finish_receipts(g: &mut Game) -> Result<(), &'static str> {
    let state = g.damage.take().ok_or("Missing damage receipts")?;
    if state.suspended {
        return state.advance(g);
    }
    Ok(())
}

fn offer(g: &mut Game, a: Action) -> Result<(), &'static str> {
    g.damage.as_mut().unwrap().prompt = Prompt::Offer(a.heap);
    Ok(())
}

fn recover(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let state = g.damage.as_mut().unwrap();
    state.prompt = Prompt::Buffer {
        slot: a.rig.unwrap(),
        start: state.heap_start,
    };
    Ok(())
}

fn aniccam(g: &mut Game, _: Action) -> Result<(), &'static str> {
    if let Some(selection) = crate::rig::draw::damage_draw(g, 1)? {
        g.damage.as_mut().unwrap().prompt = Prompt::FirstDraw {
            selection,
            sabotage: false,
        };
        return Ok(());
    }
    g.deal.draw(false, 1)?;
    resume(g)
}

/// The last batch of cards trashed from the grip or stack outside damage.
pub(crate) fn grip_trash(g: &mut Game, heap: usize, resume: Resume) -> Result<bool, &'static str> {
    if g.damage.is_some() {
        return Err("Unsupported nested grip trash reaction");
    }
    // Vera and the ice reveal are Corp effects, even on the Runner's turn.
    let source = match resume {
        Resume::Fired | Resume::Access | Resume::Score(_) | Resume::Stolen(_) => Side::Corp,
        _ => Side::Runner,
    };
    receipts(g, heap, source, resume, None)
}

/// True when the caller must stop for a prompt or a flatline.
pub(crate) fn take(
    g: &mut Game,
    n: usize,
    core: bool,
    source: Side,
    resume: Resume,
) -> Result<bool, &'static str> {
    if n == 0 {
        return Ok(false);
    }
    if g.damage.is_some() {
        return Err("Unsupported nested damage");
    }
    if !core && let Some(window) = prevention::Prevention::begin(g, n, source)? {
        #[cfg(test)]
        if matches!(resume, Resume::Unsupported) {
            return Err("Unsupported damage prevention continuation");
        }
        if let Resume::Stolen(id) = resume {
            g.run.as_mut().unwrap().stolen_focus = Some(id);
        }
        Reaction::new(resume, Prompt::Prevent(window)).open(g);
        return Ok(true);
    }
    suffer(g, n, core, source, resume)
}

/// Match.damage(cost=true) skips prevention. Even when a Corp card offers
/// the choice, the Runner pays and owns the resulting trash and damage.
pub(crate) fn pay_net_damage(g: &mut Game, n: usize, resume: Resume) -> Result<bool, &'static str> {
    if g.damage.is_some() {
        return Err("Unsupported nested damage");
    }
    suffer(g, n, false, Side::Runner, resume)
}

/// Topan and printed install abilities deal Runner-sourced meat or core
/// damage. Neither opens net prevention, even when installed during a run.
pub(crate) fn install_damage(
    g: &mut Game,
    n: usize,
    core: bool,
    phase: &'static str,
) -> Result<(), &'static str> {
    if g.damage.is_some() {
        return Err("Unsupported nested install damage");
    }
    suffer(g, n, core, Side::Runner, Resume::InstallQueue(phase)).map(|_| ())
}

/// Meat damage cannot be prevented by Airblade even during a run.
pub(crate) fn meat(g: &mut Game, n: usize, resume: Resume) -> Result<(), &'static str> {
    if g.damage.is_some() {
        return Err("Unsupported nested damage");
    }
    suffer(g, n, false, Side::Corp, resume).map(|_| ())
}

// Resolve conditions on the actual damage before an optional reaction
// (e.g. Buffer Drive) can move the damaged copy elsewhere. No damage means
// no match, even when the previous card on top of the heap would qualify.
fn after_hit(g: &Game, resume: Resume, start: usize) -> Resume {
    match resume {
        Resume::Diviner(_) => Resume::Diviner(g.discard[1].len() > start && super::diviner_ends(g)),
        Resume::Saisentan(_) => {
            Resume::Saisentan(g.discard[1].len() > start && super::printed::hit(g))
        }
        Resume::CompleteImage(id) if g.discard[1].get(start) != Some(&id) => Resume::Operation,
        other => other,
    }
}

fn suffer(
    g: &mut Game,
    n: usize,
    core: bool,
    source: Side,
    resume: Resume,
) -> Result<bool, &'static str> {
    if n == 0 {
        return Ok(false);
    }
    // Match.sufferDamage never samples or trashes cards for a lethal hit.
    if n > g.deal.runner.hand.len() {
        if let Some(r) = &mut g.run {
            // A removed ice already has no encounter record. A lethal hit
            // ends play before priority can update the run to movement.
            match resume {
                Resume::Reaction(phase) => r.lost_in_window = Some(phase),
                Resume::EncounterPriority => {
                    r.lost_in_window = Some("encounter-ice");
                }
                Resume::Detached(phase) => r.lost_in_window = Some(phase.name()),
                _ => {}
            }
        }
        g.phase = Phase::Finished;
        g.winner = Some(Side::Corp);
        g.reason = Some("flatline");
        return Ok(true);
    }
    if core {
        // A negative maximum is legal until the Runner's discard phase.
        g.core += n as u8;
    }
    let start = g.discard[1].len();
    for _ in 0..n {
        if let Some(samples) = &mut g.samples {
            samples.push(g.deal.runner.hand.len());
        }
        let i = g.deal.chance.random(g.deal.runner.hand.len());
        let id = g.deal.runner.hand.remove(i);
        g.discard[1].push(id);
    }
    let resume = after_hit(g, resume, start);
    receipts(g, start, source, resume, Some(core))
}

fn source(g: &Game, heap: Option<usize>) -> CardId {
    heap.map_or(g.identities[1], |i| g.discard[1][i])
}

pub(crate) fn focus_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source;
    match &g.damage.as_ref()?.prompt {
        Prompt::Prevent(window) => Some(window.focus_source()),
        Prompt::FirstDraw { selection, .. } => Some(Source::Rig(selection.slot)),
        Prompt::Buffer { slot, .. } => Some(Source::Rig(*slot)),
        Prompt::Offer(Some(slot)) => Some(Source::Heap(*slot)),
        _ => None,
    }
}

pub(crate) fn focus(g: &Game) -> Value {
    match g.damage.as_ref().unwrap().prompt {
        Prompt::Prevent(window) => window.focus(g),
        Prompt::FirstDraw { selection, .. } => {
            crate::rig::credits::installed_focus(g, selection.slot)
        }
        Prompt::Buffer { slot, .. } => crate::rig::credits::installed_focus(g, slot),
        Prompt::Offer(heap) => json!({"id":card(source(g, heap)).id}),
        _ => Value::Null,
    }
}

pub(crate) fn options(g: &Game, out: &mut Vec<Action>) {
    let state = g.damage.as_ref().unwrap();
    match &state.prompt {
        Prompt::FirstDraw { selection, .. } => selection.options(g, out),
        Prompt::Receipts => unreachable!("Shared damage order"),
        Prompt::Buffer { start, .. } => crate::rig::heap::options(g, Some(*start), out),
        Prompt::Prevent(window) => window.options(g, out),
        Prompt::Offer(_) => out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        })),
        Prompt::Sabotage(picked) => crate::effects::sabotage_options(g, picked, 2, out),
    }
}

pub(crate) fn apply(g: &mut Game, action: Action) -> Result<(), &'static str> {
    let mut menu = Vec::new();
    options(g, &mut menu);
    if !menu.contains(&action) {
        return Err("Invalid damage reaction");
    }
    let mut state = g.damage.take().unwrap();
    match &mut state.prompt {
        Prompt::FirstDraw {
            selection,
            sabotage: esa,
        } => {
            selection.resolve(g, action)?;
            if *esa {
                if !g.deal.corp.hand.is_empty() {
                    state.prompt = Prompt::Sabotage(Vec::new());
                    state.open(g);
                    return Ok(());
                }
                return sabotage(g, Vec::new(), state);
            }
        }
        Prompt::Buffer { start, .. } => {
            crate::rig::heap::recover(g, Some(*start), action)?;
        }
        Prompt::Prevent(window) => {
            if window.answer(g, action)? {
                state.open(g);
                return Ok(());
            }
            let start = g.discard[1].len();
            if suffer(g, window.remaining, false, window.source, state.resume)? {
                if let Some(parent) = state.parent
                    && g.winner.is_none()
                {
                    g.damage
                        .as_mut()
                        .ok_or("Missing post-prevention damage")?
                        .parent = Some(parent);
                }
                return Ok(());
            }
            state.resume = after_hit(g, state.resume, start);
            return state.advance(g);
        }
        Prompt::Offer(heap) if action.answer == Some(true) => {
            match card(source(g, *heap)).id.as_str() {
                "strike_fund" => g.credits[1] += 2,
                "steelskin_scarring" => {
                    if let Some(selection) = crate::rig::draw::damage_draw(g, 2)? {
                        state.prompt = Prompt::FirstDraw {
                            selection,
                            sabotage: false,
                        };
                        state.open(g);
                        return Ok(());
                    }
                    g.deal.draw(false, 2)?;
                }
                ESA => {
                    if let Some(selection) = crate::rig::draw::damage_draw(g, 1)? {
                        state.prompt = Prompt::FirstDraw {
                            selection,
                            sabotage: true,
                        };
                        state.open(g);
                        return Ok(());
                    }
                    g.deal.draw(false, 1)?;
                    if !g.deal.corp.hand.is_empty() {
                        state.prompt = Prompt::Sabotage(Vec::new());
                        state.open(g);
                        return Ok(());
                    }
                    return sabotage(g, Vec::new(), state);
                }
                _ => return Err("Unknown damage reaction"),
            }
        }
        Prompt::Offer(_) => {}
        Prompt::Receipts => unreachable!("Shared damage order"),
        Prompt::Sabotage(picked) => {
            if let Some(i) = action.hand {
                picked.push(i);
                if picked.len() < 2.min(g.deal.corp.hand.len()) {
                    state.open(g);
                    return Ok(());
                }
            }
            let picked = std::mem::take(picked);
            return sabotage(g, picked, state);
        }
    }
    state.next_receipt(g)
}

fn sabotage(g: &mut Game, picked: Vec<usize>, mut state: Reaction) -> Result<(), &'static str> {
    let resume = state.resume;
    if matches!(
        resume,
        Resume::Access | Resume::Thule | Resume::Ambush | Resume::Stolen(_)
    ) {
        let run = g.run.as_ref().ok_or("Missing sabotage breach")?;
        if run.flagship.is_some()
            || (matches!(resume, Resume::Ambush)
                && !run.root
                && !g.effect.aside_access
                && run.access_server() != "archives")
        {
            return Err("Unsupported sabotage during a restricted or unresolved access");
        }
    }
    // The Corp may order printed trash abilities with Âu Cơ before Esa's
    // damage instruction (and its remaining listeners) can finish.
    state.prompt = Prompt::Sabotage(Vec::new());
    state.open(g);
    crate::effects::sabotage_trash(g, &picked, 2, |g| {
        g.damage
            .take()
            .ok_or("Missing Esa damage reaction")?
            .next_receipt(g)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::game::TriggerSubject;

    fn menu(g: &Game) -> Vec<Action> {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        rows
    }

    fn install(g: &mut Game) {
        for kind in ["play", "continue", "continue"] {
            let action = menu(g).into_iter().find(|a| a.kind == kind).unwrap();
            g.apply(action).unwrap();
        }
    }

    #[test]
    fn prevention_focus_follows_the_offer_as_priority_changes() {
        use crate::tensor::focus::Source;
        let mut g =
            crate::menu::test_game(Side::Runner, &["buffer_drive", "airbladex_jsrf_ed"], 4, 12);
        install(&mut g);
        install(&mut g);
        let run = menu(&g)
            .into_iter()
            .find(|a| a.kind == "run" && a.server == Some("hq"))
            .unwrap();
        g.apply(run).unwrap();
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: Vec::new(),
            root: vec![Installed {
                instance: 3,
                faceup_agenda: false,
                id: id("prana_condenser").unwrap(),
                rezzed: true,
                advancement: 0,
                credit: 0,
                power: 0,
                extra: Default::default(),
                serial: 1,
                seen: false,
            }],
        });
        assert!(take(&mut g, 2, false, Side::Corp, Resume::RunStart).unwrap());
        assert_eq!(focus_source(&g), Some(Source::Rig(1)));
        assert_eq!(focus(&g)["id"], "airbladex_jsrf_ed");
        let decline = menu(&g)
            .into_iter()
            .find(|a| a.contribution == Some(0))
            .unwrap();
        g.apply(decline).unwrap();
        assert_eq!(focus_source(&g), Some(Source::Site(("remote1", false, 0))));
        assert_eq!(focus(&g)["id"], "prana_condenser");
        let prevent = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(true))
            .unwrap();
        g.apply(prevent).unwrap();
        assert_eq!(focus_source(&g), Some(Source::Rig(1)));
        assert_eq!(focus(&g)["id"], "airbladex_jsrf_ed");
        assert_eq!(menu(&g).len(), 2); // Only one damage remains.
    }

    #[test]
    fn first_trashed_event_matches_hardware_in_install_order_before_any_recovery() {
        for hardware in [["buffer_drive", "aniccam"], ["aniccam", "buffer_drive"]] {
            let mut g = crate::menu::test_game(
                Side::Runner,
                &[hardware[0], hardware[1], "strike_fund"],
                4,
                12,
            );
            install(&mut g);
            install(&mut g);
            let credits = g.credits[1];
            let drawn = g.deal.runner.deck[0];
            assert!(take(&mut g, 1, false, Side::Corp, Resume::Install).unwrap());
            let order = menu(&g);
            assert_eq!(order.len(), 3);
            assert_eq!(order[0].heap, Some(0));
            assert_eq!((order[1].rig, order[2].rig), (Some(0), Some(1)));
            assert!(order.iter().all(|a| a.trigger == Some("trash")));
            let buffer = order
                .into_iter()
                .find(|a| a.id == id("buffer_drive").ok())
                .unwrap();
            g.apply(buffer).unwrap();
            assert!(g.deal.runner.hand.is_empty());
            g.apply(menu(&g)[0]).unwrap();
            assert_eq!(g.deal.runner.hand, [drawn]);
            assert_eq!(g.deal.runner.deck.last(), Some(&id("strike_fund").unwrap()));
            assert_eq!(g.credits[1], credits);
            assert!(g.damage.is_none() && !crate::reactions::resolving(&g, "damage"));
        }
    }

    #[test]
    fn recovering_one_hardware_only_rebases_the_hiram_labels() {
        let mut g = crate::menu::test_game(
            Side::Runner,
            &["buffer_drive", "simulchip", "madani"],
            4,
            12,
        );
        g.identities[1] = id("hiram_0mission_svensson_shadow_of_the_past").unwrap();
        install(&mut g);
        assert!(take(&mut g, 2, false, Side::Runner, Resume::Install).unwrap());
        let order = menu(&g);
        assert_eq!(order[0].trigger_subject, Some(TriggerSubject::Heap(0)));
        assert_eq!(order[1].rig, Some(0));
        assert_eq!(order[2].trigger_subject, Some(TriggerSubject::Heap(1)));
        g.apply(order[1]).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        let pending = menu(&g);
        assert_eq!(pending.len(), 2);
        assert_eq!(pending[0].trigger_subject, None);
        assert_eq!(pending[1].trigger_subject, Some(TriggerSubject::Heap(0)));
        g.apply(pending[1]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert!(g.damage.is_none());
    }
}

#[test]
fn last_click_damage_returns_to_corp_priority_after_grip_reaction() {
    let mut g = crate::menu::test_game(Side::Corp, &[], 0, 5);
    g.deal.runner.hand = vec![crate::catalog::id("strike_fund").unwrap()];
    assert!(take(&mut g, 1, false, Side::Corp, Resume::CorpAction).unwrap());
    assert_eq!((g.phase, g.side), (Phase::Damage, Side::Runner));
    for answer in [true, false] {
        let mut branch = g.clone();
        let mut menu = Vec::new();
        branch.actions(&mut menu);
        let choice = menu.iter().find(|a| a.answer == Some(answer)).unwrap();
        branch.apply(*choice).unwrap();
        assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
        for _ in 0..2 {
            branch.actions(&mut menu);
            let pass = menu.iter().find(|a| a.kind == "continue").unwrap();
            branch.apply(*pass).unwrap();
        }
        branch.actions(&mut menu);
        assert_eq!(menu[0].kind, "end-turn");
    }
}
