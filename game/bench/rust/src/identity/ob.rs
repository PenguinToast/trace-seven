//! Ob searches the real stack of R&D cards only after a positive response.
//! The accepted card is held aside during the shuffle and never enters HQ.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::roots::YakovSource;
use crate::servers::roots::turn::{self, AfterTrash};
use crate::servers::{self, Site};

const ID: &str = "ob_superheavy_logistics_extract_export_excel";

// The effect that caused the trash determines the continuation. The
// physical card that went to Archives only determines Ob's search price.
#[derive(Debug, Clone, Copy)]
pub(crate) enum After {
    Ability,
    Harvester(u8),
    AccessEncounter(std::num::NonZeroU32),
    Turn(AfterTrash),
    Ice(crate::approach::AfterTrash),
    InterruptedRez,
    Letheia(Site, usize),
    Hype(u32),
    Azef(u32),
    Kimberlite,
    Lamplighter,
    TrashWindow,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Offer {
    pub(crate) resume: Phase,
    // A displaced paid window still resumes at its original priority.
    // Only a displacement that predates the cost changes its public timing.
    movement: bool,
    trigger: CardId,
    after: After,
    searching: bool,
    pub(crate) held: Option<CardId>,
}

impl Offer {
    pub(crate) fn advances(self, instance: u32) -> bool {
        matches!(self.after, After::Hype(target) if target == instance)
    }

    pub(crate) fn run_phase(self) -> &'static str {
        match self.after {
            After::Lamplighter => "breach",
            _ if self.resume == Phase::AccessChoice => "breach",
            _ if self.movement => "movement",
            _ => self.resume.name(),
        }
    }
}

pub(crate) fn available(g: &Game) -> bool {
    super::corp(g) == ID && g.identity.corp_used != Some(g.serial)
}

fn offer(g: &Game, trigger: CardId, after: After) -> Offer {
    Offer {
        resume: g.phase,
        movement: match g.phase {
            Phase::EncounterIce => g.run.as_ref().is_some_and(|r| r.encounter.is_none()),
            Phase::ApproachIce => crate::approach::vacant(g),
            _ => false,
        },
        trigger,
        after,
        searching: false,
        held: None,
    }
}

fn begin(g: &mut Game, trigger: CardId, after: After) -> bool {
    if !available(g) {
        return false;
    }
    g.identity.ob = Some(offer(g, trigger, after));
    g.side = Side::Corp;
    g.phase = Phase::Identity;
    true
}

#[cfg(test)]
pub(crate) fn pause(g: &mut Game, trigger: CardId) -> bool {
    begin(g, trigger, After::Ability)
}

pub(crate) fn lamplighter(g: &mut Game, _: Action) -> Result<(), &'static str> {
    // The only sibling in this window is Yakov's credit gain.
    let id = *g.discard[0].last().ok_or("Missing Lamplighter trash")?;
    if card(id).id != "lamplighter" || g.identity.ob.is_some() {
        return Err("Invalid nested Lamplighter trash");
    }
    if begin(g, id, After::Lamplighter) {
        return Ok(());
    }
    crate::reactions::resume(g)
}

// Capture the offer before paying a cost that can change the run position.
pub(crate) fn prepare_trash(g: &Game, site: Site, after: After) -> Result<Offer, &'static str> {
    let trigger = g.servers.get(site).ok_or("Missing Ob trash target")?.id;
    Ok(offer(g, trigger, after))
}

pub(crate) fn trash(
    g: &mut Game,
    site: Site,
    after: After,
) -> Result<Option<servers::Installed>, &'static str> {
    trash_prepared(g, site, prepare_trash(g, site, after)?)
}

