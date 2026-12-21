//! Printed Runner breaker rates and conditional modifiers. Keep the numbers
//! in one order here; the two TypeScript breaker helpers use different ones.
use super::{CardId, Game, Installed, Kind, RUNNER, card};

#[derive(Clone, Copy)]
pub(crate) struct Interface {
    pub target: &'static str,
    pub fee: i16,
    pub batch: u16,
    pub pump_cost: i16,
    pub boost: i16,
}

fn subtype(id: CardId, name: &str) -> bool {
    card(id).subtypes.iter().any(|s| s == name)
}

fn breaker_count(g: &Game) -> i16 {
    g.rig
        .pieces
        .iter()
        .filter(|p| subtype(p.id, "icebreaker"))
        .count() as i16
}

/// A zero boost means no printed pool-funded pump. Custom pumps and free
/// alternatives appear in the ordinary paid-ability section of encounters.
pub(crate) fn interface(g: &Game, id: CardId) -> Option<Interface> {
    #[cfg(feature = "catalog-probe")]
    if let Some(fixed) = crate::catalog_probe::interface(id) {
        return Some(fixed);
    }
    let (target, fee, batch, pump_cost, boost) = match card(id).id.as_str() {
        "utae" | "matryoshka" => ("", 1, 1, 1, 1),
        "lobisomem" => ("code gate", 1, 1, 1, 2),
        "orca" => ("sentry", 2, 999, 2, 3),
        "pressure_spike" => ("barrier", 1, 1, 2, 3),
        "boi_tata" => {
            let discount = i16::from(g.rig.trashed_own == Some(g.serial));
            ("sentry", 2 - discount, 2, 3 - discount, 3)
        }
        "mayfly" => ("all", 1, 1, 1, 1),
        "nanuq" => ("all", 2, 2, 1, 1),
        "cleaver" => ("barrier", 1, 2, 2, 1),
        "cats_cradle" => ("code gate", 1, 1, 1, 1),
        "tunnel_vision" => {
            let marked = g
                .run
                .as_ref()
                .is_some_and(|r| g.identity.mark == Some(r.server));
            (if marked { "all" } else { "" }, 2, 2, 2, 2)
        }
        "curupira" => ("barrier", 1, 1, 1, 1),
        "living_mural" => ("sentry", 1, 1, 1, 2),
        "begemot" => ("barrier", 1, 999, 0, 0),
        "hyperbaric" => ("code gate", 1, 1, 0, 0),
        "umbrella" => ("code gate", 2, 3, 0, 0),
        "carmen" => ("sentry", 1, 1, 2, 3),
        "principia" => ("barrier", 1, 1, 2, 2),
        "buzzsaw" => ("code gate", 1, 2, 3, 1),
        "unity" => ("code gate", 1, 1, 1, breaker_count(g)),
        "echelon" => ("sentry", 1, 1, 3, 2),
        "marjanah" => ("barrier", if g.success { 1 } else { 2 }, 1, 1, 1),
        "abaasy" | "shibboleth" => ("code gate", 1, 1, 2, 2),
        "gauss" => ("barrier", 1, 1, 2, 2),
        "bukhgalter" => ("sentry", 1, 1, 1, 1),
        "makler" => ("barrier", 2, 2, 2, 2),
        "rising_tide" => ("barrier", 1, 1, 1, 1),
        "sang_kancil" => {
            let run_event = g
                .resolving
                .is_some_and(|id| card(id).kind == Kind::Event && subtype(id, "run"));
            ("code gate", 1, 1, if run_event { 1 } else { 3 }, 2)
        }
        "tremolo" => {
            let cybernetics = g
                .rig
                .pieces
                .iter()
                .filter(|p| card(p.id).kind == Kind::Hardware && subtype(p.id, "cybernetic"))
                .count() as i16;
            ("barrier", (3 - cybernetics).max(0), 2, 2, 2)
        }
        "num" => ("sentry", 2, 1, 0, 0),
        "euler" => ("code gate", 2, 2, 1, 1),
        "odore" => ("sentry", 2, 999, 3, 3),
        // These Stealth abilities are separate from the printed pump.
        // They cannot be bundled into an automatic break at a strength gap.
        "afterimage" => ("sentry", 1, 2, 0, 0),
        "corsair" => ("barrier", 1, 1, 0, 0),
        "penrose" => ("code gate", 1, 1, 0, 0),
        "hantu" => ("sentry", 1, 1, 0, 0),
        "propeller" => ("barrier", 1, 1, 0, 0),
        "revolver" => ("sentry", 0, 1, 2, 3),
        _ => return None,
    };
    Some(Interface {
        target,
        fee,
        batch,
        pump_cost,
        boost,
    })
}

