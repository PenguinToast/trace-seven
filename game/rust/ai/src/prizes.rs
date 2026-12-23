//! Shared point valuation and sampling without replacement.
use super::{Kind, PrintId, definition};
use trace7_rules::{Side, cards::behavior::ScoreEntry};

pub(super) fn prize(id: PrintId, from_archives: bool) -> Option<usize> {
    if id.card().kind != Kind::Agenda {
        return None;
    }
    let points = id.card().points.unwrap_or_default();
    let value = definition(id)
        .and_then(|d| d.scoring)
        .map_or(points, |rule| {
            let counters = (rule.added_counters)(ScoreEntry {
                side: Side::Runner,
                from_archives,
            });
            rule.value(Side::Runner, counters, points)
        });
    Some(value.max(0) as usize)
}

pub(super) fn combinations(size: usize, draws: usize) -> f64 {
    if draws > size {
        return 0.;
    }
    (1..=draws.min(size - draws)).fold(1., |ways, i| ways * (size + 1 - i) as f64 / i as f64)
}
