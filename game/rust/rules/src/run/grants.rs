//! Rows granted to a particular piece persist for the run. Rows granted
//! on each subsequent encounter are visible only on the encountered ice.
use super::*;
use trace7_cards::ice::Row;
use trace7_catalog::PrintId;

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub(super) enum Grant {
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

pub(super) fn rows(
    g: &Game,
    uid: Uid,
    encountering: bool,
) -> impl Iterator<Item = Row> + Clone + '_ {
    g.run.iter().flat_map(move |run| {
        // Targeted grants precede encounter-only rows, irrespective of the
        // order in which they were gained.
        let permanent = run.grants.iter().filter_map(move |grant| match *grant {
            Grant::Target(target, by) if target == uid => definition(by)?.granted,
            _ => None,
        });
        let temporary = run.grants.iter().filter_map(move |grant| match *grant {
            Grant::Other(source, by) if encountering && source != uid => definition(by)?.granted,
            _ => None,
        });
        permanent.chain(temporary)
    })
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
