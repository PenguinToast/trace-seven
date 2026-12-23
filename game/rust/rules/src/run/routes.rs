//! Costs and target changes at a run's approach, success, and breach.
//! The paid menu and the authority to debit use the same typed quote.
use super::*;
use trace7_cards::ice::{Bypass, BypassCost};
use trace7_cards::{Modifier, Redirect, RedirectOption};

fn modifiers(g: &Game, uid: Uid) -> &'static [Modifier] {
    g.piece(uid)
        .filter(|_| !g.silenced_by_host(uid))
        .and_then(|p| definition(p.id))
        .map_or(&[], |d| d.modifiers)
}

pub fn stealth_cost(g: &Game, action: &Action) -> Option<(Uid, i16)> {
    if let Action::Encounter(Choice::TrashWithStealth { uid, cost }) = *action {
        return Some((uid, cost));
    }
    if let (
        Some(crate::runner::Pending::VariablePump { source, .. }),
        Action::Runner(crate::runner::Choice::Amount(_)),
    ) = (&g.runner_pending, action)
    {
        return Some((*source, 1));
    }
    if let Action::Encounter(Choice::Pump { uid, cost, .. }) = *action {
        if cost > 0
            && modifiers(g, uid)
                .iter()
                .any(|m| matches!(m, Modifier::MixedStealthPump { .. }))
        {
            return Some((uid, 1));
        }
        return modifiers(g, uid)
            .iter()
            .any(|m| matches!(m, Modifier::StealthPump(_)))
            .then_some((uid, cost));
    }
    let r = g.run.as_ref()?;
    let uid = r.focus?;
    let price = match (r.phase, action) {
        (Window::AccessCost, Action::Answer(true)) => r.stealth,
        (Window::Bypass, Action::Answer(true)) => {
            let BypassCost::Stealth(n) = r.bypass(g)?.cost else {
                return None;
            };
            n
        }
        (Window::Redirect, Action::Encounter(Choice::Redirect(target))) => {
            let route = r.redirect_rule(g)?;
            let choice = route.choice(*target)?;
            if choice.destination == route.origin() || route.stealth() == 0 {
                return None;
            }
            route.stealth()
        }
        _ => return None,
    };
    Some((uid, price))
}

pub fn extra_access(g: &mut Game, n: usize) -> Result<()> {
    let r = current(g)?;
    r.remaining = r.remaining.checked_add(n).ok_or("Access limit")?;
    Ok(())
}
pub fn remaining(g: &Game) -> usize {
    g.run.as_ref().map_or(0, |r| r.remaining)
}
pub fn passed_count(g: &Game) -> usize {
    g.run.as_ref().map_or(0, |r| r.passed)
}

fn approach_server(g: &mut Game) -> Result<()> {
    let site = g
        .server(&active(g)?.server)
        .ok_or("Missing attacked server")?;
    let identity = &g.corp.identity;
    let reaction = g
        .matches_trigger(identity, Event::ServerReached)
        .then_some(Trigger::new(
            identity.uid,
            RunEvent::Emit(Event::ServerReached),
        ));
    let first = !active(g)?.approached_servers.contains(&site.id);
    let arrivals = site.root.iter().filter(|p| p.rezzed).filter_map(|p| {
        let event = if first && g.matches_trigger(p, Event::FirstApproachHere) {
            Event::FirstApproachHere
        } else if g.matches_trigger(p, Event::ServerReached) {
            Event::ServerReached
        } else {
            return None;
        };
        Some(Trigger::new(p.uid, RunEvent::Emit(event)))
    });
    let interceptors = g
        .servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(|ice| {
            !ice.rezzed
                && g.matches_trigger(ice, Event::ServerReached)
                && g.discounted_rez_cost(ice, 0).is_some()
        })
        .map(|ice| Trigger::new(ice.uid, RunEvent::Emit(Event::ServerReached)));
    let costs = toll::approach_offers(g, site)
        .map(|(uid, _)| Trigger::new(uid, RunEvent::Emit(Event::ApproachServer)))
        .chain(arrivals)
        .chain(reaction)
        .chain(interceptors)
        .collect();
    if first {
        let id = site.id.clone();
        current(g)?.approached_servers.push(id);
    }
    events::replace_pending(g, costs)?;
    if active(g)?.server == "hq"
        && crate::runner::active(g).any(|p| g.matches_trigger(p, Event::ApproachHq))
    {
        g.effects(
            Side::Runner,
            g.runner.identity.uid,
            &[Effect::ContinueApproach],
        )?;
        return crate::runner::notify(g, Event::ApproachHq);
    }
    toll::next(g)?;
    Ok(())
}

