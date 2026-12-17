//! Corp choices from agenda abilities that resolve during a run. A prompt
//! remembers the attacked server even when a later effect redirects the run.
use super::*;
use crate::game::TriggerSubject;

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Spend(&'static str),
    Ice(&'static str, bool, Option<usize>),
    RezOrder {
        targets: [Site; 2],
        listener: Option<Site>,
    },
    Pass(Site, bool),
}

fn ask(g: &mut Game, id: CardId, resume: Phase, q: Choice) {
    Prompt {
        id,
        resume,
        site: None,
        first: None,
        step: Step::AgendaRun(q),
    }
    .open(g)
}

pub(crate) fn start(g: &mut Game) -> Result<(), &'static str> {
    let mut available = g
        .identity
        .agendas
        .lab
        .iter()
        .filter(|(_, target)| target.is_none());
    let Some(&(i, _)) = available.next() else {
        return Ok(());
    };
    if available.next().is_some()
        || g.phase != Phase::Initiation
        || !g.servers.subscriptions.is_empty()
    {
        return Err("Unsupported simultaneous Lightning Laboratory run-start order");
    }
    let server = g.run.as_ref().ok_or("No Laboratory run")?.server;
    ask(g, g.scored[0][i], Phase::Initiation, Choice::Spend(server));
    Ok(())
}

fn laboratory_rez(g: &mut Game, site: Site) -> Result<(), &'static str> {
    crate::servers::after_ice_rez(g, site)?;
    if g.phase != Phase::Initiation || g.servers.rez_offer.is_some() {
        return Err("Unsupported nested Laboratory rez interrupt");
    }
    Ok(())
}

// Both ice are already rezzed. Each active listener, including an Echo
// in the selected pair, matches once per target before anything resolves.
fn laboratory_pair(g: &mut Game, p: Prompt, targets: [Site; 2]) -> Result<(), &'static str> {
    if crate::identity::text(g, Side::Runner) == crate::rig::offers::BARRY
        || targets
            .iter()
            .any(|&site| crate::rig::hosts::attached(g, site, "saci"))
        || active(g, Some(targets[0].0), "brasilia_government_grid")
    {
        return Err("Unsupported grouped Laboratory rez reactions");
    }
    if crate::identity::text(g, Side::Corp) == "thunderbolt_armaments_peace_through_power"
        && targets.iter().any(|&s| {
            card(g.servers.get(s).unwrap().id)
                .subtypes
                .iter()
                .any(|t| matches!(t.as_str(), "ap" | "destroyer"))
        })
    {
        return Err("Unsupported grouped Laboratory Thunderbolt order");
    }
    let mut listeners = sources(g)
        .filter_map(|(site, source)| {
            matches!(
                card(source.id).id.as_str(),
                "working_prototype" | "cybersand_harvester"
            )
            .then_some(site)
        })
        .chain(echo_listeners(g));
    let listener = listeners.next();
    let printed = targets.map(|site| crate::approach::brasilia::intrinsic(g, site));
    if listeners.next().is_some() || (listener.is_some() && printed.contains(&true)) {
        return Err("Unsupported mixed Laboratory rez order");
    }
    drop(listeners);
    if listener.is_some() || printed == [true, true] {
        g.rig.ice_rez = Some(g.serial);
        ask(g, p.id, p.resume, Choice::RezOrder { targets, listener });
    } else {
        for target in targets {
            laboratory_rez(g, target)?;
        }
    }
    Ok(())
}

fn targets<'a>(
    g: &'a Game,
    server: &'static str,
    derez: bool,
    skip: Option<usize>,
) -> impl Iterator<Item = Action> + 'a {
    g.servers
        .iter()
        .filter(move |s| s.id == server)
        .flat_map(move |s| {
            s.ice.iter().enumerate().filter_map(move |(i, p)| {
                (p.rezzed == derez && Some(i) != skip).then_some(Action {
                    kind: "select",
                    id: Some(p.id),
                    site: Some((s.id, true, i)),
                    purpose: derez.then_some("derez"),
                    ..Default::default()
                })
            })
        })
}

