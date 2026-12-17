//! Damage suspends the caller until all resulting choices have resolved.
//! The heap indices refer to cards actually trashed by this damage instance.
use super::*;

const ESA: &str = "esa_afontov_eco_insurrectionist";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Resume {
    Unsupported,
    Install,
    Event,
    Operation,
    Fired,
    ThenTag,
    Karuna,
    Diviner(bool),
    Saisentan(bool),
    CorpTurn,
    Phat(Phase, usize),
    Ambush,
    Bangun,
    IceRez,
    Access,
    Stolen(CardId),
    Upkeep,
    Audrey(Phase),
    Shelter,
    Carnivore(usize),
    Eye,
    Abaasy,
    Moshing,
    Price,
}

#[derive(Clone, Debug)]
enum Prompt {
    Prevent { slot: usize, n: usize, source: Side },
    Buffer { slot: usize, start: usize },
    Order,
    Offer(Option<usize>),
    Sabotage(Vec<usize>),
}

impl Prompt {
    fn order(&self, g: &Game) -> Action {
        let (id, rig, heap, trigger) = match *self {
            Self::Buffer { slot, .. } => (g.rig.pieces[slot].id, Some(slot), None, "trash"),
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
    delayed_clone: bool,
}

impl Reaction {
    pub(crate) fn run_phase(&self) -> &'static str {
        match self.resume {
            Resume::Fired
            | Resume::ThenTag
            | Resume::Diviner(_)
            | Resume::Saisentan(_)
            | Resume::Karuna
            | Resume::Abaasy => "encounter-ice",
            Resume::IceRez => "approach-ice",
            Resume::Access
            | Resume::Stolen(_)
            | Resume::Ambush
            | Resume::Bangun
            | Resume::Phat(_, _)
            | Resume::Carnivore(_)
            | Resume::Eye => "breach",
            Resume::Audrey(phase) => phase.name(),
            _ => unreachable!(),
        }
    }

    fn open(self, g: &mut Game) {
        g.phase = Phase::Damage;
        g.side = if matches!(self.prompt, Prompt::Sabotage(_)) {
            Side::Corp
        } else {
            Side::Runner
        };
        g.damage = Some(self);
    }

    fn advance(mut self, g: &mut Game) -> Result<(), &'static str> {
        if !self.waiting.is_empty() {
            self.prompt = if self.waiting.len() == 1 {
                self.waiting.pop().unwrap()
            } else {
                Prompt::Order
            };
            self.open(g);
            return Ok(());
        }
        if self.delayed_clone {
            g.servers.clone_power = g.servers.clone_power.saturating_add(1);
        }
        g.side = Side::Runner;
        match self.resume {
            Resume::Unsupported => return Err("Unsupported suspended damage"),
            Resume::Install => g.phase = Phase::Response,
            Resume::Event => {
                let name = card(g.resolving.ok_or("Missing damage event")?).id.as_str();
                return crate::effects::after_cost(g, name);
            }
            Resume::Operation => return crate::effects::after_operation_damage(g),
            Resume::Fired | Resume::ThenTag => {
                g.phase = Phase::EncounterIce;
                if matches!(self.resume, Resume::ThenTag) && crate::identity::take_tag(g)? {
                    return Ok(());
                }
                return super::resolve(g);
            }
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
            Resume::CorpTurn => {
                g.phase = Phase::Start;
                g.side = Side::Corp;
                return crate::servers::roots::turn::resume(g);
            }
            Resume::Phat(phase, later) => {
                g.phase = phase;
                g.side = Side::Corp;
                return crate::servers::roots::after_phat(g, phase, later);
            }
            Resume::Ambush | Resume::Bangun => {
                g.phase = Phase::Access;
                if matches!(self.resume, Resume::Bangun) {
                    return crate::run::breach_cards::tags(g, 1);
                }
            }
            Resume::IceRez => {
                g.servers.rez_offer = None;
                g.phase = Phase::ApproachIce;
                g.side = Side::Corp;
            }
            Resume::Access => return crate::run::next(g),
            Resume::Upkeep => return crate::rig::companions::resume(g),
            Resume::Audrey(_) => return crate::rig::audrey_paid(g),
            Resume::Shelter => return crate::rig::resources::after_mill(g),
            Resume::Carnivore(slot) => return crate::run::finish_carnivore(g, slot),
            Resume::Eye => return crate::run::finish_eye(g),
            Resume::Abaasy => {
                g.deal.draw(false, 1)?;
                g.phase = Phase::EncounterIce;
            }
            Resume::Moshing => return crate::rig::economy::after_moshing(g),
            Resume::Price => crate::effects::after_price(g),
            Resume::Stolen(id) => {
                if !crate::corp::on_steal(g, id) {
                    return crate::run::next(g);
                }
            }
        }
        Ok(())
    }
}

fn trash_triggers(g: &mut Game, start: usize) -> Vec<Prompt> {
    let buffer = crate::rig::heap::first_trash(g);
    let mut waiting = Vec::new();
    for (i, &id) in g.discard[1].iter().enumerate().skip(start) {
        if matches!(card(id).id.as_str(), "steelskin_scarring" | "strike_fund") {
            waiting.push(Prompt::Offer(Some(i)));
        }
        if i == start
            && let Some(slot) = buffer
        {
            waiting.push(Prompt::Buffer { slot, start });
        }
    }
    waiting
}