impl Run {
    pub fn breach_server(&self) -> &str {
        match self.breach_target {
            Some(target) => target.id(),
            None => &self.server,
        }
    }

    pub(super) fn replacement(&self, g: &Game) -> Option<(trace7_cards::Central, u8)> {
        modifiers(g, self.source?).iter().find_map(|m| match *m {
            Modifier::BreachInstead { from, to, extra } if from.id() == self.server => {
                Some((to, extra))
            }
            _ => None,
        })
    }

    pub fn redirect_rule(&self, g: &Game) -> Option<Redirect> {
        let source = g.piece(self.source?)?;
        let route = *definition(source.id)?.run_notes.redirect?;
        if matches!(
            route,
            Redirect::Optional {
                only_on_success: true,
                ..
            }
        ) && self.success_blocked(g)
        {
            return None;
        }
        (self.server == route.origin().id()).then_some(route)
    }
}

pub(super) fn redirect(g: &Game, r: &Run) -> Option<(Uid, Redirect)> {
    let route = r.redirect_rule(g)?;
    let uid = r.source?;
    (route.stealth() == 0 || crate::pay::stealth(g, uid) >= route.stealth()).then_some((uid, route))
}

pub(super) fn early_redirect(g: &Game) -> Option<(Uid, &'static [RedirectOption])> {
    let r = g.run.as_ref()?;
    if g.phase != Phase::Run
        || r.phase != Window::ApproachServer
        || g.side != Side::Runner
        || r.manual
        || r.early.is_some()
    {
        return None;
    }
    let (uid, Redirect::Optional { choices, .. }) = redirect(g, r)? else {
        return None;
    };
    Some((uid, choices))
}

pub(super) fn destinations(choices: &[RedirectOption]) -> impl Iterator<Item = Choice> {
    choices
        .iter()
        .map(|c| Choice::Redirect(c.destination.target()))
}

/// A successful run can redirect the breach only. An approach payment
/// is due on the attacked server even when an effect changes which cards are accessed.
pub(crate) fn approach_target(g: &Game, r: &Run, server: &str) -> bool {
    match redirect(g, r) {
        Some((_, Redirect::Forced { to, .. })) => server == to.id(),
        Some((_, Redirect::Optional { choices, .. })) => {
            choices.iter().any(|c| server == c.destination.id())
        }
        None => server == r.server,
    }
}

/// Only inspect potential destinations and visible root orientation when stopping priority.
pub(crate) fn root_at_risk(g: &Game, r: &Run, server: &str) -> bool {
    if r.source
        .is_some_and(|source| modifiers(g, source).contains(&Modifier::OtherRootAccess))
    {
        return server != r.server;
    }
    match redirect(g, r) {
        Some((_, Redirect::Forced { to, .. })) => server == to.id(),
        Some((_, Redirect::Optional { choices, .. })) => {
            choices.iter().any(|c| server == c.destination.id())
        }
        None => r
            .replacement(g)
            .map_or(server == r.server, |(to, _)| server == to.id()),
    }
}

/// Could this approach expose a card? Only zone sizes, potential routes
/// and the public run source may affect this answer.
pub(crate) fn may_access(g: &Game, r: &Run) -> bool {
    let source = r.source.map_or(&[][..], |uid| modifiers(g, uid));
    if source.contains(&Modifier::OtherRootAccess) {
        return g
            .servers
            .iter()
            .any(|s| s.id != r.server && !s.root.is_empty());
    }
    source.iter().any(|m| {
        matches!(
            m,
            Modifier::ReplaceRevealTrash(_) | Modifier::ReplaceSabotage(_)
        )
    }) || g.servers.iter().any(|site| {
        root_at_risk(g, r, &site.id)
            && (!site.root.is_empty()
                || match site.id.as_str() {
                    "archives" => !g.corp.discard.is_empty(),
                    "hq" => !g.corp.hand.is_empty(),
                    "rd" => !g.corp.deck.is_empty(),
                    _ => false,
                })
    })
}

