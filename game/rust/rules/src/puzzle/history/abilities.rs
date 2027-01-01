//! Resolve portable addresses once, before the opening menu. Only the
//! physical handle and stable printed ability id enter the turn history.
use super::*;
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

fn number(s: &str) -> Option<usize> {
    if s.starts_with('0') || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<usize>().ok()?.checked_sub(1)
}

fn locate<'a>(g: &'a Game, path: &str) -> Option<&'a Piece> {
    let mut slots = path.split(".hosted.");
    let (zone, position) = slots.next()?.rsplit_once('.')?;
    let index = number(position)?;
    let mut p = match zone {
        "rig" => g.rig.iter().filter(|p| p.host.is_none()).nth(index)?,
        "hq" => g.corp.hand.get(index)?,
        "archives" => g.corp.discard.get(index)?,
        "rd" => g.corp.deck.get(index)?,
        "grip" => g.runner.hand.get(index)?,
        "heap" => g.runner.discard.get(index)?,
        "stack" => g.runner.deck.get(index)?,
        "corp.other" => g.corp.removed.get(index)?,
        "runner.other" => g.runner.removed.get(index)?,
        "corp.scored" => g.corp.scored.get(index)?,
        "runner.scored" => g.runner.scored.get(index)?,
        "corp.identity" if index == 0 => &g.corp.identity,
        "runner.identity" if index == 0 => &g.runner.identity,
        _ => {
            let (server, zone) = zone.split_once('.')?;
            let site = g.servers.iter().find(|s| s.id == server)?;
            match zone {
                "root" => site.root.iter().filter(|p| p.host.is_none()).nth(index)?,
                "ice" => site.ice.get(index)?,
                _ => return None,
            }
        }
    };
    for i in slots {
        p = g
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .chain(&g.rig)
            .chain(&g.hosted)
            .filter(|q| q.host == Some(p.uid))
            .nth(number(i)?)?;
    }
    Some(p)
}

pub(super) fn restore(g: &mut Game, uses: &[AbilityUse]) -> Result<usize> {
    let mut resources = 0;
    if uses.len() > 512 {
        return Err(UNSUPPORTED);
    }
    let mut seen = HashSet::new();
    for usage in uses {
        let p = locate(g, &usage.copy).ok_or(UNSUPPORTED)?;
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
