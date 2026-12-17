//! Ob searches the real stack of R&D cards only after a positive response.
//! The accepted card is held aside during the shuffle and never enters HQ.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::roots::YakovSource;
use crate::servers::roots::turn::{self, AfterTrash};
use crate::servers::{self, Site};

const ID: &str = "ob_superheavy_logistics_extract_export_excel";

#[derive(Debug, Clone, Copy)]
enum Yakov {
    Order(CardId, Option<Site>),
    AfterOb,
}

// The effect that caused the trash determines the continuation. The
// physical card that went to Archives only determines Ob's search price.
#[derive(Debug, Clone, Copy)]
enum After {
    Ability,
    Turn(AfterTrash),
    Ice(crate::approach::AfterTrash),
    Letheia(Site, usize),
    Hype(u32),
    Azef(u32),
    Kimberlite,
    Lamplighter,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Offer {
    pub(crate) resume: Phase,
    trigger: CardId,
    after: After,
    yakov: Option<Yakov>,
    inert: bool,
    searching: bool,
    pub(crate) held: Option<CardId>,
}

impl Offer {
    pub(crate) fn run_phase(self) -> &'static str {
        match self.after {
            After::Lamplighter => "breach",
            _ => self.resume.name(),
        }
    }
}

pub(crate) fn available(g: &Game) -> bool {
    super::corp(g) == ID && g.identity.corp_used != Some(g.serial)
}

fn begin(g: &mut Game, trigger: CardId, after: After, yakov: Option<YakovSource>) -> bool {
    if !available(g) {
        return false;
    }
    g.identity.ob = Some(Offer {
        resume: g.phase,
        trigger,
        after,
        yakov: yakov.map(|(id, site)| Yakov::Order(id, site)),
        inert: matches!(after, After::Turn(_)) && runner_trash(trigger),
        searching: false,
        held: None,
    });
    g.side = Side::Corp;
    g.phase = Phase::Identity;
    true
}

pub(crate) fn pause(g: &mut Game, trigger: CardId) -> bool {
    begin(g, trigger, After::Ability, None)
}

pub(crate) fn lamplighter(g: &mut Game, _: Action) -> Result<(), &'static str> {
    // The only sibling in this window is Yakov's credit gain.
    let id = *g.discard[0].last().ok_or("Missing Lamplighter trash")?;
    if card(id).id != "lamplighter" || g.identity.ob.is_some() {
        return Err("Invalid nested Lamplighter trash");
    }
    if begin(g, id, After::Lamplighter, None) {
        return Ok(());
    }
    crate::reactions::resume(g)
}

// These printed effects match their own trash even when the Corp
// trashes the card. Manual priority orders them before the condition
// (trashed by the Runner) is checked at resolution.
pub(crate) fn runner_trash(trigger: CardId) -> bool {
    matches!(
        card(trigger).id.as_str(),
        "calvin_b4l3y" | "nanoetching_matrix" | "vaporframe_fabricator" | "public_access_plaza"
    )
}

pub(crate) fn pause_turn(
    g: &mut Game,
    trigger: CardId,
    after: AfterTrash,
    yakov: Option<YakovSource>,
) -> bool {
    begin(g, trigger, After::Turn(after), yakov)
}

pub(crate) fn ordering(g: &Game) -> bool {
    g.identity
        .ob
        .is_some_and(|o| o.inert || matches!(o.yakov, Some(Yakov::Order(..))))
}

// A trashed Yákov is already in Archives when the Corp picks the order.
fn order(g: &Game, offer: Offer) -> Option<[Action; 2]> {
    let ob = Action {
        kind: "choice",
        purpose: Some("order"),
        trigger: Some("trash"),
        id: Some(g.identities[0]),
        ..Action::default()
    };
    if offer.inert {
        let source = Action {
            id: Some(offer.trigger),
            archives: Some(g.discard[0].len() - 1),
            ..ob
        };
        return Some([source, ob]);
    }
    let Yakov::Order(id, site) = offer.yakov? else {
        return None;
    };
    let yakov = Action {
        id: Some(id),
        site,
        archives: site.is_none().then(|| g.discard[0].len() - 1),
        ..ob
    };
    Some([ob, yakov])
}

pub(crate) fn pause_ice(
    g: &mut Game,
    trigger: CardId,
    after: crate::approach::AfterTrash,
    yakov: Option<YakovSource>,
) -> bool {
    begin(g, trigger, After::Ice(after), yakov)
}

