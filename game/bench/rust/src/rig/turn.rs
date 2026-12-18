//! Runner listeners for the shared turn-start and action-end windows.
use super::*;
use crate::reactions::{self, Source, StartSource, TurnStart::*, Window, triggers, turn_start_at};

type Result = std::result::Result<(), &'static str>;

pub(crate) fn runner_start(g: &mut Game, w: &mut Window) -> Result {
    g.rig.successful_centrals = 0;
    g.rig.attempted_centrals = 0;
    g.rig.next_main = 0;
    g.rig.stole = false;
    g.rig.trashed = false;
    if let Some(rule) = turn_start_at(g.identities[RUNNER], StartSource::Identity(Side::Runner))? {
        let matches = match rule {
            Hoshiko => g.identity.digital,
            Sable | Muslihat => true,
            _ => return Err("Unexpected Runner turn-start identity"),
        };
        if matches && !crate::identity::text(g, Side::Runner).is_empty() {
            w.push(Source::identity(g, Side::Runner), "turnStart", identity);
        }
    }
    for (i, p) in g.rig.active(g.serial) {
        let Some(rule) = turn_start_at(p.id, StartSource::Rig)? else {
            continue;
        };
        // Only TS when conditions gate the snapshot. In particular Read
        // Write Share and The Nihilist check targets when they resolve.
        let eligible = match rule {
            Amelia => p.power.unwrap_or(0) >= 3,
            Badge => p.power.unwrap_or(0) > 0,
            Smartware => p.credit > 0,
            _ => true,
        };
        if eligible {
            w.push(Source::rig(g, i)?, "turnStart", installed);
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
            w.push(Source::rig(g, i)?, "actionEnd", action);
        }
    }
    Ok(())
}

fn identity(g: &mut Game, _: Action) -> Result {
    crate::identity::runner_start(g)?;
    if g.phase == Phase::Trigger {
        reactions::resume(g)?;
    }
    Ok(())
}

fn action(g: &mut Game, a: Action) -> Result {
    upkeep::trigger(g, a.rig.ok_or("Missing Runner action-end source")?)?;
    if g.phase == Phase::Trigger {
        reactions::resume(g)?;
    }
    Ok(())
}

fn installed(g: &mut Game, a: Action) -> Result {
    let i = a.rig.ok_or("Missing Runner turn source")?;
    let p = &mut g.rig.pieces[i];
    let rule = turn_start_at(p.id, StartSource::Rig)?.ok_or("Missing Runner turn-start effect")?;
    match rule {
        Bomb => {
            let n = p.power.as_mut().ok_or("Time Bomb missing counters")?;
            if *n >= 3 {
                return challenge::Sabotage::TimeBomb(i).begin(g);
            }
            *n += 1;
        }
        Taka | Poemu | Fencer | Maemi => companions::trigger(g, i),
        Nihilist | Asmund | Urban | Alarm => upkeep::trigger(g, i)?,
        Bankhar => {
            g.rig.resource_choice = Some(i);
            g.phase = Phase::RigChoice;
        }
        Dragon => nested::dragon(g, i, true),
        Showdown => challenge::showdown(g, i),
        Share => nested::share(g, i, true),
        Badge => {
            g.rig.tag = Some(tags::Pending::Badge(i));
            g.phase = Phase::RigChoice;
        }
        Matryoshka => p.flipped = 0,
        Bounty | Tunnel | Backstitching | Virtuoso => crate::identity::identify_mark(g),
        Fermenter | Botulus => *p.virus.get_or_insert(0) += 1,
        Tranquilizer => {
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
        Rezeki => g.credits[RUNNER] += 1,
        Amelia => {
            g.rig.resource_choice = Some(i);
            g.phase = Phase::RigChoice;
        }
        Market | DailyCasts => {
            let take = p.credit.min(if rule == Market { 1 } else { 2 });
            p.credit -= take;
            g.credits[RUNNER] += take;
            if p.credit == 0 {
                trash_source(g, i);
            }
        }
        Smartware => {
            p.credit -= 1;
            g.credits[RUNNER] += 1;
        }
        _ => return Err("Unknown Runner turn-start effect"),
    }
    if g.phase == Phase::Trigger {
        reactions::resume(g)?;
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