// Match all effects on this trash receipt before anybody resolves.
// The receipt owns the instruction that follows these reactions.
// In particular Yákov can leave play during the replacement card's rez.
// A returned installation belongs to the caller's synchronous path.
// Otherwise the order or Ob question owns the saved continuation.
pub(crate) fn trash_prepared(
    g: &mut Game,
    site: Site,
    receipt: Offer,
) -> Result<Option<servers::Installed>, &'static str> {
    use crate::reactions::{self, Source, Window};
    let (old, yakov) = servers::roots::trash_for_ob(g, site);
    // An accessed card that trashes itself is revealed even if unrezzed.
    if matches!(receipt.after, After::AccessEncounter(_)) {
        *g.archives_public
            .last_mut()
            .ok_or("Missing access receipt")? = true;
    }
    let trigger = old.id;
    let ob = old.rezzed && available(g);
    let printed = reactions::triggers(trigger).trash;
    if !(ob || printed && yakov.is_some()) {
        pay_yakov(g, yakov)?;
        return Ok(Some(old));
    }
    let mut w = Window::ob_trash(receipt);
    let archived = || {
        Source::archive(
            g,
            g.discard[0]
                .len()
                .checked_sub(1)
                .ok_or("Missing trash receipt")?,
        )
    };
    if printed {
        // These intrinsic abilities require Runner trash for their payout.
        w.push(archived()?, "trash", |g, _| reactions::resume(g));
    }
    if ob {
        w.push(Source::identity(g, Side::Corp), "trash", |g, _| {
            let parent = reactions::ob_trash(g).ok_or("Missing trash parent")?;
            g.identity.ob = Some(Offer {
                after: After::TrashWindow,
                ..parent
            });
            Ok(())
        });
    }
    if let Some(source) = yakov {
        add_yakov(g, &mut w, source)?;
    }
    w.start(g)?;
    Ok(None)
}

fn add_yakov(
    g: &Game,
    w: &mut crate::reactions::Window,
    (id, site): YakovSource,
) -> Result<(), &'static str> {
    use crate::reactions::{self, Source};
    let source = match site {
        Some(s) => Source::installed(g, s)?,
        None => Source::removed_root(g, id)?,
    };
    w.push(source, "trash", |g, _| {
        g.credits[0] += 2;
        reactions::resume(g)
    });
    Ok(())
}

// A single fixed listener completes synchronously. Preserve the interrupted
// phase and seat, including when the trashed card was never rezzed.
fn pay_yakov(g: &mut Game, yakov: Option<YakovSource>) -> Result<(), &'static str> {
    if let Some(source) = yakov {
        let mut w = crate::reactions::Window::nested(g, "trash", g.phase, |_| Ok(()));
        add_yakov(g, &mut w, source)?;
        w.start(g)?;
    }
    Ok(())
}