pub(super) fn end(g: &mut Game) -> bool {
    let Some(n) = g.identity.agendas.lab.iter().position(|(_, s)| s.is_some()) else {
        return false;
    };
    let (i, site) = g.identity.agendas.lab.remove(n);
    let server = site.unwrap();
    if targets(g, server, true, None).next().is_none() {
        return false;
    }
    ask(
        g,
        g.scored[0][i],
        Phase::End,
        Choice::Ice(server, true, None),
    );
    true
}

pub(crate) fn pass(g: &mut Game, site: Site, other: bool) -> Result<(), &'static str> {
    let Some(p) = g.servers.get(site) else {
        return Ok(());
    };
    if !p.rezzed
        || g.identity.agendas.sisyphus == Some(g.serial)
        || !["code gate", "sentry"]
            .iter()
            .any(|kind| crate::rig::programs::ice_type(g, p.id, kind))
    {
        return Ok(());
    }
    let mut cards = g.scored[0]
        .iter()
        .copied()
        .filter(|&id| card(id).id == "sisyphus_protocol");
    let Some(id) = cards.next() else {
        return Ok(());
    };
    if other || cards.next().is_some() || g.phase != Phase::Movement {
        return Err("Unsupported simultaneous Sisyphus pass reactions");
    }
    g.identity.agendas.sisyphus = Some(g.serial);
    if g.credits[0] > 0 || !g.deal.corp.hand.is_empty() {
        ask(g, id, Phase::Movement, Choice::Pass(site, false));
    }
    Ok(())
}

