//! Rows granted to a particular piece persist for the run. Rows granted
//! on each subsequent encounter are visible only on the encountered ice.
use super::*;
use trace7_cards::ice::Row;
use trace7_catalog::PrintId;

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub(super) enum Grant {
    /// Fixed when this encounter starts, including across nested encounters.
    Prefix(Uid, u16, PrintId),
    Target(Uid, PrintId),
    Other(Uid, PrintId),
    Next(PrintId),
}

/// The first encounter fixes the target for the rest of the run.
pub(super) fn entering(run: &mut Run, uid: Uid) {
    run.copies = std::mem::take(&mut run.next_copies);
    for grant in &mut run.grants {
        if let Grant::Next(by) = *grant {
            *grant = Grant::Target(uid, by);
        }
    }
}

pub(super) fn entering_prefixes(g: &mut Game, uid: Uid) -> Result<()> {
    let r = current(g)?;
    r.encounters = r.encounters.checked_add(1).ok_or("Too many encounters")?;
    r.encounter_index = r.encounters;
    let index = r.encounter_index;
    if g.runner_state.encounter_count == 1 {
        let grants = crate::runner::active(g)
            .filter(|p| {
                definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::PrefixOnFirstEncounter)
                })
            })
            .map(|p| Grant::Prefix(uid, index, p.id))
            .collect::<Vec<_>>();
        current(g)?.grants.extend(grants.into_iter().rev());
    }
    Ok(())
}

/// Rezzed root effects precede the printed group on every matching ice.
/// They can come and go during a paid ability window.
pub(super) fn prefixes<'a>(
    g: &'a Game,
    ice: &'a Piece,
    encountering: bool,
) -> impl Iterator<Item = Row> + Clone + 'a {
    let enabled = !g.silenced_by_host(ice.uid);
    let encounter = g.run.iter().flat_map(move |run| {
        run.grants.iter().filter_map(move |grant| match *grant {
            Grant::Prefix(target, index, by)
                if encountering && target == ice.uid && index == run.active_encounter() =>
            {
                definition(by)?.granted
            }
            _ => None,
        })
    });
    // Printed and hosted prefixes share a chronology. A pre-rezzed
    // scenario root without an activation stamp comes before live grants.
    let stamped = g
        .prefix_order
        .iter()
        .rev()
        .filter_map(move |&uid| g.piece(uid));
    let initial = g
        .servers
        .iter()
        .flat_map(|site| &site.root)
        .filter(move |p| p.rezzed && !g.prefix_order.contains(&p.uid));
    encounter.chain(stamped.chain(initial).filter_map(move |source| {
        let d = definition(source.id)?;
        let row = d.granted?;
        if source.host == Some(ice.uid) && source.faceup
            && d.modifiers.contains(&trace7_cards::Modifier::PrefixOnHost)
        {
            return Some(row);
        }
        if !ice.rezzed || !source.rezzed || g.suppressed(source.uid) {
            return None;
        }
        d.modifiers.iter().any(|m| {
            matches!(*m, trace7_cards::Modifier::PrefixOnIce(subtype) if g.ice_has_type(ice, subtype))
        }).then_some(row)
    })).filter(move |_| enabled)
}

/// Retain fired/broken rows by their position *inside* the group. Losing
/// a granted row may never turn a broken click penalty into a broken ETR.
pub(super) fn refresh_prefixes(g: &mut Game) -> Result<()> {
    let run = active(g)?;
    let Some(ice) = run.ice.and_then(|uid| g.piece(uid)).filter(|p| p.rezzed) else {
        return Ok(());
    };
    let new = prefixes(g, ice, true).count() * (usize::from(run.copies) + 1);
    let old = run.global_prefixes;
    if new != old {
        let run = current(g)?;
        if new < old {
            run.subs.drain(new..old);
        } else {
            let row = Sub {
                granted: true,
                ..Sub::default()
            };
            run.subs
                .splice(old..old, std::iter::repeat_n(row, new - old));
        }
        run.global_prefixes = new;
    }
    Ok(())
}

pub(super) fn rows(
    g: &Game,
    uid: Uid,
    encountering: bool,
) -> impl Iterator<Item = Row> + Clone + '_ {
    g.run
        .iter()
        .filter(move |_| !g.silenced_by_host(uid))
        .flat_map(move |run| {
            // Targeted grants precede encounter-only rows, irrespective of the
            // order in which they were gained.
            let permanent = run.grants.iter().filter_map(move |grant| match *grant {
                Grant::Target(target, by) if target == uid => definition(by)?.granted,
                _ => None,
            });
            let temporary = run.grants.iter().filter_map(move |grant| match *grant {
                Grant::Other(source, by) if encountering && source != uid => {
                    definition(by)?.granted
                }
                _ => None,
            });
            permanent.chain(temporary)
        })
        .chain(g.operations_on(uid).filter_map(move |source| {
            let d = definition(source.id)?;
            if d.modifiers.contains(&trace7_cards::Modifier::PrefixOnHost)
                || g.silenced_by_host(uid)
            {
                return None;
            }
            d.granted
        }))
}

/// A copy retains its printed instruction and origin for trace resolution,
/// but does not count against limits on breaking printed subroutines.
pub(super) fn repeated(row: Row, count: u16) -> impl Iterator<Item = Row> {
    use trace7_cards::ice::RowLabel;
    let mut copy = row;
    if let RowLabel::Printed(index) = row.label {
        copy.label = RowLabel::Copied(index);
    }
    std::iter::once(row).chain(std::iter::repeat_n(copy, usize::from(count)))
}

pub(crate) fn grant(g: &mut Game, uid: Uid, by: PrintId) -> Result<()> {
    if definition(by).and_then(|d| d.granted).is_none() {
        return Err("Missing granted subroutine");
    }
    let r = current(g)?;
    if r.ice == Some(uid) && r.phase.name() == "encounter-ice" {
        let width = usize::from(r.copies) + 1;
        let suffix = r
            .grants
            .iter()
            .filter(|grant| matches!(grant, Grant::Other(source, _) if *source != uid))
            .count();
        let index = r
            .subs
            .len()
            .checked_sub(suffix * width)
            .ok_or("Missing encounter grants")?;
        r.subs.splice(
            index..index,
            std::iter::repeat_n(
                Sub {
                    granted: true,
                    ..Sub::default()
                },
                width,
            ),
        );
    }
    r.grants.push(Grant::Target(uid, by));
    Ok(())
}

pub(super) fn future(g: &mut Game, source: Uid, next_only: bool) -> Result<()> {
    let by = g.piece(source).ok_or("Missing encounter source")?.id;
    current(g)?.grants.push(if next_only {
        Grant::Next(by)
    } else {
        Grant::Other(source, by)
    });
    Ok(())
}
