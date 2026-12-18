//! The install precedes the unprotected-server check. Keep the original
//! source instance across replacement picks so a new copy cannot activate.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SourceCard {
    instance: u32,
    id: CardId,
    origin: &'static str,
}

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
            let source = SourceCard {
                instance: g.servers.get(site).unwrap().instance,
                id: p.id,
                origin: site.0,
            };
            g.phase = Phase::Effect;
            return crate::servers::install_from_pile(
                g,
                Action {
                    hand: Some(i),
                    id: Some(id),
                    ..a
                },
                crate::servers::Caller::Warm(source),
            );
        }
        Question::WarmDerez => {
            if let Some(target) = a.site {
                for site in p.site.into_iter().chain([target]) {
                    let c = g
                        .servers
                        .get_mut(site)
                        .ok_or("Missing Warm Reception target")?;
                    c.derez();
                    c.seen = true;
                    c.extra.lycian_types = 0;
                    if site.1 {
                        return crate::rig::hosts::after_derez(g, site, resume);
                    }
                }
            }
        }
        _ => unreachable!(),
    }
    resume(g)
}

pub(crate) fn complete(
    g: &mut Game,
    SourceCard {
        instance,
        id,
        origin,
    }: SourceCard,
    target: std::num::NonZeroU32,
) -> Result<(), &'static str> {
    // A nested install (e.g. A Teia) cannot inherit the scoring restriction.
    if let Some(site) = reactions::installed_site(g, target) {
        g.servers.get_mut(site).unwrap().extra.warm_install = true;
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn pick(g: &mut Game, predicate: impl Fn(&Action) -> bool) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| predicate(a)).unwrap())
            .unwrap();
    }

    #[test]
    fn installing_over_warm_reception_keeps_its_archives_slot_for_the_derez_offer() {
        let mut g = test_game(
            Side::Corp,
            &["warm_reception", "manegarm_skunkworks"],
            3,
            10,
        );
        for server in ["remote1", "remote2"] {
            g.phase = Phase::Action;
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
            g.servers.get_mut((server, false, 0)).unwrap().rezzed = true;
        }
        g.archive(id("warm_reception").unwrap(), true);
        g.deal.corp.hand = vec![id("greenmail").unwrap()];
        g.serial += 2;
        g.phase = Phase::Start;
        g.turn_start_reactions().unwrap();
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("remote1"));
        let p = g.servers.prompt.unwrap();
        assert!(matches!(p.step, Step::Turn(Question::WarmDerez)));
        assert_eq!(
            p.focus_source(&g),
            Some(crate::tensor::focus::Source::Archive(1))
        );
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn nested_teia_does_not_move_the_warm_reception_lock_to_the_newest_copy() {
        let mut g = test_game(Side::Corp, &["warm_reception"], 3, 10);
        pick(&mut g, |a| a.server == Some("new"));
        g.servers.get_mut(("remote1", false, 0)).unwrap().rezzed = true;
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        g.deal.corp.hand = vec![id("greenmail").unwrap(); 2];
        g.serial += 2;
        g.phase = Phase::Start;
        g.turn_start_reactions().unwrap();
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("new"));
        assert_eq!(g.phase, Phase::Teia);
        // The free bonus install replaces the resolving Warm Reception.
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.phase, Phase::Response);
        let original = g.servers.get(("remote2", false, 0)).unwrap();
        let bonus = g.servers.get(("remote1", false, 0)).unwrap();
        assert_eq!(original.id, bonus.id);
        assert!(original.extra.warm_install);
        assert!(!bonus.extra.warm_install);
    }
}