/// The last batch of cards trashed from the grip or stack outside damage.
pub(crate) fn grip_trash(g: &mut Game, heap: usize, resume: Resume) -> Result<bool, &'static str> {
    let waiting = trash_triggers(g, heap);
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
        delayed_clone: false,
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
    if !core && crate::servers::roots::active(g, None, "prana_condenser") {
        return Err("Unsupported Prana Condenser prevention");
    }
    let prevent = g
        .run
        .as_ref()
        .filter(|r| !core && !r.ended)
        .and_then(|_| entry::airblades(g).next());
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
            delayed_clone: false,
        }
        .open(g);
        return Ok(true);
    }
    suffer(g, n, core, source, resume)
}

/// Meat damage cannot be prevented by Airblade even during a run.
pub(crate) fn meat(g: &mut Game, n: usize, resume: Resume) -> Result<(), &'static str> {
    if g.damage.is_some() {
        return Err("Unsupported nested damage");
    }
    suffer(g, n, false, Side::Corp, resume).map(|_| ())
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
        g.phase = Phase::Finished;
        g.winner = Some(Side::Corp);
        g.reason = Some("flatline");
        return Ok(true);
    }
    if core {
        if n > g.hand_limit(Side::Runner) {
            return Err("Unsupported negative hand size after core damage");
        }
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
    let mut waiting = trash_triggers(g, start);
    if source == Side::Corp {
        crate::servers::roots::damage_trash(g, start, !waiting.is_empty())?;
    }
    // Capture the cost before any reaction can move the lost card. A fully
    // prevented Diviner hit retains the initial false value.
    let resume = if matches!(resume, Resume::Diviner(_)) {
        Resume::Diviner(super::diviner_ends(g))
    } else if matches!(resume, Resume::Saisentan(_)) {
        Resume::Saisentan(super::printed::hit(g))
    } else {
        resume
    };
    if core && !g.delayed.esa && card(g.identities[1]).id == ESA {
        g.delayed.esa = true;
        waiting.push(Prompt::Offer(None));
    }
    // Active player resolves their window first. On Runner turns the new
    // public counter is not visible while they decide on their reactions.
    let clone =
        source == Side::Corp && card(g.identities[0]).id == "au_co_the_gold_standard_in_clones";
    let delayed_clone = clone && !waiting.is_empty() && g.active == Side::Runner;
    if clone && !delayed_clone {
        g.servers.clone_power = g.servers.clone_power.saturating_add(1);
    }
    if waiting.is_empty() {
        return Ok(false);
    }
    if matches!(resume, Resume::Unsupported) {
        return Err("Unsupported damage reaction continuation");
    }
    if let Resume::Stolen(id) = resume {
        g.run.as_mut().unwrap().stolen_focus = Some(id);
    }
    Reaction {
        resume,
        waiting,
        prompt: Prompt::Order,
        delayed_clone,
    }
    .advance(g)?;
    Ok(true)
}

fn source(g: &Game, heap: Option<usize>) -> CardId {
    heap.map_or(g.identities[1], |i| g.discard[1][i])
}

pub(crate) fn focus(g: &Game) -> Value {
    match g.damage.as_ref().unwrap().prompt {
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
        Prompt::Order => out.extend(state.waiting.iter().map(|p| p.order(g))),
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
        Prompt::Prevent { slot, n, source } => {
            let count = action.contribution.unwrap() as u16;
            entry::spend_airblade(g, *slot, count)?;
            if suffer(g, *n - usize::from(count), false, *source, state.resume)? {
                return Ok(());
            }
        }
        Prompt::Order => {
            let i = menu.iter().position(|a| *a == action).unwrap();
            state.prompt = state.waiting.remove(i);
            state.open(g);
            return Ok(());
        }
        Prompt::Offer(heap) if action.answer == Some(true) => {
            match card(source(g, *heap)).id.as_str() {
                "strike_fund" => g.credits[1] += 2,
                "steelskin_scarring" => {
                    g.deal.draw(false, 2)?;
                }
                ESA => {
                    // A hand or pile mutation can invalidate pending accesses,
                    // including the indices that conceal unaccessed cards in HQ.
                    if g.run.as_ref().is_some_and(|r| {
                        matches!(state.resume, Resume::Access | Resume::Ambush)
                            && (r.central > 0 || matches!(r.server, "hq" | "archives"))
                    }) {
                        return Err("Unsupported sabotage during a central breach");
                    }
                    g.deal.draw(false, 1)?;
                    if !g.deal.corp.hand.is_empty() {
                        state.prompt = Prompt::Sabotage(Vec::new());
                        state.open(g);
                        return Ok(());
                    }
                    crate::effects::sabotage_trash(g, Vec::new(), 2);
                }
                _ => return Err("Unknown damage reaction"),
            }
        }
        Prompt::Offer(_) => {}
        Prompt::Sabotage(picked) => {
            if let Some(i) = action.hand {
                picked.push(i);
                if picked.len() < 2.min(g.deal.corp.hand.len()) {
                    state.open(g);
                    return Ok(());
                }
            }
            crate::effects::sabotage_trash(g, std::mem::take(picked), 2);
        }
    }
    state.advance(g)
}
