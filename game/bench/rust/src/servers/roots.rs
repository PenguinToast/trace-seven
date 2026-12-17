//! Root rez, paid windows and interruptible Corp card choices. A new card
//! can have a safe install, rez or prompt while a later trigger still stops.
use super::{Installed, Site};
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug)]
enum Step {
    Trash,
    Recycle,
    Advance(u8),
    Excavate,
    OfferEnd,
    PayEnd,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Prompt {
    pub id: CardId,
    pub resume: Phase,
    site: Option<Site>,
    step: Step,
    first: Option<usize>,
}

impl Prompt {
    pub fn focus(self, g: &Game) -> Value {
        if let Some(site) = self.site {
            g.servers
                .get(site)
                .unwrap()
                .projection(site.0.starts_with("remote"), None)
        } else {
            json!({"id":card(self.id).id})
        }
    }

    fn open(self, g: &mut Game) {
        g.servers.prompt = Some(self);
        g.side = Side::Corp;
        g.phase = Phase::RootChoice;
    }

    fn restore(self, g: &mut Game) {
        g.servers.prompt = None;
        g.phase = self.resume;
    }
}

fn sources(g: &Game) -> impl Iterator<Item = (Site, &Installed)> {
    g.servers.iter().flat_map(|s| {
        s.root
            .iter()
            .enumerate()
            .filter(|(_, p)| p.rezzed)
            .map(move |(i, p)| ((s.id, false, i), p))
    })
}

pub(crate) fn active(g: &Game, server: Option<&str>, name: &str) -> bool {
    sources(g).any(|(site, p)| server.is_none_or(|s| s == site.0) && card(p.id).id == name)
}

fn draw(g: &mut Game, n: usize) {
    if g.deal.draw(true, n).is_err() {
        g.winner = Some(Side::Runner);
        g.phase = Phase::Finished;
        g.reason = Some("exhaustion");
    }
}

pub(crate) fn rez(g: &mut Game, site: Site, fee: i16) -> Result<(), &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let c = card(id);
    if c.unique && active(g, None, &c.id) {
        return Err("Unsupported unique rez replacement");
    }
    let stored = match c.id.as_str() {
        "nico_campaign" => 9,
        "regolith_mining_license" => 15,
        // Ambushes still go through supported_access. A paid ability,
        // turn-start effect or other prompt is checked at its own timing.
        "urtica_cipher"
        | "manegarm_skunkworks"
        | "amaze_amusements"
        | "spin_doctor"
        | "moon_pool"
        | "mavirus"
        | "anoetic_void"
        | "behold"
        | "b_1001"
        | "vladisibirsk_city_grid"
        | "malapert_data_vault"
        | "calvin_b4l3y"
        | "humanoid_resources"
        | "nightmare_archive"
        | "hostile_architecture"
        | "bladderwort"
        | "refuge_campaign"
        | "svyatogor_excavator"
        | "wall_to_wall"
        | "federal_fundraising"
        | "warm_reception"
        | "la_costa_grid"
        | "cohort_guidance_program"
        | "gaslight"
        | "luana_campos" => 0,
        _ => return Err("Unsupported rez effect"),
    };
    let p = g.servers.get_mut(site).unwrap();
    p.rezzed = true;
    p.credit = stored;
    g.credits[0] -= fee;
    if c.id == "spin_doctor" {
        draw(g, 2)
    }
    Ok(())
}

pub(crate) fn click(g: &Game, site: Site, p: &Installed) -> bool {
    match card(p.id).id.as_str() {
        "regolith_mining_license" => p.credit > 0,
        "calvin_b4l3y" => !g.servers.calvin_used.contains(&(site.0, g.serial)),
        "humanoid_resources" => g.clicks[0] >= 3,
        _ => false,
    }
}

fn paid(g: &Game, site: Site, p: &Installed) -> Option<Action> {
    let enabled = match card(p.id).id.as_str() {
        "moon_pool" | "spin_doctor" | "mavirus" => true,
        "b_1001" => g.tags > 0 && g.run.as_ref().is_some_and(|r| r.server != site.0),
        "vladisibirsk_city_grid" => {
            p.advancement >= 2
                && g.servers
                    .iter()
                    .find(|s| s.id == site.0)
                    .unwrap()
                    .root
                    .iter()
                    .enumerate()
                    .any(|(i, q)| i != site.2 && super::advanceable(q))
        }
        _ => false,
    };
    enabled.then_some(Action {
        kind: "ability",
        site: Some(site),
        id: Some(p.id),
        ..Action::default()
    })
}

