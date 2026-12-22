//! Runner listeners for the shared turn-start and action-end windows.
use super::*;
use crate::reactions::{self, Handler, Source, Window, triggers};

type Result = std::result::Result<(), &'static str>;

pub(crate) fn runner_start(g: &mut Game, w: &mut Window) -> Result {
    g.rig.successful_centrals = 0;
    g.rig.attempted_centrals = 0;
    g.rig.next_main = 0;
    g.rig.stole = false;
    g.rig.trashed = false;
    if triggers(g.identities[RUNNER]).on_turn_start && crate::identity::has_turn_start(g) {
        w.push(
            Source::identity(g, Side::Runner),
            "turnStart",
            Handler::RunnerTurnIdentity,
        );
    }
    for (i, p) in g.rig.active(g.serial) {
        if !triggers(p.id).on_turn_start {
            continue;
        }
        // Only TS when conditions gate the snapshot. In particular Read
        // Write Share and The Nihilist check targets when they resolve.
        let eligible = match card(p.id).id.as_str() {
            "amelia_earhart" => p.power.unwrap_or(0) >= 3,
            "solidarity_badge" => p.power.unwrap_or(0) > 0,
            "smartware_distributor" => p.credit > 0,
            _ => true,
        };
        if eligible {
            w.push(Source::rig(g, i)?, "turnStart", Handler::RunnerTurnRig);
        }
    }
    Ok(())
}

pub(crate) fn action_end(g: &Game, w: &mut Window) -> Result {
    if g.active != Side::Runner {
        return Ok(());
    }
    for (i, p) in g.rig.active(g.serial) {
        if !triggers(p.id).on_action_end {
            continue;
        }
        let eligible = match card(p.id).id.as_str() {
            "underdome_irregulars" => true,
            "cacophony" => p.power.unwrap_or(0) >= 2,
            _ => return Err("Unknown Runner action-end condition"),
        };
        if eligible {
            w.push(Source::rig(g, i)?, "actionEnd", Handler::RunnerTurnRig);
        }
    }
    Ok(())
}

pub(crate) fn identity(g: &mut Game, _: Action) -> Result {
    crate::identity::runner_start(g)?;
    if g.phase == Phase::Trigger {
        reactions::resume(g)?;
    }
    Ok(())
}

pub(crate) fn installed(g: &mut Game, a: Action) -> Result {
    let i = a.rig.ok_or("Missing Runner turn source")?;
    let p = &mut g.rig.pieces[i];
    if card(p.id).id == "time_bomb" {
        let n = p.power.as_mut().unwrap();
        if *n >= 3 {
            return challenge::Sabotage::TimeBomb(i).begin(g);
        }
        *n += 1;
    } else {
        effect(g, i)?;
    }
    if g.phase == Phase::Trigger {
        reactions::resume(g)?;
    }
    Ok(())
}

fn effect(g: &mut Game, i: usize) -> Result {
    if companions::loads(g.rig.pieces[i].id) {
        companions::trigger(g, i);
        return Ok(());
    }
    let p = &mut g.rig.pieces[i];
    match card(p.id).id.as_str() {
        "the_nihilist"
        | "asmund_pudlat"
        | "urban_art_vernissage"
        | "underdome_irregulars"
        | "cacophony"
        | "alarm_clock" => return upkeep::trigger(g, i),
        resources::BANKHAR => {
            g.rig.resource_choice = Some(i);
            g.phase = Phase::RigChoice;
        }
        "gamedragon_pro" => nested::dragon(g, i, true),
        "climactic_showdown" => challenge::showdown(g, i),
        "read_write_share" => nested::share(g, i, true),
        "solidarity_badge" => {
            g.rig.tag = Some(tags::Pending::Badge(i));
            g.phase = Phase::RigChoice;
        }
        "matryoshka" => p.flipped = 0,
        "info_bounty" | "tunnel_vision" | "backstitching" | "virtuoso" => {
            crate::identity::identify_mark(g)
        }
        "fermenter" | "botulus" => *p.virus.get_or_insert(0) += 1,
        "tranquilizer" => {
            let n = p.virus.get_or_insert(0);
            *n += 1;
            if *n >= 3 {
                let host = p.host.ok_or("Tranquilizer missing host")?;
                let ice = g.servers.get_mut(host).ok_or("Missing Tranquilizer ice")?;
                if ice.rezzed {
                    ice.derez();
                    ice.seen = true;
                    hosts::saci(g, host);
                }
            }
        }
        "rezeki" => g.credits[RUNNER] += 1,
        "amelia_earhart" => {
            g.rig.resource_choice = Some(i);
            g.phase = Phase::RigChoice;
        }
        "open_market" | "daily_casts" => {
            let take = p
                .credit
                .min(if card(p.id).id == "open_market" { 1 } else { 2 });
            p.credit -= take;
            g.credits[RUNNER] += take;
            if p.credit == 0 {
                trash_source(g, i);
            }
        }
        "smartware_distributor" => {
            p.credit -= 1;
            g.credits[RUNNER] += 1;
        }
        _ => return Err("Unknown Runner trigger"),
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn test_runner_start(g: &mut Game) -> Result {
    let phase = g.phase;
    g.turn_start_reactions()?;
    if phase == Phase::Action && g.phase == Phase::Response && !reactions::current(g, "turnStart") {
        g.phase = phase;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn test_turn_end(g: &mut Game) -> Result {
    g.turn_end_reactions()
}

#[test]
fn time_bomb_from_empty_hq_orders_rd_receipts_before_remaining_income() {
    use crate::{catalog::id, menu::test_game};

    let mut g = test_game(Side::Runner, &[], 4, 5);
    g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
    let bomb = id("time_bomb").unwrap();
    let asset = id("nanoetching_matrix").unwrap();
    g.deal.corp.hand.clear();
    g.deal.corp.deck = vec![asset, asset, id("hedge_fund").unwrap()];
    place(&mut g, bomb, 0, None).unwrap();
    g.rig.pieces[0].power = Some(3);
    place(&mut g, id("rezeki").unwrap(), 0, None).unwrap();
    g.turn_start_reactions().unwrap();
    let mut menu = vec![];
    g.actions(&mut menu);
    g.apply(*menu.iter().find(|a| a.id == Some(bomb)).unwrap())
        .unwrap();
    assert_eq!((g.side, g.credits[1]), (Side::Corp, 5));
    assert_eq!(g.discard[1], [bomb]);
    assert_eq!(g.archives_public, [false; 3]);
    g.actions(&mut menu);
    assert_eq!(
        menu.iter().map(|a| a.archives).collect::<Vec<_>>(),
        [Some(0), Some(1)]
    );
    g.apply(menu[1]).unwrap();
    assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
    assert_eq!(g.credits[1], 6);
    assert_eq!(g.servers.clone_power, 0);
    assert!(g.rig.challenge.is_none());
}
