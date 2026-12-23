//! Rezzed upgrades trigger on approach, before success. The Corp can
//! choose the order, then the controller of each payment gets the offer.
use super::*;
use trace7_cards::ApproachOffer;

/// Count every rezzed source, including optional payments that might
/// become affordable before priority closes.
pub(crate) fn approach_offers<'a>(
    g: &'a Game,
    site: &'a crate::Server,
) -> impl Iterator<Item = (Uid, ApproachOffer)> + 'a {
    site.root
        .iter()
        .filter(|p| p.rezzed && !g.suppressed(p.uid))
        .filter_map(|p| Some((p.uid, definition(p.id)?.approach_offer()?)))
}

pub(super) fn advanced_price(g: &Game, rate: i16) -> i16 {
    g.run
        .as_ref()
        .and_then(|r| g.server(&r.server))
        .into_iter()
        .flat_map(|s| &s.ice)
        .filter(|p| p.advancement > 0)
        .fold(0i16, |n, _| n.saturating_add(rate))
}

/// A queued price is only a preview. Recalculate it when the triggering
/// window closes in case another ability moved advancement counters.
pub fn advanced_toll(g: &Game) -> Option<i16> {
    let r = g.run.as_ref()?;
    let offer = match r.phase {
        Window::ApproachServer => preview(g)?.1,
        Window::ApproachCost => definition(g.piece(r.focus?)?.id)?.approach_offer()?,
        _ => return None,
    };
    match offer {
        ApproachOffer::AdvancedIce(rate) => Some(advanced_price(g, rate)),
        _ => None,
    }
}

/// Only a single, public, imminent question can be answered before both
/// players finish passing priority.
fn preview(g: &Game) -> Option<(Uid, ApproachOffer)> {
    let run = g.run.as_ref()?;
    if g.phase != Phase::Run
        || run.phase != Window::ApproachServer
        || run.early.is_some()
        || run.manual
        || routes::redirect(g, run).is_some()
        // Previews are public. Do not reveal whether HQ has a legal target.
        || definition(g.corp.identity.id)
            .is_some_and(|d| d.triggers.iter().any(|t| t.on == Event::ServerReached))
    {
        return None;
    }
    let site = g.server(&run.server)?;
    if site.root.iter().any(|p| {
        p.rezzed
            && (g.matches_trigger(p, Event::ServerReached)
                || !run.approached_servers.contains(&site.id)
                    && g.matches_trigger(p, Event::FirstApproachHere))
    }) {
        return None;
    }
    let mut matches = approach_offers(g, site);
    let (uid, offer) = matches.next()?;
    (matches.next().is_none()
        && g.side == offer.payer()
        && offer.available(g.corp.credits, g.corp.hand.len())
        && !matches!(offer, ApproachOffer::AdvancedIce(rate) if advanced_price(g, rate) > available(g)))
    .then_some((uid, offer))
}

pub fn early(g: &Game) -> Option<Uid> {
    routes::early_redirect(g)
        .map(|(uid, _)| uid)
        .or_else(|| preview(g).map(|(uid, _)| uid))
        .or_else(|| ice_preview(g))
}

fn ice_sources<'a>(g: &'a Game, site: &'a crate::Server) -> impl Iterator<Item = Uid> + 'a {
    site.root
        .iter()
        .filter(|p| p.rezzed && g.matches_trigger(p, Event::ApproachIce))
        .map(|p| p.uid)
}

pub(super) fn runner_approach(g: &Game, ice: Uid) -> Option<Event> {
    let event = if g.piece(ice)?.rezzed {
        Event::ApproachRezzedIce
    } else {
        Event::ApproachUnrezzedIce
    };
    crate::runner::active(g)
        .any(|p| g.matches_trigger(p, event))
        .then_some(event)
}