/// A hidden card is a possible agenda without consulting its identity. A
/// public agenda is the stricter condition for a concealed global defense.
pub(crate) fn may_steal(g: &Game, r: &Run, public_only: bool) -> bool {
    if r.locked || g.steal_restricted() {
        return false;
    }
    let source = r.source.map_or(&[][..], |uid| modifiers(g, uid));
    if source.contains(&Modifier::OtherRootAccess) {
        return false;
    }
    let agenda = |p: &Piece| {
        if p.faceup {
            p.id.card().kind == Kind::Agenda
        } else {
            !public_only && !p.rezzed
        }
    };
    g.servers.iter().any(|site| {
        if !root_at_risk(g, r, &site.id) {
            return false;
        }
        match site.id.as_str() {
            "archives" => g.corp.discard.iter().any(agenda),
            "hq" => {
                !public_only
                    && !g.corp.hand.is_empty()
                    && !source
                        .iter()
                        .any(|m| matches!(m, Modifier::ReplaceSabotage(_)))
            }
            "rd" => {
                !public_only
                    && !g.corp.deck.is_empty()
                    && !source
                        .iter()
                        .any(|m| matches!(m, Modifier::ReplaceRevealTrash(_)))
            }
            _ => site.root.iter().any(agenda),
        }
    })
}

/// Redirection lands inside all ice. Only the destination server's
/// approach reactions are eligible.
pub(super) fn approach(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    match redirect(g, r) {
        Some((_, Redirect::Forced { to, .. })) => {
            super::reroute::redirect_inside(g, to.id())?;
        }
        Some((
            source,
            Redirect::Optional {
                stealth, choices, ..
            },
        )) => {
            let r = current(g)?;
            r.stealth = stealth;
            r.ask(Window::Redirect, source, destinations(choices));
            if let Some((uid, toll::Answer::Spend(choice @ Choice::Redirect(_)))) = r.early.take()
                && uid == source
                && r.choices.contains(&choice)
            {
                return super::apply(g, Action::Encounter(choice));
            }
            return Ok(());
        }
        _ => {}
    }
    approach_server(g)
}

impl Run {
    pub fn bypass(&self, g: &Game) -> Option<Bypass> {
        if self.phase != Window::Bypass {
            return None;
        }
        definition(g.piece(self.focus?)?.id)?.bypass
    }

    pub fn per_row(&self, unit: i16) -> Option<i16> {
        unit.checked_mul(i16::try_from(self.subs.len()).ok()?)
    }
}

pub(crate) fn bypass_price(g: &Game, action: &Action) -> Option<(Uid, i16)> {
    if !matches!(action, Action::Answer(true)) {
        return None;
    }
    let r = g.run.as_ref()?;
    let BypassCost::PerSubroutine(unit) = r.bypass(g)?.cost else {
        return None;
    };
    Some((r.focus?, r.per_row(unit)?))
}

fn power_available(g: &Game, p: &Piece, ice: Uid, limit: i16) -> bool {
    p.power > 0 && p.used != Some(g.serial) && strength(g, ice).is_some_and(|n| n <= limit)
}

impl Run {
    pub fn power_bypass(&self, g: &Game) -> Option<(bool, bool)> {
        let BypassCost::PowerOrRemove {
            max_strength,
            remove_at_threat,
        } = self.bypass(g)?.cost
        else {
            return None;
        };
        let spend = power_available(g, g.piece(self.focus?)?, self.ice?, max_strength);
        Some((spend, g.stats().threat >= remove_at_threat))
    }
}

