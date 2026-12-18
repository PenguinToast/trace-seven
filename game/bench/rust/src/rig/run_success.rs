//! Snapshot successful-run listeners before either player acts. A matched
//! copy may leave play before its turn. Affordability, draw and search
//! targets belong to resolution, even when the initial offer would be empty.
use super::*;
use crate::reactions::{self, Source, Success::*, SuccessSource, Window, success_at};

type Result<T = ()> = std::result::Result<T, &'static str>;

pub(crate) fn success(g: &mut Game, server: &str, window: &mut Window) -> Result {
    let bit = central(server);
    let first = g.rig.first_success.replace(g.serial) != Some(g.serial);
    let first_hq = bit == HQ && !g.rig.hq_success();
    let first_central = bit != 0 && g.rig.successful_centrals == 0;
    let first_mark =
        g.identity.mark == Some(server) && g.rig.mark_success.replace(g.serial) != Some(g.serial);
    g.rig.successful_centrals |= bit;

    let id = g.identities[RUNNER];
    if let Some(rule) = success_at(id, SuccessSource::Identity(Side::Runner))? {
        let matches = match rule {
            Dewi => g.active == Side::Runner,
            Sable => first_mark && crate::identity::first_mark_success(g, server),
            Ryo => {
                g.run.as_ref().is_some_and(|r| r.fired_subroutine)
                    && g.rig.ryo_at.replace(g.serial) != Some(g.serial)
            }
            _ => return Err("Unknown Runner success identity"),
        };
        if matches && !crate::identity::text(g, Side::Runner).is_empty() {
            window.push(Source::identity(g, Side::Runner), "success", identity);
        }
    }
    for (i, p) in g.rig.active(g.serial) {
        let Some(rule) = success_at(p.id, SuccessSource::Rig)? else {
            continue;
        };
        let matches = match rule {
            Stowaway => p.host.is_some_and(|h| h.0 == server),
            Wake | Maglectric => bit == HQ,
            Safecracker => matches!(bit, HQ | RD),
            PanWeave | Detente => first_hq,
            Zenit => first_central,
            Virtuoso => first_mark,
            Whistleblower | Pennyshaver => true,
            WorldTree | Dreamnet | Endurance => first,
            Nga => first && p.power.unwrap_or(0) > 0,
            Cordyceps => {
                bit != 0
                    && p.used != Some(g.serial)
                    && p.virus.unwrap_or(0) > 0
                    && g.servers.ice_count() > 1
                    && g.servers
                        .iter()
                        .any(|s| s.id == server && !s.ice.is_empty())
            }
            RedTeam => g.rig.run_source == Some(i) && g.rig.fresh_centrals & bit != 0,
            Leech => bit != 0,
            _ => return Err("Unknown installed success listener"),
        };
        if matches {
            window.push(Source::rig(g, i)?, "success", installed);
        }
    }
    if let Some(id) = g.resolving
        && let Some(rule) = success_at(id, SuccessSource::Event)?
    {
        let matches = match rule {
            Getaway | Bahia | Katorga => true,
            Transfer | Tailgate | Eye => bit == HQ,
            Jailbreak | TakeADive => matches!(bit, HQ | RD),
            Finality | Illumination | JoyRide => bit == RD,
            TrickShot => bit == RD && !g.effect.again,
            Depths => g.run.as_ref().is_some_and(|r| r.passed_ice > 0),
            _ => return Err("Unknown successful run event"),
        };
        if matches {
            window.push(Source::event(g)?, "success", event);
        }
    }
    if let Some((id, heap)) = g.run.as_ref().and_then(|r| r.fire) {
        if success_at(id, SuccessSource::DelayedHeap)? != Some(LightTheFire) {
            return Err("Missing Light the Fire success source");
        }
        window.push(Source::delayed_heap(id, heap), "success", |g, _| {
            fire::burn(g)?;
            reactions::resume(g)
        });
    }
    Ok(())
}

fn identity(g: &mut Game, a: Action) -> Result {
    let id = a.id.ok_or("Missing successful run identity")?;
    match success_at(id, SuccessSource::Identity(Side::Runner))?
        .ok_or("Missing identity listener")?
    {
        Ryo => {
            g.credits[RUNNER] += 1;
            if !g.deal.corp.hand.is_empty() {
                g.run.as_mut().unwrap().ryo_trash = true;
                g.phase = Phase::RigChoice;
                g.side = Side::Corp;
            }
        }
        Dewi => crate::identity::dewi_success(g),
        Sable => {
            g.clicks[RUNNER] += 1;
            g.rig.run_click = Some(g.serial);
        }
        _ => return Err("Unknown successful run identity"),
    }
    advance(g)
}

