//! The ice can limit printed rows without affecting granted rows. These
//! limits depend on both physical sources and are rechecked between payments.
use super::{Game, Piece, Run, Sub, Uid, breakers::live, definition};
use crate::Source;
use trace7_cards::Modifier;

/// A resolved prohibition survives the source leaving play. It expires
/// when the target leaves play, even on a same-turn reinstall.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct BreakLock {
    pub source: Source,
    pub target: Source,
}

impl BreakLock {
    /// Project only the original, publicly identifiable installation.
    pub fn public_target(self, game: &Game) -> Option<&Piece> {
        game.public_piece(self.target.uid)
            .filter(|p| p.handle == self.target.handle)
    }
}

impl Run {
    pub fn prevent_breaks(&mut self, lock: BreakLock) {
        self.run_effects_mut().break_locks.push(lock);
    }

    pub fn break_lock(&self, uid: Uid) -> Option<Source> {
        self.run_effects()
            .break_locks
            .iter()
            .find(|lock| lock.target.uid == uid)
            .map(|lock| lock.source)
    }
}

#[derive(Clone, Copy)]
pub struct BreakLimits {
    pub printed: usize,
    pub total: usize,
    pub reason: Option<&'static str>,
    pub source: Option<Source>,
}

impl BreakLimits {
    const OPEN: Self = Self {
        printed: usize::MAX,
        total: usize::MAX,
        reason: None,
        source: None,
    };

    const fn blocked(reason: &'static str, source: Option<Source>) -> Self {
        Self {
            printed: 0,
            total: 0,
            reason: Some(reason),
            source,
        }
    }

    pub(crate) fn eligible(self, sub: &Sub) -> bool {
        self.total > 0 && live(sub) && (sub.granted || self.printed > 0)
    }
}

impl Game {
    pub(super) fn denies_ai_breaks(&self, ice: &Piece) -> bool {
        !self.silenced_by_host(ice.uid)
            && definition(ice.id).is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| m.forbids_ai_break(|| self.advancement(ice)))
            })
    }

    pub fn break_guard(&self, ice: Uid) -> Option<Source> {
        self.marker(ice, Modifier::PreventBreakMarked)
            .map(Into::into)
    }

    pub fn break_limits(&self, uid: Uid) -> BreakLimits {
        let Some(run) = &self.run else {
            return BreakLimits::OPEN;
        };
        let Some(ice) = run.ice.and_then(|uid| self.piece(uid)) else {
            return BreakLimits::OPEN;
        };
        if let Some(source) = run.break_lock(uid) {
            return BreakLimits::blocked(
                "This card can’t break subroutines this run.",
                Some(source),
            );
        }
        if uid != ice.uid
            && let Some(source) = self.break_guard(ice.uid)
        {
            return BreakLimits::blocked(
                "Runner cards can’t break subroutines on this ice.",
                Some(source),
            );
        }
        if let Some(lockdown) = self.lockdown()
            && definition(lockdown.id)
                .is_some_and(|d| d.modifiers.contains(&Modifier::IcebreakersOnly))
            && !self
                .piece(uid)
                .is_some_and(|p| p.id.card().has_subtype("icebreaker"))
        {
            return BreakLimits::blocked(
                "Only icebreakers can break subroutines.",
                Some(lockdown.into()),
            );
        }
        if run.allowances.blocked
            // A conditional ability can pay to break a row without being a
            // paid ability. Check paid locks when offering the activation.
            || self.piece(uid).is_some_and(|p| self.source_disabled(p))
            || self
                .blocked_breaks
                .iter()
                .any(|class| class.subtype().is_some_and(|s| self.ice_has_type(ice, s)))
        {
            return BreakLimits::blocked("Breaking is prevented.", None);
        }
        let Some(text) = definition(ice.id) else {
            return BreakLimits::OPEN;
        };
        let is =
            |p: Option<&Piece>, subtype: &str| p.is_some_and(|p| p.id.card().has_subtype(subtype));
        let mut cap = run
            .run_effects()
            .printed_limits
            .iter()
            .filter(|&&(target, _)| target == ice.uid)
            .map(|&(_, n)| usize::from(n))
            .min()
            .unwrap_or(usize::MAX);
        if run.printed_protected {
            cap = 0;
        }
        let restrictions = if self.silenced_by_host(ice.uid) {
            &[][..]
        } else {
            text.modifiers
        };
        if ice.uid == uid
            && !restrictions.is_empty()
            && text
                .printed_break()
                .is_some_and(|b| !b.permitted(|| self.is_tagged()))
        {
            return BreakLimits::blocked("The Runner must be untagged.", None);
        }
        for modifier in restrictions {
            let limit = match *modifier {
                Modifier::BreakRequiresInstalled(subtype)
                    if !self
                        .rig
                        .iter()
                        .any(|p| p.faceup && p.id.card().has_subtype(subtype)) =>
                {
                    return BreakLimits::blocked("Breaking is prevented.", Some(ice.into()));
                }
                Modifier::OnlyFracter if !is(self.piece(uid), "fracter") => 0,
                _ if modifier.forbids_ai_break(|| self.advancement(ice))
                    && is(self.piece(uid), "ai") =>
                {
                    return BreakLimits::blocked("AI programs cannot break this ice.", None);
                }
                Modifier::LimitExceptSubtype { limit, subtype }
                    if !is(self.piece(uid), subtype) =>
                {
                    usize::from(limit)
                        + run
                            .subs
                            .iter()
                            .filter(|s| {
                                !s.granted
                                    && s.broken
                                    && is(s.by.and_then(|u| self.piece(u)), subtype)
                            })
                            .count()
                }
                _ => match modifier
                    .printed_break_limit(|| self.advancement(ice), || run.server == "hq")
                {
                    Some(limit) => limit,
                    None => continue,
                },
            };
            cap = cap.min(limit);
        }
        let budget = run
            .run_effects()
            .grip_fee
            .and_then(|(_, n)| self.runner.hand.len().checked_div(usize::from(n)))
            .unwrap_or(usize::MAX);
        if cap == usize::MAX {
            return BreakLimits {
                total: budget,
                ..BreakLimits::OPEN
            };
        }
        let printed =
            cap.saturating_sub(run.subs.iter().filter(|s| !s.granted && s.broken).count());
        let total = printed + run.subs.iter().filter(|s| s.granted && live(s)).count();
        BreakLimits {
            printed,
            total: total.min(budget),
            source: Some(ice.into()),
            reason: (total == 0)
                .then_some("This card can’t break the remaining printed subroutines."),
        }
    }
}
