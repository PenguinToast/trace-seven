//! Snapshot successful-run listeners before either player acts. A matched
//! copy may leave play before its turn. Affordability, draw and search
//! targets belong to resolution, even when the initial offer would be empty.
use super::*;
use crate::reactions::{self, Handler, Source, Window, triggers};

type Result<T = ()> = std::result::Result<T, &'static str>;
const RYO: &str = "ryo_phoenix_ono_out_of_the_ashes";
const SABLE: &str = "nyusha_sable_sintashta_symphonic_prodigy";

pub(crate) fn success(g: &mut Game, server: &str, window: &mut Window) -> Result {
    let bit = central(server);
    let first = g.rig.first_success.replace(g.serial) != Some(g.serial);
    let first_hq = bit == HQ && !g.rig.hq_success();
    let first_central = bit != 0 && g.rig.successful_centrals == 0;
    let first_mark =
        g.identity.mark == Some(server) && g.rig.mark_success.replace(g.serial) != Some(g.serial);
    g.rig.successful_centrals |= bit;

    let id = g.identities[RUNNER];
    if triggers(id).on_success {
        let matches = match card(id).id.as_str() {
            crate::identity::DEWI => true,
            SABLE => first_mark && crate::identity::first_mark_success(g, server),
            RYO => {
                g.run.as_ref().is_some_and(|r| r.fired_subroutine)
                    && g.rig.ryo_at.replace(g.serial) != Some(g.serial)
            }
            _ => return Err("Unknown Runner success identity"),
        };
        if matches && !crate::identity::text(g, Side::Runner).is_empty() {
            window.push(
                Source::identity(g, Side::Runner),
                "success",
                Handler::SuccessIdentity,
            );
        }
    }
    for (i, p) in g.rig.active(g.serial) {
        if !triggers(p.id).on_success {
            continue;
        }
        let matches = match card(p.id).id.as_str() {
            "stowaway" => p.host.is_some_and(|h| h.0 == server),
            "wake_implant_v2a_jrj" | "maglectric_rapid_748_mod" => bit == HQ,
            "mu_safecracker" => matches!(bit, HQ | RD),
            "pan_weave" | "detente" => first_hq,
            "zenit_chip_jz_2mj" => first_central,
            "virtuoso" => first_mark,
            "whistleblower" | "pennyshaver" => true,
            "world_tree" | "dreamnet" | "endurance" => first,
            "nga" => first && p.power.unwrap_or(0) > 0,
            "cordyceps" => {
                bit != 0
                    && p.used != Some(g.serial)
                    && p.virus.unwrap_or(0) > 0
                    && g.servers.ice_count() > 1
                    && g.servers
                        .iter()
                        .any(|s| s.id == server && !s.ice.is_empty())
            }
            "red_team" => g.rig.run_source == Some(i) && g.rig.fresh_centrals & bit != 0,
            "leech" => bit != 0,
            "light_the_fire" => false, // its initiating copy is now in the heap
            _ => return Err("Unknown installed success listener"),
        };
        if matches {
            window.push(Source::rig(g, i)?, "success", Handler::SuccessRig);
        }
    }
    if let Some(id) = g.resolving
        && triggers(id).on_success
    {
        let matches = match card(id).id.as_str() {
            "clean_getaway" | "bahia_bands" | "katorga_breakout" => true,
            "transfer_of_wealth" | "tailgate" | "eye_for_an_eye" => bit == HQ,
            "jailbreak" | "take_a_dive" => matches!(bit, HQ | RD),
            "finality" | "illumination" | "joy_ride" => bit == RD,
            "trick_shot" => bit == RD && !g.effect.again,
            "into_the_depths" => g.run.as_ref().is_some_and(|r| r.passed_ice > 0),
            _ => return Err("Unknown successful run event"),
        };
        if matches {
            window.push(Source::event(g)?, "success", Handler::SuccessEvent);
        }
    }
    if let Some((id, heap)) = g.run.as_ref().and_then(|r| r.fire) {
        window.push(
            Source::delayed_heap(id, heap),
            "success",
            Handler::SuccessBurn,
        );
    }
    Ok(())
}

pub(crate) fn on_success_burn(g: &mut Game, _: Action) -> Result {
    fire::burn(g)?;
    reactions::resume(g)
}

