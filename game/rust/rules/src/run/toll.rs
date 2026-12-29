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
        || run.early_queued()
        || run.manual
        || routes::approach_redirect(g, run).is_some()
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
        || r.early_queued()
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
    if let Some((source, Answer::Optional(yes))) = g.take_approach_answer()
        && sources == [source]
        && g.public_question(source, Event::ApproachIce)
    {
        g.commit_approach_answer();
        return g.resolve_card(
            Side::Corp,
            source,
            Event::ApproachIce,
            Some((Side::Corp, Action::Answer(yes))),
        );
    }
    g.order_triggers(Event::ApproachIce, None, sources)
}

/// A private, conditional answer to a public question. The original price
/// remains visible to its owner after a response changes the live offer.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ApproachAnswer {
    pub source: crate::Source,
    seat: Side,
    window: Window,
    answer: Answer,
    pub interrupted: bool,
    pub intervened: Option<crate::Source>,
}

impl ApproachAnswer {
    pub(super) fn new(g: &Game, source: Uid, answer: Answer) -> Result<Self> {
        Ok(Self {
            source: g.piece(source).ok_or("Missing approach source")?.into(),
            seat: g.side,
            window: active(g)?.phase,
            answer,
            interrupted: false,
            intervened: None,
        })
    }

    pub fn action(self) -> Action {
        match self.answer {
            Answer::Spend(choice) => Action::Encounter(choice),
            Answer::Optional(yes) => Action::Answer(yes),
        }
    }

    /// A queued approach no longer advertises its early action. Its owner
    /// can still read the public question for this exact installation.
    pub fn ice_question(self, game: &Game) -> Option<trace7_cards::behavior::Choice> {
        if !matches!(self.window, Window::Initiation | Window::Inward)
            || !self.same_installation(game)
        {
            return None;
        }
        let (_, trace7_cards::behavior::Decision::Choose(choice)) = game
            .card_instruction(
                self.source.uid,
                Event::ApproachIce,
                self.seat,
                Some(self.seat),
            )
            .ok()?
        else {
            return None;
        };
        Some(choice)
    }

    fn same_installation(self, game: &Game) -> bool {
        game.piece(self.source.uid)
            .is_some_and(|p| crate::Source::from(p) == self.source)
    }
}

impl Run {
    /// The Corp's remaining commitment is to this particular approach cost.
    /// Selected cards are still in HQ until the whole payment is complete.
    pub fn cost_cards_progress(&self) -> Option<(u8, &[Uid])> {
        let toll = self.toll.as_ref()?;
        (self.phase == Window::CostCards).then_some((toll.cards, &toll.selected))
    }

    pub(super) fn cost_cards_remaining(&self) -> Option<usize> {
        let (cards, selected) = self.cost_cards_progress().filter(|(_, s)| !s.is_empty())?;
        usize::from(cards).checked_sub(selected.len())
    }

    pub(super) fn early_queued(&self) -> bool {
        self.early.is_some_and(|a| !a.interrupted)
    }
}

impl Game {
    /// A returned copy can have the same internal UID as the original.
    /// Consent is scoped to the prior installation and question only.
    pub(super) fn take_approach_answer(&mut self) -> Option<(Uid, Answer)> {
        let selection = self.run.as_mut()?.early.take()?;
        (!selection.interrupted && selection.same_installation(self))
            .then_some((selection.source.uid, selection.answer))
    }

    /// Resolving a private choice previously offered to the opponent
    /// crosses the same undo boundary as a direct answer.
    pub(super) fn commit_approach_answer(&mut self) {
        self.disclose();
        self.queue.answer_committed = true;
    }

    pub fn approach_answer(&self, seat: Side) -> Option<ApproachAnswer> {
        let run = self.run.as_ref()?;
        let answer = run.early?;
        (answer.seat == seat
            && run.phase == answer.window
            && !self.is_finished()
            && answer.same_installation(self))
        .then_some(answer)
    }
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
        Some(offer @ ApproachOffer::Corp { .. }) => {
            // Keep the decline available while an intervening ability
            // refills HQ. Consent to payment requires a legal payment.
            if offer.available(g.corp.credits, g.corp.hand.len()) {
                out.push(Action::Answer(true));
            }
            out.push(Action::Answer(false));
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
            routes::after_approach(g)
        }
        [trigger] => resolve(g, trigger.order()),
        _ => {
            current(g)?.open(Window::ApproachOrder);
            g.side = Side::Corp;
            Ok(())
        }
    }
}

/// The same approach resumes after one ordered trigger, an interrupted
/// end attempt, or the paid Runner toll. A new run has its own queue.
pub(super) fn queue_next(g: &mut Game, side: Side, source: Uid) -> Result<()> {
    if !crate::resolution::WRITE_FRAMES {
        return g.effects(side, source, &[Effect::ContinueApproach]);
    }
    g.queue
        .push(breach::BreachStep::ContinueApproach.task(g, None)?);
    Ok(())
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
        queue_next(g, Side::Corp, uid)?;
        return g.trigger(uid, event);
    }
    let id = g.piece(uid).ok_or("Missing approach source")?.id;
    let instruction = definition(id)
        .and_then(|rule| rule.approach_offer())
        .ok_or("Missing approach instruction")?;
    g.start_card(uid);
    offer(g, uid, instruction)?;
    if let Some((source, answer)) = g.take_approach_answer()
        && source == uid
    {
        let r = active(g)?;
        match answer {
            Answer::Spend(choice)
                if r.phase == Window::ApproachCost && r.choices.contains(&choice) =>
            {
                g.commit_approach_answer();
                return super::apply(g, Action::Encounter(choice));
            }
            Answer::Optional(yes) if r.phase == Window::CorpToll => {
                g.commit_approach_answer();
                return apply(g, Action::Answer(yes));
            }
            _ => {}
        }
    }
    Ok(())
}

// If a Runner interrupts this effect the paid toll has still been used.
// Resume with the next server reaction instead of asking for the cost again.
pub(super) fn stop(g: &mut Game, uid: Uid) -> Result<()> {
    queue_next(g, Side::Corp, uid)?;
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
    let checkpoint = g.before_cost();
    match a {
        Encounter(choice @ (Choice::Order(_) | Choice::OrderPart(..))) => {
            return resolve(g, choice);
        }
        Encounter(Choice::Pay(n)) => {
            let uid = active(g)?.focus.ok_or("Missing approach source")?;
            let source = g.piece(uid).ok_or("Missing approach source")?.into();
            crate::pay::demand_for(g, n, crate::PaymentReason::ApproachToll(source))?;
        }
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
            g.trash_hq_group(batch.selected, crate::state::HqTrash::Cost)?;
            // Pool credits were committed when the Corp accepted. The
            // grouped HQ loss is the last part of the same price. Its
            // observers act before an attempt to end the run can begin.
            if crate::resolution::WRITE_FRAMES && !checkpoint.settled(g) {
                let task = breach::BreachStep::StopApproach(source).task(g, None)?;
                checkpoint.defer(g, task);
                return Ok(());
            }
            return stop(g, source);
        }
        _ => return Err("Invalid approach action"),
    }
    if crate::resolution::WRITE_FRAMES && !checkpoint.settled(g) {
        let task = breach::BreachStep::ContinueApproach.task(g, None)?;
        checkpoint.defer(g, task);
        return Ok(());
    }
    next(g)
}
