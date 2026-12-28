//! Run-long rows follow one installation, even if the ice changes servers.
//! Rows granted on subsequent encounters are visible only on the encountered ice.
use super::*;
use std::num::NonZeroU32;
use trace7_cards::ice::Row;
use trace7_catalog::PrintId;

/// A run can retain a fact about an installation after that installation
/// has left play. Retiring its reference preserves the slot (and therefore
/// row ordinals, pass counts and target locks) without a selectable target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InstallationRef {
    Live(NonZeroU32),
    Retired,
}

impl InstallationRef {
    pub(super) fn bind(uid: Uid) -> Self {
        Self::Live(NonZeroU32::new(uid).expect("an installation cannot be the Corp identity"))
    }

    pub(super) fn uid(self) -> Option<Uid> {
        match self {
            Self::Live(uid) => Some(uid.get()),
            Self::Retired => None,
        }
    }

    pub(super) fn retire(&mut self, uid: Uid) {
        if self.uid() == Some(uid) {
            *self = Self::Retired;
        }
    }
}

// Named saves encode a retired reference as zero, the Corp identity's UID.
// The identity can neither be installed nor supply an installation-bound row.
impl Serialize for InstallationRef {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        self.uid().unwrap_or_default().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for InstallationRef {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        Ok(NonZeroU32::new(Uid::deserialize(deserializer)?).map_or(Self::Retired, Self::Live))
    }
}

/// Provenance used to reconcile a changing layout. Copies from the same
/// origin retain order, so variable rows disappear last-in, first-out.
/// Run grants are append-only. Their ordinal distinguishes two grants of
/// the same template, even if one was added during a nested encounter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RowOrigin {
    #[default]
    Variable,
    Printed(usize),
    Grant(usize),
    Source(InstallationRef),
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub(super) enum Grant {
    /// Fixed when this encounter starts, including across nested encounters.
    Prefix(InstallationRef, u16, PrintId),
    Borrowed(InstallationRef, trace7_cards::ice::Template),
    Target(InstallationRef, PrintId),
    Other(InstallationRef, PrintId),
    Next(PrintId),
}

/// CR 1.12.1. A new installation cannot revive an old grant. Keep slots
/// because later ordinals identify rows in live and suspended encounters.
pub(super) fn forget_ice(run: &mut Run, uid: Uid) {
    for grant in &mut run.grants {
        let bound = match grant {
            Grant::Prefix(target, ..) | Grant::Borrowed(target, _) | Grant::Target(target, _) => {
                target
            }
            // The run-wide effect continues. Only the exclusion expires.
            Grant::Other(source, _) => source,
            Grant::Next(_) => continue,
        };
        bound.retire(uid);
    }
    run.run_types.retain(|(ice, _)| *ice != uid);
}

fn supplied_by(id: PrintId) -> Option<Row> {
    let mut row = definition(id)?.granted?;
    if let trace7_cards::ice::RowLabel::Granted(text) = row.label {
        row.label = trace7_cards::ice::RowLabel::GrantedBy(id, text);
    }
    Some(row)
}

pub(crate) fn inherit(g: &mut Game, target: Uid, donor: Uid) -> Result<()> {
    use trace7_cards::ice::Template;
    let card = g
        .piece(donor)
        .filter(|p| p.rezzed)
        .ok_or("Missing source ice")?;
    let templates = live_subroutines(g, card)
        .map(|row| {
            let template = Template::capture(card.id, row.label).ok_or("Invalid source row")?;
            if template.lookup().is_none() {
                return Err("Unknown source template");
            }
            Ok(Grant::Borrowed(InstallationRef::bind(target), template))
        })
        .collect::<Result<Vec<_>>>()?;
    let kinds: Vec<_> = ICE_TYPES
        .iter()
        .copied()
        .filter(|name| g.ice_has_type(card, name))
        .collect();
    let run = current(g)?;
    // The most recent group comes first. Prefixes inserted at encounter
    // start keep their existing place ahead of that group.
    run.grants.extend(templates.into_iter().rev());
    for name in kinds {
        if !run
            .run_types
            .iter()
            .any(|(uid, value)| *uid == target && value == name)
        {
            run.run_types.push((target, name.to_owned()));
        }
    }
    encounter::refresh_rows(g)
}

/// The first encounter fixes the target for the rest of the run.
pub(super) fn entering(run: &mut Run, uid: Uid) {
    run.copies = std::mem::take(&mut run.next_copies);
    for grant in &mut run.grants {
        if let Grant::Next(by) = *grant {
            *grant = Grant::Target(InstallationRef::bind(uid), by);
        }
    }
}

pub(super) fn add_prefix(g: &mut Game, ice: Uid, by: PrintId) -> Result<()> {
    let r = current(g)?;
    r.grants.push(Grant::Prefix(
        InstallationRef::bind(ice),
        r.encounter_index,
        by,
    ));
    encounter::refresh_rows(g)
}

