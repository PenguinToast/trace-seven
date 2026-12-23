//! Authorize a new report against today's branch, even when the form was
//! opened before a rewind. An existing report keeps its original authority.
use super::{ARCHIVE, Command, Match, Played, Result, Transaction};
use serde::Deserialize;

#[derive(Deserialize)]
struct Annotation {
    decision: Option<Played>,
}

impl Match {
    /// Return the retained head and the exact frame selected by this cursor.
    /// Neither value may escape the live ancestry of a newly filed report.
    pub(in crate::native) async fn report_cursor(
        &self,
        tx: &Transaction<'_>,
        branch: i32,
        step: i32,
        cursor: Option<usize>,
        portable: bool,
    ) -> Result<(i32, i32)> {
        if branch > self.branch || step > self.revision {
            return Err(ARCHIVE.into());
        }
        let live = self.branch(tx).await?;
        let captured = self.branch_at(tx, step).await?;
        let length = captured
            .iter()
            .zip(&live)
            .take_while(|(a, b)| a == b)
            .count();
        let retained = &captured[..length];
        let &(head, _) = retained.last().ok_or(ARCHIVE)?;
        if head != step && (branch == self.branch || cursor.is_none()) {
            return Err(ARCHIVE.into());
        }
        let Some(cursor) = cursor else {
            return Ok((head, head));
        };
        let &(revision, _) = retained.get(cursor).ok_or(ARCHIVE)?;
        if !portable || cursor == 0 {
            return Ok((head, revision));
        }
        // V3 hides preference changes. Count authenticated commands in
        // order without generating menus or replaying any past action.
        let mut visible = 0;
        let mut selected = None;
        self.visit_branch(tx, retained, |_, frame, _| {
            let revision = frame.step() as i32;
            if revision == 0 || selected.is_some() {
                return Ok(());
            }
            let (_, facts) = self
                .binding(revision)
                .read_step::<Annotation>(&frame)
                .map_err(|_| ARCHIVE)?;
            if !matches!(
                facts.decision.ok_or(ARCHIVE)?.command,
                Command::Preference(_)
            ) {
                visible += 1;
                if visible == cursor {
                    selected = Some(revision);
                }
            }
            Ok(())
        })
        .await?;
        Ok((head, selected.ok_or(ARCHIVE)?))
    }
}