impl Run {
    pub fn bypass_hint(&self, g: &Game, p: &Piece) -> Option<trace7_cards::ability::Text> {
        use trace7_cards::ice::{BypassQuote, JointDecline};
        let rule = definition(p.id)?.bypass?;
        let JointDecline::Quoted(label) = rule.decline? else {
            return None;
        };
        let (spend, remove) = match rule.cost {
            BypassCost::PowerOrRemove {
                max_strength,
                remove_at_threat,
            } => (
                power_available(g, p, self.ice?, max_strength),
                g.stats().threat >= remove_at_threat,
            ),
            _ => (false, false),
        };
        Some(label(BypassQuote {
            counters: p.power,
            spend,
            remove,
        }))
    }
}

pub(super) fn bypass_modes(g: &Game, run: &Run, out: &mut Vec<Action>) {
    use Action::Encounter;
    if run.focus.is_none() {
        out.extend(run.pending.iter().map(|t| Encounter(t.order())));
    } else if let Some((spend, remove)) = run.power_bypass(g) {
        out.push(Encounter(Choice::BypassDecline));
        if spend {
            out.push(Encounter(Choice::BypassPower));
        }
        if remove {
            out.push(Encounter(Choice::BypassRemove));
        }
    } else {
        out.push(Action::Answer(true));
        out.push(Action::Answer(false));
    }
}

fn eligible(g: &Game, ice: &Piece, p: &Piece) -> bool {
    let Some(rule) = definition(p.id).and_then(|d| d.bypass) else {
        return false;
    };
    use trace7_cards::ice::BypassTarget;
    let applies = match rule.target {
        BypassTarget::Any => true,
        BypassTarget::CorpCreditsAtLeast(amount) => g.corp.credits >= amount,
        BypassTarget::HostExcept(class) => {
            p.host == Some(ice.uid) && class.subtype().is_none_or(|s| !g.ice_has_type(ice, s))
        }
        BypassTarget::ChosenIce => g.runner_state.marked_ice.contains(&(p.uid, Some(ice.uid))),
        BypassTarget::MarkedServer => g
            .run
            .as_ref()
            .is_some_and(|r| g.runner_state.mark.as_ref() == Some(&r.server)),
    };
    if !applies
        || (rule.once && p.used == Some(g.serial))
        || (!rule.subtypes.is_empty() && !rule.subtypes.iter().any(|s| g.ice_has_type(ice, s)))
    {
        return false;
    }
    match rule.cost {
        BypassCost::Stealth(n) => crate::pay::stealth(g, p.uid) >= n,
        BypassCost::Power(n) => p.power >= i16::from(n),
        BypassCost::PowerOrRemove {
            max_strength,
            remove_at_threat,
        } => power_available(g, p, ice.uid, max_strength) || g.stats().threat >= remove_at_threat,
        BypassCost::Trash | BypassCost::TrashOnUse => true,
        BypassCost::PerSubroutine(unit) => g
            .run
            .as_ref()
            .and_then(|r| r.per_row(unit))
            .is_some_and(|n| crate::pay::ability(g, p.uid) >= n),
    }
}

pub(crate) fn can_bypass(g: &Game, uid: Uid) -> bool {
    !modifiers(g, uid).contains(&Modifier::NoBypass)
        && g.piece(uid).is_some_and(|p| {
            !g.local_modifiers(p, true)
                .any(|m| matches!(m, Modifier::NoBypassHere))
        })
}

pub(super) fn pass_bypassed(g: &mut Game, uid: Uid) -> Result<()> {
    if active(g)?.ice != Some(uid) || !can_bypass(g, uid) {
        return Err("Cannot bypass this ice");
    }
    let r = current(g)?;
    // Bypassing skips this encounter's reactions entirely.
    r.trigger_parent = None;
    if r.phase == Window::Bypass {
        r.clear_pending();
    }
    if !r.forced.is_empty() {
        return super::bypass_encounter(g, uid);
    }
    let bypass = super::record_bypass(g, uid);
    let r = current(g)?;
    r.bypassed = Some(uid);
    r.movement(Some(uid));
    super::encounter::passed(g, uid)?;
    super::delayed::end_encounter(g)?;
    g.during_event(bypass, crate::runner::bypassed)
}

