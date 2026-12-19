//! Each completed activation emits break, followed by fullBreak in the
//! same window if every arrow is now broken. The next activation belongs
//! to the caller, not to the charge or other ability that interrupted it.
use super::*;
use crate::reactions::{self, BreakListener, FullBreak, IceBreakClick, Source, Window, triggers};
use crate::rig::credits;

#[derive(Clone, Debug)]
enum Next {
    Paid(Source, Payment),
    Counters(Source, u16),
    Hardware,
}

#[derive(Default, Clone, Debug)]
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

pub(super) fn clicks(ice: CardId) -> u8 {
    if card(ice).id == "ansel_2_0" { 2 } else { 1 }
}

// The payment is one occurrence per activation (including Ansel's two
// clicks). Tyr has no matching predicate. A copy on another server fires
// but checks the actual target only when resolving, before arrow selection.
pub(super) fn click_spent(g: &mut Game) -> Result<(), &'static str> {
    let mut w = Window::nested(g, "iceBreakClick", Phase::Break, after_click);
    for s in g.servers.iter() {
        for (k, p) in s.ice.iter().enumerate() {
            let site = (s.id, true, k);
            if p.rezzed
                && let Some(rule) = triggers(p.id).on_ice_break_click
                && !crate::rig::hosts::suppressed(g, site)
            {
                match rule {
                    IceBreakClick::Tyr => w.push(Source::installed(g, site)?, "iceBreakClick", tyr),
                }
            }
        }
    }
    if w.is_empty() {
        after_click(g)
    } else {
        w.start(g)
    }
}

fn tyr(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if a.site == Some(current(g).site) {
        g.delayed.next_clicks += 1;
    }
    reactions::resume(g)
}

fn after_click(g: &mut Game) -> Result<(), &'static str> {
    manual(g, None, u16::from(clicks(current(g).ice)))
}

// The first weak break is an occurrence even when no Tailor is installed.
// Match by event, then rig order. Only test charge targets at resolution:
// another source in this same window can put the first power on a card.
pub(super) fn emit(g: &mut Game) -> Result<(), &'static str> {
    let weak = encounter::strength(current(g)) <= 0
        && g.rig.weak_broken.replace(g.serial) != Some(g.serial);
    let e = current_mut(g);
    let first = !std::mem::replace(&mut e.broke_once, true);
    let e = current(g);
    let mut w = Window::new("break", Phase::Break, finish);
    if first || weak {
        for (i, p) in g.rig.active(g.serial) {
            match triggers(p.id).on_break {
                Some(BreakListener::Flux) if first && p.host == Some(e.site) => {
                    w.push(Source::rig(g, i)?, "break", charge);
                }
                Some(BreakListener::Tailor) if weak => {
                    w.push(Source::rig(g, i)?, "break", tailor);
                }
                _ => {}
            }
        }
    }
    if triggers(e.ice).on_break == Some(BreakListener::Farmer) && active_ice(g, e) {
        w.push(Source::installed(g, e.site)?, "break", farmer);
    }
    if !e.fully_broken && e.broken == first_rows(e.count) {
        full_break(g, &mut w)?;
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

fn active_ice(g: &Game, e: &Encounter) -> bool {
    g.servers
        .get(e.site)
        .is_some_and(|p| p.rezzed && p.instance == e.instance)
        && !crate::rig::hosts::suppressed(g, e.site)
}

fn full_break(g: &mut Game, w: &mut Window) -> Result<(), &'static str> {
    current_mut(g).fully_broken = true;
    let e = current(g);
    if e.count != 0
        && let Some(i) = e.sole_breaker.and_then(|target| target.slot(g))
        && !crate::rig::muted(g, i)
    {
        let p = &g.rig.pieces[i];
        if let Some(rule) = triggers(p.id).on_full_break {
            use FullBreak::*;
            let eligible = match rule {
                Curupira => true,
                Lobisomem => programs::ice_type(g, e.ice, "code gate"),
                Orca | Abaasy | Bukhgalter | Makler => p.used != Some(g.serial),
                Lethe => return Err("Invalid full-break program"),
            };
            if eligible {
                w.push(Source::rig(g, i)?, "fullBreak", reward);
            }
        }
    }
    if triggers(e.ice).on_full_break == Some(FullBreak::Lethe) && active_ice(g, e) {
        w.push(Source::installed(g, e.site)?, "fullBreak", lethe);
    }
    Ok(())
}

/// No activation or break event occurred. Only emit fullBreak and return
/// any interrupted prompt to the side that already held priority.
pub(crate) fn priority_full_break(g: &mut Game) -> Result<(), &'static str> {
    let mut w = Window::nested(g, "fullBreak", Phase::Break, |g| {
        g.rig.break_window = None;
        Ok(())
    });
    full_break(g, &mut w)?;
    if w.is_empty() {
        return Ok(());
    }
    if g.rig.break_window.is_some() {
        return Err("Nested full break during activation");
    }
    g.rig.break_window = Some(BreakWindow::default());
    w.start(g)
}

fn charge(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if !g.rig.pieces.iter().any(|p| p.power.unwrap_or(0) > 0) {
        return reactions::resume(g);
    }
    let id = a.id.ok_or("Missing charge source")?;
    g.rig.charge = Some((id, Phase::EncounterIce, crate::rig::Charge::Optional));
    g.phase = Phase::RigChoice;
    Ok(())
}

fn tailor(g: &mut Game, _: Action) -> Result<(), &'static str> {
    g.credits[1] += 1;
    reactions::resume(g)
}

fn farmer(g: &mut Game, _: Action) -> Result<(), &'static str> {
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

fn reward(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing full-break source")?;
    let p = &mut g.rig.pieces[slot];
    use FullBreak::*;
    let rule = triggers(p.id)
        .on_full_break
        .ok_or("Missing full-break registration")?;
    if matches!(rule, Orca | Bukhgalter | Makler | Abaasy) {
        // Consume the first full break even when there is no target.
        p.used = Some(g.serial);
    }
    match rule {
        Curupira | Lobisomem => *p.power.get_or_insert(0) += 1,
        Lethe => return Err("Invalid full-break program"),
        Orca => return charge(g, a),
        Bukhgalter => g.credits[1] += 2,
        Makler => g.credits[1] += 1,
        Abaasy => {
            if !g.deal.runner.hand.is_empty() {
                g.rig.pending_break = Some(PendingBreak::Exchange(slot));
                g.phase = Phase::Break;
                return Ok(());
            }
        }
    }
    reactions::resume(g)
}

fn lethe(g: &mut Game, _: Action) -> Result<(), &'static str> {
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

fn finish(g: &mut Game) -> Result<(), &'static str> {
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
