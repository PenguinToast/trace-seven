//! Corp choices from agenda abilities that resolve during a run. A prompt
//! remembers the attacked server even when a later effect redirects the run.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Spend(&'static str),
    Ice(&'static str, bool, Option<usize>),
    Pass(bool),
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

pub(super) fn start(g: &mut Game, i: usize) -> Result<(), &'static str> {
    if g.phase != Phase::Initiation
        || !g.identity.agendas.lab.contains(&(i, None))
        || g.scored[0]
            .get(i)
            .is_none_or(|&id| card(id).id != "lightning_laboratory")
    {
        return Err("Missing Lightning Laboratory run-start source");
    }
    let server = g.run.as_ref().ok_or("No Laboratory run")?.server;
    ask(g, g.scored[0][i], Phase::Initiation, Choice::Spend(server));
    Ok(())
}

fn laboratory_derez(g: &mut Game, last: Site) -> Result<(), &'static str> {
    turn::derez_lycian(g, last);
    crate::rig::hosts::after_derez(g, last, crate::reactions::resume)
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

fn legacy_derez(g: &mut Game, a: Action) -> Result<&'static str, &'static str> {
    let slot = a
        .corp_score
        .ok_or("Missing Lightning Laboratory score slot")?;
    let n = g
        .identity
        .agendas
        .lab
        .iter()
        .position(|(i, s)| *i == slot && s.is_some())
        .ok_or("Missing Laboratory turn-end match")?;
    let (_, site) = g.identity.agendas.lab.remove(n);
    Ok(site.unwrap())
}

pub(super) fn end(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let server = if g.menu_pool.is_some() {
        crate::reactions::delayed_derez(g)
            .ok_or("Missing Laboratory snapshot")?
            .server
    } else {
        legacy_derez(g, a)?
    };
    if targets(g, server, true, None).next().is_none() {
        return crate::reactions::resume(g);
    }
    ask(
        g,
        a.id.ok_or("Missing Laboratory source")?,
        Phase::End,
        Choice::Ice(server, true, None),
    );
    Ok(())
}

pub(crate) fn match_pass(
    g: &mut Game,
    w: &mut crate::reactions::Window,
) -> Result<(), &'static str> {
    use crate::reactions::{PassIce, Source, triggers};
    g.identity
        .agendas
        .sisyphus
        .retain(|&(_, used)| used == g.serial);
    for (slot, &id) in g.scored[0].iter().enumerate() {
        if triggers(id).on_pass_ice == Some(PassIce::Sisyphus)
            && !g.identity.agendas.sisyphus.contains(&(slot, g.serial))
        {
            w.push(Source::corp_score(g, slot)?, "passIce", offer_repeat);
        }
    }
    Ok(())
}

fn offer_repeat(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.corp_score.ok_or("Missing agenda source")?;
    g.identity.agendas.sisyphus.push((slot, g.serial));
    // Even an unavailable reaction is ordered in manual timing. Earlier
    // encounters and their costs can change both choices.
    if g.credits[0] > 0 || !g.deal.corp.hand.is_empty() {
        ask(g, g.scored[0][slot], Phase::Movement, Choice::Pass(false));
        Ok(())
    } else {
        crate::reactions::resume(g)
    }
}

fn paid_repeat(g: &mut Game) -> Result<(), &'static str> {
    if let Some(e) = g.run.as_ref().and_then(|r| r.encounter.as_ref())
        && g.servers
            .get(e.site)
            .is_some_and(|p| p.instance == e.instance && p.rezzed)
    {
        return crate::encounter::repeat(g, e.site);
    }
    crate::reactions::resume(g)
}

