//! Runner events with a simple payout or a mandatory trash cost.
use super::{Action, CardId, Game, Kind, Phase, RUNNER, Side, card};
#[cfg(feature = "catalog-probe")]
use crate::catalog_probe::{Effect, effect};

/// The event has already left grip and both click and credit costs are paid.
pub fn event(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let c = card(id);
    let payout = match c.id.as_str() {
        "ritual" => Some((0, usize::from(g.clicks[RUNNER]))),
        "sure_gamble" => Some((9, 0)),
        "creative_commission" | "vrcation" => {
            g.clicks[RUNNER] = g.clicks[RUNNER].saturating_sub(1);
            Some(if c.id == "vrcation" { (0, 4) } else { (5, 0) })
        }
        "strike_fund" => Some((4, 0)),
        "steelskin_scarring" => Some((0, 3)),
        #[cfg(feature = "catalog-probe")]
        _ if matches!(effect(id), Some(Effect::Draw3)) => Some((0, 3)),
        #[cfg(feature = "catalog-probe")]
        _ if matches!(effect(id), Some(Effect::Draw5)) => Some((0, 5)),
        "spec_work" if g.rig.has_kind(Kind::Program) => None,
        "sell_out" | "isolation" if g.rig.has_kind(Kind::Resource) => None,
        "moshing" if g.deal.runner.hand.len() >= 3 => None,
        "bravado" | "kompromat" | "carpe_diem" | "tailgate" | "into_the_depths"
        | "pinhole_threading" => None,
        _ => return Err("Unsupported card effect"),
    };
    match c.id.as_str() {
        "bravado" | "kompromat" if g.servers.ice_count() == 0 => {
            // runOn only opens the selector when its filter found a server,
            // before applying prohibitions such as Front Company.
            crate::effects::finish(g);
            return Ok(());
        }
        "carpe_diem" => {
            if g.identity.mark.is_none() {
                if let Some(samples) = &mut g.samples {
                    samples.push(3);
                }
                let i = g.deal.chance.random(3);
                g.identity.mark = Some(g.servers.iter().nth(i).unwrap().id);
            }
            g.credits[RUNNER] += 4;
        }
        "tailgate" => return initiate(g, "hq"),
        _ => {}
    }
    if let Some((gain, draw)) = payout {
        finish(g, gain, draw)
    } else {
        g.phase = Phase::RigChoice;
        Ok(())
    }
}

fn initiate(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    crate::run::initiate(
        g,
        Action {
            kind: "run",
            server: Some(server),
            ..Action::default()
        },
    )
}

pub(crate) fn finish(g: &mut Game, gain: i16, draw: usize) -> Result<(), &'static str> {
    g.credits[RUNNER] += gain;
    if super::draw::interrupt(g, draw, super::draw::Resume::Event)? {
        return Ok(());
    }
    g.deal.draw(false, draw)?;
    crate::effects::finish(g);
    Ok(())
}

pub(super) fn pending(g: &Game) -> Option<CardId> {
    if g.phase == Phase::RigChoice
        && g.run.is_none()
        && g.rig.drawing.is_none()
        && g.rig.tag.is_none()
    {
        g.resolving
    } else {
        None
    }
}

pub(super) fn options(g: &Game, id: CardId, out: &mut Vec<Action>) {
    let pick = Action {
        kind: "select",
        purpose: Some("trash"),
        ..Action::default()
    };
    let name = card(id).id.as_str();
    let target = match name {
        "carpe_diem" => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                purpose: Some("run"),
                answer: Some(answer),
                ..Action::default()
            }));
            return;
        }
        "bravado" | "kompromat" | "into_the_depths" | "pinhole_threading" => {
            let iced = matches!(name, "bravado" | "kompromat");
            let start = out.len();
            for s in g.servers.iter() {
                // A prohibition removes the destination. Tolls can still be
                // declined after choosing a legal server.
                if crate::servers::roots::can_run(g, s.id) && (!iced || !s.ice.is_empty()) {
                    out.push(Action {
                        kind: "choice",
                        purpose: Some("run"),
                        mode: Some(s.id),
                        ..Action::default()
                    });
                }
            }
            // With only prohibited destinations, chooseRunServer offers
            // a single acknowledgement without a mode or pick purpose.
            if out.len() == start {
                out.push(Action {
                    kind: "choice",
                    ..Action::default()
                });
            }
            return;
        }
        "moshing" => {
            for (i, &id) in g.deal.runner.hand.iter().enumerate() {
                if !g.rig.grip_trash.contains(&i) {
                    out.push(Action {
                        id: Some(id),
                        hand: Some(i),
                        ..pick
                    });
                }
            }
            return;
        }
        "spec_work" => Kind::Program,
        "isolation" | "sell_out" => Kind::Resource,
        _ => return,
    };
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if card(p.id).kind == target {
            out.push(Action {
                id: Some(p.id),
                rig: Some(i),
                ..pick
            });
        }
    }
}