fn installed(g: &mut Game, a: Action) -> Result {
    let i = a.rig.ok_or("Missing installed success listener")?;
    let p = &mut g.rig.pieces[i];
    match success_at(p.id, SuccessSource::Rig)?.ok_or("Missing installed success listener")? {
        Virtuoso => {
            let run = g.run.as_mut().ok_or("Missing marked run")?;
            if run.server == "hq" {
                run.central += 1;
            } else {
                run.virtuoso = Some(p.instance);
            }
        }
        Whistleblower => upkeep::trigger(g, i)?,
        Maglectric => challenge::maglectric(g, i),
        Detente => challenge::detente(g, i),
        Safecracker => safecracker::trigger(g, i)?,
        Nga => challenge::nga(g, i),
        WorldTree => breach_tools::world_tree(g, i),
        Cordyceps => breach_tools::cordyceps(g, i),
        Leech => *p.virus.get_or_insert(0) += 1,
        Stowaway => g.credits[RUNNER] += 2,
        Pennyshaver => p.credit += 1,
        Endurance | Wake => *p.power.get_or_insert(0) += 1,
        PanWeave if g.credits[0] > 0 => {
            g.credits[0] -= 1;
            g.credits[1] += 1;
        }
        PanWeave => {}
        Zenit => draw::success(g, 1, 0)?,
        Dreamnet => {
            let identity = card(g.identities[RUNNER]);
            let link = identity.link.unwrap_or(0)
                + g.rig.active_count(g.serial, "cybertrooper_talut") as i16;
            let bonus =
                g.identity.digital || identity.subtypes.iter().any(|s| s == "digital") || link >= 2;
            draw::success(g, 1, i16::from(bonus))?;
        }
        RedTeam => {
            let take = p.credit.min(3);
            p.credit -= take;
            g.credits[RUNNER] += take;
            if p.credit == 0 {
                trash_source(g, i);
            }
        }
        _ => return Err("Unknown installed success effect"),
    }
    advance(g)
}

fn event(g: &mut Game, a: Action) -> Result {
    let id = a.id.ok_or("Missing success event")?;
    match success_at(id, SuccessSource::Event)?.ok_or("Missing event success listener")? {
        Jailbreak => {
            if draw::interrupt(g, 1, draw::Resume::Jailbreak)? {
                return Ok(());
            }
            g.deal.draw(false, 1)?;
            g.run.as_mut().unwrap().central += 1;
        }
        Getaway => g.credits[RUNNER] += 6,
        JoyRide => draw::success(g, 5, 0)?,
        Finality => g.run.as_mut().unwrap().central += 3,
        Bahia | Katorga | Illumination | Depths => {
            crate::effects::success_prompt(g)?;
        }
        Tailgate => g.run.as_mut().unwrap().central += 2,
        TakeADive if g.run.as_ref().unwrap().fired_subroutine => {
            if crate::identity::editorial::available(g)
                || crate::identity::corp(g) == "the_zwicky_group_invisible_hands"
            {
                return Err("Unsupported Take a Dive bad publicity reaction");
            }
            g.bad_pub += 1;
        }
        TakeADive => {}
        TrickShot => {
            let r = g.run.as_mut().unwrap();
            r.credits += 2;
            r.central += 1;
        }
        Eye => tags::success(g, crate::effects::SuccessTag::Eye)?,
        Transfer => {
            let amount = g.credits[0].min(3);
            g.credits[0] -= amount;
            tags::success(g, crate::effects::SuccessTag::Transfer(2 * amount))?;
        }
        _ => return Err("Unknown successful run event"),
    }
    advance(g)
}

fn advance(g: &mut Game) -> Result {
    if g.phase == Phase::Trigger {
        reactions::resume(g)
    } else {
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn test_success(g: &mut Game, server: &str) -> Result {
    let phase = g.phase;
    let mut w = Window::new("success", Phase::Trigger, |_| Ok(()));
    success(g, server, &mut w)?;
    w.start(g)?;
    if !reactions::resolving(g, "success") {
        g.phase = phase;
    }
    Ok(())
}
