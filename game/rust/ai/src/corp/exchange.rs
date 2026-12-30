//! Both seats see the score areas. An exchange preserves an agenda's
//! counters and overrides, and awards entry counters in its new area.
use super::*;
use trace7_rules::{
    Side,
    cards::{
        CorpEffect, Selection,
        behavior::{ScoreEntry, Scoring},
    },
};

pub(crate) fn swaps_scores(d: &Definition) -> bool {
    matches!(
        d.play,
        [Effect::Corp(CorpEffect::SelectCards(
            Selection::SwapScored(None)
        ))]
    )
}

pub(crate) struct Exchange<'a> {
    give: &'a Seen,
    take: &'a Seen,
    pub(crate) wins: bool,
    pub(super) gain: i64,
    pub(super) denied: i64,
}

// Preserve hosted points, which are included in the effective score but
// not the base. The Runner tax applies equally before and after the swap.
fn values(card: &Seen, from: Side, tax: i64) -> Option<(i64, i64)> {
    let id = card.id?;
    let base = card.score_value.or(id.card().points)?;
    let rule = Scoring::for_print(id);
    let counters = i16::try_from(card.counters.agenda).ok()?;
    let old = i64::from(rule.value(from, counters, base));
    let keep = card.score_points.map_or(old, |n| {
        i64::from(n) + if from == Side::Runner { tax } else { 0 }
    });
    let extra = (rule.added_counters)(ScoreEntry {
        side: from.other(),
        from_archives: false,
    });
    let moved = i64::from(rule.value(from.other(), counters.checked_add(extra)?, base));
    Some((keep, keep - old + moved))
}

impl Seat<'_> {
    pub(crate) fn stolen_exchange(&self, a: &Offer, stolen: &str) -> Option<i64> {
        let v = self.view;
        let give = v.runner.scored.iter().find(|p| p.uid == stolen)?;
        let take = v
            .corp
            .scored
            .iter()
            .find(|p| Some(&p.uid) == a.card.as_ref())?;
        let tax = self.taxes_with_local(Default::default()).points;
        let (old_r, new_c) = values(give, Side::Runner, tax)?;
        let (old_c, new_r) = values(take, Side::Corp, tax)?;
        let gain = new_r - old_r;
        let concession = new_c - old_c;
        if near_win(&v.runner, gain) && (!v.active.is_corp() || !near_win(&v.corp, concession)) {
            return Some(300);
        }
        Some(if near_win(&v.corp, concession) || gain <= concession {
            0
        } else {
            120 + 10 * (gain - concession) + gain
        })
    }

    pub(crate) fn score_exchange(&self) -> Option<Exchange<'_>> {
        let v = self.view;
        if v.corp.scored.is_empty() || v.runner.scored.is_empty() {
            return None;
        }
        let tax = self.taxes_with_local(Default::default()).points;
        let mut best = None;
        let mut rank = (false, 0, 0);
        for give in &v.corp.scored {
            let Some((old_c, new_r)) = values(give, Side::Corp, tax) else {
                continue;
            };
            for take in &v.runner.scored {
                let Some((old_r, new_c)) = values(take, Side::Runner, tax) else {
                    continue;
                };
                let gained = new_c - old_c;
                let conceded = new_r - old_r;
                let wins = near_win(&v.corp, gained);
                if !wins && (gained <= conceded || near_win(&v.runner, conceded)) {
                    continue;
                }
                let next = (wins, gained - conceded, gained);
                if next > rank {
                    best = Some(Exchange {
                        give,
                        take,
                        wins,
                        gain: gained,
                        denied: -conceded,
                    });
                    rank = next;
                }
            }
        }
        best
    }

    /// A tag trace can justify bidding above the normal ceiling
    /// when a held exchange can finish the game this action phase.
    pub(crate) fn exchange_after_trace(&self, id: PrintId, clicks: i64, cash: i64) -> bool {
        if self.level != ARCHITECT
            || clicks < 1
            || cash < 0
            || !self.view.active.is_corp()
            || self.view.runner.tagged()
            || !matches!(id.card().kind, Kind::Operation | Kind::Agenda)
            || id.card().has_subtype("terminal")
            || !definition(id)
                .and_then(|d| d.trace)
                .is_some_and(|t| t.tags_per_point() || t.single_tag())
        {
            return false;
        }
        self.held_exchange(clicks, cash) && self.score_exchange().is_some_and(|pair| pair.wins)
    }

    fn held_exchange(&self, clicks: i64, cash: i64) -> bool {
        self.hand.iter().filter_map(|p| p.id).any(|p| {
            definition(p).is_some_and(|d| d.requires_tagged() && swaps_scores(d))
                && play_clicks(p) <= clicks
                && i64::from(p.card().cost.unwrap_or_default()) <= cash
        })
    }

    pub(super) fn exchange_play(&self) -> Option<usize> {
        if self.view.corp.scored.is_empty() || self.view.runner.scored.is_empty() {
            return None;
        }
        if !self.view.runner.tagged()
            && let Some((i, _, _)) = self.stored_tags().next()
            && self.held_exchange(self.clicks, self.credits)
            && self.score_exchange().is_some()
        {
            return Some(i);
        }
        self.view.offers.iter().enumerate().find_map(|(i, a)| {
            if !legal(a) || a.kind != OfferKind::Play && !self.scored_trace(a) {
                return None;
            }
            let d = rules(a)?;
            if swaps_scores(d) {
                return self.score_exchange().map(|_| i);
            }
            let base = i64::from(d.trace?.base);
            self.exchange_after_trace(
                a.id?,
                self.clicks - a.click_cost.max(1),
                self.credits - cost(a) - self.trace_boost_needed(base),
            )
            .then_some(i)
        })
    }

    pub(super) fn exchange_pick(&self) -> Option<usize> {
        if !swaps_scores(rules(self.view.focus.as_ref()?)?) {
            return None;
        }
        // The engine asks first for a Corp card, then a Runner card.
        // Both score areas remain unchanged until the second pick.
        let pair = self.score_exchange()?;
        self.view.offers.iter().position(|a| {
            a.kind == OfferKind::Select
                && a.card
                    .as_ref()
                    .is_some_and(|uid| *uid == pair.give.uid || *uid == pair.take.uid)
        })
    }
}
