//! Costs and target changes at a run's approach, success, and breach.
//! The paid menu and the authority to debit use the same typed quote.
use super::*;
use trace7_cards::ice::{
    Bypass, BypassContext, BypassCost, BypassPayment, BypassQuote, BypassSource,
};
use trace7_cards::{Modifier, Redirect, RedirectOption};

mod bypasses;
pub(crate) use bypasses::resume_bypasses;
use bypasses::select_bypass;
pub(super) use bypasses::{next_bypass, offer_bypass};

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

impl Run {
    /// Successful-run bonuses name the attacked central. At breach time
    /// a replacement may instead be accessing the other central.
    pub(crate) fn access_central(site: &str) -> Result<trace7_cards::Central> {
        match site {
            "hq" => Ok(trace7_cards::Central::Hq),
            "rd" => Ok(trace7_cards::Central::Rd),
            _ => Err("Missing central breach"),
        }
    }

    /// A purchased bonus is bound to the chosen central, not to the
    /// current destination of the attack. Only new breaches consult it.
    pub(crate) fn grant_each_breach(&mut self, server: &str, amount: u8) -> Result<()> {
        let central = Self::access_central(server)?;
        let slot = usize::from(central == trace7_cards::Central::Rd);
        let total = &mut self.run_effects_mut().central_access[slot];
        *total = total.checked_add(amount.into()).ok_or("Access limit")?;
        Ok(())
    }

    pub(crate) fn central_bonuses(&self) -> [u16; 2] {
        self.run_effects().central_access
    }

    /// One increase to this pending or open breach. Returning to a
    /// sibling does not consume it or carry it along.
    pub(crate) fn increase_access(&mut self, n: usize) -> Result<()> {
        self.breach.remaining = self.breach.remaining.checked_add(n).ok_or("Access limit")?;
        Ok(())
    }
}

pub fn extra_access(g: &mut Game, n: usize) -> Result<()> {
    current(g)?.increase_access(n)?;
    // This is an actual increase during the breach. Retain the paid
    // instruction as its owner, independent of the run's starting source.
    if n > 0 {
        g.record_occurrence(crate::Occurrence::ExtraAccess(n));
    }
    Ok(())
}
pub fn remaining(g: &Game) -> usize {
    g.run.as_ref().map_or(0, |r| r.breach.remaining)
}
pub fn passed_count(g: &Game) -> usize {
    g.run.as_ref().map_or(0, |r| r.passed)
}

impl Run {
    /// The same test prices a possible rez immediately before reaching the
    /// server and schedules it after priority closes. Always check again.
    pub(crate) fn root_arrival(&self, g: &Game, p: &crate::Piece) -> Option<Event> {
        if !self.approached_servers.contains(&self.server)
            && g.matches_trigger(p, Event::FirstApproachHere)
        {
            Some(Event::FirstApproachHere)
        } else if g.matches_trigger(p, Event::ServerReached) {
            Some(Event::ServerReached)
        } else {
            None
        }
    }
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
    let run = active(g)?;
    let first = !run.approached_servers.contains(&site.id);
    let arrivals = site
        .non_ice()
        .filter(|p| p.rezzed)
        .filter_map(|p| Some(Trigger::new(p.uid, RunEvent::Emit(run.root_arrival(g, p)?))));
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
        toll::queue_next(g)?;
        return crate::runner::notify(g, Event::ApproachHq);
    }
    toll::next(g)?;
    Ok(())
}

impl Run {
    pub fn breach_server(&self) -> &str {
        match self.breach.target {
            Some(target) => target.id(),
            None => &self.server,
        }
    }

