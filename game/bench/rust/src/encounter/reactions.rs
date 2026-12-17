//! Damage suspends the caller until all resulting choices have resolved.
//! The heap indices refer to cards actually trashed by this damage instance.
use super::*;

const ESA: &str = "esa_afontov_eco_insurrectionist";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Resume {
    LightTheFire,
    RunStart,
    Unsupported,
    #[cfg(test)]
    Install,
    InstallQueue(&'static str),
    Reaction(&'static str),
    PaidAccess,
    Event,
    Operation,
    CompleteImage(CardId),
    Fired,
    Seraph,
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
    Hostile,
    Chisel,
    Upkeep,
    Audrey(Phase),
    Shelter(Phase),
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
    Aniccam(usize),
    Hiram(usize),
    Prana {
        site: Site,
        n: usize,
        source: Side,
    },
    Prevent {
        slot: usize,
        n: usize,
        source: Side,
    },
    Buffer {
        slot: usize,
        start: usize,
    },
    Order,
    CorpOrder(Site),
    Offer(Option<usize>),
    Sabotage(Vec<usize>),
}

impl Prompt {
    fn order(&self, g: &Game, repeated: bool) -> Action {
        let (id, rig, heap, trigger) = match *self {
            Self::Buffer { slot, .. } => (g.rig.pieces[slot].id, Some(slot), None, "trash"),
            Self::Aniccam(slot) => (g.rig.pieces[slot].id, Some(slot), None, "trash"),
            Self::Hiram(_) => (g.identities[1], None, None, "trash"),
            Self::Offer(Some(i)) => (g.discard[1][i], None, Some(i), "trash"),
            Self::Offer(None) => (g.identities[1], None, None, "damage"),
            _ => unreachable!("Only triggered abilities can be ordered"),
        };
        Action {
            kind: "choice",
            purpose: Some("order"),
            trigger: Some(trigger),
            id: Some(id),
            rig,
            heap,
            // Only a repeated trigger names the public heap card. The
            // reaction source stays the identity, never a hidden deck slot.
            trigger_subject: match *self {
                Self::Hiram(i) if repeated => Some(crate::game::TriggerSubject::Heap(i)),
                _ => None,
            },
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Reaction {
    resume: Resume,
    // Each occurrence is queued in its original order, including Buffer Drive
    // immediately after the first trashed card's own ability, if any.
    waiting: Vec<Prompt>,
    prompt: Prompt,
    clone_power: bool,
    storgotic: Option<Site>,
}

impl Reaction {
    pub(crate) fn run_phase(&self) -> &'static str {
        match self.resume {
            Resume::Fired
            | Resume::Seraph
            | Resume::StickAndPoke { .. }
            | Resume::Chisel
            | Resume::ThenTag(_)
            | Resume::Diviner(_)
            | Resume::Saisentan(_)
            | Resume::Karuna
            | Resume::Abaasy => "encounter-ice",
            Resume::IceRez(Phase::Agenda) => "breach",
            Resume::IceRez(phase) => phase.name(),
            Resume::Methuselah(_) | Resume::RunStart => "initiation",
            Resume::SacrificeZone | Resume::Argus => "success",
            Resume::Access
            | Resume::Thule
            | Resume::PaidAccess
            | Resume::Hostile
            | Resume::Stolen(_)
            | Resume::Ambush
            | Resume::Bangun
            | Resume::Phat(_)
            | Resume::Carnivore(_)
            | Resume::Eye => "breach",
            Resume::Audrey(phase) | Resume::Shelter(phase) => phase.name(),
            Resume::InstallQueue(phase) | Resume::Reaction(phase) => phase,
            _ => unreachable!(),
        }
    }

    fn open(self, g: &mut Game) {
        g.phase = Phase::Damage;
        g.side = if matches!(
            self.prompt,
            Prompt::Sabotage(_) | Prompt::Prana { .. } | Prompt::CorpOrder(_)
        ) {
            Side::Corp
        } else {
            Side::Runner
        };
        g.damage = Some(self);
    }

    fn clone_counter(&mut self, g: &mut Game) {
        if std::mem::take(&mut self.clone_power) {
            g.servers.clone_power = g.servers.clone_power.saturating_add(1);
        }
    }

    // The active player exhausts their queue before the other player's
    // counters appear, even though both Corp effects are automatic alone.
    fn pending(&mut self, g: &mut Game) -> Result<bool, &'static str> {
        if g.active == Side::Corp && self.corp_order(g)? {
            return Ok(true);
        }
        automatic_if_last(g, &mut self.waiting)?;
        if !self.waiting.is_empty() {
            self.prompt = if self.waiting.len() == 1 {
                self.waiting.pop().unwrap()
            } else {
                Prompt::Order
            };
            return Ok(true);
        }
        self.corp_order(g)
    }

    fn corp_order(&mut self, g: &mut Game) -> Result<bool, &'static str> {
        if let Some(site) = self.storgotic {
            if self.clone_power {
                self.prompt = Prompt::CorpOrder(site);
                return Ok(true);
            }
            self.storgotic = None;
            crate::servers::roots::utility::charge_storgotic(g, site)?;
        }
        self.clone_counter(g);
        Ok(false)
    }

    fn advance(mut self, g: &mut Game) -> Result<(), &'static str> {
        if self.pending(g)? {
            self.open(g);
            return Ok(());
        }
        g.side = Side::Runner;
        match self.resume {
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
            Resume::PaidAccess => return crate::run::paid_access(g),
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
            Resume::StickAndPoke { detached } => {
                g.deal.draw(false, 1)?;
                if detached {
                    g.phase = Phase::Movement;
                    return Ok(());
                }
                g.phase = Phase::EncounterIce;
                return super::resolve(g);
            }
            Resume::Fired | Resume::ThenTag(_) => {
                g.phase = Phase::EncounterIce;
                if let Resume::ThenTag(n) = self.resume
                    && crate::identity::take_tags(g, n)?
                {
                    return Ok(());
                }
                return super::resolve(g);
            }
            Resume::Seraph => return super::priority(g),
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
            Resume::Thule | Resume::Stolen(_) | Resume::Hostile => {
                return crate::reactions::resume(g);
            }
            Resume::Chisel => return super::after_chisel(g),
            Resume::Upkeep => return crate::rig::companions::resume(g),
            Resume::Audrey(_) => return crate::rig::audrey_paid(g),
            Resume::Shelter(_) => return crate::rig::resources::after_mill(g),
            Resume::Methuselah(i) => return crate::rig::resources::store(g, i),
            Resume::Carnivore(slot) => return crate::run::finish_carnivore(g, slot),
            Resume::Eye => return crate::run::finish_eye(g),
            Resume::Abaasy => {
                g.deal.draw(false, 1)?;
                return crate::reactions::resume(g);
            }
            Resume::Moshing => return crate::rig::economy::after_moshing(g),
            Resume::Price => crate::effects::after_price(g),
        }
        Ok(())
    }
}

fn trash_triggers(g: &mut Game, start: usize, source: Side) -> Vec<Prompt> {
    let buffer = crate::rig::heap::first_trash(g);
    let hiram = source == Side::Runner
        && card(g.identities[1]).id == "hiram_0mission_svensson_shadow_of_the_past";
    let mut waiting = Vec::new();
    for (i, &id) in g.discard[1].iter().enumerate().skip(start) {
        if matches!(card(id).id.as_str(), "steelskin_scarring" | "strike_fund") {
            waiting.push(Prompt::Offer(Some(i)));
        }
        if hiram && card(id).kind == Kind::Hardware {
            waiting.push(Prompt::Hiram(i));
        }
        // Count the first event even if Aniccam enters play later in the
        // turn. Event resolution tracks its trash in effects::finish.
        // Discarding to hand size never emits a trash event.
        if card(id).kind == Kind::Event
            && g.rig.first_event_trash.replace(g.serial) != Some(g.serial)
            && let Some(slot) = g.rig.pieces.iter().position(|p| card(p.id).id == "aniccam")
        {
            waiting.push(Prompt::Aniccam(slot));
        }
        if i == start
            && let Some(slot) = buffer
        {
            waiting.push(Prompt::Buffer { slot, start });
        }
    }
    waiting
}

fn automatic_if_last(g: &mut Game, waiting: &mut Vec<Prompt>) -> Result<(), &'static str> {
    if matches!(waiting.as_slice(), [Prompt::Hiram(_)]) {
        // The private look resolves without a decision or a change to R&D.
        waiting.clear();
    } else if matches!(waiting.as_slice(), [Prompt::Aniccam(_)]) {
        waiting.clear();
        if let Some(selection) = crate::rig::draw::damage_draw(g, 1)? {
            waiting.push(Prompt::FirstDraw {
                selection,
                sabotage: false,
            });
        } else {
            g.deal.draw(false, 1)?;
        }
    }
    Ok(())
}

