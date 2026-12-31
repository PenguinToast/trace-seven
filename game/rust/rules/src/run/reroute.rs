//! Redirection changes the attacked server immediately. Finish the current
//! instruction (including any optional jack-out) before traversing again.
use super::*;
use Side::{Corp, Runner};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) enum Arrival {
    Approach,
    Encounter,
}

/// Only the server name survives a pause. Rebuild the landing position
/// from its current ice when answering, including after a save.
struct Destination {
    server: String,
    outside: Option<(Arrival, usize)>,
}

impl Destination {
    fn at(site: &crate::Server, outside: Option<Arrival>) -> Self {
        Self {
            server: site.id.clone(),
            outside: outside.map(|mode| (mode, site.ice.len())),
        }
    }

    fn apply(self, g: &mut Game) -> Result<()> {
        // An encounter during access can still name another server and
        // impose an exit cost. Only the movement and its receipt expire.
        let Some(r) = g.run.as_ref().filter(|r| r.can_move_to_position()) else {
            return Ok(());
        };
        let from_ice_ahead = r.ice_ahead(g);
        let r = current(g)?;
        let from = std::mem::replace(&mut r.server, self.server.clone());
        if let Some((mode, position)) = self.outside {
            r.position = position;
            r.redirecting = Some(mode);
            r.moving = None;
            r.early = None;
        }
        let ice_ahead = active(g)?.ice_ahead(g);
        g.record_run_event(crate::Occurrence::Redirected {
            from,
            from_ice_ahead,
            server: self.server,
            ice_ahead,
            outside: self.outside.is_some(),
        });
        Ok(())
    }
}

impl Arrival {
    /// Both Corp instructions ask for a different server. Restrictions
    /// on declaring a new run do not apply to an existing attack.
    fn alternative(self, g: &Game, site: &crate::Server) -> Option<Destination> {
        (site.id != g.run.as_ref()?.server).then(|| Destination::at(site, Some(self)))
    }

    pub(crate) fn offers(self, g: &Game) -> impl Iterator<Item = Action> {
        use crate::corp_extra::orders::Choice::MoveTo;
        g.servers.iter().filter_map(move |site| {
            let to = self.alternative(g, site)?;
            Some(match self {
                Self::Approach => Action::CorpChoice(MoveTo(to.server)),
                Self::Encounter => Action::Runner(crate::runner::Choice::Assign(Some(to.server))),
            })
        })
    }

    pub(crate) fn redirect(self, g: &mut Game, server: &str) -> Result<()> {
        let to = g
            .server(server)
            .and_then(|site| self.alternative(g, site))
            .ok_or("Invalid destination")?;
        to.apply(g)
    }
}

pub(super) fn redirect_inside(g: &mut Game, server: &str) -> Result<()> {
    Destination::at(g.server(server).ok_or("Missing destination")?, None).apply(g)
}

/// Revisit the installed copy, even if a nested install changed its position.
pub(crate) fn repeat(g: &mut Game, ice: Uid) -> Result<bool> {
    let Some(r) = g.run.as_ref().filter(|r| r.can_move_to_position()) else {
        return Ok(false);
    };
    let Some(index) = g
        .server(&r.server)
        .and_then(|s| s.ice.iter().position(|p| p.uid == ice))
    else {
        return Ok(false);
    };
    let r = current(g)?;
    r.position = index + 1;
    r.redirecting = Some(Arrival::Approach);
    r.moving = None;
    r.early = None;
    Ok(true)
}

pub(crate) fn repeat_and_offer(g: &mut Game, owner: Side, source: Uid, ice: Uid) -> Result<()> {
    if repeat(g, ice)? {
        g.effects(owner, source, &[Effect::OfferJackOut { named: false }])?;
    }
    Ok(())
}

pub(crate) fn redirect_outside(g: &mut Game, server: &str) -> Result<()> {
    let site = g.server(server).ok_or("Missing destination")?;
    Destination::at(site, Some(Arrival::Approach)).apply(g)
}

pub(super) fn continue_outside(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    if g.server(&r.server).is_none() {
        return finish(g);
    }
    if r.resolving_encounter() {
        // Redirecting a run is not passing the current ice. Encounter-end
        // reactions still see the original ice and broken rows.
        delayed::end_encounter(g)?;
        crate::runner::after_break(g)?;
        current(g)?.open(Window::Inward);
        return Ok(());
    }
    let next = r
        .position
        .checked_sub(1)
        .and_then(|index| g.server(&r.server)?.ice.get(index))
        .map(|p| p.uid);
    breakers::retain_run_boosts(g)?;
    g.side = Runner;
    g.passed = false;
    let r = current(g)?;
    r.subs.clear();
    r.ice = None;
    r.bypassed = None;
    r.full_break_triggered = false;
    r.full_break_credit = None;
    r.added_types.clear();
    r.card_types.clear();
    r.allowances.encounter_bonus.clear();
    r.allowances.blocked = false;
    r.weakened = 0;
    r.zero_intrinsic = false;
    r.open(Window::Inward);
    if let (Some(Arrival::Encounter), Some(ice)) = (r.redirecting.take(), next) {
        r.ice = Some(ice);
        return encounter::enter(g);
    }
    advance(g, Window::Inward)
}

