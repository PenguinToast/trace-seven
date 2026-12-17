//! Corp choices from agenda abilities that resolve during a run. A prompt
//! remembers the attacked server even when a later effect redirects the run.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Spend(&'static str),
    Ice(&'static str, bool, Option<usize>),
    Barry(LabPair),
    PassOrder(Site),
    Pass(Site, bool),
}

// Both ice protect the attacked server. Preserve the original event order
// for the Corp even if the Runner chooses the second subject first.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LabPair {
    slots: [usize; 2],
    instances: [u32; 2],
}

impl LabPair {
    fn sites(self, g: &Game) -> [Site; 2] {
        let server = g.run.as_ref().unwrap().server;
        self.slots.map(|i| (server, true, i))
    }

    pub(crate) fn after_barry(self, g: &mut Game) -> Result<(), &'static str> {
        if g.run.is_none() || g.phase != Phase::Initiation || g.side != Side::Runner {
            return Err("Missing Laboratory run after Barry");
        }
        let sites = self.sites(g);
        for (site, instance) in sites.into_iter().zip(self.instances) {
            if g.servers
                .get(site)
                .is_none_or(|p| !p.rezzed || p.instance != instance)
            {
                return Err("Unsupported Laboratory ice change during Barry install");
            }
        }
        rez::laboratory(g, sites)
    }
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

fn laboratory_rez(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if rez::single(g, site, rez::AfterRez::Priority)? {
        return Ok(());
    }
    crate::servers::after_ice_rez(g, site)?;
    if !crate::approach::lab_interrupted(g)
        && (g.phase != Phase::Initiation || g.servers.rez_offer.is_some())
    {
        return Err("Unsupported nested Laboratory rez interrupt");
    }
    Ok(())
}

// Both ice are already rezzed. Each active listener, including an Echo
// in the selected pair, matches once per target before anything resolves.
fn laboratory_pair(g: &mut Game, targets: [Site; 2]) -> Result<(), &'static str> {
    if targets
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
    if crate::identity::text(g, Side::Runner) == crate::rig::offers::BARRY {
        if g.active != Side::Runner
            || g.phase != Phase::Initiation
            || g.run.as_ref().is_none_or(|r| r.server != targets[0].0)
            || crate::reactions::resolving(g, "rez")
        {
            return Err("Unsupported interrupted Laboratory rez with Barry");
        }
        let pair = LabPair {
            slots: targets.map(|s| s.2),
            instances: targets.map(|site| g.servers.get(site).unwrap().instance),
        };
        // Manual timing orders the two matches even with an empty grip.
        g.rig.ice_rez = Some(g.serial);
        ask(g, g.identities[1], Phase::Initiation, Choice::Barry(pair));
        g.side = Side::Runner;
        return Ok(());
    }
    rez::laboratory(g, targets)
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

pub(super) fn end(g: &mut Game, a: Action) -> Result<(), &'static str> {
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
    let server = site.unwrap();
    if targets(g, server, true, None).next().is_none() {
        return crate::reactions::resume(g);
    }
    ask(
        g,
        g.scored[0][slot],
        Phase::End,
        Choice::Ice(server, true, None),
    );
    Ok(())
}

pub(crate) fn pass(g: &mut Game, site: Site, other: bool) -> Result<(), &'static str> {
    let Some(p) = g.servers.get(site) else {
        return Ok(());
    };
    if !p.rezzed
        || !["code gate", "sentry"]
            .iter()
            .any(|kind| crate::rig::programs::installed_type(g, site, p, kind))
    {
        return Ok(());
    }
    if waiting(g).next().is_some() {
        return Err("Unsupported nested pass during Sisyphus reactions");
    }
    let copies = &mut g.identity.agendas.sisyphus;
    copies.retain(|(_, used)| *used == Some(g.serial));
    for (slot, &id) in g.scored[0].iter().enumerate() {
        if card(id).id == "sisyphus_protocol" && !copies.iter().any(|&(i, _)| i == slot) {
            copies.push((slot, None));
        }
    }
    if waiting(g).next().is_none() {
        return Ok(());
    }
    if other || g.phase != Phase::Movement {
        return Err("Unsupported simultaneous Sisyphus pass reactions");
    }
    resume_pass(g, site)
}

fn waiting(g: &Game) -> impl Iterator<Item = usize> + '_ {
    g.identity
        .agendas
        .sisyphus
        .iter()
        .filter_map(|&(i, used)| used.is_none().then_some(i))
}

// Do not rematch on returning from a forced encounter. New score slots
// cannot join this window. Forfeited ones are removed by agendas::removed.
pub(crate) fn resume_pass(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let (slot, ordering) = {
        let mut pending = waiting(g);
        let Some(slot) = pending.next() else {
            return Ok(());
        };
        (slot, pending.next().is_some())
    };
    if ordering {
        let id = g.scored[0][slot];
        ask(g, id, Phase::Movement, Choice::PassOrder(site));
        return Ok(());
    }
    offer_repeat(g, site, slot)
}

fn offer_repeat(g: &mut Game, site: Site, slot: usize) -> Result<(), &'static str> {
    let (_, used) = g
        .identity
        .agendas
        .sisyphus
        .iter_mut()
        .find(|(i, used)| *i == slot && used.is_none())
        .ok_or("Missing Sisyphus reaction")?;
    *used = Some(g.serial);
    // Even an unavailable trigger is ordered in manual timing. Recheck
    // whether its cost is payable after all previous encounters and costs.
    if g.credits[0] > 0 || !g.deal.corp.hand.is_empty() {
        let id = g.scored[0][slot];
        ask(g, id, Phase::Movement, Choice::Pass(site, false));
        Ok(())
    } else {
        resume_pass(g, site)
    }
}

impl Choice {
    pub(super) fn focus(self, id: CardId) -> Value {
        if matches!(
            self,
            Self::Barry(_) | Self::PassOrder(_) | Self::Pass(_, true)
        ) {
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
            Self::Barry(pair) => out.extend(pair.sites(g).map(|site| Action {
                id: Some(g.identities[1]),
                purpose: Some("order"),
                trigger: Some("rez"),
                trigger_subject: Some(crate::game::TriggerSubject::Server(site)),
                ..base
            })),
            Self::PassOrder(_) => out.extend(waiting(g).map(|i| Action {
                id: Some(g.scored[0][i]),
                corp_score: Some(i),
                purpose: Some("order"),
                trigger: Some("passIce"),
                ..base
            })),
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
                        // Free means no discount or additional payment. Only an
                        // existing active namesake needs uniqueness cleanup.
                        if sites.iter().all(Option::is_some) && rez::replaces(g, site, id) {
                            return Err("Unsupported grouped unique ice replacement");
                        }
                        crate::servers::supported_ice(id)?;
                        g.servers.get_mut(site).unwrap().rezzed = true;
                    }
                }
                if derez {
                    return crate::reactions::resume(g);
                } else if let [Some(one), Some(two)] = sites {
                    laboratory_pair(g, [one, two])?;
                } else {
                    for site in sites.into_iter().flatten() {
                        laboratory_rez(g, site)?;
                    }
                }
            }
            Self::Barry(pair) => {
                // The chosen subject labels the reaction but neither install
                // depends on which ice was selected.
                return crate::rig::offers::laboratory(g, pair, true);
            }
            Self::PassOrder(site) => {
                return offer_repeat(g, site, a.corp_score.ok_or("Missing Sisyphus slot")?);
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
                        Some("decline") => return resume_pass(g, site),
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
                return resume_pass(g, site);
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
        assert_eq!(g.servers.prompt.unwrap().focus(&g), Value::Null);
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
