use super::*;
use crate::Visible;

/// Pending evidence for a single encounter. The handle of an Archives
/// card is never linked to the handle of an installation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct ArchiveInstall {
    turn: u32,
    run: u64,
    site: String,
    ice: String,
    index: usize,
    deck: i64,
    draws: u64,
    shuffles: u64,
    hand: usize,
    cursor: u64,
    board: BTreeSet<String>,
    exposed: BTreeMap<String, PrintId>,
}

impl ArchiveInstall {
    pub(super) fn before(v: &Observation) -> Option<Self> {
        use trace7_rules::cards::ice::{InstallFrom, Subroutine};
        let run = v.run.as_ref()?;
        if run.phase != "encounter-ice" || v.corp.discard.is_empty() {
            return None;
        }
        let ice = run.ice.as_ref()?;
        let rows = definition(ice.id?)?.ice?.subs;
        if ice.suppressed || rows.len() != ice.subs.len() || ice.subs.iter().any(|s| s.granted) {
            return None;
        }
        let index = rows.iter().zip(&ice.subs).position(|(sub, row)| {
            !row.broken
                && !row.fired
                && matches!(
                    sub,
                    Subroutine::Install(
                        InstallFrom::FreeFromHqOrArchives
                            | InstallFrom::HqOrArchives
                            | InstallFrom::HqOrArchivesNamed
                            | InstallFrom::Archives
                    )
                )
        })?;
        let exposed = v
            .corp
            .discard
            .iter()
            .map(|p| Some((p.uid.clone(), p.id?)))
            .collect::<Option<_>>()?;
        Some(Self {
            turn: v.turn,
            run: v.run_event_count,
            site: run.server.clone(),
            ice: ice.uid.clone(),
            index,
            deck: v.corp.deck,
            draws: v.corp_draws,
            shuffles: v.corp_shuffles,
            hand: v.corp.hand_size,
            cursor: v.hq_changes.count,
            exposed,
            board: v
                .servers
                .iter()
                .flat_map(|s| s.corp_installations())
                .map(|p| p.uid.clone())
                .collect(),
        })
    }

    pub(super) fn after(mut self, v: &Observation) -> Option<(String, PrintId)> {
        let run = v.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        let row = ice.subs.get(self.index)?;
        if run.phase != "movement"
            || v.turn != self.turn
            || v.run_event_count != self.run
            || self.site != run.server
            || self.ice != ice.uid
            || !row.fired
            || row.broken
            || ice.subs.iter().any(|s| s.granted)
            || v.corp.deck != self.deck
            || v.corp_draws != self.draws
            || v.corp_shuffles != self.shuffles
        {
            return None;
        }
        // Every intervening HQ change must be an arrival. In particular
        // an install from HQ, even of unseen ice, would break this chain.
        let hq = &v.hq_changes;
        let n = usize::try_from(hq.count.checked_sub(self.cursor)?).ok()?;
        let changes = &hq.recent[hq.recent.len().checked_sub(n)?..];
        if v.corp.hand_size.checked_sub(self.hand)? != n
            || changes
                .iter()
                .any(|(_, c)| !matches!(c, HqChange::Arrived(_)))
        {
            return None;
        }
        let mut added = None;
        for s in &v.servers {
            for p in &s.ice {
                if !self.board.remove(&p.uid) {
                    return None;
                }
            }
            for p in s.root_contents() {
                if !self.board.remove(&p.uid) {
                    if added.is_some() || !remote(s) || p.print().is_some() {
                        return None;
                    }
                    added = Some(p);
                }
            }
        }
        let p = added?;
        if !self.board.is_empty() {
            return None;
        }
        // No new, hidden or replaced discard. Ignore HQ arrival titles:
        // all removed cards that could occupy the slot must agree.
        for kept in &v.corp.discard {
            if self.exposed.remove(&kept.uid)? != kept.id? {
                return None;
            }
        }
        if self.exposed.len() != n + 1 {
            return None;
        }
        let mut candidates = self
            .exposed
            .into_values()
            .filter(|id| matches!(id.card().kind, Kind::Agenda | Kind::Asset | Kind::Upgrade));
        let id = candidates.next()?;
        candidates
            .all(|other| other == id)
            .then(|| (p.uid.clone(), id))
    }
}