/// The last batch of cards trashed from the grip or stack outside damage.
pub(crate) fn grip_trash(g: &mut Game, heap: usize, resume: Resume) -> Result<bool, &'static str> {
    // Vera and the ice reveal are Corp effects, even on the Runner's turn.
    let source = match resume {
        Resume::Fired | Resume::Access | Resume::Score(_) | Resume::Stolen(_) => Side::Corp,
        _ => Side::Runner,
    };
    let mut waiting = trash_triggers(g, heap, source);
    automatic_if_last(g, &mut waiting)?;
    if waiting.is_empty() {
        return Ok(false);
    }
    if g.damage.is_some() {
        return Err("Unsupported nested grip trash reaction");
    }
    Reaction {
        resume,
        waiting,
        prompt: Prompt::Order,
        clone_power: false,
        storgotic: None,
    }
    .advance(g)?;
    Ok(true)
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
    let prevent = g
        .run
        .as_ref()
        .filter(|r| !core && !r.ended)
        .and_then(|_| entry::airblades(g).next());
    let prana = (!core)
        .then(|| {
            crate::servers::roots::sources(g)
                .find(|(_, p)| card(p.id).id == "prana_condenser")
                .map(|(site, _)| site)
        })
        .flatten();
    if let Some(site) = prana {
        if prevent.is_some() || matches!(resume, Resume::Unsupported) {
            return Err("Unsupported simultaneous or nested Prana Condenser prevention");
        }
        if let Resume::Stolen(id) = resume {
            g.run.as_mut().unwrap().stolen_focus = Some(id);
        }
        Reaction {
            resume,
            waiting: Vec::new(),
            prompt: Prompt::Prana { site, n, source },
            clone_power: false,
            storgotic: None,
        }
        .open(g);
        return Ok(true);
    }
    if let Some(slot) = prevent {
        if matches!(resume, Resume::Unsupported) {
            return Err("Unsupported Airblade damage continuation");
        }
        if entry::airblades(g).nth(1).is_some() {
            return Err("Unsupported simultaneous Airblade damage prevention");
        }
        if let Resume::Stolen(id) = resume {
            g.run.as_mut().unwrap().stolen_focus = Some(id);
        }
        Reaction {
            resume,
            waiting: Vec::new(),
            prompt: Prompt::Prevent { slot, n, source },
            clone_power: false,
            storgotic: None,
        }
        .open(g);
        return Ok(true);
    }
    suffer(g, n, core, source, resume)
}