pub(crate) fn pause_letheia(g: &mut Game, trigger: CardId, site: Site, position: usize) -> bool {
    begin(g, trigger, After::Letheia(site, position), None)
}

pub(crate) fn pause_azef(
    g: &mut Game,
    trigger: CardId,
    instance: u32,
    yakov: Option<YakovSource>,
) -> bool {
    begin(g, trigger, After::Azef(instance), yakov)
}

pub(crate) fn pause_kimberlite(g: &mut Game, trigger: CardId) -> bool {
    begin(g, trigger, After::Kimberlite, None)
}

pub(crate) fn pause_hype(g: &mut Game, trigger: CardId, target: u32) -> bool {
    begin(g, trigger, After::Hype(target), None)
}

fn candidates(g: &Game, offer: Offer) -> impl Iterator<Item = (usize, CardId)> + '_ {
    let cost = card(offer.trigger).cost.unwrap_or(0) - 1;
    g.deal
        .corp
        .deck
        .iter()
        .copied()
        .enumerate()
        .filter(move |&(_, id)| {
            let c = card(id);
            c.kind != Kind::Agenda && c.cost == Some(cost) && servers::can_install(g, id)
        })
}

pub(super) fn menu(g: &Game, offer: Offer, out: &mut Vec<Action>) {
    if let Some(choices) = order(g, offer) {
        out.extend(choices);
        return;
    }
    let choice = Action {
        kind: "choice",
        ..Default::default()
    };
    if !offer.searching {
        out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            ..choice
        }));
        return;
    }
    let install = Action {
        purpose: Some("install"),
        ..choice
    };
    if let Some(id) = offer.held {
        servers::quotes(
            g,
            Action {
                id: Some(id),
                ..install
            },
            out,
        );
        for a in out {
            a.id = None;
            a.credit_cost = Some(0);
        }
        return;
    }
    for (slot, id) in candidates(g, offer) {
        out.push(Action {
            kind: "select",
            id: Some(id),
            credit_cost: Some(0),
            stack_slot: Some(slot),
            ..install
        });
    }
    out.sort_by_key(|a| a.id);
    out.push(Action {
        mode: Some("decline"),
        ..install
    });
}

pub(crate) fn resume(g: &mut Game, offer: Offer) -> Result<(), &'static str> {
    g.identity.ob = None;
    g.phase = offer.resume;
    if matches!(offer.yakov, Some(Yakov::AfterOb)) {
        g.credits[0] += 2;
    }
    match offer.after {
        After::Azef(instance) => return crate::corp::agendas::after_azef(g, instance),
        After::Kimberlite => return crate::corp::agendas::after_kimberlite(g, offer.trigger),
        After::Turn(after) => return turn::after_ob(g, offer.trigger, after),
        After::Ice(after) => return after.resume(g),
        After::Letheia(site, position) => {
            return servers::roots::after_letheia(g, offer.trigger, site, position);
        }
        After::Hype(target) => return servers::roots::hype_advance(g, target),
        After::Lamplighter => return crate::reactions::resume(g),
        After::Ability => {}
    }
    match card(offer.trigger).id.as_str() {
        "mavirus" => return crate::rig::purge(g),
        "regolith_mining_license" => g.phase = Phase::Response,
        "humanoid_resources" => servers::roots::humanoid::after_trash(g, offer.trigger),
        "charlotte_cacador" => g.credits[0] += 3,
        "bass_ch1r180g4" => {
            g.clicks[0] += 2;
            g.phase = Phase::Response;
        }
        "event_horizon" => {
            g.side = Side::Runner;
            return crate::rig::Stop::Nested.attempt(g);
        }
        _ => return Err("Unsupported Ob continuation"),
    }
    Ok(())
}

fn shuffle(g: &mut Game, offer: Offer) -> Result<(), &'static str> {
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
    if offer.held.is_none() {
        return resume(g, offer);
    }
    g.identity.ob = Some(offer);
    Ok(())
}