pub(super) fn resolve(g: &mut Game, id: CardId, a: Action) -> Result<(), &'static str> {
    let mut menu = Vec::new();
    options(g, id, &mut menu);
    if g.side != Side::Runner || !menu.contains(&a) {
        return Err("Invalid Runner event choice");
    }
    if a.kind == "choice" {
        if a.purpose.is_none() || a.answer == Some(false) {
            crate::effects::finish(g);
            return Ok(());
        }
        return initiate(g, a.mode.or(g.identity.mark).ok_or("Missing event server")?);
    }
    if let Some(i) = a.rig {
        super::trash_source(g, i);
        return if card(id).id == "isolation" {
            finish(g, 7, 0)
        } else {
            finish(g, 4, 2)
        };
    }
    let i = a.hand.ok_or("Expected grip position")?;
    // Hold the chosen positions until all three selections have been made.
    let picked = &mut g.rig.grip_trash;
    picked.push(i);
    if picked.len() < 3 {
        return Ok(());
    }
    let start = g.discard[RUNNER].len();
    for &i in picked.iter() {
        g.discard[RUNNER].push(g.deal.runner.hand[i]);
    }
    picked.sort_unstable();
    for &i in picked.iter().rev() {
        g.deal.runner.hand.remove(i);
    }
    picked.clear();
    if crate::encounter::reactions::grip_trash(g, start, crate::encounter::Resume::Moshing)? {
        return Ok(());
    }
    after_moshing(g)
}