/// Rezzed root effects precede the printed group on every matching ice.
/// They can come and go during a paid ability window.
pub(super) fn prefixes<'a>(
    g: &'a Game,
    ice: &'a Piece,
    encountering: bool,
) -> impl Iterator<Item = (RowOrigin, Row)> + Clone + 'a {
    let enabled = !g.silenced_by_host(ice.uid);
    let encounter = g.run.iter().flat_map(move |run| {
        run.grants
            .iter()
            .enumerate()
            .filter_map(move |(i, grant)| match *grant {
                Grant::Prefix(target, index, by)
                    if encountering
                        && target.uid() == Some(ice.uid)
                        && index == run.active_encounter() =>
                {
                    supplied_by(by).map(|row| (RowOrigin::Grant(i), row))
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
    let borrowed = g.run.iter().flat_map(move |run| {
        run.grants
            .iter()
            .enumerate()
            .rev()
            .filter_map(move |(i, grant)| match *grant {
                Grant::Borrowed(target, template) if target.uid() == Some(ice.uid) => {
                    Some((RowOrigin::Grant(i), template.borrowed()?))
                }
                _ => None,
            })
    });
    encounter.chain(borrowed).chain(stamped.chain(initial).filter_map(move |source| {
        let d = definition(source.id)?;
        let row = supplied_by(source.id)?;
        if source.host == Some(ice.uid) && source.faceup
            && d.modifiers.contains(&trace7_cards::Modifier::PrefixOnHost)
        {
            return Some((RowOrigin::Source(InstallationRef::bind(source.uid)),row));
        }
        if !ice.rezzed || !source.rezzed || g.suppressed(source.uid) {
            return None;
        }
        d.modifiers.iter().any(|m| {
            matches!(*m, trace7_cards::Modifier::PrefixOnIce(subtype) if g.ice_has_type(ice, subtype))
        }).then_some((RowOrigin::Source(InstallationRef::bind(source.uid)),row))
    })).filter(move |_| enabled)
}

pub(super) fn rows(
    g: &Game,
    uid: Uid,
    encountering: bool,
) -> impl Iterator<Item = (RowOrigin, Row)> + Clone + '_ {
    g.run
        .iter()
        .filter(move |_| !g.silenced_by_host(uid))
        .flat_map(move |run| {
            // Targeted grants precede encounter-only rows, irrespective of the
            // order in which they were gained.
            let permanent =
                run.grants
                    .iter()
                    .enumerate()
                    .filter_map(move |(i, grant)| match *grant {
                        Grant::Target(target, by) if target.uid() == Some(uid) => {
                            supplied_by(by).map(|row| (RowOrigin::Grant(i), row))
                        }
                        _ => None,
                    });
            let temporary =
                run.grants
                    .iter()
                    .enumerate()
                    .filter_map(move |(i, grant)| match *grant {
                        Grant::Other(source, by) if encountering && source.uid() != Some(uid) => {
                            supplied_by(by).map(|row| (RowOrigin::Grant(i), row))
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
            supplied_by(source.id)
                .map(|row| (RowOrigin::Source(InstallationRef::bind(source.uid)), row))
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

impl Game {
    pub(crate) fn strengthen_ice_for_run(&mut self, ice: Uid, amount: i16, extra_row: bool) {
        let target = self.public_piece(ice).map(crate::Source::from);
        let origin = self.queue.origin().filter(|o| {
            o.cause
                .source()
                .is_some_and(|s| self.public_piece(s.uid).is_some())
        });
        let Some(run) = self.run.as_mut() else { return };
        run.strengthen(ice, amount);
        if let Some(ice) = target {
            if let Some(origin) = origin {
                run.lasting_strength.push((ice, origin, amount));
            }
            self.record_reminder(crate::Occurrence::IceStrengthThisRun {
                ice,
                amount,
                extra_row,
            });
        }
    }
}

pub(crate) fn grant(g: &mut Game, uid: Uid, by: PrintId) -> Result<()> {
    grant_rows(g, uid, by, 1)
}

/// One stable origin per granted row, even when the source and instruction
/// are identical. Refresh once after installing the whole group.
pub(crate) fn grant_rows(g: &mut Game, uid: Uid, by: PrintId, count: usize) -> Result<()> {
    if definition(by).and_then(|d| d.granted).is_none() {
        return Err("Missing granted subroutine");
    }
    let r = current(g)?;
    r.grants.extend(std::iter::repeat_n(
        Grant::Target(InstallationRef::bind(uid), by),
        count,
    ));
    if r.ice == Some(uid) && r.phase.name() == "encounter-ice" {
        encounter::refresh_rows(g)?;
    }
    Ok(())
}

pub(super) fn future(g: &mut Game, source: Uid, next_only: bool) -> Result<()> {
    let by = g.piece(source).ok_or("Missing encounter source")?.id;
    current(g)?.grants.push(if next_only {
        Grant::Next(by)
    } else {
        Grant::Other(InstallationRef::bind(source), by)
    });
    Ok(())
}
