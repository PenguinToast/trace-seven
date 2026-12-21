//! Installation searches that keep a specific copy live through shuffling,
//! replacement and rez. A Tucana bid also holds the original stolen agenda
//! on the access projection, without making any other R&D card public.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Step {
    Confirm,
    Find,
    Place(CardId, Option<usize>),
    Discount(CardId, &'static str),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Search {
    source: Option<Tucana>,
    step: Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::corp) enum Tucana {
    Root(Site),
    Trashed(usize),
}

impl Tucana {
    pub(super) fn piece(self, g: &Game) -> &crate::servers::Installed {
        match self {
            Self::Root(site) => g.servers.get(site).unwrap(),
            Self::Trashed(i) => &g.run.as_ref().unwrap().persistent[i].copy,
        }
    }
}

pub(crate) fn tucana(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let r = g.run.as_ref().ok_or("Missing Tucana breach")?;
    let id = r.stolen_focus.ok_or("Missing Tucana steal")?;
    let source = if let Some(site) = a.site {
        Tucana::Root(site)
    } else {
        let i = r
            .persistent
            .iter()
            .position(|grid| {
                grid.archive == a.archives
                    && grid.server == r.access_server()
                    && Some(grid.copy.id) == a.id
            })
            .ok_or("Missing retained Tucana")?;
        Tucana::Trashed(i)
    };
    g.phase = Phase::Access;
    offer(g, id, Some(source));
    Ok(())
}

pub(in crate::corp) fn offer(g: &mut Game, id: CardId, site: Option<Tucana>) {
    g.identity.agendas.research = Some(Search {
        source: site,
        step: if card(id).id == "architect_deployment_test" && site.is_none() {
            Step::Find
        } else {
            Step::Confirm
        },
    });
    g.servers.agenda = Some((id, g.phase));
    g.side = Side::Corp;
    g.phase = Phase::Agenda;
}

pub(crate) fn ice_discount(g: &Game) -> bool {
    matches!(
        g.identity.agendas.research,
        Some(Search {
            source: Some(_),
            step: Step::Place(..) | Step::Discount(..)
        })
    )
}

pub(crate) fn free(g: &Game) -> bool {
    matches!(
        g.identity.agendas.research,
        Some(Search {
            source: None,
            step: Step::Place(..)
        })
    )
}

fn split_fee(g: &Game, server: &str) -> i16 {
    g.servers.iter().find(|s| s.id == server).unwrap().ice.len() as i16
}

/// Shuffle every copy, including the card just chosen by title.
pub(super) fn shuffle_copy(g: &mut Game, mut slot: usize) -> usize {
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    for from in (1..g.deal.corp.deck.len()).rev() {
        let to = g.deal.chance.random(from + 1);
        g.deal.corp.deck.swap(from, to);
        if slot == from {
            slot = to;
        } else if slot == to {
            slot = from;
        }
    }
    slot
}

impl Search {
    fn top_five(self, g: &Game) -> bool {
        self.source.is_none()
            && g.servers
                .agenda_id()
                .is_some_and(|id| card(id).id == "architect_deployment_test")
    }

    fn valid(self, g: &Game, id: CardId) -> bool {
        if self.source.is_some() {
            card(id).kind == Kind::Ice
        } else {
            servers::can_install(g, id)
        }
    }