pub(crate) fn after_moshing(g: &mut Game) -> Result<(), &'static str> {
    finish(g, 3, 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn play(g: &mut Game, kind: &str) {
        let mut rows = vec![];
        g.actions(&mut rows);
        g.apply(rows.into_iter().find(|a| a.kind == kind).unwrap())
            .unwrap();
    }

    #[test]
    fn front_company_blocks_event_remotes_and_can_flatline_before_approach() {
        let mut g = crate::menu::test_game(Side::Corp, &["front_company"], 3, 12);
        let mut rows = vec![];
        g.actions(&mut rows);
        let new = rows.iter().find(|a| a.server == Some("new")).unwrap();
        g.apply(*new).unwrap();
        play(&mut g, "rez");
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[RUNNER] = 4;
        for event in ["pinhole_threading", "into_the_depths"] {
            let mut branch = g.clone();
            branch.deal.runner.hand = vec![id(event).unwrap()];
            play(&mut branch, "play");
            branch.actions(&mut rows);
            let modes = rows.iter().map(|a| a.mode.unwrap()).collect::<Vec<_>>();
            assert_eq!(modes, ["hq", "rd", "archives"]);
            branch.servers.first_run = Some(branch.serial);
            branch.actions(&mut rows);
            assert!(rows.iter().any(|a| a.mode == Some("remote1")));
        }
        g.deal.runner.hand.clear();
        g.actions(&mut rows);
        let archives = rows.iter().find(|a| a.server == Some("archives")).unwrap();
        g.apply(*archives).unwrap();
        assert_eq!(g.winner, Some(Side::Corp));
        let phase = crate::tensor::run_phase(&g, g.run.as_ref().unwrap());
        assert_eq!(phase, "initiation");
    }

    #[test]
    fn front_company_blocks_the_only_iced_server_after_the_event_is_paid() {
        let mut corp = crate::menu::test_game(Side::Corp, &["front_company", "ping"], 3, 12);
        let mut rows = vec![];
        for server in ["new", "remote1"] {
            corp.actions(&mut rows);
            let install = rows
                .iter()
                .find(|a| a.hand == Some(0) && a.server == Some(server))
                .unwrap();
            corp.apply(*install).unwrap();
            if server == "new" {
                play(&mut corp, "rez");
                play(&mut corp, "continue");
                play(&mut corp, "continue");
            }
        }
        for event in ["bravado", "kompromat"] {
            let mut g = crate::menu::test_game(Side::Runner, &[event], 4, 9);
            g.servers = corp.servers.clone();
            let source = id(event).unwrap();
            let paid = 9 - card(source).cost.unwrap();
            let mut no_ice = g.clone();
            no_ice.servers.sites[3].ice.clear();
            play(&mut no_ice, "play");
            assert_eq!(no_ice.phase, Phase::Response);

            let mut later = g.clone();
            later.servers.first_run = Some(later.serial);
            play(&mut later, "play");
            later.actions(&mut rows);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].mode, Some("remote1"));
            assert_eq!(rows[0].purpose, Some("run"));

            play(&mut g, "play");
            assert_eq!(g.resolving, Some(source));
            assert_eq!((g.clicks[RUNNER], g.credits[RUNNER]), (3, paid));
            g.actions(&mut rows);
            assert_eq!(
                rows,
                [Action {
                    kind: "choice",
                    ..Default::default()
                }]
            );
            g.apply(rows[0]).unwrap();
            for branch in [g, no_ice] {
                assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
                assert!(branch.run.is_none() && branch.resolving.is_none());
                assert_ne!(branch.servers.first_run, Some(branch.serial));
                assert_eq!((branch.clicks[RUNNER], branch.credits[RUNNER]), (3, paid));
                assert_eq!(branch.bad_pub, 0);
                if event == "bravado" {
                    assert_eq!(branch.discard[RUNNER], [source]);
                } else {
                    assert_eq!(branch.servers.removed, [source]);
                }
            }
        }
    }

    #[test]
    fn moshing_uses_original_positions_then_pays_in_selection_order() {
        let mut g = crate::menu::test_game(
            Side::Runner,
            &["moshing", "strike_fund", "leech", "unity", "cleaver"],
            4,
            6,
        );
        play(&mut g, "play");
        let mut rows = vec![];
        g.actions(&mut rows);
        let mut payout = g.clone();
        for &i in &[0, 2, 3] {
            payout.apply(rows[i]).unwrap();
        }
        assert_eq!(payout.phase, Phase::Damage);
        assert_eq!(payout.credits[RUNNER], 6);
        let mut reactions = vec![];
        payout.actions(&mut reactions);
        let yes = reactions
            .into_iter()
            .find(|a| a.answer == Some(true))
            .unwrap();
        payout.apply(yes).unwrap();
        assert_eq!(payout.credits[RUNNER], 11);
        assert_eq!(payout.phase, Phase::Response);
        g.apply(rows[2]).unwrap();
        assert!(g.apply(rows[2]).is_err());
        g.apply(rows[1]).unwrap();
        assert_eq!(g.deal.runner.hand.len(), 4);
        assert_eq!(g.credits[RUNNER], 6);
        g.apply(rows[3]).unwrap();
        let expected = ["unity", "leech", "cleaver", "moshing"].map(|s| id(s).unwrap());
        assert_eq!(g.discard[RUNNER], expected);
        assert_eq!(g.deal.runner.hand.len(), 4);
        assert_eq!((g.credits[RUNNER], g.clicks[RUNNER]), (9, 3));
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn installed_cost_precedes_all_draws_and_credits() {
        for (source, event, credits, drawn) in [
            ("daily_casts", "isolation", 12, 0),
            ("daily_casts", "sell_out", 10, 2),
            ("leech", "spec_work", 12, 2),
        ] {
            let mut g = crate::menu::test_game(Side::Runner, &[source, event], 4, 10);
            for k in ["play", "continue", "continue", "play"] {
                play(&mut g, k);
            }
            assert_eq!(g.phase, Phase::RigChoice);
            assert!(g.deal.runner.hand.is_empty());
            assert_eq!(g.resolving, Some(id(event).unwrap()));
            play(&mut g, "select");
            assert_eq!(g.credits[RUNNER], credits);
            assert_eq!(g.deal.runner.hand.len(), drawn);
            assert_eq!(g.discard[RUNNER], [id(source).unwrap(), id(event).unwrap()]);
        }
    }
}
