//! Resolve portable addresses once, before the opening menu. Only the
//! physical handle and stable printed ability id enter the turn history.
use super::*;
use crate::puzzle::address::{Row, Slots};
use crate::{Kind, Piece, definition};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::puzzle) struct AbilityUse {
    copy: String,
    mode: Option<String>,
    count: u8,
}

struct Opening<'a>(&'a Game);

impl<'a> Slots for Opening<'a> {
    type Card = &'a Piece;
    fn servers(&self) -> impl Iterator<Item = &str> {
        self.0.servers.iter().map(|s| s.id.as_str())
    }
    fn at(&self, row: Row<'_, Self::Card>, index: usize) -> Option<Self::Card> {
        use Row::*;
        let g = self.0;
        let board = crate::visibility::Board { g, seat: g.side };
        match row {
            Identity(s) => (index == 0).then(|| &g.player(s).identity),
            Hand(s) => g.player(s).hand.get(index),
            Deck(s) => g.player(s).deck.get(index),
            Discard(s) => g.player(s).discard.get(index),
            Scored(s) => g.player(s).scored.get(index),
            Other(s) => g.player(s).removed.get(index),
            Rig => board.rig().filter(|p| p.host.is_none()).nth(index),
            Ice(site) => g.server(site)?.ice.get(index),
            Root(site) => g.server(site)?.root_slots().nth(index),
            Encounter => None,
            Children(p) => board
                .installed_children(p)
                .chain(board.held_children(p))
                .nth(index),
        }
    }
}

pub(super) fn restore(g: &mut Game, uses: &[AbilityUse]) -> Result<usize> {
    let mut resources = 0;
    if uses.len() > 512 {
        return Err(UNSUPPORTED);
    }
    let mut seen = HashSet::new();
    for usage in uses {
        let p = Opening(g).resolve(&usage.copy).ok_or(UNSUPPORTED)?;
        let d = definition(p.id).ok_or(UNSUPPORTED)?;
        let mut choices = d.abilities.iter().filter(|a| {
            a.cost.clicks().is_some_and(|n| n > 0)
                && a.mode.and_then(|m| m.id) == usage.mode.as_deref()
        });
        let entry = match choices.next() {
            Some(a) if choices.next().is_none() => Repeat::Ability(p.handle, a.id),
            None if d.archive_play.is_some() && usage.mode.is_none() => Repeat::Archive(p.handle),
            _ => return Err(UNSUPPORTED),
        };
        if !(1..=99).contains(&usage.count) || !seen.insert((p.uid, usage.mode.as_deref())) {
            return Err(UNSUPPORTED);
        }
        if p.id.card().kind == Kind::Resource {
            resources += usize::from(usage.count);
            g.runner_state.this_turn.resource_action = Some(g.serial);
        }
        g.this_turn.acted = true;
        g.this_turn
            .repeats
            .get_or_insert_default()
            .extend(std::iter::repeat_n(entry, usize::from(usage.count)));
    }
    Ok(resources)
}