pub(super) fn apply(g: &mut Game, mut offer: Offer, a: Action) -> Result<(), &'static str> {
    if let Some(choices) = order(g, offer) {
        if !choices.contains(&a) {
            return Err("Invalid Ob trash order");
        }
        if offer.inert {
            // Either order leaves only Ob's yes/no question. No Runner
            // trash benefit can resolve after the Corp's own action.
            offer.inert = false;
        } else if a == choices[0] {
            offer.yakov = Some(Yakov::AfterOb);
        } else {
            g.credits[0] += 2;
            offer.yakov = None;
        }
        g.identity.ob = Some(offer);
        return Ok(());
    }
    if !offer.searching {
        if !a.answer.ok_or("Missing Ob response")? {
            return resume(g, offer);
        }
        g.identity.corp_used = Some(g.serial);
        offer.searching = true;
        if candidates(g, offer).next().is_none() {
            return shuffle(g, offer);
        }
        g.identity.ob = Some(offer);
        return Ok(());
    }
    if let Some(id) = offer.held {
        servers::install(g, Action { id: Some(id), ..a })?;
        if g.phase != Phase::Replace {
            return after_install(g, offer);
        }
        return Ok(());
    }
    if let Some(i) = a.stack_slot {
        if !candidates(g, offer).any(|(slot, id)| slot == i && a.id == Some(id)) {
            return Err("Invalid Ob target");
        }
        offer.held = Some(g.deal.corp.deck.remove(i));
    } else if a.mode != Some("decline") {
        return Err("Missing Ob target");
    }
    shuffle(g, offer)
}