pub(crate) fn paid_options(g: &Game, out: &mut Vec<Action>) {
    if g.side == Side::Corp && g.phase.window().is_some() {
        for s in g.servers.iter() {
            crate::approach::extra_abilities(g, s, out);
            for (i, p) in s.root.iter().enumerate().filter(|(_, p)| p.rezzed) {
                out.extend(paid(g, (s.id, false, i), p));
            }
        }
    }
}

pub(crate) fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let site = a.site.ok_or("Missing paid source")?;
    let p = g.servers.get(site).ok_or("Invalid paid source")?;
    if site.1 || !p.rezzed || g.side != Side::Corp {
        return Err("Inactive paid source");
    }
    let id = p.id;
    let name = card(id).id.as_str();
    if g.phase == Phase::Action {
        // Click quotes have already been checked by corp::apply.
        if name != "calvin_b4l3y" {
            return Err("Unsupported Corp click ability");
        }
        g.clicks[0] -= 1;
        g.servers.calvin_used.push((site.0, g.serial));
        draw(g, 2);
        return Ok(());
    }
    if g.phase.window().is_none() || paid(g, site, p) != Some(a) {
        return Err("Invalid paid ability");
    }
    if name == "b_1001" {
        g.tags -= 1;
        g.side = Side::Runner;
        g.passed = false;
        crate::run::finish(g);
        return Ok(());
    }
    let step = match name {
        "spin_doctor" => Step::Recycle,
        "moon_pool" => Step::Trash,
        "mavirus" => Step::Recycle, // trashes itself, no selection
        _ => return Err("Unsupported Corp paid ability"),
    };
    if g.run.as_ref().is_some_and(|r| r.server == site.0)
        && site.0.starts_with("remote")
        && g.servers
            .iter()
            .any(|s| s.id == site.0 && s.root.len() == 1 && s.ice.is_empty())
    {
        return Err("Unsupported removal of attacked remote");
    }
    if name == "mavirus" && corp_trash_trigger(g) {
        return Err("Unsupported Corp identity trash trigger");
    }
    g.servers.remove_root(site, true);
    g.passed = false;
    if name == "mavirus" {
        g.archive(id, true);
        g.rig.purge();
        return Ok(());
    }
    g.servers.removed.push(id);
    let prompt = Prompt {
        id,
        resume: g.phase,
        site: None,
        step,
        first: None,
    };
    if name == "moon_pool" && !g.deal.corp.hand.is_empty() {
        prompt.open(g);
        Ok(())
    } else {
        recycle(g, prompt)
    }
}

fn corp_trash_trigger(g: &Game) -> bool {
    card(g.identities[0]).id == "ob_superheavy_logistics_extract_export_excel"
}