pub(super) fn offer_bypass(g: &mut Game, uid: Uid) -> Result<bool> {
    let ice = g.piece(uid).ok_or("Missing encountered ice")?;
    let allowed = can_bypass(g, uid);
    let mut sources = Vec::new();
    for p in g.rig.iter().filter(|p| p.faceup && !g.suppressed(p.uid)) {
        if allowed && eligible(g, ice, p) {
            sources.push(Trigger::new(p.uid, RunEvent::Emit(Event::EncounteredIce)));
        }
        if p.host == Some(uid) && g.matches_subject(p, Event::HostEncountered, Some(uid)) {
            sources.push(Trigger::new(p.uid, RunEvent::Emit(Event::HostEncountered)));
        }
    }
    if sources.is_empty() {
        return Ok(false);
    }
    events::replace_pending(g, sources)?;
    next_bypass(g)?;
    Ok(true)
}

fn select_bypass(g: &mut Game, choice: Choice) -> Result<()> {
    let r = current(g)?;
    let index = r
        .pending
        .iter()
        .position(|t| t.order() == choice)
        .ok_or("Missing bypass source")?;
    let trigger = r.pending.remove(index);
    r.open(Window::Bypass);
    if matches!(trigger.event, RunEvent::Emit(Event::HostEncountered)) {
        let ice = r.ice.ok_or("Missing encountered ice")?;
        let parent = r.trigger_parent;
        let hosted = trigger.uid;
        let original = g.piece(ice).ok_or("Missing encountered ice")?;
        // Only previously *ineligible* tools may join after this effect.
        // A declined bypass must not be offered again in the same encounter.
        let latent = g
            .rig
            .iter()
            .filter(|p| {
                p.faceup
                    && !g.suppressed(p.uid)
                    && definition(p.id).is_some_and(|d| d.bypass.is_some())
                    && !eligible(g, original, p)
            })
            .map(|p| p.uid)
            .collect();
        g.queue
            .push(crate::effects::Task::ResumeBypasses { ice, latent });
        return g.during_event(parent, |g| {
            g.trigger_on(hosted, Event::HostEncountered, Some(ice))
        });
    }
    r.focus = Some(trigger.uid);
    Ok(())
}

/// A host reaction can change the encountered ice's strength or trash it.
/// Re-evaluate the live set before following another scheduled instruction.
pub(crate) fn resume_bypasses(g: &mut Game, uid: Uid, latent: &[Uid]) -> Result<()> {
    let Some(run) = g
        .run
        .as_ref()
        .filter(|r| r.phase == Window::Bypass && r.ice == Some(uid))
    else {
        return Ok(());
    };
    let Some(ice) = g.piece(uid).filter(|p| p.rezzed) else {
        let r = current(g)?;
        r.clear_pending();
        r.open(Window::Displaced);
        return Ok(());
    };
    let allowed = can_bypass(g, uid);
    let mut pending = Vec::new();
    for p in g.rig.iter().filter(|p| p.faceup && !g.suppressed(p.uid)) {
        let remaining = |event| {
            run.pending
                .iter()
                .any(|t| t.uid == p.uid && matches!(t.event, RunEvent::Emit(e) if e == event))
        };
        if allowed
            && (latent.contains(&p.uid) || remaining(Event::EncounteredIce))
            && eligible(g, ice, p)
        {
            pending.push(Trigger::new(p.uid, RunEvent::Emit(Event::EncounteredIce)));
        }
        if p.host == Some(uid) && remaining(Event::HostEncountered) {
            pending.push(Trigger::new(p.uid, RunEvent::Emit(Event::HostEncountered)));
        }
    }
    if !run
        .pending
        .iter()
        .map(|t| t.uid)
        .eq(pending.iter().map(|t| t.uid))
    {
        events::replace_pending(g, pending)?;
    }
    next_bypass(g)
}

