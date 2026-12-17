//! Eligibility differs between accessing a card and using a breaker. Hosted
//! credits stay on the physical card through each individual payment.
use super::{Game, card};

/// A split payment that draws zero credits from its installed source
/// doesn't consume the turn's first spend. Keep this history even when
/// The Twinning is installed later in the turn.
pub(crate) fn spend(g: &mut Game, slot: usize, n: i16) {
    if n == 0 {
        return;
    }
    g.rig.pieces[slot].credit -= n;
    if g.rig.spent_installed.replace(g.serial) != Some(g.serial) {
        for p in &mut g.rig.pieces {
            if card(p.id).id == "the_twinning" {
                *p.power.get_or_insert(0) += 1;
            }
        }
    }
}

pub(crate) fn refill(g: &mut Game) {
    for p in &mut g.rig.pieces {
        match card(p.id).id.as_str() {
            "azimat" => p.credit = p.credit.max(2),
            "mantle" => p.credit = p.credit.max(1),
            _ => {}
        }
    }
}

pub(crate) fn available(g: &Game, source: &str) -> i16 {
    g.rig
        .pieces
        .iter()
        .filter(|p| card(p.id).id == source)
        .map(|p| p.credit)
        .sum()
}

pub(crate) fn slot(g: &Game, source: &str) -> Option<usize> {
    g.rig
        .pieces
        .iter()
        .position(|p| p.credit > 0 && card(p.id).id == source)
}

pub(crate) fn single(g: &Game, source: &str) -> Result<Option<usize>, &'static str> {
    let index = slot(g, source);
    if let Some(i) = index
        && (g.run.as_ref().is_some_and(|r| r.credits > 0)
            || available(g, source) != g.rig.pieces[i].credit)
    {
        return Err("Unsupported simultaneous installed and run credit sources");
    }
    Ok(index)
}

pub(super) fn check(g: &Game, id: super::CardId) -> Result<(), &'static str> {
    let stealth = |id| {
        matches!(
            card(id).id.as_str(),
            "penrose" | "afterimage" | "corsair" | "mu_safecracker" | "hantu"
        )
    };
    if (card(id).id == "mantle" && g.rig.pieces.iter().any(|p| stealth(p.id)))
        || (stealth(id) && g.rig.pieces.iter().any(|p| card(p.id).id == "mantle"))
    {
        return Err("Unsupported simultaneous Mantle and stealth ability");
    }
    Ok(())
}