// The general turn-start ordering prompt is still owned by corp::start.
// Do not run an effect ahead of another that could change its outcome.
pub(crate) fn start(g: &mut Game) -> Result<(), &'static str> {
    let mut effect = None;
    let mut campaign = false;
    for (site, p) in sources(g) {
        match card(p.id).id.as_str() {
            "nico_campaign" => {
                campaign = true;
                continue;
            }
            "bladderwort" | "refuge_campaign" | "svyatogor_excavator" => {}
            "wall_to_wall"
            | "federal_fundraising"
            | "warm_reception"
            | "la_costa_grid"
            | "cohort_guidance_program"
            | "gaslight"
            | "luana_campos" => return Err("Unsupported Corp turn-start effect"),
            _ => continue,
        }
        if effect.replace((site, p.id)).is_some() {
            return Err("Unsupported mixed Corp turn-start effects");
        }
    }
    // AU Co. participates in trigger ordering even at zero power. A later
    // simultaneous trigger can grant power before the optional filter.
    if (effect.is_some() || campaign)
        && card(g.identities[0]).id == "au_co_the_gold_standard_in_clones"
    {
        return Err("Unsupported AU Co. turn-start order");
    }
    let Some((site, id)) = effect else {
        return Ok(());
    };
    if campaign {
        return Err("Unsupported mixed Corp turn-start effects");
    }
    match card(id).id.as_str() {
        "refuge_campaign" => g.credits[0] += 2,
        "bladderwort" => {
            if g.credits[0] < 4 && card(g.identities[0]).id == "au_co_the_gold_standard_in_clones" {
                return Err("Unsupported Corp damage power trigger");
            }
            g.credits[0] += 1;
            if g.credits[0] <= 4 {
                crate::encounter::damage(g, 1)?
            }
        }
        "svyatogor_excavator" => {
            if installed(g).any(|(other, _)| other != site) {
                Prompt {
                    id,
                    resume: g.phase,
                    site: Some(site),
                    step: Step::Excavate,
                    first: None,
                }
                .open(g);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub(crate) fn anoetic(g: &mut Game, server: &str, tolls: usize) -> Result<bool, &'static str> {
    let mut triggers = sources(g)
        .filter(|(site, p)| site.0 == server && card(p.id).id == "anoetic_void")
        .map(|(site, p)| (site, p.id));
    let Some((site, id)) = triggers.next() else {
        return Ok(false);
    };
    if triggers.next().is_some() || tolls > 0 {
        return Err("Unsupported mixed approach triggers");
    }
    drop(triggers);
    if g.deal.corp.hand.len() < 2 || g.credits[0] < 2 {
        return Ok(false);
    }
    Prompt {
        id,
        resume: g.phase,
        site: Some(site),
        step: Step::OfferEnd,
        first: None,
    }
    .open(g);
    Ok(true)
}

fn installed(g: &Game) -> impl Iterator<Item = (Site, CardId)> + '_ {
    g.servers.iter().flat_map(|s| {
        [(true, &s.ice), (false, &s.root)]
            .into_iter()
            .flat_map(move |(ice, row)| {
                row.iter()
                    .enumerate()
                    .map(move |(i, p)| ((s.id, ice, i), p.id))
            })
    })
}

pub(crate) fn choices(g: &Game, out: &mut Vec<Action>) {
    let p = g.servers.prompt.unwrap();
    let mut pick = Action {
        kind: "select",
        ..Action::default()
    };
    match p.step {
        Step::OfferEnd => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Action::default()
            }));
            return;
        }
        Step::Excavate | Step::Advance(_) => {
            let counters = matches!(p.step, Step::Advance(_));
            pick.purpose = Some(if counters { "advance" } else { "trash" });
            for (site, id) in installed(g) {
                if Some(site) != p.site {
                    out.push(Action {
                        id: Some(id),
                        site: Some(site),
                        ..pick
                    });
                }
            }
            if counters {
                out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
                    id: Some(p.id),
                    rig: Some(i),
                    ..pick
                }));
            }
        }
        Step::Trash | Step::PayEnd => {
            pick.purpose = Some("trash");
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if Some(i) != p.first {
                    out.push(Action {
                        id: Some(id),
                        hand: Some(i),
                        ..pick
                    });
                }
            }
            if matches!(p.step, Step::PayEnd) {
                return;
            }
        }
        Step::Recycle => {
            pick.purpose = Some("recycle");
            for (i, &id) in g.discard[0].iter().enumerate() {
                if Some(i) != p.first && recyclable(g, p, i) {
                    out.push(Action {
                        id: Some(id),
                        archives: Some(i),
                        ..pick
                    });
                }
            }
        }
    }
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: pick.purpose,
        ..Action::default()
    });
}

fn recyclable(g: &Game, p: Prompt, i: usize) -> bool {
    card(p.id).id == "spin_doctor" || !g.archives_public[i]
}

fn recycle(g: &mut Game, p: Prompt) -> Result<(), &'static str> {
    let p = Prompt {
        step: Step::Recycle,
        first: None,
        ..p
    };
    if (0..g.discard[0].len()).any(|i| recyclable(g, p, i)) {
        p.open(g);
        Ok(())
    } else {
        shuffle(g, p, None)
    }
}

// Both cards shuffle even when no card was picked. Each selected copy
// moves to the top of R&D before the shared Fisher-Yates shuffle.
fn shuffle(g: &mut Game, p: Prompt, second: Option<usize>) -> Result<(), &'static str> {
    let moon = card(p.id).id == "moon_pool";
    if moon
        && (p.first.is_some() || second.is_some())
        && card(g.identities[0]).id == "hyoubu_institute_absolute_clarity"
    {
        return Err("Unsupported identity reveal trigger");
    }
    let mut agendas = 0;
    for i in selected(p.first, second) {
        let id = g.discard[0].remove(i);
        g.archives_public.remove(i);
        if card(id).kind == Kind::Agenda {
            agendas += 1
        }
        g.deal.corp.deck.insert(0, id);
    }
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
    if moon && agendas > 0 && (installed(g).next().is_some() || !g.rig.pieces.is_empty()) {
        Prompt {
            step: Step::Advance(agendas),
            first: None,
            ..p
        }
        .open(g);
    } else {
        p.restore(g);
    }
    Ok(())
}