// Keep the pending slots separate from the currently quoted cost. A saved
// order selects a copy before Smart can fold an indistinguishable group.
fn next_bypass(g: &mut Game) -> Result<()> {
    if let Some(source) = events::scheduled(g) {
        return select_bypass(g, source);
    }
    let r = active(g)?;
    let ice = r.ice.ok_or("Missing encountered ice")?;
    let Some(first) = r.pending.first() else {
        current(g)?.open(Window::EncounterIce);
        return encounter::start_triggers(g, ice);
    };
    if r.pending.len() == 1 {
        return select_bypass(g, first.order());
    }
    current(g)?.open(Window::Bypass);
    Ok(())
}

pub(super) fn offer_access(g: &Game, run: &Run, p: &Piece) -> Option<Trigger> {
    let n = modifiers(g, p.uid).iter().find_map(|m| match m {
        Modifier::PayForCentralAccess { hq, rd } => match run.server.as_str() {
            "hq" => Some(*hq),
            "rd" => Some(*rd),
            _ => None,
        },
        _ => None,
    })?;
    (crate::pay::stealth(g, p.uid) >= n).then_some(Trigger::new(p.uid, RunEvent::BuyAccess(n)))
}

fn other_root_ids<'a>(g: &'a Game, r: &'a Run) -> impl Iterator<Item = Uid> + 'a {
    g.servers
        .iter()
        .filter(|s| s.id != r.server)
        .flat_map(|s| s.root.iter().map(|p| p.uid))
        .filter(|uid| r.access_only.is_empty() || r.access_only.contains(uid))
}

pub(super) fn other_roots(g: &Game, r: &Run, out: &mut Vec<Action>) {
    out.extend(other_root_ids(g, r).map(Action::Select));
}

pub(super) fn replace(g: &mut Game) -> Result<bool> {
    let r = active(g)?;
    if let Some(source) = r.source
        && modifiers(g, source).contains(&Modifier::OtherRootAccess)
    {
        let mut candidates = other_root_ids(g, r);
        let targets = (candidates.next(), candidates.next());
        drop(candidates);
        g.record_breach_replacement(source, None);
        let r = current(g)?;
        r.focus = Some(source);
        r.phase = Window::OtherRoot;
        match targets {
            (None, _) => finish(g)?,
            (Some(uid), None) => {
                g.record_forced_target(uid);
                apply(g, Action::Select(uid))?;
            }
            _ => {}
        }
        return Ok(true);
    }
    Ok(false)
}

fn additional_access(g: &Game, r: &Run) -> Option<u8> {
    let p = &g.runner.identity;
    if !matches!(r.server.as_str(), "rd" | "hq")
        || r.broke_subroutine
        || p.used == Some(g.serial)
        || g.suppressed(p.uid)
    {
        return None;
    }
    modifiers(g, p.uid).iter().find_map(|m| match m {
        Modifier::ExtraWithoutBreaking(n) => Some(*n),
        _ => None,
    })
}

pub(super) fn begin(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    if r.access_only.is_empty() && additional_access(g, r).is_some() {
        let uid = g.runner.identity.uid;
        let r = current(g)?;
        r.open(Window::AdditionalAccess);
        r.focus = Some(uid);
        return Ok(());
    }
    continue_breach(g)
}

