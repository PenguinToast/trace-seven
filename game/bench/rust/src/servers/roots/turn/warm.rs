//! The install precedes the unprotected-server check. Keep the original
//! source instance across replacement picks so a new copy cannot activate.
use super::*;

pub(super) fn begin(g: &mut Game, p: Prompt) {
    if g.deal
        .corp
        .hand
        .iter()
        .any(|&id| crate::servers::can_install(g, id))
    {
        ask(g, p, Question::Warm);
    } else {
        partner(g, p);
    }
}

fn partners(g: &Game, site: Option<Site>) -> impl Iterator<Item = (Site, CardId)> + '_ {
    installed(g).filter(move |&(s, _)| Some(s) != site && g.servers.get(s).unwrap().rezzed)
}

fn partner(g: &mut Game, p: Prompt) {
    if p.site.is_none_or(|s| bare(g, s)) && partners(g, p.site).next().is_some() {
        ask(g, p, Question::WarmDerez);
    }
}

pub(super) fn options(g: &Game, p: Prompt, q: Question, out: &mut Vec<Action>) {
    let install = Action {
        kind: "choice",
        purpose: Some("install"),
        ..Default::default()
    };
    match q {
        Question::Warm => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if crate::servers::can_install(g, id) {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        hand: Some(i),
                        credit_cost: (card(id).kind != Kind::Ice).then_some(0),
                        ..install
                    });
                }
            }
            out.push(Action {
                mode: Some("decline"),
                ..install
            });
        }
        Question::WarmDest(i) => {
            let start = out.len();
            crate::servers::quotes(
                g,
                Action {
                    id: Some(g.deal.corp.hand[i]),
                    ..install
                },
                out,
            );
            for a in &mut out[start..] {
                a.id = None;
            }
        }
        Question::WarmDerez => {
            let pick = Action {
                purpose: Some("derez"),
                ..install
            };
            out.extend(partners(g, p.site).map(|(site, id)| Action {
                kind: "select",
                site: Some(site),
                id: Some(id),
                ..pick
            }));
            out.push(Action {
                mode: Some("decline"),
                ..pick
            });
        }
        _ => unreachable!(),
    }
}

pub(super) fn answer(g: &mut Game, p: Prompt, q: Question, a: Action) -> Result<(), &'static str> {
    match q {
        Question::Warm => {
            if let Some(i) = a.hand {
                ask(g, p, Question::WarmDest(i));
                return Ok(());
            }
            partner(g, p);
        }
        Question::WarmDest(i) => {
            let id = g.deal.corp.hand[i];
            let site = p.site.unwrap();
            g.servers.warm = Some((g.servers.get(site).unwrap().instance, p.id, site.0));
            g.phase = Phase::Effect;
            crate::servers::install(
                g,
                Action {
                    hand: Some(i),
                    id: Some(id),
                    ..a
                },
            )?;
            return complete(g);
        }
        Question::WarmDerez => {
            if let Some(target) = a.site {
                for site in p.site.into_iter().chain([target]) {
                    let c = g
                        .servers
                        .get_mut(site)
                        .ok_or("Missing Warm Reception target")?;
                    c.rezzed = false;
                    c.seen = true;
                    c.extra.lycian_types = 0;
                    if site.1 {
                        crate::rig::hosts::saci(g, site);
                    }
                    // A derezzed card loses its outstanding turn-start trigger.
                    g.servers.turn_queue.retain(|&s| s != Some(site));
                }
            }
        }
        _ => unreachable!(),
    }
    resume(g)
}

pub(crate) fn complete(g: &mut Game) -> Result<(), &'static str> {
    if g.phase == Phase::Replace {
        return Ok(());
    }
    if !matches!(g.phase, Phase::Effect | Phase::Response) {
        return Err("Unsupported simultaneous Warm Reception install");
    }
    // Keep the original source and installation until Shelter has finished.
    if crate::rig::resources::waits(g) {
        g.phase = Phase::Response;
        return Ok(());
    }
    let (instance, id, origin) = g
        .servers
        .warm
        .take()
        .ok_or("Missing Warm Reception source")?;
    let installed = g.servers.installed_count;
    let placed = g
        .servers
        .sites
        .iter_mut()
        .flat_map(|s| s.root.iter_mut().chain(&mut s.ice))
        .find(|p| p.instance == installed)
        .ok_or("Missing Warm Reception install")?;
    placed.extra.warm_install = true;
    g.phase = Phase::Start;
    // The resolving ability still refers to the original server after
    // replacing its own source. Test for protection after installation.
    if g.servers
        .iter()
        .any(|s| s.id == origin && !s.ice.is_empty())
    {
        return resume(g);
    }
    let site = sources(g)
        .find(|(_, p)| p.instance == instance)
        .map(|(s, _)| s);
    partner(
        g,
        Prompt {
            id,
            site,
            resume: g.phase,
            step: Step::Excavate,
            first: None,
        },
    );
    resume(g)
}