    /// Before arrival a public suppression effect can still change the
    /// expected route. Once declared, the recorded success is authoritative.
    fn breach_modifiers(&self, g: &Game) -> &'static [Modifier] {
        let source = self.source.map_or(&[][..], |uid| modifiers(g, uid));
        if !source.is_empty() && !self.successful && self.success_blocked(g) {
            &[]
        } else {
            source
        }
    }

    pub(super) fn replacement(&self, g: &Game) -> Option<(trace7_cards::Central, u8)> {
        self.breach_modifiers(g).iter().find_map(|m| match *m {
            Modifier::BreachInstead { from, to, extra } if from.id() == self.server => {
                Some((to, extra))
            }
            _ => None,
        })
    }

    pub fn redirect_rule(&self, g: &Game) -> Option<Redirect> {
        let source = self.instruction_source(g)?;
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

/// A change at would-succeed timing must leave all approach reactions
/// on the original server, including any payments due there.
pub(super) fn approach_redirect(g: &Game, r: &Run) -> Option<(Uid, Redirect)> {
    redirect(g, r).filter(|(_, route)| {
        !matches!(
            route,
            Redirect::Optional {
                only_on_success: true,
                ..
            }
        )
    })
}

pub(super) fn early_redirect(g: &Game) -> Option<(Uid, &'static [RedirectOption])> {
    let r = g.run.as_ref()?;
    if g.phase != Phase::Run
        || r.phase != Window::ApproachServer
        || g.side != Side::Runner
        || r.manual
        || r.early_queued()
    {
        return None;
    }
    let (uid, Redirect::Optional { choices, .. }) = approach_redirect(g, r)? else {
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
    match approach_redirect(g, r) {
        Some((_, Redirect::Forced { to, .. })) => server == to.id(),
        Some((_, Redirect::Optional { choices, .. })) => {
            choices.iter().any(|c| server == c.destination.id())
        }
        None => server == r.server,
    }
}

/// Only inspect potential destinations and visible root orientation when stopping priority.
pub(crate) fn root_at_risk(g: &Game, r: &Run, server: &str) -> bool {
    run_root_at_risk(g, r, server) || (r.server != server && marked_breach(g, r, server))
}

pub(super) fn marked_breach(g: &Game, r: &Run, server: &str) -> bool {
    !g.runner_state.this_turn.mark_success
        && g.runner_state
            .this_turn
            .mark
            .as_deref()
            .is_some_and(|mark| approach_target(g, r, mark))
        && !r.success_blocked(g)
        && crate::runner::active(g).any(|p| {
            definition(p.id)
                .and_then(|d| d.timing.first_mark_breach)
                .is_some_and(|to| to.id() == server)
        })
}

fn run_root_at_risk(g: &Game, r: &Run, server: &str) -> bool {
    let source = r.breach_modifiers(g);
    if source
        .iter()
        .any(|m| matches!(m, Modifier::ReplaceSabotage(_)))
    {
        return false;
    }
    if source.contains(&Modifier::OtherRootAccess) {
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
    let source = r.breach_modifiers(g);
    if source.contains(&Modifier::OtherRootAccess) {
        return other_root_ids(g, r).next().is_some();
    }
    source
        .iter()
        .any(|m| matches!(m, Modifier::ReplaceRevealTrash(_)))
        || g.servers.iter().any(|site| {
            run_root_at_risk(g, r, &site.id)
                && (site.root_slots().next().is_some()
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
    if r.steal_locked() || g.steal_restricted() {
        return false;
    }
    let source = r.breach_modifiers(g);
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
            _ => site.root_contents().any(agenda),
        }
    })
}

pub(super) fn after_approach(g: &mut Game) -> Result<()> {
    if let Some((
        source,
        Redirect::Optional {
            only_on_success: true,
            choices,
            stealth,
            ..
        },
    )) = redirect(g, active(g)?)
    {
        let run = current(g)?;
        run.stealth = stealth;
        run.ask(Window::Redirect, source, destinations(choices));
        return Ok(());
    }
    success(g)
}

/// Redirection lands inside all ice. Only the destination server's
/// approach reactions are eligible.
pub(super) fn approach(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    match approach_redirect(g, r) {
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
            if let Some((uid, toll::Answer::Spend(choice @ Choice::Redirect(_)))) =
                g.take_approach_answer()
                && uid == source
                && active(g)?.choices.contains(&choice)
            {
                g.commit_approach_answer();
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

impl Run {
    fn bypass_context(&self, g: &Game, p: &Piece) -> BypassContext {
        BypassContext {
            source: BypassSource {
                power: p.power.into(),
                used: p.used == Some(g.serial),
            },
            strength: self.ice.and_then(|ice| strength(g, ice)).map(i64::from),
            threat: g.threat().into(),
        }
    }

    pub fn bypass_quote(&self, g: &Game) -> Option<BypassQuote> {
        let BypassCost::Alternatives(quote) = self.bypass(g)?.cost else {
            return None;
        };
        Some(quote(self.bypass_context(g, g.piece(self.focus?)?)))
    }

    pub(crate) fn bypass_payment(&self, g: &Game, mode: Choice) -> Option<BypassPayment> {
        match mode {
            Choice::BypassPower => self.bypass_quote(g)?.spend,
            Choice::BypassRemove => self.bypass_quote(g)?.remove,
            _ => None,
        }
    }

    pub fn bypass_hint(&self, g: &Game, p: &Piece) -> Option<trace7_cards::ability::Text> {
        use trace7_cards::ice::JointDecline;
        let rule = definition(p.id)?.bypass?;
        if !self.bypass_available(g, p) {
            return Some(trace7_cards::ability::Text::Key(
                "Can’t use this ability right now.",
            ));
        }
        let JointDecline::Quoted(label) = rule.decline? else {
            return None;
        };
        let terms = match rule.cost {
            BypassCost::Alternatives(quote) => quote(self.bypass_context(g, p)),
            _ => BypassQuote::default(),
        };
        Some(label(terms))
    }
}

pub(super) fn bypass_modes(g: &Game, run: &Run, out: &mut Vec<Action>) {
    use Action::Encounter;
    if run.focus.is_none() {
        out.extend(run.pending.iter().map(|t| Encounter(t.order())));
    } else if let Some(quote) = run.bypass_quote(g) {
        out.push(Encounter(Choice::BypassDecline));
        if quote.spend.is_some() {
            out.push(Encounter(Choice::BypassPower));
        }
        if quote.remove.is_some() {
            out.push(Encounter(Choice::BypassRemove));
        }
    } else {
        out.push(Action::Answer(true));
        out.push(Action::Answer(false));
    }
}

// CR 9.6.5c-d. Match the trigger at the occurrence. Instructions such
// as checking the Corp balance or quoting a fee wait for resolution.
fn bypass_for(g: &Game, ice: &Piece, p: &Piece) -> Option<Bypass> {
    let rule = definition(p.id)?.bypass?;
    use trace7_cards::ice::BypassTarget;
    let applies = match rule.target {
        BypassTarget::Any | BypassTarget::CorpCreditsAtLeast(_) => true,
        BypassTarget::HostExcept(_) => p.host == Some(ice.uid),
        BypassTarget::ChosenIce => {
            g.runner_state.ice_mark(p.uid) == crate::runner::IceMark::Bound(ice.uid)
        }
        BypassTarget::MarkedServer => g
            .run
            .as_ref()
            .is_some_and(|r| g.runner_state.this_turn.mark.as_ref() == Some(&r.server)),
    };
    (applies
        && !(rule.once && p.used == Some(g.serial))
        && (rule.subtypes.is_empty() || rule.subtypes.iter().any(|s| g.ice_has_type(ice, s))))
    .then_some(rule)
}

impl Trigger {
    pub(super) fn bypass_ready(&self, g: &Game, r: &Run) -> bool {
        match self.event {
            RunEvent::Emit(Event::EncounteredIce) => g
                .rig
                .iter()
                .find(|p| p.uid == self.uid)
                .is_some_and(|p| r.bypass_available(g, p)),
            RunEvent::EncounterReaction(event) => g.trigger_available(self.uid, event),
            _ => true,
        }
    }
}

impl Run {
    fn bypass_available(&self, g: &Game, p: &Piece) -> bool {
        let Some(ice) = self.ice.and_then(|uid| g.piece(uid)) else {
            return false;
        };
        let Some(rule) = definition(p.id).and_then(|d| d.bypass) else {
            return false;
        };
        if let trace7_cards::ice::BypassTarget::CorpCreditsAtLeast(amount) = rule.target
            && g.corp.credits < amount
        {
            return false;
        }
        if let trace7_cards::ice::BypassTarget::HostExcept(class) = rule.target
            && class.subtype().is_some_and(|s| g.ice_has_type(ice, s))
        {
            return false;
        }
        match rule.cost {
            BypassCost::Stealth(n) => crate::pay::stealth(g, p.uid) >= n,
            BypassCost::Power(n) => p.power >= i16::from(n),
            BypassCost::Alternatives(quote) => quote(self.bypass_context(g, p)).available(),
            BypassCost::Trash => true,
            BypassCost::PerSubroutine(unit) => self
                .per_row(unit)
                .is_some_and(|n| crate::pay::ability(g, p.uid) >= n),
        }
    }
}

pub(crate) fn can_bypass(g: &Game, uid: Uid) -> bool {
    !modifiers(g, uid).contains(&Modifier::NoBypass)
        && g.piece(uid).is_some_and(|p| {
            !g.local_modifiers(p, crate::Server::protects)
                .any(|m| matches!(m, Modifier::NoBypassHere))
        })
}

pub(super) fn pass_bypassed(g: &mut Game, uid: Uid) -> Result<()> {
    complete_bypass(g, uid, None)
}

fn finish_bypass_cost(
    g: &mut Game,
    checkpoint: Boundary,
    ice: Uid,
    encounter: EncounterOwner,
    payment: Option<super::BypassCharge>,
) -> Result<()> {
    checkpoint.finish(
        g,
        payment,
        |payment, g| resolve_paid_bypass(g, ice, encounter, payment),
        |payment| crate::effects::Task::ResolveBypass {
            ice,
            encounter,
            payment,
        },
    )
}

/// Spending from a hosted account can open a reaction window. The paid
/// bypass belongs to the captured encounter, even if that window uses the
/// same ice as a different target.
pub(crate) fn resolve_paid_bypass(
    g: &mut Game,
    ice: Uid,
    encounter: EncounterOwner,
    payment: Option<super::BypassCharge>,
) -> Result<()> {
    if !g
        .run
        .as_ref()
        .is_some_and(|r| r.phase == Window::Bypass && r.ice == Some(ice) && encounter.is_current(g))
    {
        return Ok(());
    }
    if !g.piece(ice).is_some_and(|p| p.rezzed) {
        return bypasses::close_missing(g);
    }
    if !can_bypass(g, ice) {
        return next_bypass(g);
    }
    complete_bypass(g, ice, payment)
}

fn complete_bypass(g: &mut Game, uid: Uid, payment: Option<super::BypassCharge>) -> Result<()> {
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
        return super::bypass_encounter(g, uid, payment);
    }
    // Bypass reactions can still affect the ice before it is passed.
    r.bypassed = Some(uid);
    r.open(Window::Bypass);
    super::notify_bypass(g, uid, payment)
}

pub(super) fn offer_access(g: &Game, run: &Run, p: &Piece) -> Option<Trigger> {
    let n = modifiers(g, p.uid)
        .iter()
        .find_map(|m| m.stealth_access(&run.server))?;
    // The server determines whether the ability triggers. Its cost is
    // checked when the Runner resolves it, after any earlier instructions.
    Some(Trigger::new(p.uid, RunEvent::BuyAccess(n)))
}

fn other_root_ids<'a>(g: &'a Game, r: &'a Run) -> impl Iterator<Item = Uid> + 'a {
    g.servers
        .iter()
        .filter(|s| s.id != r.server)
        .flat_map(|s| s.root_contents().map(|p| p.uid))
        .filter(|&uid| g.may_access_installation(uid))
        .filter(|uid| r.breach.access_only.is_empty() || r.breach.access_only.contains(uid))
}

pub(super) fn other_roots(g: &Game, r: &Run, out: &mut Vec<Action>) {
    out.extend(other_root_ids(g, r).map(Action::Select));
}

pub(super) fn access_other_root(g: &mut Game, source: Uid) -> Result<()> {
    let has_target = other_root_ids(g, active(g)?).next().is_some();
    g.record_breach_replacement(source, None);
    let r = current(g)?;
    r.focus = Some(source);
    r.phase = Window::OtherRoot;
    if !has_target {
        finish(g)?;
    }
    Ok(())
}

pub(super) fn begin(g: &mut Game) -> Result<()> {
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
        g.this_turn.archives_revealed.clear();
        for p in g.corp.discard.iter_mut().filter(|p| !p.faceup) {
            p.faceup = true;
            g.this_turn.archives_revealed.push((p.id, p.handle));
        }
        if !g.this_turn.archives_revealed.is_empty() {
            g.start_rule(crate::Rule::Access);
            g.disclose();
            if g.activity.is_some() {
                g.record_occurrence(crate::Occurrence::ArchivesFlipped(
                    g.this_turn.archives_revealed.clone(),
                ));
            }
            crate::runner::notify(g, Event::ArchivesFlipped)?;
        }
    }
    Ok(())
}

/// A destination can be chosen before the debit. The run stays on the
/// original server until its payment window has closed. A switched or
/// ended run cannot inherit an earlier route or another central's bonus.
pub(super) fn redirect_after_payment(
    g: &mut Game,
    destination: trace7_cards::Central,
    on_success: bool,
) -> Result<()> {
    let r = active(g)?;
    if r.phase != Window::Redirect || r.redirecting.is_some() {
        return Ok(());
    }
    super::reroute::redirect_inside(g, destination.id())?;
    if on_success {
        success(g)
    } else {
        approach_server(g)
    }
}

pub(super) fn access_after_payment(g: &mut Game, server: trace7_cards::Central) -> Result<()> {
    let r = current(g)?;
    if r.phase != Window::AccessCost {
        return Ok(());
    }
    if r.server == server.id() {
        r.increase_access(1)?;
    }
    r.open(Window::Success);
    Ok(())
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    let r = active(g)?;
    match (r.phase, a) {
        (Window::Redirect, Action::Encounter(Choice::Redirect(target))) => {
            let route = r.redirect_rule(g).ok_or("Invalid redirect")?;
            let destination = route
                .choice(target)
                .ok_or("Invalid destination")?
                .destination;
            let on_success = matches!(
                route,
                Redirect::Optional {
                    only_on_success: true,
                    ..
                }
            );
            let action = Action::Encounter(Choice::Redirect(target));
            if let Some((uid, cost)) = stealth_cost(g, &action) {
                let paid = breach::BreachStep::Redirect {
                    destination,
                    on_success,
                }
                .task(g, None)?;
                let checkpoint = g.before_cost();
                crate::pay::stealth_pay(g, uid, cost)?;
                checkpoint.defer(g, paid);
                Ok(())
            } else {
                redirect_after_payment(g, destination, on_success)
            }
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
            let payment = r.bypass_payment(g, mode).ok_or("Bypass cost unavailable")?;
            let encounter = r.encounter_owner();
            let checkpoint = g.before_cost();
            if payment.power > 0 {
                g.spend_power(source, payment.power)?;
            }
            if let Some(after) = payment.after {
                let serial = g.serial;
                let p = g.piece_mut(source).ok_or("Missing bypass source")?;
                if i64::from(p.power) != after.power {
                    return Err("Invalid bypass counter payment");
                }
                if after.used {
                    p.used = Some(serial);
                }
            } else {
                let card = g.detach(source)?;
                g.runner.removed.push(card);
            }
            finish_bypass_cost(
                g,
                checkpoint,
                uid,
                encounter,
                (payment.power > 0).then_some(super::BypassCharge::Power(payment.power)),
            )
        }
        (Window::Bypass, Action::Answer(yes)) => {
            let uid = r.ice.ok_or("Missing encountered ice")?;
            if yes {
                let source = r.focus.ok_or("Missing bypass source")?;
                let rule = r.bypass(g).ok_or("Invalid bypass")?;
                let mut payment = None;
                let checkpoint = g.before_cost();
                let encounter = r.encounter_owner();
                match rule.cost {
                    BypassCost::PerSubroutine(unit) => {
                        let price = r.per_row(unit).ok_or("Too many subroutines")?;
                        payment = crate::pay::bypass(g, source, price, false)?;
                    }
                    BypassCost::Trash => g.trash_as_cost(source)?,
                    BypassCost::Power(n) => {
                        g.spend_power(source, n)?;
                        payment = Some(super::BypassCharge::Power(n));
                    }
                    BypassCost::Alternatives(_) => return Err("Choose a bypass cost"),
                    BypassCost::Stealth(n) => {
                        payment = crate::pay::bypass(g, source, n, true)?;
                    }
                }
                if rule.once {
                    g.piece_mut(source).ok_or("Missing bypass source")?.used = Some(g.serial);
                }
                finish_bypass_cost(g, checkpoint, uid, encounter, payment)
            } else {
                next_bypass(g)
            }
        }
        (Window::AccessCost, Action::Answer(yes)) => {
            if yes {
                let (source, cost) =
                    stealth_cost(g, &Action::Answer(true)).ok_or("Missing access source")?;
                let server = Run::access_central(&r.server)?;
                let paid = breach::BreachStep::CentralBonus(server).task(g, None)?;
                let checkpoint = g.before_cost();
                let debit = crate::pay::extra_access(g, source, cost, server, 1, true)?;
                g.during_event(debit, |g| checkpoint.defer(g, paid));
            } else {
                current(g)?.open(Window::Success);
            }
            Ok(())
        }
        (Window::OtherRoot, Action::Select(uid)) => {
            let agenda =
                g.piece(uid).ok_or("Missing access target")?.id.card().kind == Kind::Agenda;
            let r = current(g)?;
            r.breach.single_access = true;
            r.breach.total = 1;
            r.breach.prevent_steal |= agenda;
            breach::access(g, Choice::Root(uid))
        }
        _ => Err("Unexpected run instruction"),
    }
}