fn continue_breach(g: &mut Game) -> Result<()> {
    let run = current(g)?;
    run.open(Window::Breach);
    if run.breach_server() == "rd" {
        crate::runner::rd_access(g)?;
    } else if run.breach_server() == "hq" {
        crate::runner::notify(g, Event::HqAccessCount)?;
        crate::runner::notify(g, Event::HqBreach)?;
    } else if run.breach_server() == "archives" {
        // Reveal the whole batch before any response can interrupt access.
        // Already public cards and later discards aren't part of this event.
        g.archives_revealed.clear();
        for p in g.corp.discard.iter_mut().filter(|p| !p.faceup) {
            p.faceup = true;
            g.archives_revealed.push((p.id, p.handle));
        }
        if !g.archives_revealed.is_empty() {
            g.start_rule(crate::Rule::Access);
            g.disclose();
            g.record_occurrence(crate::Occurrence::ArchivesRevealed);
            crate::runner::notify(g, Event::ArchivesFlipped)?;
        }
    }
    Ok(())
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    if let Some((uid, n)) = stealth_cost(g, &a) {
        crate::pay::stealth_pay(g, uid, n)?;
    }
    let r = active(g)?;
    match (r.phase, a) {
        (Window::Redirect, Action::Encounter(Choice::Redirect(target))) => {
            let choice = r
                .redirect_rule(g)
                .and_then(|route| route.choice(target))
                .ok_or("Invalid destination")?;
            super::reroute::redirect_inside(g, choice.destination.id())?;
            approach_server(g)
        }
        (
            Window::Bypass,
            Action::Encounter(source @ (Choice::Order(_) | Choice::OrderPart(..))),
        ) if r.focus.is_none() => select_bypass(g, source),
        (Window::Bypass, Action::Encounter(Choice::SkipBypasses(source))) => {
            let id = g.piece(source).ok_or("Missing bypass source")?.id;
            let mut pending = std::mem::take(&mut current(g)?.pending);
            pending.retain(|t| g.piece(t.uid).is_some_and(|p| p.id != id));
            current(g)?.pending = pending;
            next_bypass(g)
        }
        (Window::Bypass, Action::Encounter(Choice::BypassDecline)) => {
            apply(g, Action::Answer(false))
        }
        (
            Window::Bypass,
            Action::Encounter(mode @ (Choice::BypassPower | Choice::BypassRemove)),
        ) => {
            let uid = r.ice.ok_or("Missing encountered ice")?;
            let source = r.focus.ok_or("Missing bypass source")?;
            let (spend, remove) = r.power_bypass(g).ok_or("Missing bypass costs")?;
            let banish = if mode == Choice::BypassPower && spend {
                g.spend_power(source, 1)?;
                let serial = g.serial;
                let p = g.piece_mut(source).ok_or("Missing bypass source")?;
                p.used = Some(serial);
                p.power == 0
            } else if mode == Choice::BypassRemove && remove {
                true
            } else {
                return Err("Bypass cost unavailable");
            };
            if banish {
                let card = g.detach(source)?;
                g.runner.removed.push(card);
            }
            pass_bypassed(g, uid)
        }
        (Window::Bypass, Action::Answer(yes)) => {
            let uid = r.ice.ok_or("Missing encountered ice")?;
            if yes {
                let source = r.focus.ok_or("Missing bypass source")?;
                let rule = r.bypass(g).ok_or("Invalid bypass")?;
                match rule.cost {
                    BypassCost::PerSubroutine(unit) => {
                        let price = r.per_row(unit).ok_or("Too many subroutines")?;
                        crate::pay::ability_pay(g, source, price)?;
                    }
                    BypassCost::Trash => g.trash_as_cost(source)?,
                    BypassCost::TrashOnUse => g.trash_by(Side::Runner, source)?,
                    BypassCost::Power(n) => g.spend_power(source, n)?,
                    BypassCost::PowerOrRemove { .. } => return Err("Choose a bypass cost"),
                    BypassCost::Stealth(_) => {} // Paid with the other stealth costs above.
                }
                if rule.once {
                    g.piece_mut(source).ok_or("Missing bypass source")?.used = Some(g.serial);
                }
                pass_bypassed(g, uid)
            } else {
                next_bypass(g)
            }
        }
        (Window::AccessCost, Action::Answer(yes)) => {
            if yes {
                extra_access(g, 1)?;
            }
            current(g)?.open(Window::Success);
            Ok(())
        }
        (Window::AdditionalAccess, Action::Answer(yes)) => {
            if yes {
                let extra = additional_access(g, r).ok_or("Access bonus no longer available")?;
                g.runner.identity.used = Some(g.serial);
                extra_access(g, usize::from(extra))?;
            }
            continue_breach(g)
        }
        (Window::OtherRoot, Action::Select(uid)) => {
            let agenda =
                g.piece(uid).ok_or("Missing access target")?.id.card().kind == Kind::Agenda;
            let r = current(g)?;
            r.single_access = true;
            r.total = 1;
            r.locked |= agenda;
            breach::access(g, Choice::Root(uid))
        }
        _ => Err("Unexpected run instruction"),
    }
}