/// Topan is Runner-sourced meat damage, so neither Corp damage payouts
/// nor prevention restricted to non-meat damage apply.
pub(crate) fn topan(g: &mut Game) -> Result<(), &'static str> {
    if g.damage.is_some() {
        return Err("Unsupported nested Topan damage");
    }
    suffer(g, 1, false, Side::Runner, Resume::InstallQueue("action")).map(|_| ())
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

pub(super) fn suffer(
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
        if let Resume::Reaction(phase) = resume
            && let Some(r) = &mut g.run
        {
            r.lost_in_window = Some(phase);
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
    let mut waiting = trash_triggers(g, start, source);
    let resume = after_hit(g, resume, start);
    if core && !g.delayed.esa && card(g.identities[1]).id == ESA {
        g.delayed.esa = true;
        waiting.push(Prompt::Offer(None));
    }
    let mut state = Reaction {
        resume,
        waiting,
        prompt: Prompt::Order,
        clone_power: source == Side::Corp
            && crate::identity::corp(g) == "au_co_the_gold_standard_in_clones",
        storgotic: if source == Side::Corp {
            crate::servers::roots::utility::storgotic(g, start)
        } else {
            None
        },
    };
    if !state.pending(g)? {
        return Ok(false);
    }
    if matches!(resume, Resume::Unsupported) {
        return Err("Unsupported damage reaction continuation");
    }
    if let Resume::Stolen(id) = resume {
        g.run.as_mut().unwrap().stolen_focus = Some(id);
    }
    state.open(g);
    Ok(true)
}

fn source(g: &Game, heap: Option<usize>) -> CardId {
    heap.map_or(g.identities[1], |i| g.discard[1][i])
}

pub(crate) fn focus(g: &Game) -> Value {
    match g.damage.as_ref().unwrap().prompt {
        Prompt::Prana { site, .. } => g
            .servers
            .get(site)
            .unwrap()
            .projection(site.0.starts_with("remote"), Some(Side::Corp)),
        Prompt::FirstDraw { selection, .. } => {
            crate::rig::credits::installed_focus(g, selection.slot)
        }
        Prompt::Buffer { slot, .. } | Prompt::Prevent { slot, .. } => {
            crate::rig::credits::installed_focus(g, slot)
        }
        Prompt::Offer(heap) => json!({"id":card(source(g, heap)).id}),
        _ => Value::Null,
    }
}

pub(crate) fn options(g: &Game, out: &mut Vec<Action>) {
    let state = g.damage.as_ref().unwrap();
    match &state.prompt {
        Prompt::FirstDraw { selection, .. } => selection.options(g, out),
        Prompt::Aniccam(_) | Prompt::Hiram(_) => unreachable!("Automatic trash ability"),
        Prompt::Buffer { start, .. } => crate::rig::heap::options(g, Some(*start), out),
        Prompt::Prevent { slot, n, .. } => {
            let limit = usize::from(g.rig.pieces[*slot].power.unwrap_or(0)).min(*n);
            out.extend((0..=limit).map(|i| Action {
                kind: "choice",
                purpose: Some("preventDamage"),
                contribution: Some(i as i16),
                ..Default::default()
            }));
        }
        Prompt::Order => {
            let repeated = state
                .waiting
                .iter()
                .filter(|p| matches!(p, Prompt::Hiram(_)))
                .nth(1)
                .is_some();
            out.extend(state.waiting.iter().map(|p| p.order(g, repeated)));
        }
        Prompt::CorpOrder(site) => {
            let order = Action {
                kind: "choice",
                purpose: Some("order"),
                ..Default::default()
            };
            out.extend([
                Action {
                    id: Some(g.servers.get(*site).unwrap().id),
                    site: Some(*site),
                    trigger: Some("trash"),
                    ..order
                },
                Action {
                    id: Some(g.identities[0]),
                    trigger: Some("damage"),
                    ..order
                },
            ]);
        }
        Prompt::Prana { .. } | Prompt::Offer(_) => out.extend([true, false].map(|answer| Action {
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
            if let Some(i) = action.heap {
                // Moving this copy cancels its unresolved trash ability only.
                state.waiting.retain_mut(|p| {
                    if let Prompt::Offer(Some(j)) = p {
                        if *j == i {
                            return false;
                        }
                        *j -= usize::from(*j > i);
                    }
                    true
                });
            }
        }
        Prompt::Prana { site, n, source } => {
            let prevent = action.answer == Some(true);
            if prevent {
                let p = g.servers.get_mut(*site).ok_or("Missing Prana Condenser")?;
                p.power = p.power.checked_add(1).ok_or("Prana power overflow")?;
                g.credits[0] += 3;
            }
            let start = g.discard[1].len();
            if suffer(g, *n - usize::from(prevent), false, *source, state.resume)? {
                return Ok(());
            }
            state.resume = after_hit(g, state.resume, start);
        }
        Prompt::Prevent { slot, n, source } => {
            let count = action.contribution.unwrap() as u16;
            entry::spend_airblade(g, *slot, count)?;
            let start = g.discard[1].len();
            if suffer(g, *n - usize::from(count), false, *source, state.resume)? {
                return Ok(());
            }
            state.resume = after_hit(g, state.resume, start);
        }
        Prompt::CorpOrder(_) => {
            if let Some(site) = action.site {
                crate::servers::roots::utility::charge_storgotic(g, site)?;
                state.storgotic = None;
            } else {
                state.clone_counter(g);
            }
        }
        Prompt::Order => {
            let i = menu.iter().position(|a| *a == action).unwrap();
            state.prompt = state.waiting.remove(i);
            if matches!(state.prompt, Prompt::Hiram(_)) {
                return state.advance(g);
            }
            if matches!(state.prompt, Prompt::Aniccam(_)) {
                if let Some(selection) = crate::rig::draw::damage_draw(g, 1)? {
                    state.prompt = Prompt::FirstDraw {
                        selection,
                        sabotage: false,
                    };
                    state.open(g);
                    return Ok(());
                }
                g.deal.draw(false, 1)?;
                return state.advance(g);
            }
            state.open(g);
            return Ok(());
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
        Prompt::Aniccam(_) | Prompt::Hiram(_) => unreachable!("Automatic trash ability"),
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
    state.advance(g)
}

fn sabotage(g: &mut Game, picked: Vec<usize>, mut state: Reaction) -> Result<(), &'static str> {
    let resume = state.resume;
    if matches!(
        resume,
        Resume::Access | Resume::Thule | Resume::Ambush | Resume::Stolen(_)
    ) {
        let start = g.discard[0].len();
        let drawn = g.deal.corp.deck.len().min(2 - picked.len());
        let run = g.run.as_mut().ok_or("Missing sabotage breach")?;
        if run.flagship.is_some()
            || (matches!(resume, Resume::Ambush) && !run.root && run.access_server() != "archives")
        {
            return Err("Unsupported sabotage during a restricted or unresolved access");
        }
        run.sabotage(
            &picked,
            drawn,
            start..start + drawn + picked.len(),
            g.deal.corp.deck.len() - drawn,
        );
    }
    // The Corp may order printed trash abilities with Âu Cơ before Esa's
    // damage instruction (and its remaining listeners) can finish.
    state.prompt = Prompt::Sabotage(Vec::new());
    state.open(g);
    crate::effects::sabotage_trash(g, &picked, 2, |g| {
        g.damage
            .take()
            .ok_or("Missing Esa damage reaction")?
            .advance(g)
    })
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