    pub(super) fn focus_source(self, g: &Game) -> Option<crate::tensor::focus::Source> {
        use crate::tensor::focus::Source;
        if servers::funding::focus(g).is_some() {
            return g.servers.replacement_source();
        }
        match self.step {
            Step::Confirm | Step::Find if self.source.is_none() => {
                crate::reactions::agenda_source(g)
            }
            Step::Confirm => crate::reactions::running_source(g),
            Step::Find => None,
            Step::Place(_, Some(_)) => Some(Source::Deck),
            Step::Place(_, None) | Step::Discount(..) => Some(Source::Recovered),
        }
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        if let Some(face) = servers::funding::focus(g) {
            return face;
        }
        match self.step {
            Step::Confirm | Step::Find if self.source.is_none() => g.servers.agenda_focus(),
            Step::Confirm => self
                .source
                .unwrap()
                .piece(g)
                .projection(true, Some(Side::Corp)),
            Step::Find => Value::Null,
            Step::Place(id, _) | Step::Discount(id, _) => {
                let mut focus = json!({"id":card(id).id});
                if let Some(n) = servers::requirement(g, id) {
                    focus["advancement"] = json!(n);
                }
                focus
            }
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        match self.step {
            Step::Confirm => out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                ..choice
            })),
            Step::Find => {
                let purpose = self.source.is_none().then_some("install");
                let start = out.len();
                let top = self.top_five(g);
                for (i, &id) in g
                    .deal
                    .corp
                    .deck
                    .iter()
                    .take(if top { 5 } else { usize::MAX })
                    .enumerate()
                {
                    if self.valid(g, id) {
                        out.push(Action {
                            kind: "select",
                            id: Some(id),
                            stack_slot: Some(i),
                            deck_position: top.then_some(i + 1),
                            purpose,
                            ..choice
                        });
                    }
                }
                out[start..].sort_by_key(crate::menu::search_key);
                out.push(Action {
                    mode: Some("decline"),
                    purpose,
                    ..choice
                });
            }
            Step::Place(id, _) => {
                let start = out.len();
                servers::quotes(
                    g,
                    Action {
                        id: Some(id),
                        purpose: Some("install"),
                        ..choice
                    },
                    out,
                );
                for a in &mut out[start..] {
                    a.id = None;
                    a.credit_cost = self.source.is_none().then_some(0);
                }
            }
            Step::Discount(id, s) => {
                servers::funding::discounts(g, id, split_fee(g, s), 3, out);
            }
        }
    }

    pub(super) fn answer(mut self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        self.step = match self.step {
            Step::Confirm if a.answer == Some(true) => {
                if !g.deal.corp.deck.iter().any(|&id| self.valid(g, id)) {
                    shuffle(g);
                    return finish(g);
                }
                Step::Find
            }
            Step::Confirm => return finish(g),
            Step::Find => {
                let Some(i) = a.stack_slot else {
                    if !self.top_five(g) {
                        shuffle(g);
                    }
                    return finish(g);
                };
                let id = g.deal.corp.deck[i];
                if self.source.is_some() {
                    if g.effect.recovered.is_some() {
                        return Err("Unsupported nested Tucana search");
                    }
                    g.effect.recovered = Some(g.deal.corp.deck.remove(i));
                    shuffle(g);
                    Step::Place(id, None)
                } else {
                    let slot = if self.top_five(g) {
                        i
                    } else {
                        shuffle_copy(g, i)
                    };
                    Step::Place(id, Some(slot))
                }
            }
            Step::Place(id, slot) => {
                g.phase = Phase::Effect;
                let install = Action {
                    id: Some(id),
                    stack_slot: slot,
                    ..a
                };
                if self.source.is_none() {
                    return servers::agenda_install(g, install, Placement::Research);
                }
                servers::install(g, install)?;
                let dest = match a.server.unwrap() {
                    "new" => g.servers.sites.last().unwrap().id,
                    s => s,
                };
                self.step = Step::Discount(id, dest);
                g.identity.agendas.research = Some(self);
                return after_install(g);
            }
            Step::Discount(_, dest) => {
                let answer = a.contribution.unwrap();
                let depth = split_fee(g, dest);
                let Some(discount) = servers::funding::split(g, depth, 3, answer)? else {
                    return Ok(());
                };
                // End the search now. A bonus installation must not inherit
                // this discount while the agenda is paused.
                g.identity.agendas.research = None;
                return servers::split_install(g, servers::SplitRez::Tucana(3 - discount));
            }
        };
        g.identity.agendas.research = Some(self);
        Ok(())
    }
}

pub(crate) fn tucana_installed(g: &mut Game, site: Site, paid: bool) -> Result<(), &'static str> {
    let ice = g.servers.get_mut(site).ok_or("Missing Tucana ice")?;
    ice.seen = true;
    let id = ice.id;
    if !paid {
        crate::identity::reveal(g);
        return finish(g);
    }
    rez(g, site, id)
}

fn rez(g: &mut Game, site: Site, id: CardId) -> Result<(), &'static str> {
    // The search has ended, but keep the parent agenda (and original
    // access/score phase) until all rez reactions have finished.
    let after = roots::rez::AfterRez::Install;
    if site.1 {
        servers::check_ice_rez(g, id)?;
        g.servers.get_mut(site).unwrap().rezzed = true;
        return roots::rez::single(g, site, after);
    } else if card(id).kind == Kind::Agenda {
        g.servers.get_mut(site).unwrap().seen = true;
        crate::identity::reveal(g);
    } else {
        return roots::rez_with(g, site, 0, after);
    }
    crate::corp::finish_agenda(g)
}

