//! Resolve subtypes on the installed copy. The selectable vocabulary is
//! narrower than the types printed on older ice or granted during a run.
use super::{Game, ICE_TYPES, Piece};
use trace7_cards::Modifier;

impl Game {
    pub(crate) fn live_ice_types<'a>(&'a self, ice: &'a Piece) -> impl Iterator<Item = &'a str> {
        let vocabulary: &'a [&'a str] = ICE_TYPES;
        let ordinary = vocabulary
            .iter()
            .copied()
            .filter(move |name| self.ice_has_type(ice, name));
        // Mirrored subtypes can come from other rezzed ice, never from a
        // hidden defender. A name granted twice is still a single subtype.
        let printed = std::iter::once(ice)
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|other| other.uid != ice.uid && other.rezzed),
            )
            .flat_map(|card| card.id.card().subtypes.iter().map(String::as_str));
        let granted = self.run.iter().flat_map(|r| {
            r.run_effects()
                .run_types
                .iter()
                .map(|(_, name)| name.as_str())
        });
        let mut extra = Vec::new();
        for name in printed.chain(granted) {
            if !ICE_TYPES.contains(&name) && !extra.contains(&name) && self.ice_has_type(ice, name)
            {
                extra.push(name);
            }
        }
        ordinary.chain(extra)
    }

    /// Avoid allocating a second list for a visible copy with its printed types.
    pub(crate) fn modified_ice_types(&self, ice: &Piece) -> Option<Box<[String]>> {
        if !ice.rezzed {
            return None;
        }
        let printed = ice.id.card();
        let dynamic = super::definition(ice.id).is_some_and(|d| {
            d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::MirrorIceSubtypes | Modifier::OddSubtype { .. }))
        }) || self.ice_types.iter().any(|&(uid, _)| uid == ice.uid)
            || self
                .runner_state
                .turn_effects
                .primary_types
                .contains(&ice.uid)
            || self
                .runner_state
                .turn_effects
                .painted
                .iter()
                .any(|&(uid, _)| uid == ice.uid)
            || self
                .rig
                .iter()
                .chain(&self.hosted)
                .any(|p| p.faceup && p.host == Some(ice.uid))
            || self.run.as_ref().is_some_and(|r| {
                r.run_effects()
                    .run_types
                    .iter()
                    .any(|(uid, _)| *uid == ice.uid)
                    || r.added_types.iter().any(|(_, uid, _)| *uid == ice.uid)
            });
        if !dynamic {
            return None;
        }
        let types: Vec<_> = self.live_ice_types(ice).collect();
        if types.len() == printed.subtypes.len() && types.iter().all(|t| printed.has_subtype(t)) {
            return None;
        }
        Some(types.into_iter().map(str::to_owned).collect())
    }
}
