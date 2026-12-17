//! A rez window contains one entry per (physical source, event) match.
//! Freeze the matches, not the menu: a source can disappear while a printed
//! ability is resolving, or lose its last ambiguous subject after a choice.
use super::*;
use crate::game::TriggerSubject;

#[derive(Debug, Clone, Copy)]
pub(crate) struct RezTrigger {
    original: Site,
    instance: u32,
    // Only grouped events can produce multiple matches per source.
    subject: Option<Site>,
    charge_echo: bool,
}

impl RezTrigger {
    fn capture(g: &Game, source: Site, subject: Option<Site>, harmonic: bool) -> Self {
        let p = g.servers.get(source).unwrap();
        Self {
            original: source,
            instance: p.instance,
            subject,
            charge_echo: harmonic && card(p.id).id == "echo",
        }
    }

    // Hákarl can derez another source. Stavka can trash one and move a
    // surviving copy into a lower slot. A new install never inherits it.
    fn source(self, g: &Game) -> Option<Site> {
        let same = |s| {
            g.servers
                .get(s)
                .is_some_and(|p| p.instance == self.instance)
        };
        let current = if same(self.original) {
            self.original
        } else {
            installed(g).find_map(|(s, _)| same(s).then_some(s))?
        };
        (g.servers.get(current)?.rezzed && (current.1 || !crate::rig::fire::blank(g, current.0)))
            .then_some(current)
    }

    fn resolve(self, g: &mut Game, source: Site) -> Result<(), &'static str> {
        let initiation = source.1 && g.phase == Phase::Initiation;
        if self.charge_echo {
            crate::approach::harmonic::charge(g, source)?;
        } else {
            resolve_rez(g, source)?;
        }
        if initiation
            && !crate::approach::lab_interrupted(g)
            && (g.phase != Phase::Initiation || g.servers.rez_offer.is_some())
        {
            return Err("Unsupported nested Laboratory rez interrupt");
        }
        Ok(())
    }
}

fn listeners(g: &Game, ice: bool, include_echo: bool) -> Vec<Site> {
    let mut sites: Vec<_> = sources(g)
        .filter_map(|(site, p)| {
            (card(p.id).id == "working_prototype"
                || (ice && card(p.id).id == "cybersand_harvester"))
                .then_some(site)
        })
        .collect();
    // An inert Echo still participates in a manual order, even on roots.
    if include_echo {
        sites.extend(echo_listeners(g));
        if sites.len() > 1 {
            sites.sort_by_key(|site| {
                (
                    g.servers.iter().position(|s| s.id == site.0),
                    !site.1,
                    site.2,
                )
            });
        }
    }
    sites
}

pub(crate) fn mixed_echo(
    g: &mut Game,
    printed: Option<Site>,
    harmonic: bool,
) -> Result<(), &'static str> {
    matched_rez(g, printed, true, Some(harmonic))
}

pub(super) fn queue_rez(
    g: &mut Game,
    printed: Option<Site>,
    root: bool,
) -> Result<(), &'static str> {
    // Pure ice orders reach here only after any separate Echo order.
    matched_rez(g, printed, !root, root.then_some(false))
}

fn matched_rez(
    g: &mut Game,
    printed: Option<Site>,
    ice: bool,
    echo: Option<bool>,
) -> Result<(), &'static str> {
    let pending = printed
        .into_iter()
        .chain(listeners(g, ice, echo.is_some()))
        .map(|site| RezTrigger::capture(g, site, None, echo == Some(true)))
        .collect();
    open(g, pending)
}

// Both selected ice are active before either event is collected. Match in
// selection order, then board order. Even an Echo rezzed second sees both.
pub(super) fn laboratory(g: &mut Game, targets: [Site; 2]) -> Result<(), &'static str> {
    let sites = listeners(g, true, true);
    let printed = targets.map(|site| crate::approach::brasilia::intrinsic(g, site));
    if !sites.is_empty() && printed.contains(&true) {
        return Err("Unsupported mixed printed Laboratory rez order");
    }
    g.rig.ice_rez = Some(g.serial);
    let mut pending = Vec::new();
    for (target, intrinsic) in targets.into_iter().zip(printed) {
        if intrinsic {
            pending.push(RezTrigger::capture(g, target, None, false));
        } else {
            // Includes suppression checks and non-triggered rez costs.
            crate::approach::on_rez(g, target)?;
        }
        let harmonic = card(g.servers.get(target).unwrap().id)
            .subtypes
            .iter()
            .any(|t| t == "harmonic");
        for &source in &sites {
            pending.push(RezTrigger::capture(g, source, Some(target), harmonic));
        }
    }
    open(g, pending)
}

fn open(g: &mut Game, pending: Vec<RezTrigger>) -> Result<(), &'static str> {
    if !g.servers.rez_order.is_empty() {
        return Err("Unsupported nested rez during trigger ordering");
    }
    g.servers.rez_order = pending;
    continue_rez(g)
}

pub(crate) fn continue_rez(g: &mut Game) -> Result<(), &'static str> {
    let mut pending = std::mem::take(&mut g.servers.rez_order);
    pending.retain(|n| n.source(g).is_some());
    g.servers.rez_order = pending;
    if let Some(site) = g.servers.rez_order.first().and_then(|n| n.source(g)) {
        if g.servers.rez_order.len() == 1 {
            let last = g.servers.rez_order.pop().unwrap();
            return last.resolve(g, site);
        }
        Prompt {
            id: g.servers.get(site).unwrap().id,
            resume: g.phase,
            site: Some(site),
            step: Step::RezOrder(g.side),
            first: None,
        }
        .open(g);
    }
    Ok(())
}

// Project and select through the same mapping. As soon as the source has
// only one pending reaction, even its last public target label disappears.
pub(super) fn choices(g: &Game) -> impl Iterator<Item = (usize, Action)> + '_ {
    let pending = &g.servers.rez_order;
    pending.iter().enumerate().filter_map(move |(i, n)| {
        let site = n.source(g)?;
        let subject = n.subject.filter(|_| {
            pending.iter().enumerate().any(|(j, other)| {
                i != j && n.original == other.original && n.instance == other.instance
            })
        });
        let choice = Action {
            kind: "choice",
            purpose: Some("order"),
            trigger: Some("rez"),
            site: Some(site),
            id: Some(g.servers.get(site)?.id),
            trigger_subject: subject.map(TriggerSubject::Server),
            ..Action::default()
        };
        Some((i, choice))
    })
}

pub(super) fn select(g: &mut Game, p: Prompt, side: Side, a: Action) -> Result<(), &'static str> {
    let i = choices(g)
        .find_map(|(i, choice)| (a == choice).then_some(i))
        .ok_or("Unknown rez source or subject")?;
    let pending = g.servers.rez_order.remove(i);
    p.restore(g);
    g.side = side;
    pending.resolve(g, a.site.unwrap())?;
    // A printed prompt suspends the queue. Resume when the original
    // approach or Laboratory window returns, never after a terminal.
    if g.phase == p.resume && g.winner.is_none() {
        continue_rez(g)?;
    }
    if g.phase == p.resume
        && g.winner.is_none()
        && g.servers.rez_order.is_empty()
        && let Some(offer) = g.identity.ob_rez
        && offer.held.is_some_and(|id| card(id).kind != Kind::Ice)
    {
        g.identity.ob_rez = None;
        return crate::identity::ob::resume(g, offer);
    }
    Ok(())
}
