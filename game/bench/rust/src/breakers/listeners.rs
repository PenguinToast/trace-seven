//! Each completed activation emits break, followed by fullBreak in the
//! same window if every arrow is now broken. The next activation belongs
//! to the caller, not to the charge or other ability that interrupted it.
use super::*;
use crate::reactions::{self, Finish, Handler, Source, Window};
use crate::rig::credits;

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug)]
enum Next {
    Paid(Source, Payment),
    Counters(Source, u16),
    Hardware,
}

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Default, Clone, Debug)]
#[cfg_attr(feature = "checkpoint", serde(default))]
pub(crate) struct BreakWindow {
    next: Option<Next>,
    tag: bool,
}

pub(super) fn paid(g: &mut Game, p: Payment) -> Result<(), &'static str> {
    defer(g, Next::Paid(Source::rig(g, p.slot)?, p))
}

pub(super) fn counters(g: &mut Game, slot: usize, batch: u16) -> Result<(), &'static str> {
    defer(g, Next::Counters(Source::rig(g, slot)?, batch))
}

pub(super) fn hardware(g: &mut Game) -> Result<(), &'static str> {
    if g.rig.break_window.is_some() {
        return defer(g, Next::Hardware);
    }
    credits::hardware_used(g)
}

fn defer(g: &mut Game, next: Next) -> Result<(), &'static str> {
    let pending = g.rig.break_window.as_mut().ok_or("Missing break window")?;
    if pending.next.is_some() {
        return Err("Duplicate break continuation");
    }
    pending.next = Some(next);
    Ok(())
}

// The first weak break is an occurrence even when no Tailor is installed.
// Match by event, then rig order. Only test charge targets at resolution:
// another source in this same window can put the first power on a card.
pub(super) fn emit(g: &mut Game, slot: Option<usize>, prior: SubMask) -> Result<(), &'static str> {
    let weak = encounter::strength(current(g)) <= 0
        && g.rig.weak_broken.replace(g.serial) != Some(g.serial);
    let e = current(g);
    let full = e.broken.count_ones() == u32::from(e.count);
    let mut w = Window::new("break", Phase::Break, Finish::BreakWindow);
    if prior == 0 || weak {
        for (i, p) in g.rig.active(g.serial) {
            match card(p.id).id.as_str() {
                "flux_capacitor" if prior == 0 && p.host == Some(e.site) => {
                    w.push(Source::rig(g, i)?, "break", Handler::BreakCharge);
                }
                "the_tungsten_tailor" if weak => {
                    w.push(Source::rig(g, i)?, "break", Handler::BreakTailor);
                }
                _ => {}
            }
        }
    }
    let ice = card(e.ice).id.as_str();
    if ice == "gold_farmer" && !crate::rig::hosts::attached(g, e.site, "hush") {
        w.push(Source::installed(g, e.site)?, "break", Handler::BreakFarmer);
    }
    if full {
        if let Some(i) = slot
            && g.rig.sole_breaker == Some(i)
            && !crate::rig::muted(g, i)
        {
            let p = &g.rig.pieces[i];
            let eligible = match card(p.id).id.as_str() {
                "curupira" => true,
                "lobisomem" => programs::ice_type(g, e.ice, "code gate"),
                "orca" | "abaasy" | "bukhgalter" | "makler" => p.used != Some(g.serial),
                _ => false,
            };
            if eligible {
                w.push(Source::rig(g, i)?, "fullBreak", Handler::FullBreakReward);
            }
        }
        if ice == "lethe" && !crate::rig::hosts::attached(g, e.site, "hush") {
            w.push(
                Source::installed(g, e.site)?,
                "fullBreak",
                Handler::FullBreakLethe,
            );
        }
    }
    if w.is_empty() {
        // Only Umbrella can already be suspended at its own onBreak.
        return if g.rig.break_window.is_some() {
            finish(g)
        } else {
            Ok(())
        };
    }
    g.rig.break_window.get_or_insert_default();
    w.start(g)
}