pub(crate) fn base_strength(g: &Game, p: &Installed) -> i16 {
    let c = card(p.id);
    let bonus = match c.id.as_str() {
        "gauss" if p.installed == g.serial => 3,
        "begemot" => i16::from(g.core),
        "living_mural" if p.installed == g.serial && p.used == Some(g.serial) => 3,
        "hyperbaric" => p.power.unwrap_or(0) as i16,
        "shibboleth" if g.points[0].max(g.points[1]) >= 4 => -2,
        "echelon" => breaker_count(g),
        "rising_tide" => g.discard[RUNNER]
            .iter()
            .filter(|&&id| subtype(id, "fracter"))
            .count() as i16,
        _ => 0,
    };
    let turbines = if subtype(p.id, "icebreaker") && !subtype(p.id, "ai") {
        g.rig
            .pieces
            .iter()
            .filter(|p| card(p.id).id == "k2cp_turbine")
            .count() as i16
    } else {
        0
    };
    let penalty = if subtype(p.id, "icebreaker") {
        crate::corp::score_ice::penalty(g)
    } else {
        0
    };
    c.strength.unwrap_or(0) - penalty
        + bonus
        + 2 * turbines
        + if p.installed == g.serial {
            p.install_strength
        } else {
            0
        }
}

pub(crate) fn matches(ice: CardId, target: &str) -> bool {
    target == "all" || subtype(ice, target)
}

// Manual choice order in gameplayMessages.ts. Re-selecting a present
// subtype is legal. Multiple copies accumulate until the encounter ends.
const ICE_TYPES: [&str; 21] = [
    "barrier",
    "code gate",
    "sentry",
    "bioroid",
    "ap",
    "destroyer",
    "observer",
    "harmonic",
    "mythic",
    "trap",
    "tracer",
    "advertisement",
    "ambush",
    "deep net",
    "deflector",
    "expendable",
    "grail",
    "liability",
    "morph",
    "next",
    "psi",
];

pub(crate) fn ice_types(g: &Game) -> &'static [&'static str] {
    if g.menu_pool.is_some() {
        &ICE_TYPES
    } else {
        &ICE_TYPES[..11]
    }
}

// Pelangi and Lycian use the same subtype mask. A host modifier belongs to
// this installation, even before the host ice is rezzed.
fn gained_type(g: &Game, site: crate::servers::Site, types: u32, target: &str) -> bool {
    (types != 0
        && ice_types(g)
            .iter()
            .position(|&name| name == target)
            .is_some_and(|i| types & (1 << i) != 0))
        || (matches!(target, "sentry" | "barrier" | "code gate")
            && super::hosts::attached(g, site, "chromatophores"))
}

// Use the site for queries across the board. A second copy of the ice
// being encountered must not inherit its temporary subtypes.
pub(crate) fn installed_type(
    g: &Game,
    site: crate::servers::Site,
    ice: &crate::servers::Installed,
    target: &str,
) -> bool {
    if matches(ice.id, target) {
        return true;
    }
    let types = if ice.rezzed {
        g.run
            .as_ref()
            .and_then(|r| r.encounter.as_ref())
            .filter(|e| e.site == site && e.ice == ice.id)
            .map_or(u32::from(ice.extra.lycian_types), |e| e.gained_types)
    } else {
        0
    };
    gained_type(g, site, types, target)
}

pub(crate) fn ice_type(g: &Game, ice: CardId, target: &str) -> bool {
    matches(ice, target)
        || g.run
            .as_ref()
            .and_then(|r| r.encounter.as_ref())
            .is_some_and(|e| e.ice == ice && gained_type(g, e.site, e.gained_types, target))
}

/// A free alternative doesn't replace the paid manual batch. Penrose can
/// cover barriers for one credit only on the turn it was installed.
pub(crate) fn alternative(g: &Game, p: &Installed, ice: CardId) -> Option<i16> {
    match card(p.id).id.as_str() {
        "euler" if p.installed == g.serial && ice_type(g, ice, "code gate") => Some(0),
        "penrose" if p.installed == g.serial && ice_type(g, ice, "barrier") => Some(1),
        "utae"
            if ice_type(g, ice, "code gate")
                && g.rig
                    .pieces
                    .iter()
                    .filter(|p| card(p.id).kind == Kind::Resource && subtype(p.id, "virtual"))
                    .count()
                    >= 3 =>
        {
            Some(1)
        }
        "odore"
            if ice_type(g, ice, "sentry")
                && g.rig
                    .pieces
                    .iter()
                    .filter(|p| card(p.id).kind == Kind::Resource && subtype(p.id, "virtual"))
                    .count()
                    >= 3 =>
        {
            Some(0)
        }
        _ => None,
    }
}

/// Positive changes target the breaker, negative changes target the ice.
pub(crate) fn stealth_change(id: CardId) -> Option<i16> {
    match card(id).id.as_str() {
        "afterimage" => Some(2),
        "penrose" => Some(3),
        "corsair" => Some(-3),
        _ => None,
    }
}

pub(crate) fn pump_counters(p: &Installed) -> Option<u16> {
    match card(p.id).id.as_str() {
        "propeller" => p.power,
        "hantu" => p.virus,
        _ => None,
    }
}

pub(crate) fn spend_pump_counters(p: &mut Installed, n: u16) {
    match card(p.id).id.as_str() {
        "propeller" => *p.power.as_mut().unwrap() -= n,
        "hantu" => *p.virus.as_mut().unwrap() -= n,
        _ => unreachable!(),
    }
}