impl Choice {
    pub(super) fn focus(self, id: CardId) -> Value {
        if matches!(self, Self::Pass(true)) {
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
            Self::Ice(server, derez, skip) => {
                out.extend(targets(g, server, derez, skip));
                if !derez {
                    out.push(Action {
                        mode: Some("decline"),
                        ..base
                    });
                }
            }
            Self::Pass(false) => {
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
            Self::Pass(true) => {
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
                    // Multiple Laboratories can offer their counters in either order.
                    let slot = crate::reactions::running_corp_score_slot(g)
                        .filter(|&i| g.scored[0].get(i) == Some(&p.id))
                        .ok_or("Missing Lightning Laboratory run-start source")?;
                    let state = &mut g.identity.agendas;
                    let index = state
                        .lab
                        .iter()
                        .position(|&pair| pair == (slot, None))
                        .ok_or("Missing Laboratory counter")?;
                    if g.menu_pool.is_some() {
                        use crate::corp::agendas::{AgendaPath, DelayedDerez};
                        state.lab.remove(index);
                        state.lab_end.push(DelayedDerez {
                            id: p.id,
                            path: AgendaPath::Score(slot),
                            server,
                        });
                    } else {
                        state.lab[index].1 = Some(server);
                    }
                    if targets(g, server, false, None).next().is_some() {
                        ask(g, p.id, p.resume, Self::Ice(server, false, None));
                    }
                }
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
                let sites = [first, second].map(|i| i.map(|i| (server, true, i)));
                if derez {
                    // At turn end each selection has its own occurrence.
                    // The next ice stays rezzed during the first payout.
                    let last = sites[1].ok_or("Missing Laboratory derez target")?;
                    if let Some(one) = sites[0] {
                        turn::derez_lycian(g, one);
                        return crate::rig::hosts::after_derez_on(g, one, last, laboratory_derez);
                    }
                    return laboratory_derez(g, last);
                }
                return rez::laboratory(g, sites);
            }
            Self::Pass(trash) => {
                if trash {
                    let i = a.hand.ok_or("Missing Sisyphus trash")?;
                    return crate::reactions::hq::trash(g, &[i], false, paid_repeat);
                }
                match a.mode {
                    Some("decline") => return crate::reactions::resume(g),
                    Some("pay") => g.credits[0] -= 1,
                    Some("trash") => {
                        ask(g, p.id, p.resume, Self::Pass(true));
                        return Ok(());
                    }
                    _ => return Err("Invalid Sisyphus payment"),
                }
                return paid_repeat(g);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::game::TriggerSubject;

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
    fn laboratory_spends_the_selected_copy_and_leaves_the_other_offer_live() {
        for first in [0, 1] {
            for server in ["rd", "hq"] {
                let mut g = ready("lightning_laboratory", "palisade", false);
                g.scored[0].push(id("lightning_laboratory").unwrap());
                g.identity.agendas.lab.extend([(0, None), (1, None)]);
                play(&mut g, |a| a.kind == "run" && a.server == Some(server));
                play(&mut g, |a| {
                    a.trigger == Some("runStart") && a.corp_score == Some(first)
                });
                play(&mut g, |a| a.answer == Some(true));
                if server == "hq" {
                    play(&mut g, |a| a.kind == "select");
                    assert!(g.servers.sites[0].ice[0].rezzed);
                }
                assert_eq!(
                    crate::reactions::running_corp_score_slot(&g),
                    Some(1 - first)
                );
                play(&mut g, |a| a.answer == Some(false));
                assert_eq!(g.identity.agendas.lab[first], (first, Some(server)));
                assert_eq!(g.identity.agendas.lab[1 - first], (1 - first, None));
                assert_eq!((g.side, g.phase), (Side::Runner, Phase::Initiation));
            }
        }
    }

    #[test]
    fn laboratory_declines_second_rez_without_retiring_a_unique_ice_or_collecting_payment() {
        for name in ["tyr", "bloop", "valentao", "piranhas", "biawak"] {
            let mut g = ready("lightning_laboratory", name, false);
            g.credits[0] = 0;
            g.tags = 1;
            let mut other = g.servers.sites[0].ice[0].clone();
            other.id = id("afshar").unwrap();
            other.instance = 2;
            g.servers.sites[0].ice.push(other);
            g.identity.agendas.lab.push((0, None));
            play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            play(&mut g, |a| a.answer == Some(true));
            play(&mut g, |a| a.site == Some(("hq", true, 0)));
            assert!(g.servers.sites[0].ice.iter().all(|p| !p.rezzed));
            play(&mut g, |a| a.mode == Some("decline"));
            assert!(g.servers.sites[0].ice[0].rezzed);
            assert!(!g.servers.sites[0].ice[1].rezzed);
            assert_eq!((g.credits[0], g.tags, g.bad_pub), (0, 1, 0));
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
            assert!(!crate::reactions::resolving(&g, "rez"));
        }
    }

    #[test]
    fn laboratory_rebases_both_picks_when_the_active_namesake_leaves() {
        for old in 0..3 {
            for unique_first in [false, true] {
                let mut g = ready("lightning_laboratory", "tyr", false);
                let mut ice = g.servers.sites[0].ice[0].clone();
                ice.instance = 2;
                ice.id = id("ping").unwrap();
                g.servers.sites[0].ice.push(ice.clone());
                ice.instance = 3;
                ice.id = id("tyr").unwrap();
                ice.rezzed = true;
                g.servers.sites[0].ice.insert(old, ice);
                g.identity.agendas.lab.push((0, None));
                play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
                play(&mut g, |a| a.answer == Some(true));
                play(&mut g, |a| {
                    a.id == id(if unique_first { "tyr" } else { "ping" }).ok()
                });
                assert!(g.discard[0].is_empty());
                play(&mut g, |a| a.kind == "select");
                let row = &g.servers.sites[0].ice;
                assert_eq!((row[0].instance, row[1].instance), (1, 2));
                assert!(row.iter().all(|p| p.rezzed));
                assert_eq!(g.discard[0], [id("tyr").unwrap()]);
                assert_eq!(g.archives_public, [true]);
                assert_eq!(g.tags, 1);
                assert_eq!(g.run.as_ref().unwrap().position, 2);
                assert_eq!((g.side, g.phase), (Side::Runner, Phase::Initiation));
            }
        }
    }

    #[test]
    fn laboratory_publishes_both_rezzes_even_if_the_first_copy_is_already_in_archives() {
        for first in [0, 1] {
            let mut g = ready("lightning_laboratory", "tyr", false);
            let mut p = g.servers.sites[0].ice[0].clone();
            p.instance = 2;
            g.servers.sites[0].ice.push(p.clone());
            p.instance = 3;
            p.id = id("working_prototype").unwrap();
            p.rezzed = true;
            g.servers.sites[1].root.push(p);
            g.identity.agendas.lab.push((0, None));
            play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            play(&mut g, |a| a.answer == Some(true));
            for i in [first, 1 - first] {
                play(&mut g, |a| a.site == Some(("hq", true, i)));
            }
            assert_eq!(g.discard[0], [id("tyr").unwrap()]);
            assert_eq!(g.servers.sites[0].ice.len(), 1);
            assert_eq!(g.servers.sites[0].ice[0].instance, 2 - first as u32);
            // detach shifts an inner loss immediately. An outer loss is
            // reflected at the end of the runStart window instead.
            assert_eq!(g.run.as_ref().unwrap().position, 1 + first);
            let mut menu = vec![];
            g.actions(&mut menu);
            assert_eq!(menu.len(), 2);
            assert_eq!(menu[0].trigger_subject, Some(TriggerSubject::Archive(0)));
            assert_eq!(
                menu[1].trigger_subject,
                Some(TriggerSubject::Server(("hq", true, 0)))
            );
            g.apply(menu[first]).unwrap();
            assert_eq!(g.servers.sites[1].root[0].power, 2);
            assert_eq!(g.run.as_ref().unwrap().position, 1);
            assert_eq!((g.side, g.phase), (Side::Runner, Phase::Initiation));
        }
    }

    #[test]
    fn laboratory_cloud_eater_marks_only_the_copy_whose_live_rez_resolves() {
        for derez_first in [false, true] {
            let mut g = ready("lightning_laboratory", "cloud_eater", false);
            let mut p = g.servers.sites[0].ice[0].clone();
            p.instance = 2;
            g.servers.sites[0].ice.push(p.clone());
            p.instance = 3;
            p.id = id("brasilia_government_grid").unwrap();
            p.rezzed = true;
            g.servers.sites[0].root.push(p);
            g.identity.agendas.lab.push((0, None));
            play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            play(&mut g, |a| a.answer == Some(true));
            for i in [0, 1] {
                play(&mut g, |a| a.site == Some(("hq", true, i)));
            }
            play(&mut g, |a| {
                a.trigger == Some("rez") && a.archives == Some(0)
            });
            assert_eq!(g.servers.sites[0].ice[0].extra.cloud_eater_rez, None);
            if !derez_first {
                play(&mut g, |a| a.site == Some(("hq", true, 0)));
            }
            play(&mut g, |a| {
                a.trigger_subject == Some(TriggerSubject::Archive(0))
            });
            // Derezzing the survivor cancels its pending intrinsic. A mark
            // set before payment remains on that installation.
            play(&mut g, |a| a.kind == "select");
            let survivor = &g.servers.sites[0].ice[0];
            assert_eq!((survivor.instance, survivor.rezzed), (2, false));
            assert_eq!(
                survivor.extra.cloud_eater_rez,
                (!derez_first).then_some(g.serial)
            );
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        }
    }

    #[test]
    fn laboratory_retired_subtypes_keep_their_own_prompt_and_never_change_the_survivor() {
        for archived_first in [false, true] {
            let mut g = ready("lightning_laboratory", "lycian_multi_munition", false);
            let mut p = g.servers.sites[0].ice[0].clone();
            p.instance = 2;
            g.servers.sites[0].ice.push(p);
            g.identity.agendas.lab.push((0, None));
            play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            play(&mut g, |a| a.answer == Some(true));
            play(&mut g, |a| a.site == Some(("hq", true, 1)));
            play(&mut g, |a| a.kind == "select");
            play(&mut g, |a| a.archives.is_some() == archived_first);
            for archived in [archived_first, !archived_first] {
                use crate::tensor::focus::Source;
                assert_eq!(
                    matches!(
                        crate::approach::rez_focus_source(&g),
                        Some(Source::Archive(0))
                    ),
                    archived
                );
                let mut choices = vec![];
                g.actions(&mut choices);
                assert_eq!(choices.len(), 7);
                play(&mut g, |a| a.ice_type == Some(if archived { 2 } else { 4 }));
            }
            let survivor = &g.servers.sites[0].ice[0];
            assert_eq!((survivor.instance, survivor.extra.lycian_types), (1, 4));
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
            assert!(!crate::reactions::resolving(&g, "rez"));
        }
    }

    #[test]
    fn laboratory_records_hush_at_reveal_even_when_uniqueness_trashes_its_host() {
        for hushed in [0, 1] {
            let mut g = ready("lightning_laboratory", "lycian_multi_munition", false);
            let mut p = g.servers.sites[0].ice[0].clone();
            p.instance = 2;
            g.servers.sites[0].ice.push(p);
            let hush = id("hush").unwrap();
            crate::rig::place(&mut g, hush, 0, Some(("hq", true, hushed))).unwrap();
            g.identity.agendas.lab.push((0, None));
            play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            play(&mut g, |a| a.answer == Some(true));
            for i in [0, 1] {
                play(&mut g, |a| a.site == Some(("hq", true, i)));
            }
            // Only the unsuppressed occurrence was collected.
            assert_eq!(g.discard[1].contains(&hush), hushed == 0);
            play(&mut g, |a| a.ice_type == Some(7));
            assert_eq!(
                g.servers.sites[0].ice[0].extra.lycian_types,
                if hushed == 0 { 7 } else { 0 }
            );
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        }
    }

    #[test]
    fn brasilia_can_derez_the_live_namesake_to_boost_only_the_retired_piece() {
        let mut g = ready("lightning_laboratory", "lycian_multi_munition", false);
        let mut p = g.servers.sites[0].ice[0].clone();
        p.instance = 2;
        g.servers.sites[0].ice.push(p.clone());
        p.instance = 3;
        p.id = id("brasilia_government_grid").unwrap();
        p.rezzed = true;
        g.servers.sites[0].root.push(p);
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        play(&mut g, |a| a.site == Some(("hq", true, 0)));
        play(&mut g, |a| a.kind == "select");
        let mut order = vec![];
        g.actions(&mut order);
        assert_eq!(order.len(), 4);
        assert_eq!(order[0].archives, Some(0));
        assert_eq!(order[1].trigger_subject, Some(TriggerSubject::Archive(0)));
        assert_eq!(order[2].site, Some(("hq", true, 0)));
        assert_eq!(
            order[3].trigger_subject,
            Some(TriggerSubject::Server(("hq", true, 0)))
        );
        g.apply(order[1]).unwrap();
        play(&mut g, |a| {
            a.kind == "select" && a.site == Some(("hq", true, 0))
        });
        assert_eq!(g.run.as_ref().unwrap().boosted_ice, [1; 3]);
        assert!(!g.servers.sites[0].ice[0].rezzed);
        // Only the still-active Grid and the retired intrinsic remain.
        let mut rest = vec![];
        g.actions(&mut rest);
        assert_eq!(rest.len(), 2);
        assert_eq!(rest[0].archives, Some(0));
        assert_eq!(rest[1].site, Some(("hq", false, 0)));
        g.apply(rest[0]).unwrap();
        play(&mut g, |a| a.ice_type == Some(7));
        assert_eq!(g.servers.sites[0].ice[0].extra.lycian_types, 0);
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
    }

    #[test]
    fn laboratory_ping_keeps_initiation_and_resumes_remaining_rez_listeners() {
        let mut g = ready("lightning_laboratory", "ping", false);
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        g.deal.runner.hand = vec![id("dr_nuka_vrolyck").unwrap()];
        let mut p = g.servers.sites[0].ice[0].clone();
        p.id = id("working_prototype").unwrap();
        p.instance = 2;
        p.rezzed = true;
        g.servers.sites[1].root.push(p);
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        play(&mut g, |a| a.kind == "select");
        play(&mut g, |a| {
            a.trigger == Some("rez") && a.id == id("ping").ok()
        });
        assert_eq!(
            (g.tags, g.phase, g.side),
            (1, Phase::RigChoice, Side::Runner)
        );
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "initiation"
        );
        assert_eq!(g.servers.sites[1].root[0].power, 0);
        play(&mut g, |a| a.mode == Some("decline"));
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert_eq!(g.servers.sites[1].root[0].power, 1);
        assert!(!crate::reactions::resolving(&g, "runStart"));
    }

    #[test]
    fn laboratory_resumes_each_prototype_occurrence_after_an_interrupted_rez() {
        let mut g = ready("lightning_laboratory", "anemone", false);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        let mut p = g.servers.sites[0].ice[0].clone();
        p.id = id("palisade").unwrap();
        p.instance = 2;
        g.servers.sites[0].ice.push(p.clone());
        p.id = id("working_prototype").unwrap();
        p.rezzed = true;
        p.instance = 3;
        g.servers.sites[1].root.push(p);
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        for i in 0..2 {
            play(&mut g, |a| a.site == Some(("hq", true, i)));
        }
        let mut options = Vec::new();
        g.actions(&mut options);
        assert_eq!(options.len(), 3);
        assert_eq!(options[0].id, id("anemone").ok());
        g.apply(options[0]).unwrap();
        assert_eq!((g.phase, g.side), (Phase::IceRez, Side::Corp));
        assert_eq!(g.servers.sites[1].root[0].power, 0);
        play(&mut g, |a| a.mode == Some("decline"));
        g.actions(&mut options);
        assert_eq!(options.len(), 2);
        for (i, action) in options.iter().enumerate() {
            assert_eq!(
                action.trigger_subject,
                Some(TriggerSubject::Server(("hq", true, i)))
            );
        }
        g.apply(options[1]).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert_eq!(g.servers.sites[1].root[0].power, 2);
        assert!(!crate::reactions::resolving(&g, "runStart"));
    }

    #[test]
    fn initiation_alone_cannot_open_an_ice_prompt_without_a_rez_frame() {
        let mut g = ready("lightning_laboratory", "ablative_barrier", true);
        g.points[0] = 3;
        g.deal.corp.hand = vec![id("regolith_mining_license").unwrap()];
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert_eq!(
            crate::approach::on_rez(&mut g, ("hq", true, 0)),
            Err("Unsupported unframed ice rez")
        );
        assert!(g.servers.rez_offer.is_none() && g.servers.rez_resume.is_none());
    }

    #[test]
    fn laboratory_barrier_install_waits_for_grid_then_returns_to_pending_rez_occurrences() {
        let mut g = ready("lightning_laboratory", "ablative_barrier", false);
        g.points[0] = 3;
        g.deal.corp.hand = vec![id("regolith_mining_license").unwrap()];
        let mut p = g.servers.sites[0].ice[0].clone();
        p.id = id("whitespace").unwrap();
        p.instance = 2;
        g.servers.sites[0].ice.push(p.clone());
        p.id = id("working_prototype").unwrap();
        p.rezzed = true;
        p.instance = 3;
        g.servers.sites[1].root.push(p.clone());
        p.id = id("tranquility_home_grid").unwrap();
        p.instance = 4;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            root: vec![p],
            ice: vec![],
        });
        g.servers.last_remote = 1;
        g.servers.installed_count = 4;
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        for i in 0..2 {
            play(&mut g, |a| a.site == Some(("hq", true, i)));
        }
        for before in 0..=2 {
            let mut branch = g.clone();
            for _ in 0..before {
                play(&mut branch, |a| a.id == id("working_prototype").ok());
            }
            if before < 2 {
                play(&mut branch, |a| a.id == id("ablative_barrier").ok());
            }
            play(&mut branch, |a| a.hand == Some(0));
            play(&mut branch, |a| a.server == Some("remote1"));
            assert_eq!(branch.phase, Phase::Replace);
            play(&mut branch, |a| a.mode == Some("decline"));
            assert_eq!(branch.phase, Phase::RootChoice);
            assert_eq!(branch.servers.sites[1].root[0].power, before);
            assert_eq!(
                crate::tensor::run_phase(&branch, branch.run.as_ref().unwrap()),
                "initiation"
            );
            assert!(branch.servers.barrier_source.is_none());
            assert!(branch.deal.corp.hand.is_empty());
            let credits = branch.credits[0];
            play(&mut branch, |a| a.first_option == Some(true));
            assert_eq!(branch.credits[0], credits + 2);
            if before == 0 {
                play(&mut branch, |a| a.id == id("working_prototype").ok());
            }
            assert_eq!(branch.servers.sites[1].root[0].power, 2);
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert!(branch.servers.rez_offer.is_none() && branch.servers.rez_resume.is_none());
            for event in ["install", "rez", "runStart"] {
                assert!(!crate::reactions::resolving(&branch, event));
            }
        }
    }