fn selected(first: Option<usize>, second: Option<usize>) -> impl Iterator<Item = usize> {
    first
        .into_iter()
        .chain(second.map(|i| i - usize::from(first.is_some_and(|n| n < i))))
}

fn excavate(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let target = g.servers.get(site).unwrap();
    if target.rezzed && corp_trash_trigger(g) {
        return Err("Unsupported Corp identity trash trigger");
    }
    let old = if site.1 {
        let i = g.servers.sites.iter().position(|s| s.id == site.0).unwrap();
        let s = &mut g.servers.sites[i];
        let p = s.ice.remove(site.2);
        if i >= 3 && s.root.is_empty() && s.ice.is_empty() {
            g.servers.sites.remove(i);
        }
        p
    } else {
        g.servers.remove_root(site, true)
    };
    g.archive(old.id, old.rezzed || old.faceup());
    g.credits[0] += 3;
    Ok(())
}

pub(crate) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let p = g.servers.prompt.ok_or("Missing root prompt")?;
    let mut menu = Vec::new();
    choices(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid root choice");
    }
    match p.step {
        Step::Excavate => {
            if let Some(site) = a.site {
                excavate(g, site)?;
            }
            p.restore(g);
            g.after_start();
        }
        Step::OfferEnd => {
            if a.answer == Some(true) {
                g.credits[0] -= 2;
                Prompt {
                    step: Step::PayEnd,
                    ..p
                }
                .open(g);
            } else {
                g.servers.prompt = None;
                g.side = Side::Runner;
                crate::run::breach(g)?;
            }
        }
        Step::Trash | Step::PayEnd | Step::Recycle => {
            let index = a.hand.or(a.archives);
            // The hand and Archives stay unchanged between the two picks.
            if p.first.is_none()
                && index.is_some()
                && menu.iter().filter(|a| a.kind == "select").count() > 1
            {
                Prompt { first: index, ..p }.open(g);
                return Ok(());
            }
            if matches!(p.step, Step::Recycle) {
                return shuffle(g, p, index);
            }
            if (p.first.is_some() || index.is_some())
                && card(g.identities[0]).id == "au_co_the_gold_standard_in_clones"
            {
                return Err("Unsupported Corp hand trash power trigger");
            }
            for i in selected(p.first, index) {
                let id = g.deal.corp.hand.remove(i);
                g.archive(id, false);
            }
            if matches!(p.step, Step::PayEnd) {
                p.restore(g);
                g.side = Side::Runner;
                crate::run::finish(g);
            } else {
                return recycle(g, p);
            }
        }
        Step::Advance(n) => {
            let counter = if let Some(site) = a.site {
                Some(&mut g.servers.get_mut(site).unwrap().advancement)
            } else {
                a.rig.map(|i| &mut g.rig.pieces[i].advancement)
            };
            if let Some(c) = counter {
                *c = c.checked_add(1).ok_or("Too many counters")?;
            }
            if n > 1 {
                Prompt {
                    step: Step::Advance(n - 1),
                    ..p
                }
                .open(g);
            } else {
                p.restore(g);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    fn options(g: &Game) -> Vec<Action> {
        let mut out = vec![];
        g.actions(&mut out);
        out
    }

    fn pick(g: &mut Game, kind: &str) {
        let a = options(g).into_iter().find(|a| a.kind == kind).unwrap();
        g.apply(a).unwrap();
    }

    fn remote(hand: &[&str]) -> Game {
        let mut g = test_game(Side::Corp, hand, 3, 12);
        let a = options(&g)
            .into_iter()
            .find(|a| a.hand == Some(0) && a.server == Some("new"))
            .unwrap();
        g.apply(a).unwrap();
        pick(&mut g, "rez");
        g
    }

    #[test]
    fn au_co_must_order_with_bladderwort_even_without_power() {
        let mut g = remote(&["bladderwort"]);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let before = g.credits;
        assert_eq!(start(&mut g), Err("Unsupported AU Co. turn-start order"));
        assert_eq!(g.credits, before);
    }

    #[test]
    fn spin_doctor_draws_then_recycles_original_slots_in_selection_order() {
        let mut g = remote(&["spin_doctor"]);
        assert_eq!(g.deal.corp.hand.len(), 2);
        let one = id("palisade").unwrap();
        let two = id("hedge_fund").unwrap();
        g.archive(one, false);
        g.archive(two, true);
        g.samples = Some(vec![]);
        let mut expected = vec![one, two];
        expected.extend(&g.deal.corp.deck);
        g.deal.chance.clone().shuffle(&mut expected);
        pick(&mut g, "ability");
        assert_eq!(g.servers.removed, [id("spin_doctor").unwrap()]);
        let picks = options(&g);
        g.apply(picks[1]).unwrap();
        assert_eq!(g.discard[0], [one, two]);
        assert!(g.apply(picks[1]).is_err());
        g.apply(picks[0]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.corp.deck, expected);
        assert!(g.archives_public.is_empty());
        assert_eq!(
            g.samples.unwrap(),
            (2..=expected.len()).rev().collect::<Vec<_>>()
        );
    }

    #[test]
    fn moon_pool_filters_facedown_archives_and_can_place_both_counters_on_the_same_ice() {
        let mut g = remote(&["moon_pool", "diviner", "offworld_office", "send_a_message"]);
        g.archive(id("hedge_fund").unwrap(), true);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "play");
        pick(&mut g, "ability");
        pick(&mut g, "select");
        assert_eq!(g.deal.corp.hand.len(), 2);
        pick(&mut g, "select");
        assert_eq!(
            options(&g).iter().map(|a| a.archives).collect::<Vec<_>>(),
            [Some(1), Some(2), None]
        );
        pick(&mut g, "select");
        pick(&mut g, "select");
        assert_eq!(g.discard[0], [id("hedge_fund").unwrap()]);
        for _ in 0..2 {
            assert_eq!(options(&g)[0].purpose, Some("advance"));
            pick(&mut g, "select");
        }
        assert_eq!(g.servers.sites[0].ice[0].advancement, 2);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn anoetic_void_ends_a_run_only_after_paying_and_trashing_both_copies() {
        let mut g = remote(&["anoetic_void", "hedge_fund", "hedge_fund"]);
        g.active = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.run = Some(crate::run::Run::default());
        g.run.as_mut().unwrap().server = "remote1";
        let before = g.credits[0];
        crate::run::breach(&mut g).unwrap();
        let yes = options(&g)[0];
        assert_eq!(yes.answer, Some(true));
        g.apply(yes).unwrap();
        assert_eq!(g.credits[0], before - 2);
        pick(&mut g, "select");
        assert!(g.run.is_some());
        assert_eq!(g.deal.corp.hand.len(), 2);
        assert_eq!(options(&g).len(), 1);
        pick(&mut g, "select");
        assert!(g.run.is_none());
        assert_eq!(g.archives_public, [false, false]);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
    }

    #[test]
    fn sole_excavator_target_is_optional_and_facedown_trash_precedes_the_mandatory_draw() {
        let mut g = remote(&["svyatogor_excavator", "diviner"]);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "play");
        let before = g.credits[0];
        g.phase = Phase::Start;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        assert_eq!(g.phase, Phase::RootChoice);
        assert_eq!(options(&g).len(), 2);
        assert!(g.deal.corp.hand.is_empty());
        pick(&mut g, "select");
        assert_eq!(g.deal.corp.hand.len(), 1);
        assert_eq!(g.credits[0], before + 3);
        assert_eq!(g.archives_public, [false]);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn mirrormorph_stops_before_an_unsupported_third_distinct_action() {
        let mut g = test_game(Side::Corp, &[], 5, 0);
        g.identities[0] = id("mirrormorph_endless_iteration").unwrap();
        pick(&mut g, "credit");
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "draw");
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        let purge = options(&g).into_iter().find(|a| a.kind == "purge").unwrap();
        assert_eq!(
            g.apply(purge),
            Err("Unsupported Mirrormorph third distinct action")
        );
        assert_eq!(g.clicks[0], 3);
        pick(&mut g, "credit");
        assert_eq!(g.phase, Phase::Response);
    }
}
