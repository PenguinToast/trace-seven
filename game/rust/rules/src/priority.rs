//! Decisions for paid windows, following engine/priority.ts. This module
//! never builds or removes legal moves. It only determines which offered
//! menus need an explicit choice before the window can close.
use crate::{
    Action, Effect, Event, Game, Phase, Piece, Side, Uid,
    cards::{
        effects,
        eligibility::{Pass, Window},
    },
    definition,
    run::{Choice, Window as RunWindow},
};
use serde::{Deserialize, Serialize};

pub const WINDOWS: &[&str] = &[
    "start-window",
    "response",
    "end-window",
    "initiation",
    "approach-ice",
    "encounter-ice",
    "movement",
    "inward",
    "approach-server",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Smart,
    Always,
    Able,
    Pass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Stop,
    /// The index of the sole consent being exercised, never a menu default.
    Pass(usize),
    Combine,
}

fn hidden_root(cards: &[Piece]) -> bool {
    cards.iter().any(|p| !p.rezzed && !p.faceup)
}

// Only inspect public facts. A pause for a potential rez must look the same
// for a concealed agenda and an asset, even if the Corp has no credits.
fn board_stop(g: &Game, side: Side, window: &str) -> bool {
    // A swap may be impossible given the actual types in HQ. Offer the
    // same timing stop regardless, so the opponent cannot infer them.
    if side == Side::Corp
        && g.corp.scored.iter().any(|p| {
            definition(p.id)
                .and_then(|d| d.timing.smart_bluff)
                .is_some_and(|bluff| bluff(&window_facts(g, p, window)))
        })
    {
        return true;
    }
    match (side, window) {
        (Side::Corp, "start-window") => {
            g.active == Side::Corp && g.servers.iter().any(|site| hidden_root(&site.root))
        }
        (Side::Corp, "approach-ice") => g
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| g.piece(uid))
            .is_some_and(|p| !p.rezzed),
        (Side::Corp, "approach-server") => g.run.as_ref().is_some_and(|r| {
            g.servers
                .iter()
                .any(|site| hidden_root(&site.root) && crate::run::root_at_risk(g, r, &site.id))
        }),
        (Side::Runner, "encounter-ice") => g.run.as_ref().is_some_and(|r| {
            r.phase == RunWindow::EncounterIce && r.subs.iter().any(|s| !s.broken && !s.fired)
        }),
        _ => false,
    }
}

/// Only the acting player sees legal targets. Timing gets public counts
/// and the threatened server, including when the legal menu is empty.
fn window_facts<'a>(g: &'a Game, p: &Piece, name: &'a str) -> Window<'a> {
    let site = g.run.as_ref().and_then(|r| g.server(&r.server));
    let approach_cards = site
        .into_iter()
        .flat_map(crate::run::approach_offers)
        .map(|(_, offer)| offer.hq_cost())
        .max()
        .unwrap_or(0);
    let rez_draw = effects(p.id, Event::Rezzed)
        .filter_map(|effect| match effect {
            Effect::Draw(n) => Some(usize::from(n)),
            _ => None,
        })
        .sum();
    Window {
        name,
        active: g.active,
        server: site.map(|s| s.id.as_str()),
        at_server: site.is_some_and(|s| s.root.iter().chain(&s.ice).any(|q| p.uid == q.uid)),
        occupied: site.is_some_and(|s| !s.root.is_empty() || !s.ice.is_empty()),
        hq: g.corp.hand.len(),
        rd: g.corp.deck.len(),
        archives: g.corp.discard.len(),
        agenda: p.agenda,
        tags: g.runner.tags,
        passed_tag: g.run.as_ref().is_some_and(|r| r.passed_tag),
        approach_cards,
        rez_draw,
    }
}

fn card_stop(g: &Game, uid: Uid, window: &str, rez: bool) -> Option<bool> {
    let p = g.piece(uid)?;
    let timing = definition(p.id)?.timing;
    let check = if rez {
        timing.smart_rez
    } else {
        timing.smart_stop
    }?;
    Some(check(&window_facts(g, p, window)))
}

pub(crate) fn record_pass(g: &mut Game) {
    if g.side != Side::Corp {
        return;
    }
    let Some(window) = g.window() else { return };
    let response = g
        .servers
        .iter()
        .flat_map(|s| &s.root)
        .filter(|p| p.rezzed)
        .find_map(|p| {
            let on_pass = definition(p.id)?.timing.on_pass?;
            on_pass(&window_facts(g, p, window))
        });
    if let (Some(Pass::UntilNextTag), Some(r)) = (response, &mut g.run) {
        r.passed_tag = true;
    }
}

/// Can be asked about the *opponent's* menu before combining a paid
/// window and the active player's click actions. Do not use g.side for it.
pub fn smart_stop(g: &Game, side: Side, window: &str, actions: &[Action]) -> bool {
    board_stop(g, side, window)
        || actions.iter().any(|a| match a {
            Action::Continue | Action::Encounter(Choice::Pump { .. }) => false,
            _ if window == "response" && side == g.active => true,
            Action::Rez { uid, .. } => card_stop(g, *uid, window, true).unwrap_or(false),
            Action::Ability { uid, .. } => card_stop(g, *uid, window, false).unwrap_or(true),
            _ => true,
        })
}