    #[test]
    fn scored_message_orders_each_distinct_prototype_before_finishing_agenda() {
        let mut g = crate::menu::test_game(Side::Corp, &["send_a_message"], 3, 10);
        play(&mut g, |a| a.server == Some("new"));
        g.servers.sites[3].root[0].advancement = 5;
        let mut piece = g.servers.sites[3].root[0].clone();
        piece.advancement = 0;
        piece.rezzed = true;
        piece.id = id("working_prototype").unwrap();
        for i in 0..2 {
            piece.instance = 8 + i as u32;
            g.servers.sites[i].root.push(piece.clone());
        }
        piece.instance = 10;
        piece.id = id("sleipnir").unwrap();
        piece.rezzed = false;
        g.servers.sites[3].ice.push(piece);
        play(&mut g, |a| a.kind == "score");
        play(&mut g, |a| a.kind == "select");
        assert!(crate::reactions::ordering(&g));
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        for (i, action) in menu.into_iter().enumerate() {
            assert_eq!(action.site, Some((g.servers.sites[i].id, false, 0)));
            assert_eq!(action.trigger, Some("rez"));
            assert_eq!(action.trigger_subject, None);
            assert_eq!(g.servers.sites[i].root[0].power, 0);
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
            assert!(branch.servers.agenda.is_none());
            assert!(!crate::reactions::resolving(&branch, "rez"));
            for j in 0..2 {
                assert_eq!(branch.servers.sites[j].root[0].power, 1);
            }
        }
    }