pub fn ice_preview(g: &Game) -> Option<Uid> {
    let r = g.run.as_ref()?;
    if g.phase != Phase::Run
        || g.side != Side::Corp
        || !matches!(r.phase, Window::Initiation | Window::Inward)
        || r.manual
        || r.early.is_some()
    {
        return None;
    }
    let site = g.server(&r.server)?;
    let ice = site.ice.get(r.position.checked_sub(1)?)?;
    if runner_approach(g, ice.uid).is_some() {
        return None;
    }
    let mut sources = ice_sources(g, site);
    let uid = sources.next()?;
    (sources.next().is_none() && g.public_question(uid, Event::ApproachIce)).then_some(uid)
}

pub(super) fn approach_ice(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    let site = g.server(&r.server).ok_or("Missing approached server")?;
    let sources = ice_sources(g, site).collect::<Vec<_>>();
    if !sources.is_empty() {
        current(g)?.approach_pass = None;
    }
    if let Some((source, Answer::Optional(yes))) = current(g)?.early.take()
        && sources == [source]
        && g.public_question(source, Event::ApproachIce)
    {
        return g.resolve_card(
            Side::Corp,
            source,
            Event::ApproachIce,
            Some((Side::Corp, Action::Answer(yes))),
        );
    }
    g.order_triggers(Event::ApproachIce, sources, Vec::new())
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Answer {
    Spend(Choice),
    Optional(bool),
}

impl Answer {
    pub(super) fn from_action(action: &Action) -> Option<Self> {
        match *action {
            Action::Encounter(
                choice @ (Choice::Redirect(_) | Choice::EndRun | Choice::Spend(_) | Choice::Pay(_)),
            ) => Some(Self::Spend(choice)),
            Action::Answer(yes) => Some(Self::Optional(yes)),
            _ => None,
        }
    }
}

fn costs(g: &Game, credits: i16, clicks: u8) -> impl Iterator<Item = Choice> {
    [
        Some(Choice::EndRun),
        (g.runner.clicks >= clicks).then_some(Choice::Spend(clicks)),
        (available(g) >= credits).then_some(Choice::Pay(credits)),
    ]
    .into_iter()
    .flatten()
}

pub(super) fn previews(g: &Game, out: &mut Vec<Action>) {
    if let Some((_, choices)) = routes::early_redirect(g) {
        out.extend(routes::destinations(choices).map(Action::Encounter));
        return;
    }
    match preview(g).map(|(_, offer)| offer) {
        Some(ApproachOffer::AdvancedIce(rate)) => {
            out.extend(
                [Choice::Pay(advanced_price(g, rate)), Choice::EndRun].map(Action::Encounter),
            );
        }
        Some(ApproachOffer::Runner { credits, clicks }) => {
            out.extend(costs(g, credits, clicks).map(Action::Encounter))
        }
        Some(ApproachOffer::Corp { .. }) => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        None => {}
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Payment {
    credits: i16,
    cards: u8,
    selected: Vec<Uid>,
}

pub(super) fn options(g: &Game, r: &Run, out: &mut Vec<Action>) {
    if let Some(payment) = &r.toll {
        out.extend(
            g.corp
                .hand
                .iter()
                .filter(|p| !payment.selected.contains(&p.uid))
                .map(|p| Action::Select(p.uid)),
        );
    }
}

pub(crate) fn next(g: &mut Game) -> Result<()> {
    if g.run.as_ref().is_none_or(|r| r.phase == Window::RunEnd) {
        return Ok(());
    }
    if let Some(uid) = events::scheduled(g) {
        return resolve(g, uid);
    }
    match active(g)?.pending.as_slice() {
        [] if active(g)?.redirecting.is_some() => Ok(()),
        [] => {
            g.side = Side::Runner;
            success(g)
        }
        [trigger] => resolve(g, trigger.order()),
        _ => {
            current(g)?.open(Window::ApproachOrder);
            g.side = Side::Corp;
            Ok(())
        }
    }
}

fn resolve(g: &mut Game, choice: Choice) -> Result<()> {
    let pending = &mut current(g)?.pending;
    let i = pending
        .iter()
        .position(|trigger| trigger.order() == choice)
        .ok_or("Missing approach trigger")?;
    let trigger = pending.remove(i);
    let uid = trigger.uid;
    if let RunEvent::Emit(event @ (Event::ServerReached | Event::FirstApproachHere)) = trigger.event
    {
        g.effects(Side::Corp, uid, &[Effect::ContinueApproach])?;
        return g.trigger(uid, event);
    }
    let id = g.piece(uid).ok_or("Missing approach source")?.id;
    let instruction = definition(id)
        .and_then(|rule| rule.approach_offer())
        .ok_or("Missing approach instruction")?;
    g.start_card(uid);
    offer(g, uid, instruction)?;
    let Some(r) = &mut g.run else { return Ok(()) };
    if let Some((source, answer)) = r.early.take()
        && source == uid
    {
        match answer {
            Answer::Spend(choice)
                if r.phase == Window::ApproachCost && r.choices.contains(&choice) =>
            {
                return super::apply(g, Action::Encounter(choice));
            }
            Answer::Optional(yes) if r.phase == Window::CorpToll => {
                return apply(g, Action::Answer(yes));
            }
            _ => {}
        }
    }
    Ok(())
}

// If a Runner interrupts this effect the paid toll has still been used.
// Resume with the next server reaction instead of asking for the cost again.
fn stop(g: &mut Game, uid: Uid) -> Result<()> {
    g.effects(Side::Corp, uid, &[Effect::ContinueApproach])?;
    super::end_from_card(g, uid)
}

pub(super) fn offer(g: &mut Game, uid: Uid, instruction: ApproachOffer) -> Result<()> {
    if !instruction.available(g.corp.credits, g.corp.hand.len()) {
        return next(g);
    }
    g.side = instruction.payer();
    match instruction {
        ApproachOffer::AdvancedIce(rate) => {
            let price = advanced_price(g, rate);
            if price > available(g) {
                return stop(g, uid);
            }
            current(g)?.ask(
                Window::ApproachCost,
                uid,
                [Choice::Pay(price), Choice::EndRun],
            );
        }
        ApproachOffer::Runner { credits, clicks } => {
            let options = costs(g, credits, clicks).collect::<Vec<_>>();
            current(g)?.ask(Window::ApproachCost, uid, options);
        }
        ApproachOffer::Corp { credits, cards } => {
            let r = current(g)?;
            r.open(Window::CorpToll);
            r.focus = Some(uid);
            r.toll = Some(Payment {
                credits,
                cards,
                selected: Vec::new(),
            });
        }
    }
    Ok(())
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    use Action::Encounter;
    match a {
        Encounter(choice @ (Choice::Order(_) | Choice::OrderPart(..))) => {
            return resolve(g, choice);
        }
        Encounter(Choice::Pay(n)) => crate::pay::demand(g, n)?,
        Encounter(Choice::Spend(n)) => g.spend_toll(n)?,
        Encounter(Choice::EndRun) => {
            let uid = active(g)?.focus.ok_or("Missing approach source")?;
            return stop(g, uid);
        }
        Action::Answer(false) => current(g)?.toll = None,
        Action::Answer(true) => {
            let r = current(g)?;
            let toll = r.toll.as_ref().ok_or("Missing toll")?;
            let price = toll.credits;
            r.phase = Window::CostCards;
            return g.pay(Side::Corp, price);
        }
        Action::Select(uid) => {
            let r = current(g)?;
            let toll = r.toll.as_mut().ok_or("Missing cost")?;
            toll.selected.push(uid);
            if toll.selected.len() < usize::from(toll.cards) {
                return Ok(());
            }
            let source = r.focus.ok_or("Missing approach source")?;
            let batch = r.toll.take().ok_or("Missing payment")?;
            for uid in batch.selected {
                let mut card = g.take(uid)?;
                g.rotate(&mut card);
                card.faceup = false;
                g.discard_card(card);
            }
            return stop(g, source);
        }
        _ => return Err("Invalid approach action"),
    }
    next(g)
}