pub(crate) fn after_install(g: &mut Game, offer: Offer) -> Result<(), &'static str> {
    if g.servers.prompt.is_some() {
        return Err("Unsupported suspended Ob install effect");
    }
    if crate::rig::resources::during_ob(g, offer)? {
        return Ok(());
    }
    let id = offer.held.ok_or("Missing Ob card")?;
    let ice = card(id).kind == Kind::Ice;
    let site: Site = g
        .servers
        .iter()
        .find_map(|s| {
            let row = if ice { &s.ice } else { &s.root };
            row.last()
                .filter(|p| p.instance == g.servers.installed_count && p.id == id)
                .map(|_| (s.id, ice, row.len() - 1))
        })
        .ok_or("Missing Ob install")?;
    if ice
        && let Some(run) = &g.run
        && run.server == site.0
    {
        if matches!(
            offer.after,
            After::Ice(crate::approach::AfterTrash::Mic(Phase::ApproachIce))
        ) && run.position == site.2 + 1
        {
            return Err("Unsupported Ob replacement of the approached M.I.C.");
        }
        if run.encounter.is_some() && card(id).id == "rime" {
            return Err("Unsupported Ob Rime boost during an encounter");
        }
    }
    g.identity.ob = None;
    g.phase = offer.resume;
    // Ob waives the printed credits, but the Corp must be offered the
    // additional cost even if it cannot pay. The card is now on the board.
    if matches!(
        card(id).id.as_str(),
        "bloop" | "piranhas" | "valentao" | "plutus"
    ) {
        return servers::roots::utility::ob_cost(g, site, offer);
    }
    if ice {
        servers::check_ice_rez(g, id)?;
        g.servers.get_mut(site).unwrap().rezzed = true;
        if g.active == Side::Corp
            && g.run.is_none()
            && card(g.identities[1]).id == crate::rig::offers::BARRY
        {
            g.identity.ob_rez = Some(offer);
        } else if card(id).id == "stavka" {
            if let Some(run) = g.run.as_mut() {
                if matches!(offer.after, After::Ice(crate::approach::AfterTrash::Fired)) {
                    run.ob_rez = Some(offer);
                }
            } else {
                g.identity.ob_rez = Some(offer);
            }
        }
        servers::after_ice_rez(g, site)?;
        if crate::rig::offers::waiting_for_barry(g) {
            if g.run.as_ref().is_some_and(|run| run.ob_rez.is_some()) {
                return Err("Unsupported Barry during a nested Stavka rez");
            }
            g.identity.ob_rez = Some(offer);
            return Ok(());
        }
        let pending = match g.run.as_mut() {
            Some(run) => &mut run.ob_rez,
            None => &mut g.identity.ob_rez,
        };
        if pending.is_some() {
            if g.phase == Phase::IceRez && g.servers.rez_offer == Some(site) {
                return Ok(());
            }
            *pending = None;
        }
    } else if !crate::rig::fire::blank(g, site.0) && !crate::corp::rez_timing(g, &card(id).id) {
        // Ob reveals the installed replacement when it cannot be rezzed.
        g.servers.get_mut(site).unwrap().seen = true;
    } else {
        servers::roots::rez(g, site, 0)?;
        // A root's own rez effect and the listeners matched by this rez
        // resolve before the original trash instruction can continue.
        if g.phase == Phase::RootChoice && crate::reactions::resolving(g, "rez") {
            if g.identity.ob_rez.is_some() {
                return Err("Unsupported nested Ob rez order");
            }
            g.identity.ob_rez = Some(offer);
            return Ok(());
        }
    }
    if g.winner.is_some() {
        return Ok(());
    }
    if g.phase != offer.resume {
        return Err("Unsupported suspended Ob rez effect");
    }
    resume(g, offer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    fn choose(g: &mut Game, pick: impl Fn(&Action) -> bool) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let a = menu.into_iter().find(pick).unwrap();
        g.apply(a).unwrap();
    }

    fn install(g: &mut Game, target: &str) {
        let print = id(target).unwrap();
        g.deal.corp.deck = vec![print, id("hedge_fund").unwrap()];
        choose(g, |a| a.answer == Some(true));
        choose(g, |a| a.id == Some(print));
        let destination = if card(print).kind == Kind::Ice {
            "hq"
        } else {
            "new"
        };
        choose(g, |a| a.server == Some(destination));
    }

    // Match the actual turn-start parent. The trashed card may itself be
    // waiting to pay out, but its replacement must never inherit that match.
    fn start_excavation(g: &mut Game, trigger: &str) {
        let excavator = id("svyatogor_excavator").unwrap();
        let victim = id(trigger).unwrap();
        for print in [excavator, victim] {
            g.deal.corp.hand.push(print);
            g.phase = Phase::Action;
            choose(g, |a| a.id == Some(print) && a.server == Some("new"));
            g.servers.sites.last_mut().unwrap().root[0].rezzed = true;
        }
        g.phase = Phase::Start;
        g.clicks[0] = 3;
        g.turn_start_reactions().unwrap();
        if crate::reactions::ordering(g) {
            choose(g, |a| {
                a.trigger == Some("turnStart") && a.id == Some(excavator)
            });
        }
        choose(g, |a| a.purpose == Some("trash") && a.id == Some(victim));
        assert_eq!(g.discard[0], [victim]);
        assert!(crate::reactions::current(g, "turnStart"));
    }

    fn excavate(trigger: &str, target: &str) -> Game {
        let mut g = test_game(Side::Corp, &[], 3, 5);
        g.identities[0] = id(ID).unwrap();
        start_excavation(&mut g, trigger);
        install(&mut g, target);
        g
    }

    #[test]
    fn barry_waits_for_corp_rez_but_precedes_excavator_including_decline() {
        for ice in ["envelopment", "piranhas"] {
            let mut g = test_game(Side::Corp, &[], 3, 5);
            g.identities = [id(ID).unwrap(), id(crate::rig::offers::BARRY).unwrap()];
            g.deal.runner.hand = vec![id("daily_casts").unwrap()];
            start_excavation(&mut g, "superdeep_borehole");
            install(&mut g, ice);
            if ice == "piranhas" {
                choose(&mut g, |a| a.answer == Some(true));
                assert_eq!(g.bad_pub, 1);
            } else {
                assert_eq!(g.servers.get(("hq", true, 0)).unwrap().power, 4);
            }
            assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
            assert_eq!(g.credits[0], 5);
            for accept in [true, false] {
                let mut branch = g.clone();
                choose(&mut branch, |a| a.hand.is_some() == accept);
                assert_eq!(branch.side, Side::Corp);
                assert_eq!(branch.phase, Phase::Response);
                assert_eq!(branch.credits[0], 8);
                assert_eq!(branch.clicks, g.clicks);
                assert_eq!(branch.deal.runner.hand.is_empty(), accept);
                assert!(branch.identity.ob_rez.is_none());
            }
        }
    }

    #[test]
    fn ob_waits_for_both_rez_effects_before_paying_excavator() {
        let mut g = test_game(Side::Corp, &["working_prototype"], 3, 10);
        choose(&mut g, |a| a.server == Some("new"));
        choose(&mut g, |a| a.kind == "rez");
        g.identities[0] = id(ID).unwrap();
        g.phase = Phase::Start;
        let before = g.credits[0];
        let first = ("remote1", false, 0);
        let power = g.servers.get(first).unwrap().power;
        start_excavation(&mut g, "anthill_excavation_contract");
        install(&mut g, "regolith_mining_license");
        let second = ("remote4", false, 0);
        assert_eq!(g.credits[0], before);
        assert_eq!(g.servers.get(second).unwrap().credit, 0);
        for site in [first, second] {
            let mut branch = g.clone();
            choose(&mut branch, |a| {
                a.trigger == Some("rez") && a.site == Some(site)
            });
            assert_eq!(branch.servers.get(first).unwrap().power, power + 1);
            assert_eq!(branch.servers.get(second).unwrap().credit, 15);
            assert_eq!(
                (branch.phase, branch.credits[0]),
                (Phase::Response, before + 3)
            );
            assert!(
                branch.identity.ob_rez.is_none() && !crate::reactions::resolving(&branch, "rez")
            );
        }
    }

    #[test]
    fn ob_reveals_restricted_assets_but_respects_their_different_rez_windows() {
        let mut g = excavate("mercia_b4ll4rd", "daily_quest");
        let site = ("remote3", false, 0);
        let quest = g.servers.get(site).unwrap();
        assert!(quest.seen && !quest.rezzed);
        assert_eq!((g.phase, g.credits[0]), (Phase::Response, 8));
        choose(&mut g, |a| a.kind == "rez" && a.site == Some(site));
        assert!(g.servers.get(site).unwrap().rezzed);
        assert_eq!(g.credits[0], 7);

        let site = ("remote1", false, 0);
        for active in [Side::Corp, Side::Runner] {
            let mut g = test_game(Side::Corp, &[], 3, 5);
            g.identities[0] = id(ID).unwrap();
            g.active = active;
            g.phase = Phase::End;
            assert!(pause(&mut g, id("mavirus").unwrap()));
            install(&mut g, "front_company");
            let source = g.servers.get(site).unwrap();
            assert_eq!(source.rezzed, active == Side::Corp);
            assert!(source.rezzed || source.seen);
            assert_eq!(g.credits[0], 5);
        }
    }

    #[test]
    fn ob_liability_is_optional_and_paid_once_before_excavator_income() {
        let site = ("hq", true, 0);
        for name in ["piranhas", "valentao"] {
            let g = excavate("superdeep_borehole", name);
            assert_eq!((g.phase, g.credits[0]), (Phase::RootChoice, 5));
            assert!(!g.servers.get(site).unwrap().seen);
            let mut decline = g.clone();
            choose(&mut decline, |a| a.answer == Some(false));
            let ice = decline.servers.get(site).unwrap();
            assert!(!ice.rezzed && ice.seen);
            assert_eq!((decline.bad_pub, decline.credits[0]), (0, 8));
            for (tags, publicity) in [(0, true), (1, true), (1, false)] {
                let mut branch = g.clone();
                branch.tags = tags;
                choose(&mut branch, |a| a.answer == Some(true));
                if tags > 0 {
                    assert!(!branch.servers.get(site).unwrap().rezzed);
                    choose(&mut branch, |a| a.first_option == Some(publicity));
                }
                assert!(branch.servers.get(site).unwrap().rezzed);
                assert_eq!(branch.bad_pub, u8::from(publicity));
                assert_eq!(branch.tags, tags - u8::from(!publicity));
                assert_eq!((branch.phase, branch.credits[0]), (Phase::Response, 8));
            }
        }
    }

    #[test]
    fn ob_unaffordable_cost_reveals_and_plutus_waits_for_all_three_cards() {
        for (trigger, target, site) in [
            ("wall_to_wall", "plutus", ("remote3", false, 0)),
            ("refuge_campaign", "bloop", ("hq", true, 0)),
        ] {
            let mut g = excavate(trigger, target);
            choose(&mut g, |a| a.answer == Some(true));
            let stuck = g.servers.get(site).unwrap();
            assert!(!stuck.rezzed && stuck.seen);
            assert_eq!((g.phase, g.credits[0]), (Phase::Response, 8));
        }
        let mut g = excavate("wall_to_wall", "plutus");
        let site = ("remote3", false, 0);
        g.deal.corp.hand = vec![id("tithe").unwrap(); 3];
        choose(&mut g, |a| a.answer == Some(true));
        for slot in [1, 2, 0] {
            assert!(!g.servers.get(site).unwrap().rezzed);
            assert_eq!(g.credits[0], 5);
            choose(&mut g, |a| a.hand == Some(slot));
        }
        assert!(g.servers.get(site).unwrap().rezzed);
        assert_eq!(&g.discard[0][1..], &[id("tithe").unwrap(); 3]);
        assert_eq!((g.phase, g.credits[0]), (Phase::Response, 8));
    }
}