pub(super) fn after_install(g: &mut Game) -> Result<(), &'static str> {
    // Tucana divides the discount after replacements, before placement.
    if g.phase == Phase::Replace {
        return Ok(());
    }
    if !ice_discount(g) || !matches!(g.phase, Phase::Effect | Phase::Response) {
        return Err("Missing Tucana discount");
    }
    g.phase = Phase::Agenda;
    Ok(())
}

pub(super) fn installed(g: &mut Game, instance: std::num::NonZeroU32) -> Result<(), &'static str> {
    let Some(site) = crate::reactions::installed_site(g, instance) else {
        return finish(g);
    };
    let id = g.servers.get(site).unwrap().id;
    g.identity
        .agendas
        .research
        .take()
        .ok_or("Missing install-and-rez search")?;
    g.phase = Phase::Agenda;
    rez(g, site, id)
}

fn finish(g: &mut Game) -> Result<(), &'static str> {
    g.identity.agendas.research = None;
    crate::corp::finish_agenda(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn choose(g: &mut Game, pick: impl Fn(&Action) -> bool) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let a = menu
            .iter()
            .find(|a| pick(a))
            .unwrap_or_else(|| panic!("Missing expected {:?} choice in {menu:?}", g.phase));
        g.apply(*a).unwrap();
    }

    fn board(names: &[&str], top: &str) -> Game {
        let mut g = crate::menu::test_game(Side::Corp, names, 3, 9);
        for _ in names {
            choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
            g.phase = Phase::Action;
            g.side = Side::Corp;
        }
        g.phase = Phase::Response;
        g.identities[1] = id(crate::rig::offers::BARRY).unwrap();
        g.deal.runner.hand = vec![id("the_twinning").unwrap()];
        g.credits[1] = 5;
        g.deal.corp.deck = vec![id(top).unwrap()];
        g
    }

    fn tucana_destination(g: &mut Game, dest: &str) -> CardId {
        g.servers.sites[3].root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Access;
        g.run.insert(Default::default()).server = "remote1";
        let stolen = id("the_basalt_spire").unwrap();
        g.scored[1].push(stolen);
        g.archive(id("ping").unwrap(), false);
        crate::run::breach_cards::steal_window(g, stolen).unwrap();
        choose(g, |a| a.id == id("tucana").ok());
        choose(g, |a| a.answer == Some(true));
        choose(g, |a| a.stack_slot == Some(0));
        choose(g, |a| a.server == Some(dest));
        stolen
    }

    fn tucana_search(g: &mut Game, dest: &str) -> CardId {
        let stolen = tucana_destination(g, dest);
        choose(g, |a| a.contribution == Some(0));
        stolen
    }

    #[test]
    fn a_run_event_changes_the_rez_price_even_on_a_different_server() {
        // The steal is in remote1. Tucana installs in HQ, where the entire
        // allowance is available. A price of 2 + 3 - 3 must still be funded.
        for (event, credits, rezzed, balance) in [
            (None, 1, true, 1),
            (Some("tread_lightly"), 1, false, 1),
            (Some("tread_lightly"), 2, true, 0),
        ] {
            let mut g = board(&["tucana"], "flyswatter");
            g.resolving = event.map(|name| id(name).unwrap());
            g.credits[0] = credits;
            tucana_search(&mut g, "hq");
            let ice = g.servers.get(("hq", true, 0)).unwrap();
            assert_eq!(
                (ice.rezzed, ice.seen, g.credits[0]),
                (rezzed, true, balance)
            );
        }
    }

    #[test]
    fn tucana_confirms_before_affordability_and_waits_for_editorial() {
        for credits in [1, 2] {
            let mut g = board(&["tucana"], "valentao");
            g.identities[0] = id("editorial_division_ad_nihilum").unwrap();
            g.credits[0] = credits;
            let stolen = tucana_search(&mut g, "hq");
            let ice = ("hq", true, 0);
            assert_eq!(crate::run::run_phase(&g, g.run.as_ref().unwrap()), "breach");
            assert!(!g.servers.get(ice).unwrap().seen);
            assert_eq!(g.credits[0], credits);
            choose(&mut g, |a| a.answer == Some(true));
            if credits == 2 {
                assert_eq!((g.phase, g.bad_pub, g.credits[0]), (Phase::Identity, 1, 0));
                assert_eq!(crate::run::run_phase(&g, g.run.as_ref().unwrap()), "breach");
                let p = g.servers.get(ice).unwrap();
                assert!(!p.rezzed && !p.seen);
                choose(&mut g, |a| a.answer == Some(false));
            } else {
                assert_eq!((g.bad_pub, g.credits[0]), (0, credits));
            }
            let p = g.servers.get(ice).unwrap();
            assert!(p.seen);
            assert_eq!(p.rezzed, credits == 2);
            assert_eq!(g.run.as_ref().unwrap().stolen_focus, Some(stolen));
        }
    }

    #[test]
    fn tucana_liability_remembers_synapse_replaced_the_paid_copy() {
        let mut g = board(&["tucana"], "piranhas");
        g.identities[0] = id("synapse_global_faster_than_thought").unwrap();
        g.deal.corp.hand = vec![id("palisade").unwrap()];
        g.tags = 1;
        g.credits[0] = 2;
        let stolen = tucana_search(&mut g, "hq");
        let ice = ("hq", true, 0);
        choose(&mut g, |a| a.answer == Some(true));
        choose(&mut g, |a| a.first_option == Some(false));
        assert_eq!((g.phase, g.tags, g.credits[0]), (Phase::Identity, 0, 0));
        assert_eq!(crate::run::run_phase(&g, g.run.as_ref().unwrap()), "breach");
        assert!(!g.servers.get(ice).unwrap().rezzed);
        let mut decline = g.clone();
        choose(&mut decline, |a| a.mode == Some("decline"));
        assert!(decline.servers.get(ice).unwrap().rezzed);
        choose(&mut g, |a| a.hand == Some(0));
        choose(&mut g, |a| a.server == Some("hq"));
        assert_eq!(crate::run::run_phase(&g, g.run.as_ref().unwrap()), "breach");
        choose(&mut g, |a| a.site == Some(ice));
        let p = g.servers.get(ice).unwrap();
        assert_eq!(p.id, id("palisade").unwrap());
        assert!(!p.rezzed);
        for b in [g, decline] {
            assert_eq!(b.run.as_ref().unwrap().stolen_focus, Some(stolen));
            assert_eq!((b.bad_pub, b.credits[0]), (0, 0));
        }
    }

    #[test]
    fn tucana_quotes_biawak_before_forfeit_and_resumes_the_steal_after_funding() {
        for credits in [0, 1, 11] {
            let mut g = board(&["tucana"], "biawak");
            let agenda = id("offworld_office").unwrap();
            g.scored[0].push(agenda);
            g.points[0] = 2;
            g.credits[0] = credits;
            let stolen = tucana_search(&mut g, "hq");
            let ice = ("hq", true, 0);
            if credits == 0 {
                let p = g.servers.get(ice).unwrap();
                assert!(p.seen && !p.rezzed);
                assert_eq!(g.scored[0], [agenda]);
                assert_eq!(g.run.as_ref().unwrap().stolen_focus, Some(stolen));
                continue;
            }
            assert!(!g.servers.get(ice).unwrap().rezzed);
            let mut choices = Vec::new();
            g.actions(&mut choices);
            assert_eq!(choices.len(), if credits == 11 { 2 } else { 1 });
            assert_eq!(choices[0].corp_score, Some(0));
            for a in choices {
                let mut b = g.clone();
                b.apply(a).unwrap();
                let declined = a.mode == Some("decline");
                assert_eq!(b.credits[0], credits - if declined { 11 } else { 1 });
                assert_eq!(b.points[0], if declined { 2 } else { 0 });
                assert!(b.servers.get(ice).unwrap().rezzed);
                assert_eq!(b.run.as_ref().unwrap().stolen_focus, Some(stolen));
            }
        }
    }

    #[test]
    fn teia_and_grid_resolve_before_tucana_checks_the_rez_price() {
        let mut g = board(&["tucana", "tranquility_home_grid"], "karuna");
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        g.identities[1] = id("zahya_sadeghi_versatile_smuggler").unwrap();
        g.servers.sites[4].root[0].rezzed = true;
        g.deal.corp.hand = vec![id("regolith_mining_license").unwrap()];
        g.deal.corp.deck.push(id("hedge_fund").unwrap());
        g.serial += 1; // Grid's own install was on the preceding Corp turn.
        g.credits[0] = 0;
        let stolen = tucana_search(&mut g, "remote1");
        assert_eq!(g.phase, Phase::Teia);
        let ice = ("remote1", true, 0);
        assert!(!g.servers.get(ice).unwrap().seen);
        choose(&mut g, |a| a.hand == Some(0));
        choose(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.phase, Phase::RootChoice);
        assert!(!g.servers.get(ice).unwrap().rezzed);
        for gain in [true, false] {
            let mut b = g.clone();
            choose(&mut b, |a| a.first_option == Some(gain));
            assert_eq!(b.servers.get(ice).unwrap().rezzed, gain);
            assert!(b.servers.get(ice).unwrap().seen);
            assert_eq!(b.credits[0], i16::from(gain));
            assert_eq!(b.run.as_ref().unwrap().stolen_focus, Some(stolen));
        }
    }

    #[test]
    fn tucana_reveals_only_after_a_failed_rez_and_cannot_spend_the_bonus_on_it() {
        // Palisade is covered by the discount. Pharos still costs 4, so a
        // balance of 3 must leave the ice unrezzed, then pay for the reveal.
        for (ice, rezzed, balance) in [("palisade", true, 3), ("pharos", false, 4)] {
            let mut g = board(&["tucana"], ice);
            g.identities[0] = id(crate::identity::HYOUBU).unwrap();
            g.credits[0] = 3;
            let stolen = tucana_search(&mut g, "hq");
            let p = g.servers.get(("hq", true, 0)).unwrap();
            assert_eq!(p.rezzed, rezzed);
            assert!(p.seen);
            assert_eq!(g.credits[0], balance);
            assert_eq!(g.run.as_ref().unwrap().stolen_focus, Some(stolen));
        }
    }

    #[test]
    fn wave_search_finishes_before_resuming_the_remaining_rez_and_steal() {
        let mut g = board(&["tucana", "working_prototype"], "wave");
        g.servers.sites[4].root[0].rezzed = true;
        let target = id("palisade").unwrap();
        g.deal.corp.deck.push(target);
        tucana_search(&mut g, "remote1");
        choose(&mut g, |a| a.hand == Some(0));
        let prototype = ("remote2", false, 0);
        for (first, power) in [("wave", 0), ("working_prototype", 1)] {
            let mut b = g.clone();
            choose(&mut b, |a| a.id == id(first).ok());
            choose(&mut b, |a| a.answer == Some(true));
            assert_eq!(b.servers.get(prototype).unwrap().power, power);
            assert_eq!(b.phase, Phase::IceRez);
            choose(&mut b, |a| a.id == Some(target));
            assert_eq!(b.deal.corp.hand.last(), Some(&target));
            assert_eq!(b.servers.get(prototype).unwrap().power, 1);
            assert!(!b.servers.wave_search && b.servers.rez_resume.is_none());
            assert_eq!(super::super::focus(&b)["id"], "the_basalt_spire");
        }
    }

    #[test]
    fn cybersand_preserves_tucana_discount_for_rez_and_resumes_the_same_steal() {
        let mut g = board(&["tucana", "cybersand_harvester", "tithe"], "pharos");
        let bank = ("remote2", false, 0);
        let p = g.servers.get_mut(bank).unwrap();
        p.rezzed = true;
        p.credit = 2;
        let stolen = tucana_destination(&mut g, "remote3");
        assert_eq!(g.phase, Phase::Replace);
        choose(&mut g, |a| a.mode == Some("decline"));
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu[0].contribution, Some(0));
        g.apply(menu[0]).unwrap();
        assert_eq!(super::super::focus(&g)["id"], "cybersand_harvester");
        assert_eq!(g.servers.sites[5].ice.len(), 1);
        assert_eq!(g.effect.recovered, id("pharos").ok());
        choose(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits[0], 5);
        assert_eq!(g.servers.get(bank).unwrap().credit, 1);
        assert!(g.servers.sites[5].ice[1].rezzed);
        assert_eq!(g.run.as_ref().unwrap().stolen_focus, Some(stolen));
    }

    #[test]
    fn tucana_holds_the_paid_split_and_stolen_agenda_through_barry() {
        let mut g = board(&["tucana"], "envelopment");
        let stolen = tucana_search(&mut g, "hq");
        let site = ("hq", true, 0);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        assert_eq!(g.run.as_ref().unwrap().stolen_focus, Some(stolen));
        assert_eq!(g.servers.agenda_id(), Some(stolen));
        assert!(g.identity.agendas.research.is_none());
        assert!(g.effect.recovered.is_none());
        assert_eq!(g.servers.get(site).unwrap().power, 0);
        assert_eq!(g.credits[0], 7);

        for install in [false, true] {
            let mut b = g.clone();
            choose(&mut b, |a| a.hand.is_some() == install);
            assert_eq!(b.credits, [7, if install { 2 } else { 5 }]);
            assert_eq!(b.rig.pieces.len(), usize::from(install));
            assert_eq!(b.servers.get(site).unwrap().power, 4);
            assert!(!crate::reactions::resolving(&b, "rez"));
            assert_eq!((b.side, b.phase), (Side::Corp, Phase::Agenda));
            assert_eq!(super::super::focus(&b)["id"], "the_basalt_spire");
        }
    }

    #[test]
    fn tucana_stavka_waits_for_ob_then_returns_to_the_same_steal() {
        let mut g = board(&["tucana"], "stavka");
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.identities[1] = id("tao_salonga_telepresence_magician").unwrap();
        let stolen = tucana_search(&mut g, "remote1");
        let instance = g.servers.get(("remote1", true, 0)).unwrap().instance;
        assert_eq!(g.phase, Phase::IceRez);
        let mut declined = g.clone();
        choose(&mut declined, |a| a.mode == Some("decline"));
        assert_eq!(declined.run.as_ref().unwrap().strength_bonus(instance), 0);
        assert_eq!(super::super::focus(&declined)["id"], "the_basalt_spire");

        let mut standalone = g.clone();
        standalone.run.as_mut().unwrap().standalone = true;
        choose(&mut standalone, |a| a.id == id("tucana").ok());
        choose(&mut standalone, |a| a.answer == Some(false));
        let breach = standalone.run.as_ref().unwrap();
        assert_eq!(breach.strength_bonus(instance), 0);
        assert_eq!(breach.stolen_focus, Some(stolen));

        choose(&mut g, |a| a.id == id("tucana").ok());
        assert!(g.identity.ob.is_some());
        assert!(g.servers.rez_offer.is_none() && g.servers.rez_resume.is_none());
        let run = g.run.as_ref().unwrap();
        assert_eq!(crate::tensor::run_phase(&g, run), "breach");
        assert_eq!(run.strength_bonus(instance), 0);
        for install in [false, true] {
            let mut branch = g.clone();
            branch.deal.corp.deck.push(id("tithe").unwrap());
            choose(&mut branch, |a| a.answer == Some(install));
            if install {
                choose(&mut branch, |a| a.id == id("tithe").ok());
                choose(&mut branch, |a| a.server == Some("hq"));
                assert!(branch.servers.get(("hq", true, 0)).unwrap().rezzed);
            }
            let run = branch.run.as_ref().unwrap();
            assert_eq!(run.strength_bonus(instance), 5);
            assert_eq!(run.stolen_focus, Some(stolen));
            assert!(!crate::reactions::resolving(&branch, "rez"));
            assert_eq!((branch.side, branch.phase), (Side::Corp, Phase::Agenda));
            assert_eq!(super::super::focus(&branch)["id"], "the_basalt_spire");
        }
    }

    #[test]
    fn agenda_rez_waits_for_sacrifice_and_ob_before_finishing_the_score() {
        let mut g = board(&["architect_deployment_test", "tucana"], "stavka");
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.identities[1] = id("tao_salonga_telepresence_magician").unwrap();
        g.servers.sites[3].root[0].advancement = 4;
        g.servers.sites[4].root[0].rezzed = true;
        choose(&mut g, |a| a.kind == "score");
        choose(&mut g, |a| a.stack_slot == Some(0));
        choose(&mut g, |a| a.server == Some("hq"));
        choose(&mut g, |a| a.id == id("tucana").ok());
        assert!(g.identity.ob.is_some());
        assert!(crate::reactions::resolving(&g, "rez"));
        assert!(g.servers.rez_offer.is_none() && g.servers.rez_resume.is_none());
        for (accept, install) in [(false, false), (true, false), (true, true)] {
            let mut branch = g.clone();
            let grid = id("tranquility_home_grid").unwrap();
            branch.deal.corp.deck.push(grid);
            choose(&mut branch, |a| a.answer == Some(accept));
            if install {
                choose(&mut branch, |a| a.id == Some(grid));
                choose(&mut branch, |a| a.server == Some("new"));
                let placed = &branch.servers.sites.last().unwrap().root[0];
                assert_eq!((placed.id, placed.rezzed), (grid, true));
            } else if accept {
                choose(&mut branch, |a| a.mode == Some("decline"));
            }
            assert!(branch.run.is_none() && branch.identity.ob.is_none());
            assert!(!crate::reactions::resolving(&branch, "rez"));
            assert!(branch.servers.agenda_id().is_none());
            assert!(branch.servers.get(("hq", true, 0)).unwrap().rezzed);
            assert_eq!((branch.side, branch.phase), (Side::Corp, Phase::Response));
        }
    }

    #[test]
    fn architect_rezzes_its_own_copy_after_teia_installs_another_copy() {
        let print = "regolith_mining_license";
        let mut g = board(&["architect_deployment_test"], print);
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        g.serial += 2;
        g.deal.corp.hand.push(id(print).unwrap());
        g.servers.sites[3].root[0].advancement = 4;
        choose(&mut g, |a| a.kind == "score");
        choose(&mut g, |a| a.stack_slot == Some(0));
        choose(&mut g, |a| a.server == Some("new"));
        assert_eq!(g.phase, Phase::Teia);
        assert!(!g.servers.get(("remote2", false, 0)).unwrap().rezzed);
        choose(&mut g, |a| a.hand == Some(0));
        let original = g.servers.get(("remote2", false, 0)).unwrap();
        let bonus = g.servers.get(("remote3", false, 0)).unwrap();
        assert_eq!(original.id, bonus.id);
        assert!(original.rezzed && !bonus.rezzed);
        assert_eq!((original.credit, bonus.credit), (15, 0));
        assert!(g.servers.agenda_id().is_none());
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
    }

    #[test]
    fn architect_resolves_corp_rez_first_then_barry_before_finishing_score() {
        let mut g = board(&["architect_deployment_test"], "envelopment");
        g.servers.sites[3].root[0].advancement = 4;
        choose(&mut g, |a| a.kind == "score");
        choose(&mut g, |a| a.stack_slot == Some(0));
        choose(&mut g, |a| a.server == Some("hq"));
        assert_eq!(g.servers.get(("hq", true, 0)).unwrap().power, 4);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        choose(&mut g, |a| a.mode == Some("decline"));
        assert!(g.servers.agenda_id().is_none());
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
        assert_eq!(g.credits[0], 9);
    }

    #[test]
    fn interactive_rez_restores_the_score_after_both_players_choose() {
        let mut g = board(&["architect_deployment_test"], "lycian_multi_munition");
        g.servers.sites[3].root[0].advancement = 4;
        choose(&mut g, |a| a.kind == "score");
        choose(&mut g, |a| a.stack_slot == Some(0));
        choose(&mut g, |a| a.server == Some("hq"));
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::IceRez));
        choose(&mut g, |a| a.ice_type == Some(3));
        assert_eq!(
            g.servers.get(("hq", true, 0)).unwrap().extra.lycian_types,
            3
        );
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        assert!(g.servers.rez_offer.is_none() && g.servers.rez_resume.is_none());
        choose(&mut g, |a| a.mode == Some("decline"));
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
        assert!(g.servers.agenda_id().is_none());
    }

    #[test]
    fn free_root_rez_waits_for_both_counter_purchase_and_prototype() {
        let mut g = board(
            &["architect_deployment_test", "working_prototype"],
            "reduced_service",
        );
        g.servers.sites[3].root[0].advancement = 4;
        g.servers.sites[4].root[0].rezzed = true;
        choose(&mut g, |a| a.kind == "score");
        choose(&mut g, |a| a.stack_slot == Some(0));
        choose(&mut g, |a| a.server == Some("new"));
        choose(&mut g, |a| a.id == id("reduced_service").ok());
        let prototype = ("remote2", false, 0);
        assert_eq!(g.servers.get(prototype).unwrap().power, 0);
        assert!(g.servers.agenda_id().is_some());
        choose(&mut g, |a| a.contribution == Some(2));
        assert_eq!(g.servers.get(prototype).unwrap().power, 1);
        assert_eq!(g.credits[0], 7);
        assert_eq!(g.phase, Phase::Response);
        assert!(g.servers.agenda_id().is_none());
    }
}