pub(crate) fn outside(g: &mut Game, target: trace7_cards::ice::Outside) -> Result<()> {
    use trace7_cards::ice::Outside;
    let Some(r) = g
        .run
        .as_ref()
        .filter(|r| !r.off_run() && r.phase != Window::RunEnd)
    else {
        return Ok(());
    };
    match target {
        // Trashing the last card can remove this remote. Suspend the
        // original approach without recording a move to a missing server.
        // After any jack-out offer, continue_outside ends the run neutrally.
        Outside::Same => {
            if let Some(site) = g.server(&r.server) {
                return Destination::at(site, Some(Arrival::Approach)).apply(g);
            }
            if r.can_move_to_position() {
                current(g)?.redirecting = Some(Arrival::Approach);
            }
            Ok(())
        }
        Outside::Archives => redirect_outside(g, "archives"),
        Outside::OtherArchives if r.server == "archives" => Ok(()),
        Outside::OtherArchives => {
            redirect_outside(g, "archives")?;
            current(g)?.jack_until_encounter = true;
            Ok(())
        }
    }
}

pub(crate) fn destinations(g: &Game, source: Uid, out: &mut Vec<Action>) {
    use crate::corp_extra::orders::Choice::MoveTo;
    out.extend(
        g.servers
            .iter()
            .filter(|s| !s.ice.iter().any(|p| p.uid == source))
            .map(|s| Action::CorpChoice(MoveTo(s.id.clone()))),
    );
}

pub(crate) fn offer_move(g: &mut Game, source: Uid, effect: Effect) -> Result<()> {
    if g.servers.len() > 1
        && g.servers
            .iter()
            .any(|s| s.ice.iter().any(|p| p.uid == source))
    {
        g.ask(Corp, Corp, source, effect)?;
    }
    Ok(())
}

/// Moving the interceptor in front of the Runner ends this approach.
/// Passing it opens a new approach, with a fresh set of eligible interceptors.
pub(crate) fn intercept(g: &mut Game, uid: Uid) -> Result<()> {
    let Some(r) = &g.run else { return Ok(()) };
    if r.phase == Window::RunEnd || g.server(&r.server).is_none() {
        return Ok(());
    }
    let server = r.server.clone();
    let Some((s, i)) = g.servers.iter().enumerate().find_map(|(s, site)| {
        site.ice
            .iter()
            .position(|p| p.uid == uid && p.rezzed)
            .map(|i| (s, i))
    }) else {
        return Ok(());
    };
    if let Some(run) = &mut g.run {
        run.ice_removed_at(&g.servers[s].id, i);
        run.ice_inserted_at(&server, 0);
    }
    let piece = g.servers[s].ice.remove(i);
    g.server_mut(&server)
        .ok_or("Missing destination")?
        .ice
        .insert(0, piece);
    let r = current(g)?;
    r.clear_pending();
    r.position = 1;
    r.redirecting = Some(Arrival::Encounter);
    r.moving = None;
    r.early = None;
    Ok(())
}

pub(crate) fn move_ice(g: &mut Game, source: Uid, server: &str, trash: bool) -> Result<()> {
    let Some((from, index)) = g
        .servers
        .iter()
        .enumerate()
        .find_map(|(i, s)| s.ice.iter().position(|p| p.uid == source).map(|j| (i, j)))
    else {
        return Ok(());
    };
    // A paid redirection may still trash the current ice. A request to
    // make the outermost ice outermost again has no movement to report.
    if !trash && g.servers[from].id == server && index + 1 == g.servers[from].ice.len() {
        return Ok(());
    }
    if let Some(run) = &mut g.run {
        run.ice_removed_at(&g.servers[from].id, index);
    }
    let p = g.servers[from].ice.remove(index);
    let card = crate::Source::from(&p);
    let public = p.rezzed;
    let destination = g.server_mut(server).ok_or("Missing destination")?;
    destination.ice.push(p);
    let outside = destination.ice.len();
    if let Some(run) = &mut g.run {
        run.including_suspended(|r| {
            if r.traversal().1 == Some(source) {
                // This still consumes a step even if the moved ice trashes itself.
                r.server = server.to_owned();
                r.position = outside;
                r.moving = None;
            }
        });
    }
    g.record_occurrence(crate::Occurrence::IceMoved {
        card,
        server: server.to_owned(),
        outermost: !trash,
        public,
    });
    if trash {
        g.trash_by(crate::Side::Corp, source)?;
    }
    Ok(())
}