pub(crate) fn ordering(g: &Game) -> bool {
    crate::reactions::ordering(g) && crate::reactions::ob_trash(g).is_some()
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
    match offer.after {
        After::Azef(instance) => return crate::corp::agendas::after_azef(g, instance),
        After::Kimberlite => return crate::corp::agendas::after_kimberlite(g, offer.trigger),
        After::Turn(after) => return turn::after_ob(g, offer.trigger, after),
        After::Ice(after) => return after.resume(g),
        After::InterruptedRez => return crate::reactions::restore_interrupt(g, "rez"),
        After::Letheia(site, position) => {
            return servers::roots::after_letheia(g, offer.trigger, site, position);
        }
        After::Hype(target) => return servers::roots::hype_advance(g, target),
        After::Lamplighter | After::TrashWindow => return crate::reactions::resume(g),
        After::AccessEncounter(target) => {
            return crate::run::breach_cards::resume_ganked(g, target);
        }
        After::Harvester(stored) => {
            g.credits[0] += i16::from(stored);
            return Ok(());
        }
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
        return servers::ob_install(g, Action { id: Some(id), ..a });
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

pub(crate) fn rez_installed(g: &mut Game, offer: Offer, site: Site) -> Result<(), &'static str> {
    let id = offer.held.ok_or("Missing Ob card")?;
    let ice = site.1;
    if ice
        && let Some(run) = &g.run
        && run.server == site.0
    {
        if matches!(
            crate::reactions::ob_trash(g).unwrap_or(offer).after,
            After::Ice(crate::approach::AfterTrash::Mic(Phase::ApproachIce))
        ) && run.position == site.2 + 1
        {
            return Err("Unsupported Ob replacement of the approached M.I.C.");
        }
        if run.encounter.is_some() && card(id).id == "rime" {
            return Err("Unsupported Ob Rime boost during an encounter");
        }
    }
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
        let after = servers::roots::rez::AfterRez::Ob(offer);
        return servers::roots::rez::single(g, site, after);
    } else if !crate::rig::fire::blank(g, site.0) && !crate::corp::rez_timing(g, &card(id).id) {
        // Ob reveals the installed replacement when it cannot be rezzed.
        g.servers.get_mut(site).unwrap().seen = true;
    } else {
        return servers::roots::rez_with(g, site, 0, servers::roots::rez::AfterRez::Ob(offer));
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
        assert!(crate::reactions::resolving(g, "turnStart"));
        assert!(crate::reactions::current(g, "trash"));
        assert_eq!(crate::reactions::ob_trash(g).unwrap().trigger, victim);
    }

    fn excavate(trigger: &str, target: &str) -> Game {
        let mut g = test_game(Side::Corp, &[], 3, 5);
        g.identities[0] = id(ID).unwrap();
        start_excavation(&mut g, trigger);
        install(&mut g, target);
        g
    }

    #[test]
    fn mavirus_cost_waits_for_both_orders_before_purge() {
        let mut g = test_game(Side::Corp, &["mavirus", "yakov_erikovich_avdakov"], 3, 12);
        g.identities[0] = id(ID).unwrap();
        for _ in 0..2 {
            choose(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
            if g.phase == Phase::Replace {
                choose(&mut g, |a| a.mode == Some("decline"));
            }
            choose(&mut g, |a| a.kind == "rez");
            if g.servers.sites[0].root.len() == 1 {
                choose(&mut g, |a| a.kind == "continue");
                choose(&mut g, |a| a.kind == "continue");
            }
        }
        let before = g.credits[0];
        g.scored[0].push(id("cyberdex_sandbox").unwrap());
        choose(&mut g, |a| {
            a.kind == "ability" && a.id == id("mavirus").ok()
        });
        let mut options = vec![];
        g.actions(&mut options);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].id, id(ID).ok());
        assert_eq!(options[1].site, Some(("hq", false, 0)));
        for (index, a) in options.into_iter().enumerate() {
            let mut b = g.clone();
            b.apply(a).unwrap();
            assert_eq!(b.credits[0], before + 2 * index as i16);
            choose(&mut b, |a| a.answer == Some(false));
            // Only now can the purge pay Cyberdex Sandbox.
            assert_eq!(b.credits[0], before + 6);
            assert_eq!((b.phase, b.side), (Phase::Response, Side::Corp));
        }
    }

    #[test]
    fn mavirus_waits_for_the_grid_install_window_before_ob_rez_and_purge() {
        let mut g = test_game(Side::Corp, &["tranquility_home_grid", "mavirus"], 3, 12);
        g.identities[0] = id(ID).unwrap();
        for server in ["new", "remote1"] {
            choose(&mut g, |a| a.hand == Some(0) && a.server == Some(server));
            if server == "remote1" {
                choose(&mut g, |a| a.mode == Some("decline"));
            }
            choose(&mut g, |a| a.kind == "rez");
            if server == "new" {
                choose(&mut g, |a| a.kind == "continue");
                choose(&mut g, |a| a.kind == "continue");
            }
        }
        g.serial += 1;
        g.active = Side::Runner;
        g.scored[0].push(id("cyberdex_sandbox").unwrap());
        let mine = id("regolith_mining_license").unwrap();
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.deck = vec![mine, hedge];
        let before = g.credits[0];
        choose(&mut g, |a| {
            a.kind == "ability" && a.id == id("mavirus").ok()
        });
        choose(&mut g, |a| a.answer == Some(true));
        choose(&mut g, |a| a.id == Some(mine));
        choose(&mut g, |a| a.server == Some("remote1"));
        choose(&mut g, |a| a.mode == Some("decline"));
        assert!(crate::reactions::current(&g, "install"));
        assert!(g.identity.ob.is_none());
        assert_eq!(g.credits[0], before);
        assert!(!g.servers.sites[3].root[1].rezzed);
        choose(&mut g, |a| a.first_option == Some(false));
        assert_eq!(g.deal.corp.hand, [hedge]);
        assert!(g.servers.sites[3].root[1].rezzed);
        assert_eq!(g.credits[0], before + 4);
        assert!(!crate::reactions::current(&g, "install"));
    }

    #[test]
    fn emptying_regolith_orders_ob_with_the_shifted_yakov_before_response() {
        let mine = "regolith_mining_license";
        let yakov = "yakov_erikovich_avdakov";
        let mut g = test_game(Side::Corp, &[mine, yakov], 3, 10);
        g.identities[0] = id(ID).unwrap();
        for server in ["new", "remote1"] {
            choose(&mut g, |a| a.hand == Some(0) && a.server == Some(server));
            if server == "remote1" {
                // Keep Regolith when installing the upgrade in the same root.
                choose(&mut g, |a| a.mode == Some("decline"));
            }
            choose(&mut g, |a| a.kind == "rez");
            choose(&mut g, |a| a.kind == "continue");
            choose(&mut g, |a| a.kind == "continue");
        }
        g.servers.sites[3].root[0].credit = 3;
        let balance = g.credits[0];
        choose(&mut g, |a| {
            a.kind == "ability" && a.site == Some(("remote1", false, 0))
        });
        assert_eq!(g.discard[0], [id(mine).unwrap()]);
        assert_eq!(g.credits[0], balance + 3);
        let mut order = Vec::new();
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        assert!(order.iter().all(|a| a.trigger == Some("trash")));
        assert_eq!(order[0].id, id(ID).ok());
        assert_eq!(order[1].id, id(yakov).ok());
        assert_eq!(order[1].site, Some(("remote1", false, 0)));
        for (i, action) in order.into_iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            assert_eq!(branch.credits[0], balance + if i == 0 { 3 } else { 5 });
            choose(&mut branch, |a| a.answer == Some(false));
            assert_eq!(branch.credits[0], balance + 5);
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
            assert!(!crate::reactions::resolving(&branch, "trash"));
        }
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
    fn ob_bloop_suspends_excavator_until_both_hosted_saci_have_paid() {
        let mut g = test_game(Side::Corp, &["echo"], 3, 5);
        g.identities[0] = id(ID).unwrap();
        let host = ("rd", true, 0);
        choose(&mut g, |a| a.server == Some("rd"));
        for _ in 0..2 {
            crate::rig::place(&mut g, id("saci").unwrap(), 0, Some(host)).unwrap();
        }
        g.servers.get_mut(host).unwrap().rezzed = true;
        let before = g.credits;
        start_excavation(&mut g, "refuge_campaign");
        install(&mut g, "bloop");
        choose(&mut g, |a| a.answer == Some(true));
        choose(&mut g, |a| a.site == Some(host));
        let incoming = ("hq", true, 0);
        assert_eq!(g.credits, before);
        assert!(!g.servers.get(host).unwrap().rezzed);
        assert!(!g.servers.get(incoming).unwrap().rezzed);
        assert!(g.identity.ob_rez.is_some());
        choose(&mut g, |a| a.rig == Some(1) && a.trigger == Some("derez"));
        assert!(g.servers.get(incoming).unwrap().rezzed);
        assert!(g.identity.ob_rez.is_none());
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        assert_eq!(g.credits, [before[0] + 3, before[1] + 6]);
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
