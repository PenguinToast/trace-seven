//! The ice can limit printed rows without affecting granted rows. These
//! limits depend on both physical sources and are rechecked between payments.
use super::{Game, Piece, Run, Sub, Uid, breakers::live, definition};
use trace7_cards::Modifier;

#[derive(Clone, Copy)]
pub struct BreakLimits {
    pub printed: usize,
    pub total: usize,
    pub reason: Option<&'static str>,
    pub cite_ice: bool,
}

impl BreakLimits {
    const OPEN: Self = Self {
        printed: usize::MAX,
        total: usize::MAX,
        reason: None,
        cite_ice: false,
    };

    const fn blocked(reason: &'static str, cite_ice: bool) -> Self {
        Self {
            printed: 0,
            total: 0,
            reason: Some(reason),
            cite_ice,
        }
    }

    pub(crate) fn eligible(self, sub: &Sub) -> bool {
        self.total > 0 && live(sub) && (sub.granted || self.printed > 0)
    }

    pub(crate) fn permits(self, run: &Run, rows: &[usize]) -> bool {
        rows.len() <= self.total
            && rows.iter().filter(|&&i| !run.subs[i].granted).count() <= self.printed
    }
}

impl Game {
    pub fn break_limits(&self, uid: Uid) -> BreakLimits {
        let Some(run) = &self.run else {
            return BreakLimits::OPEN;
        };
        let Some(ice) = run.ice.and_then(|uid| self.piece(uid)) else {
            return BreakLimits::OPEN;
        };
        if run.breaks.blocked
            || self.blocked_breaks.iter().any(|class| {
                class
                    .subtype()
                    .is_some_and(|s| ice.id.card().has_subtype(s))
            })
        {
            return BreakLimits::blocked("Breaking is prevented.", false);
        }
        let Some(text) = definition(ice.id) else {
            return BreakLimits::OPEN;
        };
        let is =
            |p: Option<&Piece>, subtype: &str| p.is_some_and(|p| p.id.card().has_subtype(subtype));
        let mut cap = usize::MAX;
        for modifier in text.modifiers {
            let limit = match *modifier {
                Modifier::BreakWhileUntagged if ice.uid == uid && self.runner.tags > 0 => {
                    return BreakLimits::blocked("The Runner must be untagged.", false);
                }
                Modifier::OnlyFracter if !is(self.piece(uid), "fracter") => {
                    return BreakLimits::blocked(
                        "This card can’t break the remaining printed subroutines.",
                        true,
                    );
                }
                Modifier::NoAiBreak(n)
                    if ice.advancement >= n.into() && is(self.piece(uid), "ai") =>
                {
                    return BreakLimits::blocked("AI programs cannot break this ice.", false);
                }
                Modifier::LimitHqBreaks(n) if run.server == "hq" => usize::from(n),
                Modifier::LimitPrintedBreaks { limit, advancement }
                    if ice.advancement >= advancement.into() =>
                {
                    usize::from(limit)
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
                _ => continue,
            };
            cap = cap.min(limit);
        }
        if cap == usize::MAX {
            return BreakLimits::OPEN;
        }
        let printed =
            cap.saturating_sub(run.subs.iter().filter(|s| !s.granted && s.broken).count());
        let total = printed + run.subs.iter().filter(|s| s.granted && live(s)).count();
        BreakLimits {
            printed,
            total,
            cite_ice: true,
            reason: (total == 0)
                .then_some("This card can’t break the remaining printed subroutines."),
        }
    }
}
