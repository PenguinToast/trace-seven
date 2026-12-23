//! A bounded, process-local LRU of authenticated bytes. No game, rendered
//! view, authorization decision, or pending timing preference is cached.
use super::{Frame, Match, Result, database};
use std::{collections::VecDeque, sync::Mutex};
use tokio_postgres::GenericClient;

const MAX_ENTRIES: usize = 128;
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
pub(super) struct Pair {
    pub frame: Frame,
    pub parent: Option<Frame>,
    pub progress: Option<super::Progress>,
}

struct Entry {
    id: Box<str>,
    branch: i32,
    pair: Pair,
}

impl Entry {
    fn matches(&self, m: &Match, rev: i32) -> bool {
        self.id.as_ref() == m.id && self.branch == m.branch && self.pair.frame.step() as i32 == rev
    }

    // Count shared frames in both entries. Evicting one sibling must never
    // accidentally free up budget for bytes retained by another.
    fn bytes(&self) -> usize {
        size_of::<Self>()
            + self.id.len()
            + self.pair.frame.heap_size()
            + self.pair.parent.as_ref().map_or(0, Frame::heap_size)
    }
}

type Cache = Mutex<VecDeque<Entry>>;
static CACHE: Cache = Mutex::new(VecDeque::new());

#[cfg(test)]
tokio::task_local! {
    static ISOLATED: Cache;
}

fn with_cache<T>(read: impl FnOnce(&Cache) -> T) -> T {
    #[cfg(test)]
    if ISOLATED.try_with(|_| ()).is_ok() {
        return ISOLATED.with(read);
    }
    read(&CACHE)
}

#[cfg(test)]
impl Match {
    /// Isolate a warm-cache scenario from unrelated test databases. Both
    /// peers in its task still share the ordinary LRU limits, authentication,
    /// eviction and synchronization. Background tasks and concurrent replica
    /// tests retain the normal process-wide cache.
    pub(in crate::native) async fn isolated_heads(test: impl Future<Output = ()>) {
        ISOLATED.scope(Cache::default(), test).await
    }

    /// A fresh replica has neither the verified heads nor their accumulated
    /// statistics. Evict only the scenario's match to test that recovery path.
    pub(in crate::native) fn forget_cached_heads(id: &str) {
        with_cache(|cache| {
            cache
                .lock()
                .unwrap()
                .retain(|entry| entry.id.as_ref() != id)
        });
    }
}

/// It's safe to populate this immediately after INSERT, before commit.
/// Reuse requires both rows to be visible with their exact MACs and links
/// in the reader's own transaction, even if a rolled-back revision is reused.
pub(super) fn remember(
    m: &Match,
    frame: &Frame,
    parent: Option<&Frame>,
    progress: Option<super::Progress>,
) {
    let entry = Entry {
        id: m.id.as_str().into(),
        branch: m.branch,
        pair: Pair {
            frame: frame.clone(),
            parent: parent.cloned(),
            progress,
        },
    };
    with_cache(|cache| {
        let Ok(mut cache) = cache.lock() else { return };
        let rev = frame.step() as i32;
        cache.retain(|old| !old.matches(m, rev));
        cache.push_back(entry);
        let mut bytes = cache.iter().map(Entry::bytes).sum::<usize>();
        while cache.len() > MAX_ENTRIES || bytes > MAX_BYTES {
            let Some(old) = cache.pop_front() else { break };
            bytes -= old.bytes();
        }
    });
}

/// Rewinds reuse an immutable prefix but invalidate the old branch cache.
/// After a *fresh* authenticated read of the target, its running totals can
/// follow that exact revision. A reused revision number after a rollback
/// does not qualify unless its payload and ancestry are identical.
pub(super) fn inherited_progress(
    m: &Match,
    rev: i32,
    row: &tokio_postgres::Row,
) -> Option<super::Progress> {
    if m.branch == 0 {
        return None;
    }
    let previous = with_cache(|cache| {
        cache
            .lock()
            .ok()?
            .iter()
            .rev()
            .find(|e| {
                e.id.as_ref() == m.id
                    && e.branch < m.branch
                    && e.pair.frame.step() as i32 == rev
                    && e.pair.progress.is_some()
            })
            .map(|e| e.pair.clone())
    })?;
    if previous.frame.parent().map_or(-1, |p| p as i32) != row.get::<_, i32>(1)
        || !previous.frame.matches_wire(&m.binding(rev), row.get(2))
    {
        return None;
    }
    previous.progress
}

fn candidate(m: &Match, rev: i32) -> Option<Pair> {
    with_cache(|cache| {
        let mut cache = cache.lock().ok()?;
        let index = cache.iter().rposition(|entry| entry.matches(m, rev))?;
        let entry = cache.remove(index)?;
        let pair = entry.pair.clone();
        cache.push_back(entry);
        Some(pair)
    })
}

/// Only deeper, immutable ancestry is trusted from the earlier verification.
/// Every hit still checks the binding (including deal and signing key), branch,
/// step, logical parent and complete payload of each requested row.
pub(super) async fn load(
    m: &Match,
    tx: &(impl GenericClient + Sync),
    rev: i32,
) -> Result<Option<Pair>> {
    let Some(pair) = candidate(m, rev) else {
        return Ok(None);
    };
    let parent = pair.parent.as_ref().map(|frame| frame.step() as i32);
    let rows = tx
        .query(
            "SELECT rev,parent,frame FROM native_steps
         WHERE id=$1 AND rev IN ($2,$3) AND octet_length(frame)<=$4
         ORDER BY rev DESC",
            &[&m.id, &rev, &parent, &(Frame::MAX_ENCODED_BYTES as i32)],
        )
        .await
        .map_err(database)?;
    if rows.len() != 1 + usize::from(parent.is_some()) {
        return Ok(None);
    }
    for (row, frame) in rows
        .iter()
        .zip(std::iter::once(&pair.frame).chain(&pair.parent))
    {
        let step: i32 = row.get(0);
        if step != frame.step() as i32
            || row.get::<_, i32>(1) != frame.parent().map_or(-1, |p| p as i32)
            || !frame.matches_wire(&m.binding(step), row.get(2))
        {
            return Ok(None);
        }
    }
    Ok(Some(pair))
}