impl Choice {
    pub(super) fn focus(self, id: CardId) -> Value {
        if matches!(self, Self::Pass(_, true) | Self::RezOrder { .. }) {
            return Value::Null;
        }
        let c = card(id);
        let mut face = json!({"id":c.id,"advancement":c.advancement});
        if !matches!(self, Self::Pass(..)) {
            face["counters"] = json!({"agenda":u8::from(matches!(self,Self::Spend(_)))});
        }
        face
    }
    pub(super) fn choices(self, g: &Game, out: &mut Vec<Action>) {
        let base = Action {
            kind: "choice",
            ..Default::default()
        };
        match self {
            Self::Spend(_) => out.extend([true, false].map(|yes| Action {
                answer: Some(yes),
                purpose: Some("optional"),
                ..base
            })),
            Self::RezOrder { targets, listener } => {
                for target in targets {
                    // Manual timing projects the same listener twice but
                    // distinguishes the rezzed ice in selection order.
                    let site = listener.unwrap_or(target);
                    out.push(Action {
                        id: Some(g.servers.get(site).unwrap().id),
                        site: Some(site),
                        trigger_subject: listener.map(|_| TriggerSubject::Server(target)),
                        purpose: Some("order"),
                        trigger: Some("rez"),
                        ..base
                    });
                }
            }
            Self::Ice(server, derez, skip) => {
                out.extend(targets(g, server, derez, skip));
                if !derez {
                    out.push(Action {
                        mode: Some("decline"),
                        ..base
                    });
                }
            }
            Self::Pass(_, false) => {
                for mode in ["decline", "pay", "trash"] {
                    if (mode == "pay" && g.credits[0] == 0)
                        || (mode == "trash" && g.deal.corp.hand.is_empty())
                    {
                        continue;
                    }
                    out.push(Action {
                        mode: Some(mode),
                        purpose: Some("mode"),
                        ..base
                    });
                }
            }
            Self::Pass(_, true) => {
                out.extend(g.deal.corp.hand.iter().enumerate().map(|(i, &id)| Action {
                    kind: "select",
                    purpose: Some("trash"),
                    id: Some(id),
                    hand: Some(i),
                    ..base
                }))
            }
        }
    }
    pub(super) fn answer(self, g: &mut Game, p: Prompt, a: Action) -> Result<(), &'static str> {
        p.restore(g);
        g.side = Side::Runner;
        match self {
            Self::Spend(server) => {
                if a.answer == Some(true) {
                    let lab = g
                        .identity
                        .agendas
                        .lab
                        .iter_mut()
                        .find(|(_, s)| s.is_none())
                        .ok_or("Missing Laboratory counter")?;
                    lab.1 = Some(server);
                    if targets(g, server, false, None).next().is_some() {
                        ask(g, p.id, p.resume, Self::Ice(server, false, None));
                    }
                }
            }
            Self::RezOrder { targets, listener } => {
                let [mut first, mut second] = targets;
                let selected = match listener {
                    Some(source) if a.site == Some(source) => match a.trigger_subject {
                        Some(TriggerSubject::Server(s)) => Some(s),
                        _ => None,
                    },
                    None if a.trigger_subject.is_none() => a.site,
                    _ => None,
                };
                if selected == Some(second) {
                    std::mem::swap(&mut first, &mut second);
                } else if selected != Some(first) {
                    return Err("Invalid Laboratory rez order");
                }
                laboratory_rez(g, first)?;
                laboratory_rez(g, second)?;
            }
            Self::Ice(server, derez, first) => {
                let second = a.site.map(|s| s.2);
                if first.is_none()
                    && second.is_some()
                    && targets(g, server, derez, second).next().is_some()
                {
                    ask(g, p.id, p.resume, Self::Ice(server, derez, second));
                    return Ok(());
                }
                // Both pieces become active before the simultaneous rez event.
                // Preserve selection order even when the two titles match.
                let sites = [first, second].map(|i| i.map(|i| (server, true, i)));
                for site in sites.into_iter().flatten() {
                    let id = g.servers.get(site).ok_or("Missing Laboratory ice")?.id;
                    if derez {
                        turn::derez_lycian(g, site);
                    } else {
                        if card(id).unique || card(id).id == "liability" {
                            return Err(
                                "Unsupported Laboratory special rez cost or unique replacement",
                            );
                        }
                        crate::servers::check_ice_rez(g, id)?;
                        g.servers.get_mut(site).unwrap().rezzed = true;
                    }
                }
                if derez {
                    g.finish_turn();
                } else if let [Some(one), Some(two)] = sites {
                    laboratory_pair(g, p, [one, two])?;
                } else {
                    for site in sites.into_iter().flatten() {
                        laboratory_rez(g, site)?;
                    }
                }
            }
            Self::Pass(site, trash) => {
                if trash {
                    let i = a.hand.ok_or("Missing Sisyphus trash")?;
                    let id = g.deal.corp.hand.remove(i);
                    g.archive(id, false);
                    if crate::identity::corp(g) == "au_co_the_gold_standard_in_clones" {
                        g.servers.clone_power += 1;
                    }
                } else {
                    match a.mode {
                        Some("decline") => return Ok(()),
                        Some("pay") => g.credits[0] -= 1,
                        Some("trash") => {
                            ask(g, p.id, p.resume, Self::Pass(site, true));
                            return Ok(());
                        }
                        _ => return Err("Invalid Sisyphus payment"),
                    }
                }
                if g.servers.get(site).is_some_and(|p| p.rezzed) {
                    return crate::encounter::repeat(g, site);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn ready(agenda: &str, ice: &str, rezzed: bool) -> Game {
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 10);
        g.servers.sites[0].ice.push(Installed {
            instance: 1,
            id: id(ice).unwrap(),
            rezzed,
            seen: false,
            serial: 1,
            advancement: 0,
            faceup_agenda: false,
            credit: 0,
            power: 0,
            extra: Default::default(),
        });
        g.scored[0].push(id(agenda).unwrap());
        g
    }

    fn play(g: &mut Game, matches: impl Fn(&Action) -> bool) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let pick = menu.iter().find(|a| matches(a)).unwrap();
        g.apply(*pick).unwrap();
    }

    #[test]
    fn single_laboratory_rez_grants_thunderbolt_before_initiation_priority() {
        let mut g = ready("lightning_laboratory", "ansel_2_0", false);
        g.identities[0] = id("thunderbolt_armaments_peace_through_power").unwrap();
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        play(&mut g, |a| a.kind == "select");
        assert_eq!(g.run.as_ref().unwrap().extra_rows(1), 1);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Initiation));
    }

    #[test]
    fn laboratory_orders_both_targets_for_one_listener_before_paying_it() {
        for (name, power, credit) in [
            ("working_prototype", 2, 0),
            ("cybersand_harvester", 0, 4),
            ("echo", 1, 0),
        ] {
            let mut g = ready("lightning_laboratory", "palisade", false);
            let mut ice = g.servers.sites[0].ice[0].clone();
            ice.instance = 2;
            let source = if name == "echo" {
                // Only the selected Echo is harmonic. The other reaction
                // still appears in the menu and must not grant a counter.
                ice.id = id(name).unwrap();
                ("hq", true, 1)
            } else {
                let mut asset = ice.clone();
                asset.instance = 3;
                asset.id = id(name).unwrap();
                asset.rezzed = true;
                g.servers.sites.push(crate::servers::Server {
                    id: "remote1",
                    root: vec![asset],
                    ice: Vec::new(),
                });
                ("remote1", false, 0)
            };
            g.servers.sites[0].ice.push(ice);
            g.identity.agendas.lab.push((0, None));
            play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            play(&mut g, |a| a.answer == Some(true));
            let targets = [("hq", true, 1), ("hq", true, 0)];
            for site in targets {
                play(&mut g, |a| a.site == Some(site));
            }
            let mut menu = Vec::new();
            g.actions(&mut menu);
            assert_eq!(menu.len(), 2);
            let p = g.servers.get(source).unwrap();
            assert_eq!((p.power, p.credit), (0, 0));
            for (target, action) in targets.into_iter().zip(menu) {
                assert_eq!(action.site, Some(source));
                assert_eq!(action.id, id(name).ok());
                assert_eq!(action.trigger, Some("rez"));
                assert_eq!(action.trigger_subject, Some(TriggerSubject::Server(target)));
                let mut branch = g.clone();
                branch.apply(action).unwrap();
                let p = branch.servers.get(source).unwrap();
                assert_eq!((p.power, p.credit), (power, credit));
                assert_eq!(
                    (branch.side, branch.phase),
                    (Side::Runner, Phase::Initiation)
                );
            }
        }
    }

    #[test]
    fn laboratory_batches_both_rezzes_even_when_neither_bumi_has_a_target() {
        let mut g = ready("lightning_laboratory", "bumi_1_0", false);
        let mut second = g.servers.sites[0].ice[0].clone();
        second.instance = 2;
        g.servers.sites[0].ice.push(second);
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        let sites = [("hq", true, 1), ("hq", true, 0)];
        for site in sites {
            play(&mut g, |a| a.site == Some(site));
        }
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert!(g.servers.sites[0].ice.iter().all(|p| p.rezzed));
        assert_eq!(menu.len(), 2);
        for (action, site) in menu.into_iter().zip(sites) {
            assert_eq!(action.site, Some(site));
            assert_eq!(action.trigger, Some("rez"));
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            assert_eq!(
                (branch.side, branch.phase),
                (Side::Runner, Phase::Initiation)
            );
        }
    }

    #[test]
    fn laboratory_spends_only_after_acceptance_and_derezzes_the_attacked_server() {
        let mut g = ready("lightning_laboratory", "palisade", false);
        g.credits[0] = 0;
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        let mut declined = g.clone();
        play(&mut declined, |a| a.answer == Some(false));
        assert_eq!(declined.identity.agendas.lab, [(0, None)]);
        play(&mut g, |a| a.answer == Some(true));
        play(&mut g, |a| a.kind == "select");
        assert!(g.servers.sites[0].ice[0].rezzed);
        assert_eq!(g.credits[0], 0);
        g.run = None;
        g.phase = Phase::End;
        g.finish_turn();
        play(&mut g, |a| a.purpose == Some("derez"));
        assert!(!g.servers.sites[0].ice[0].rezzed);
        assert!(g.servers.sites[0].ice[0].seen);
        assert!(g.identity.agendas.lab.is_empty());
    }
}