    #[test]
    fn laboratory_waits_for_knickknack_and_orders_with_subscription_before_priority() {
        let mut g = ready("lightning_laboratory", "palisade", false);
        g.identity.agendas.lab.push((0, None));
        g.deal.runner.hand = vec![id("knickknack_obrian").unwrap(), id("daily_casts").unwrap()];
        for _ in 0..2 {
            play(&mut g, |a| a.kind == "play");
            play(&mut g, |a| a.kind == "continue");
            play(&mut g, |a| a.kind == "continue");
        }
        let mut asset = g.servers.sites[0].ice[0].clone();
        asset.id = id("tiered_subscription").unwrap();
        asset.instance = 2;
        asset.rezzed = true;
        g.servers.sites[1].root.push(asset);
        let credits = g.credits[0];
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        play(&mut g, |a| a.rig == Some(1));
        assert_eq!(g.deal.runner.hand.len(), 1);
        let mut options = Vec::new();
        g.actions(&mut options);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].site, Some(("rd", false, 0)));
        assert_eq!(options[1].corp_score, Some(0));
        for first in options {
            assert_eq!(first.trigger, Some("runStart"));
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            assert_eq!(branch.credits[0], credits + i16::from(first.site.is_some()));
            play(&mut branch, |a| a.answer == Some(true));
            play(&mut branch, |a| a.kind == "select");
            assert!(branch.servers.sites[0].ice[0].rezzed);
            assert_eq!(branch.credits[0], credits + 1);
            assert_eq!(
                (branch.side, branch.phase),
                (Side::Runner, Phase::Initiation)
            );
            assert!(!crate::reactions::resolving(&branch, "runStart"));
        }
    }

    #[test]
    fn laboratory_hakarl_invalidates_tiered_before_sync_or_the_last_automatic_trigger() {
        let mut g = ready("lightning_laboratory", "hakarl_1_0", false);
        g.identity.agendas.lab.push((0, None));
        let mut asset = g.servers.sites[0].ice[0].clone();
        asset.instance = 2;
        asset.id = id("tiered_subscription").unwrap();
        asset.rezzed = true;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: Vec::new(),
            root: vec![asset],
        });
        g.delayed.lockdown = Some(id("sync_rerouting").unwrap());
        let before = g.credits[0];
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        let tiered = Some(("remote1", false, 0));
        for sync_first in [false, true] {
            let mut branch = g.clone();
            if sync_first {
                play(&mut branch, |a| a.corp_other == Some(0));
                play(&mut branch, |a| a.answer == Some(false));
            }
            play(&mut branch, |a| a.corp_score == Some(0));
            play(&mut branch, |a| a.answer == Some(true));
            play(&mut branch, |a| a.site == Some(("hq", true, 0)));
            assert_eq!(branch.phase, Phase::IceRez);
            let mut decline = branch.clone();
            play(&mut branch, |a| a.site == tiered);
            assert!(!branch.servers.sites[3].root[0].rezzed);
            play(&mut decline, |a| a.mode == Some("decline"));
            if !sync_first {
                // A single surviving trigger goes directly to the Runner's
                // payment prompt. Declining Hákarl preserves the order menu.
                assert_eq!((branch.side, branch.phase), (Side::Runner, Phase::Effect));
                play(&mut branch, |a| a.answer == Some(true));
                play(&mut decline, |a| a.site == tiered);
                play(&mut decline, |a| a.answer == Some(true));
            }
            assert_eq!(branch.credits[0], before);
            assert_eq!(decline.credits[0], before + 1);
            for state in [branch, decline] {
                assert_eq!(state.tags, u8::from(sync_first));
                assert_eq!(state.credits[1], if sync_first { 10 } else { 6 });
                assert_eq!((state.side, state.phase), (Side::Runner, Phase::Initiation));
                assert!(!crate::reactions::resolving(&state, "runStart"));
            }
        }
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
    fn barry_orders_both_laboratory_subjects_before_hafrun_can_choose_a_target() {
        let mut g = ready("lightning_laboratory", "palisade", false);
        let mut ice = g.servers.sites[0].ice[0].clone();
        ice.instance = 2;
        ice.id = id("hafrun").unwrap();
        g.servers.sites[0].ice.push(ice);
        g.identities[1] = id(crate::rig::offers::BARRY).unwrap();
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.deal.runner.hand = vec![id("hermes").unwrap(), id("daily_casts").unwrap()];
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        let targets = [("hq", true, 1), ("hq", true, 0)];
        for target in targets {
            play(&mut g, |a| a.site == Some(target));
        }
        assert_eq!((g.phase, g.side), (Phase::RootChoice, Side::Runner));
        assert!(g.servers.sites[0].ice.iter().all(|p| p.rezzed));
        assert_eq!(g.rig.ice_rez, Some(g.serial));
        assert_eq!(g.identity.agendas.lab, [(0, Some("hq"))]);
        assert!(g.servers.prompt.is_none() && crate::reactions::ordering(&g));
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        for (a, target) in menu.into_iter().zip(targets) {
            assert_eq!(a.id, Some(g.identities[1]));
            assert_eq!(a.trigger_subject, Some(TriggerSubject::Server(target)));
            let mut b = g.clone();
            b.apply(a).unwrap();
            assert_eq!((b.phase, b.side), (Phase::RigChoice, Side::Runner));
            if target.2 == 1 {
                play(&mut b, |a| a.hand == Some(0));
            } else {
                play(&mut b, |a| a.mode == Some("decline"));
            }
            play(&mut b, |a| a.id == id("daily_casts").ok());
            assert_eq!((b.phase, b.side), (Phase::IceRez, Side::Corp));
            assert_eq!(b.clicks[1], g.clicks[1]);
            assert_eq!(b.rig.pieces.len(), target.2 + 1);
            play(&mut b, |a| a.hand == Some(0));
            play(&mut b, |a| a.rig == Some(target.2));
            assert_eq!(b.run.as_ref().unwrap().no_break, [target.2]);
            assert_eq!((b.phase, b.side), (Phase::Initiation, Side::Runner));
        }
        // A grip with only programs still produces the manual order menu.
        g.deal.runner.hand = vec![id("malandragem").unwrap()];
        play(&mut g, |a| {
            a.trigger_subject == Some(TriggerSubject::Server(targets[1]))
        });
        assert_eq!((g.phase, g.side), (Phase::IceRez, Side::Corp));
    }

    #[test]
    fn laboratory_hakarl_can_cancel_the_other_rez_trigger_before_priority() {
        let mut g = ready("lightning_laboratory", "hakarl_1_0", false);
        let mut ice = g.servers.sites[0].ice[0].clone();
        ice.instance = 2;
        ice.id = id("anemone").unwrap();
        g.servers.sites[0].ice.push(ice);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 2];
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        for i in 0..2 {
            play(&mut g, |a| a.site == Some(("hq", true, i)));
        }
        play(&mut g, |a| {
            a.trigger == Some("rez") && a.site == Some(("hq", true, 0))
        });
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::IceRez));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "initiation"
        );
        let mut cancel = g.clone();
        play(&mut cancel, |a| a.site == Some(("hq", true, 1)));
        assert!(!cancel.servers.sites[0].ice[1].rezzed);
        assert_eq!(cancel.servers.bioroid_lock, Some(cancel.serial));
        assert_eq!(
            (cancel.side, cancel.phase),
            (Side::Runner, Phase::Initiation)
        );
        assert_eq!(cancel.deal.corp.hand.len(), 1);
        play(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.servers.rez_offer, Some(("hq", true, 1)));
        play(&mut g, |a| a.hand == Some(0));
        assert!(g.deal.runner.hand.is_empty() && g.deal.corp.hand.is_empty());
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Initiation));
        assert!(!crate::reactions::resolving(&g, "rez") && g.servers.rez_resume.is_none());
    }

    #[test]
    fn laboratory_bumi_returns_to_initiation_after_trashing_or_declining() {
        let mut g = ready("lightning_laboratory", "bumi_1_0", false);
        g.identity.agendas.lab.push((0, None));
        let trojan = id("stowaway").unwrap();
        g.deal.runner.hand = vec![trojan];
        play(&mut g, |a| a.kind == "play");
        play(&mut g, |a| a.site == Some(("hq", true, 0)));
        for _ in 0..2 {
            play(&mut g, |a| a.kind == "continue");
        }
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        play(&mut g, |a| a.kind == "select");
        assert_eq!((g.phase, g.side), (Phase::IceRez, Side::Corp));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "initiation"
        );
        for trash in [false, true] {
            let mut branch = g.clone();
            play(&mut branch, |a| {
                a.purpose == Some("trash") && a.rig.is_some() == trash
            });
            assert_eq!(branch.discard[1].contains(&trojan), trash);
            assert_eq!(branch.rig.pieces.is_empty(), trash);
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert!(branch.servers.rez_offer.is_none() && branch.servers.rez_resume.is_none());
            assert!(branch.servers.sites[0].ice[0].rezzed);
        }
    }

    #[test]
    fn laboratory_anemone_keeps_initiation_through_damage_and_decline() {
        let mut g = ready("lightning_laboratory", "anemone", false);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.deal.runner.hand = vec![id("strike_fund").unwrap(), id("sure_gamble").unwrap()];
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        play(&mut g, |a| a.kind == "select");
        let mut decline = g.clone();
        play(&mut decline, |a| a.mode == Some("decline"));
        assert_eq!(
            (decline.side, decline.phase),
            (Side::Runner, Phase::Initiation)
        );
        assert_eq!(decline.deal.runner.hand.len(), 2);
        let pool = g.credits[1];
        play(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.phase, Phase::Damage);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "initiation"
        );
        play(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.credits[1], pool + 2);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Initiation));
        assert!(g.servers.rez_offer.is_none() && g.servers.rez_resume.is_none());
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
    fn laboratory_updates_subjects_per_physical_listener_and_restores_runner_priority() {
        let mut g = ready("lightning_laboratory", "palisade", false);
        let mut ice = g.servers.sites[0].ice[0].clone();
        ice.instance = 2;
        ice.id = id("echo").unwrap();
        g.servers.sites[0].ice.push(ice.clone());
        for (instance, remote) in [(3, "remote1"), (4, "remote2")] {
            let mut asset = ice.clone();
            asset.id = id("working_prototype").unwrap();
            asset.instance = instance;
            asset.rezzed = true;
            g.servers.sites.push(crate::servers::Server {
                id: remote,
                root: vec![asset],
                ice: Vec::new(),
            });
        }
        let echo = ("hq", true, 1);
        let palisade = ("hq", true, 0);
        let left = ("remote1", false, 0);
        let right = ("remote2", false, 0);
        g.identity.agendas.lab.push((0, None));
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        play(&mut g, |a| a.answer == Some(true));
        for site in [palisade, echo] {
            play(&mut g, |a| a.site == Some(site));
        }

        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert_eq!(menu.len(), 6);
        for (i, action) in menu.iter().enumerate() {
            assert_eq!(action.site, Some([echo, left, right][i % 3]));
            assert_eq!(
                action.trigger_subject,
                Some(TriggerSubject::Server([palisade, echo][i / 3]))
            );
        }
        let stale = menu[4];
        g.apply(menu[1]).unwrap();
        g.actions(&mut menu);
        // One Prototype still has two subjects even though its namesake
        // now has only one. Its stale two-subject choice must be rejected.
        assert_eq!(menu.len(), 5);
        for a in &menu {
            assert_eq!(a.trigger_subject.is_none(), a.site == Some(left));
        }
        assert!(g.clone().apply(stale).is_err());
        play(&mut g, |a| {
            a.site == Some(echo) && a.trigger_subject == Some(TriggerSubject::Server(echo))
        });
        assert_eq!(g.servers.get(echo).unwrap().power, 1);
        play(&mut g, |a| a.site == Some(left));
        play(&mut g, |a| a.site == Some(right));
        play(&mut g, |a| a.site == Some(echo));
        // The last pending trigger fired automatically. The inert Echo on
        // Palisade didn't charge it again.
        assert!(!crate::reactions::resolving(&g, "rez"));
        assert_eq!(g.servers.get(echo).unwrap().power, 1);
        for site in [left, right] {
            assert_eq!(g.servers.get(site).unwrap().power, 2);
        }
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Initiation));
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
    fn laboratory_turn_end_tracks_activation_order_and_forfeited_sources() {
        use crate::menu_pool::Pool;
        use crate::tensor::focus::Source as Focus;

        for pool in [None, Some(Pool::Open)] {
            let mut g = ready("lightning_laboratory", "palisade", true);
            g.menu_pool = pool;
            let lab = g.scored[0][0];
            g.scored[0].push(lab);
            g.identity.agendas.lab.extend([(0, None), (1, None)]);
            g.points[0] = 2 * i16::from(card(lab).points.unwrap());
            let mut ice = g.servers.sites[0].ice[0].clone();
            ice.instance = 2;
            g.servers.sites[1].ice.push(ice);

            // Use the second scored copy first, on a different server.
            play(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
            play(&mut g, |a| a.corp_score == Some(1));
            play(&mut g, |a| a.answer == Some(true));
            play(&mut g, |a| a.answer == Some(false));
            g.run = None;
            g.phase = Phase::Action;
            play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            play(&mut g, |a| a.answer == Some(true));
            g.run = None;
            g.phase = Phase::End;

            let mut kept = g.clone();
            kept.turn_end_reactions().unwrap();
            let mut menu = Vec::new();
            kept.actions(&mut menu);
            let order: Vec<_> = menu.iter().map(|a| a.corp_score.unwrap()).collect();
            assert_eq!(order, if pool.is_some() { [1, 0] } else { [0, 1] });
            play(&mut kept, |a| a.corp_score == Some(1));
            play(&mut kept, |a| a.site == Some(("rd", true, 0)));
            play(&mut kept, |a| a.site == Some(("hq", true, 0)));

            // Removing slot 0 rebases the other physical copy. A second
            // removed card must not steal the pending agenda's address.
            g.servers.removed.extend([id("mayfly").unwrap(), lab]);
            let mut plutus = g.servers.sites[0].ice[0].clone();
            plutus.instance = 3;
            plutus.id = id("plutus").unwrap();
            plutus.rezzed = false;
            g.servers.sites.push(crate::servers::Server {
                id: "remote1",
                root: vec![plutus],
                ice: vec![],
            });
            g.servers.last_remote = 1;
            g.servers.installed_count = 3;
            crate::corp::forfeit_for_rez(
                &mut g,
                0,
                crate::corp::AfterForfeit::Plutus(("remote1", false, 0)),
            )
            .unwrap();
            g.servers.removed.push(id("spin_doctor").unwrap());
            g.turn_end_reactions().unwrap();
            if pool.is_some() {
                menu.clear();
                g.actions(&mut menu);
                assert_eq!(menu.len(), 2);
                assert_eq!((menu[0].corp_score, menu[1].corp_other), (Some(0), Some(1)));
                play(&mut g, |a| a.corp_other == Some(1));
                menu.clear();
                g.actions(&mut menu);
                let mut encoder = crate::tensor::Encoder::default();
                let mut words = Vec::new();
                encoder.encode(&g, &[], &menu, None, &mut words);
                encoder.current_links(&g, &menu, &mut words).unwrap();
                let board = &words[52..52 + 32 * words[0] as usize];
                let markers: Vec<_> = board
                    .chunks_exact(32)
                    .filter(|row| row[1] == 11)
                    .map(|row| (row[0], row[15]))
                    .collect();
                assert_eq!(
                    markers,
                    [
                        (lab as i16, 0),
                        (lab as i16, 1),
                        (id("spin_doctor").unwrap() as i16, 0)
                    ]
                );
                play(&mut g, |a| a.site == Some(("hq", true, 0)));
            }
            assert_eq!(
                g.servers.prompt.unwrap().focus_source(&g),
                Some(Focus::Score(0))
            );
            play(&mut g, |a| a.site == Some(("rd", true, 0)));
            assert_eq!(g.servers.sites[0].ice[0].rezzed, pool.is_none());
            assert!(!g.servers.sites[1].ice[0].rezzed);
            assert!(g.identity.agendas.lab_end.is_empty());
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
        g.turn_end_reactions().unwrap();
        play(&mut g, |a| a.purpose == Some("derez"));
        assert!(!g.servers.sites[0].ice[0].rezzed);
        assert!(g.servers.sites[0].ice[0].seen);
        assert!(g.identity.agendas.lab.is_empty());
    }
}