/// Only the revealed discard itself may be passed automatically. A root
/// card on Archives, an agenda, or any alternative action still needs input.
fn public_discard(g: &Game, menu: &[Action]) -> bool {
    if g.phase != Phase::Run
        || g.side != Side::Runner
        || !matches!(menu, [Action::Encounter(Choice::Leave)])
    {
        return false;
    }
    g.run.as_ref().is_some_and(|r| {
        r.phase == RunWindow::Access
            && r.server == "archives"
            && r.access
                .is_some_and(|uid| g.corp.discard.iter().any(|p| p.uid == uid && p.faceup))
    })
}

pub fn policy(g: &Game, menu: &[Action], mode: Mode, both_smart: bool) -> Decision {
    if g.winner.is_some() {
        return Decision::Stop;
    }
    let Some(window) = g.window() else {
        return if mode == Mode::Smart && public_discard(g, menu) {
            Decision::Pass(0)
        } else {
            Decision::Stop
        };
    };
    // Unrecognized future windows and missing pass actions require input.
    if !WINDOWS.contains(&window) {
        return Decision::Stop;
    }
    let Some(pass) = menu.iter().position(|a| *a == Action::Continue) else {
        return Decision::Stop;
    };
    if window == "response"
        && g.side == g.active
        && both_smart
        && mode == Mode::Smart
        && g.can_combine()
    {
        return Decision::Combine;
    }
    let stop = match mode {
        Mode::Always => true,
        Mode::Pass => false,
        Mode::Able => menu.iter().any(|a| *a != Action::Continue),
        Mode::Smart => smart_stop(g, g.side, window, menu),
    };
    if stop {
        Decision::Stop
    } else {
        Decision::Pass(pass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, table};

    #[test]
    fn smart_opening_reaches_first_click_only_after_mandatory_draw() {
        let mut g = table();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = Phase::Mulligan;
        let opening = g.corp.hand.len();
        for _ in 0..2 {
            assert_eq!(policy(&g, &g.actions(), Mode::Smart, true), Decision::Stop);
            g.apply(Action::Keep).unwrap();
        }
        for _ in 0..2 {
            let menu = g.actions();
            let Decision::Pass(index) = policy(&g, &menu, Mode::Smart, true) else {
                panic!("unexpected start stop")
            };
            g.apply(menu[index].clone()).unwrap();
        }
        assert_eq!(g.corp.hand.len(), opening + 1);
        assert_eq!(
            policy(&g, &g.actions(), Mode::Smart, true),
            Decision::Combine
        );
        g.combine().unwrap();
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.corp.clicks, 3);
        assert!(g.actions().contains(&Action::Credit));
        assert!(g.actions().contains(&Action::Purge));
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, true), Decision::Stop);
    }

    #[test]
    fn start_stop_does_not_disclose_a_concealed_agenda() {
        for name in ["offworld_office", "nico_campaign"] {
            let mut g = table();
            g.side = Side::Corp;
            g.active = Side::Corp;
            g.phase = Phase::Start;
            let uid = install(&mut g, name);
            g.piece_mut(uid).unwrap().rezzed = false;
            g.corp.credits = 0;
            assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
            assert_eq!(
                policy(&g, &g.actions(), Mode::Pass, false),
                Decision::Pass(0)
            );
            assert_eq!(
                policy(&g, &g.actions(), Mode::Able, false),
                Decision::Pass(0)
            );
        }
    }

    #[test]
    fn archive_recovery_interrupts_only_an_endangered_draw() {
        let mut g = table();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = Phase::Start;
        install(&mut g, "spin_doctor");
        g.corp.discard.push(g.corp.hand.pop().unwrap());
        assert!(matches!(
            policy(&g, &g.actions(), Mode::Smart, false),
            Decision::Pass(_)
        ));
        g.corp.deck.clear();
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
    }

    #[test]
    fn smart_swap_stop_is_identical_with_and_without_a_legal_hq_target() {
        let mut g = table();
        let uid = install(&mut g, "project_yagi_uda");
        let mut agenda = g.take(uid).unwrap();
        agenda.agenda = 1;
        g.corp.scored.push(agenda);
        install(&mut g, "palisade");
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..8 {
            if g.window() == Some("approach-ice") && g.side == Side::Corp {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.window(), Some("approach-ice"));
        let ability = Action::Ability { uid, index: 0 };
        assert!(!g.actions().contains(&ability));
        assert!(crate::corp_extra::paid(&mut g, uid, 0).is_err());
        assert_eq!(g.corp.scored[0].agenda, 1);
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
        g.corp.hand[0].id = crate::id("anemone").unwrap();
        assert!(g.actions().contains(&ability));
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
    }

    #[test]
    fn passing_tag_defense_preserves_the_ability_and_a_new_tag_restores_the_stop() {
        let mut g = table();
        let uid = install(&mut g, "b_1001");
        let ice = install(&mut g, "palisade");
        let p = g.take(ice).unwrap();
        g.server_mut("rd").unwrap().ice.push(p);
        g.tag(1).unwrap();
        g.apply(Action::Run("rd".into())).unwrap();
        g.apply(Action::Continue).unwrap();
        let ability = Action::Ability { uid, index: 0 };
        assert!(g.actions().contains(&ability));
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.window(), Some("approach-ice"));
        let mut g = crate::test_support::restore(&g);
        assert!(g.actions().contains(&ability));
        assert!(matches!(
            policy(&g, &g.actions(), Mode::Smart, false),
            Decision::Pass(_)
        ));
        g.tag(1).unwrap();
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
    }
}