pub(crate) fn identity(g: &mut Game, a: Action) -> Result {
    match card(a.id.ok_or("Missing successful run identity")?)
        .id
        .as_str()
    {
        RYO => {
            g.credits[RUNNER] += 1;
            if !g.deal.corp.hand.is_empty() {
                g.run.as_mut().unwrap().ryo_trash = true;
                g.phase = Phase::RigChoice;
                g.side = Side::Corp;
            }
        }
        crate::identity::DEWI => crate::identity::dewi_success(g),
        SABLE => {
            g.clicks[RUNNER] += 1;
            g.rig.run_click = Some(g.serial);
        }
        _ => return Err("Unknown successful run identity"),
    }
    advance(g)
}

pub(crate) fn installed(g: &mut Game, a: Action) -> Result {
    let i = a.rig.ok_or("Missing installed success listener")?;
    let p = &mut g.rig.pieces[i];
    match card(p.id).id.as_str() {
        "virtuoso" => {
            let run = g.run.as_mut().ok_or("Missing marked run")?;
            if run.server == "hq" {
                run.central += 1;
            } else {
                run.virtuoso = Some(p.instance);
            }
        }
        "whistleblower" => upkeep::trigger(g, i)?,
        "maglectric_rapid_748_mod" => challenge::maglectric(g, i),
        "detente" => challenge::detente(g, i),
        "mu_safecracker" => safecracker::trigger(g, i)?,
        "nga" => challenge::nga(g, i),
        "world_tree" => breach_tools::world_tree(g, i),
        "cordyceps" => breach_tools::cordyceps(g, i),
        "leech" => *p.virus.get_or_insert(0) += 1,
        "stowaway" => g.credits[RUNNER] += 2,
        "pennyshaver" => p.credit += 1,
        "endurance" | "wake_implant_v2a_jrj" => *p.power.get_or_insert(0) += 1,
        "pan_weave" if g.credits[0] > 0 => {
            g.credits[0] -= 1;
            g.credits[1] += 1;
        }
        "pan_weave" => {}
        "zenit_chip_jz_2mj" => draw::success(g, 1, 0)?,
        "dreamnet" => {
            let identity = card(g.identities[RUNNER]);
            let link = identity.link.unwrap_or(0)
                + g.rig.active_count(g.serial, "cybertrooper_talut") as i16;
            let bonus =
                g.identity.digital || identity.subtypes.iter().any(|s| s == "digital") || link >= 2;
            draw::success(g, 1, i16::from(bonus))?;
        }
        "red_team" => {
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

pub(crate) fn event(g: &mut Game, a: Action) -> Result {
    match card(a.id.ok_or("Missing success event")?).id.as_str() {
        "jailbreak" => {
            if draw::interrupt(g, 1, draw::Resume::Jailbreak)? {
                return Ok(());
            }
            g.deal.draw(false, 1)?;
            g.run.as_mut().unwrap().central += 1;
        }
        "clean_getaway" => g.credits[RUNNER] += 6,
        "joy_ride" => draw::success(g, 5, 0)?,
        "finality" => g.run.as_mut().unwrap().central += 3,
        "bahia_bands" | "katorga_breakout" | "illumination" | "into_the_depths" => {
            crate::effects::success_prompt(g)?;
        }
        "tailgate" => g.run.as_mut().unwrap().central += 2,
        "take_a_dive" if g.run.as_ref().unwrap().fired_subroutine => {
            if crate::identity::editorial::available(g)
                || crate::identity::corp(g) == "the_zwicky_group_invisible_hands"
            {
                return Err("Unsupported Take a Dive bad publicity reaction");
            }
            g.bad_pub += 1;
        }
        "take_a_dive" => {}
        "trick_shot" => {
            let r = g.run.as_mut().unwrap();
            r.credits += 2;
            r.central += 1;
        }
        "eye_for_an_eye" => tags::success(g, crate::effects::SuccessTag::Eye)?,
        "transfer_of_wealth" => {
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
    let mut w = Window::new("success", Phase::Trigger, crate::reactions::Finish::NoOp);
    success(g, server, &mut w)?;
    w.start(g)?;
    if !reactions::current(g, "success") {
        g.phase = phase;
    }
    Ok(())
}
