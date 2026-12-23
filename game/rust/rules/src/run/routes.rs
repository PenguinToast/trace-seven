//! Costs and target changes at a run's approach, success, and breach.
//! The paid menu and the authority to debit use the same typed quote.
use super::*;
use trace7_cards::ice::{Bypass, BypassCost};
use trace7_cards::{Modifier, Redirect, RedirectOption};

fn modifiers(g: &Game, uid: Uid) -> &'static [Modifier] {
    g.piece(uid)
        .and_then(|p| definition(p.id))
        .map_or(&[], |d| d.modifiers)
}

pub fn stealth_cost(g: &Game, action: &Action) -> Option<(Uid, i16)> {
    if let Action::Encounter(Choice::Pump { uid, cost, .. }) = *action {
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
    let costs = toll::approach_offers(g, site)
        .map(|(uid, _)| Trigger {
            uid,
            event: RunEvent::Emit(Event::ApproachServer),
        })
        .collect();
    current(g)?.replace_pending(costs);
    toll::next(g)?;
    Ok(())
}

impl Run {
    pub(crate) fn breach_server(&self) -> &str {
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

    pub(crate) fn redirect_rule(&self, g: &Game) -> Option<Redirect> {
        let source = g.piece(self.source?)?;
        let route = *definition(source.id)?.run_notes.redirect?;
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

/// A hidden card is a possible agenda without consulting its identity. A
/// public agenda is the stricter condition for a concealed global defense.
pub(crate) fn may_steal(g: &Game, r: &Run, public_only: bool) -> bool {
    if r.locked {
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
        Some((_, Redirect::Forced { to, .. })) => current(g)?.server = to.id().into(),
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
    pub(crate) fn bypass(&self, g: &Game) -> Option<Bypass> {
        if self.phase != Window::Bypass {
            return None;
        }
        definition(g.piece(self.focus?)?.id)?.bypass
    }

    pub(crate) fn per_row(&self, unit: i16) -> Option<i16> {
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

fn eligible(g: &Game, ice: &Piece, p: &Piece) -> bool {
    let Some(rule) = definition(p.id).and_then(|d| d.bypass) else {
        return false;
    };
    use trace7_cards::ice::BypassTarget;
    let applies = match rule.target {
        BypassTarget::Any => true,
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
        BypassCost::Trash => true,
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
    r.bypassed = Some(uid);
    r.movement(Some(uid));
    g.trigger(uid, Event::PassedIce)?;
    crate::runner::notify_host(g, Event::HostPassed, uid)?;
    crate::runner::bypassed(g)
}

pub(super) fn offer_bypass(g: &mut Game, uid: Uid) -> Result<bool> {
    let ice = g.piece(uid).ok_or("Missing encountered ice")?;
    if !can_bypass(g, uid) {
        return Ok(false);
    }
    // A declined copy cannot hide a later copy with a different price or target.
    let prior = active(g)?.focus;
    let start = prior
        .and_then(|source| g.rig.iter().position(|p| p.uid == source))
        .map_or(0, |i| i + 1);
    let source = g.rig[start..]
        .iter()
        .find(|p| p.faceup && eligible(g, ice, p))
        .map(|p| p.uid);
    let Some(source) = source else {
        return Ok(false);
    };
    let r = current(g)?;
    r.open(Window::Bypass);
    r.focus = Some(source);
    Ok(true)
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
    (crate::pay::stealth(g, p.uid) >= n).then_some(Trigger {
        uid: p.uid,
        event: RunEvent::BuyAccess(n),
    })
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
        let r = current(g)?;
        r.focus = Some(source);
        r.phase = Window::OtherRoot;
        match targets {
            (None, _) => finish(g)?,
            (Some(uid), None) => apply(g, Action::Select(uid))?,
            _ => {}
        }
        return Ok(true);
    }
    Ok(false)
}

fn additional_access(g: &Game, r: &Run) -> Option<u8> {
    let p = &g.runner.identity;
    if !matches!(r.server.as_str(), "rd" | "hq") || r.broke_subroutine || p.used == Some(g.serial) {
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
            current(g)?.server = choice.destination.id().into();
            approach_server(g)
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
                    BypassCost::Power(n) => {
                        g.piece_mut(source)
                            .ok_or("Missing bypass source")?
                            .spend_power(n)?;
                    }
                    BypassCost::Stealth(_) => {} // Paid with the other stealth costs above.
                }
                if rule.once {
                    g.piece_mut(source).ok_or("Missing bypass source")?.used = Some(g.serial);
                }
                pass_bypassed(g, uid)
            } else if offer_bypass(g, uid)? {
                Ok(())
            } else {
                current(g)?.open(Window::EncounterIce);
                encounter::start_triggers(g, uid)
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