pub(crate) fn charge(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if !g.rig.pieces.iter().any(|p| p.power.unwrap_or(0) > 0) {
        return reactions::resume(g);
    }
    let id = a.id.ok_or("Missing charge source")?;
    g.rig.charge = Some((id, Phase::EncounterIce, true));
    g.phase = Phase::RigChoice;
    Ok(())
}

pub(crate) fn tailor(g: &mut Game, _: Action) -> Result<(), &'static str> {
    g.credits[1] += 1;
    reactions::resume(g)
}

pub(crate) fn farmer(g: &mut Game, _: Action) -> Result<(), &'static str> {
    // The count advances only when this listener resolves. A printed
    // arrow broken under Hush still counts if the ability returns.
    let e = current_mut(g);
    let printed = (e.broken & !granted_mask(e)).count_ones() as u8;
    let counted = std::mem::replace(&mut e.gold_counted, printed);
    for _ in counted..printed {
        credits::corp_loss(g, 1);
    }
    reactions::resume(g)
}

pub(crate) fn reward(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing full-break source")?;
    let p = &mut g.rig.pieces[slot];
    let name = card(p.id).id.as_str();
    if matches!(name, "curupira" | "lobisomem") {
        *p.power.get_or_insert(0) += 1;
    } else {
        p.used = Some(g.serial);
        match name {
            "orca" => return charge(g, a),
            "bukhgalter" => g.credits[1] += 2,
            "makler" => g.credits[1] += 1,
            "abaasy" => {
                if !g.deal.runner.hand.is_empty() {
                    g.rig.pending_break = Some(PendingBreak::Exchange(slot));
                    g.phase = Phase::Break;
                    return Ok(());
                }
            }
            _ => return Err("Unknown full-break reward"),
        }
    }
    reactions::resume(g)
}

pub(crate) fn lethe(g: &mut Game, _: Action) -> Result<(), &'static str> {
    g.phase = Phase::EncounterIce;
    g.side = Side::Runner;
    if crate::identity::take_tag(g)? {
        g.rig
            .break_window
            .as_mut()
            .ok_or("Missing Lethe activation")?
            .tag = true;
        return Ok(());
    }
    reactions::resume(g)
}

pub(crate) fn waiting_for_tag(g: &Game) -> bool {
    g.rig.break_window.as_ref().is_some_and(|w| w.tag)
}

pub(crate) fn finish(g: &mut Game) -> Result<(), &'static str> {
    let pending = g
        .rig
        .break_window
        .take()
        .ok_or("Missing break continuation")?;
    g.phase = Phase::EncounterIce;
    g.side = Side::Runner;
    match pending.next {
        None => Ok(()),
        Some(Next::Hardware) => credits::hardware_used(g),
        Some(Next::Paid(source, mut p)) => {
            // Charging Environmental Testing can remove an earlier rig slot.
            // A changed fee or a lost source must stop the original plan.
            let Some(i) = source.resolve(g).and_then(|a| a.rig) else {
                return Ok(());
            };
            let piece = &g.rig.pieces[i];
            let e = current(g);
            let Some(b) = interface(g, piece.id) else {
                return Ok(());
            };
            let quote =
                programs::alternative(g, piece, e.ice).map_or((b.fee, b.batch), |price| (price, 1));
            if quote != (p.fee, p.batch)
                || !may_break(g, i)
                || strength(g, i) < encounter::strength(e)
                || credits::money(g, credits::Purpose::Ability) < p.fee
            {
                return Ok(());
            }
            p.slot = i;
            pay(g, p, None, false)
        }
        Some(Next::Counters(source, batch)) => {
            let Some(i) = source.resolve(g).and_then(|a| a.rig) else {
                return Ok(());
            };
            if counter_break(g, i).is_none() {
                return Ok(());
            }
            spend_counters(g, i, batch, true)
        }
    }
}
