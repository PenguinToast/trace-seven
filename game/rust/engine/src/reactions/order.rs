//! Only the acting seat's matched occurrences enter this calculation.
//! Indices refer to those occurrences, including multiple matches from
//! one physical card. The game reopens this window after every resolution.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) enum Hint {
    Unknown,
    Inert,
    Unavailable,
    Dormant,
    NoTargets,
    Fixed,
    Recover,
    SoloChoice,
    Mark,
    RunnerDraw,
    OptionalCorpDraw,
    FinalPayout,
    Assignment,
    MoveGrid,
    #[serde(rename = "revealRD")]
    RevealRd,
    CorpDraw,
}

impl Hint {
    pub fn ready(self, manual: bool) -> bool {
        manual || self != Self::Unavailable
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Window {
    hints: Vec<Hint>,
    manual: bool,
    quota: Vec<usize>,
    scheduled: Vec<isize>,
    // Each pair names an income and another occurrence that can change it.
    adjustments: Vec<(usize, usize)>,
    deck: usize,
    observe_corp: bool,
    observe_runner: bool,
    // Roots of unprotected remote servers. None means a non-moving card.
    roots: Vec<Vec<Option<usize>>>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) enum Resolution {
    Pick(usize),
    Offer(Vec<usize>),
}

#[derive(Serialize, Debug, PartialEq)]
pub(super) struct Plan {
    #[serde(flatten)]
    result: Resolution,
    cancel: bool,
}

impl Window {
    pub fn resolve(&self) -> Plan {
        use Resolution::*;
        let pick = |i| Plan {
            result: Pick(i),
            cancel: false,
        };
        // A quota-dependent access replacement waits for all increases.
        let adjusting = !self.quota.is_empty() && self.quota.len() < self.hints.len();
        let candidates = (0..self.hints.len()).filter(|i| !adjusting || !self.quota.contains(i));
        let mut first = None;
        let mut ready = Vec::new();
        for i in candidates {
            first.get_or_insert(i);
            if self.hints.len() == 1 || self.hints[i].ready(self.manual) {
                ready.push(i);
            }
        }
        if adjusting && self.quota.len() + 1 == self.hints.len() {
            return pick(first.unwrap());
        }
        // A scheduled order stops as soon as the set of legal choices
        // changes. A newly affordable option deserves a fresh decision.
        let cancel = !self.scheduled.is_empty();
        if cancel
            && self.scheduled.len() == ready.len()
            && ready
                .iter()
                .all(|&i| self.scheduled.contains(&(i as isize)))
        {
            return pick(self.scheduled[0] as usize);
        }
        let result = match ready.as_slice() {
            [] => first.map_or_else(|| Offer(vec![]), Pick),
            [only] => Pick(*only),
            _ if self.manual => Offer(ready),
            _ => match self.smart(&ready) {
                Some(i) => Pick(ready[i]),
                None => Offer(ready),
            },
        };
        Plan { result, cancel }
    }

    fn smart(&self, ready: &[usize]) -> Option<usize> {
        use Hint::*;
        let hints: Vec<_> = ready
            .iter()
            .map(|&i| {
                if self
                    .adjustments
                    .iter()
                    .any(|&(target, source)| target == i && ready.contains(&source))
                {
                    Unknown
                } else {
                    self.hints[i]
                }
            })
            .collect();
        let first = |hint| hints.iter().position(|&h| h == hint);
        let all = |allowed: &[Hint]| hints.iter().all(|h| allowed.contains(h));
        if let Some(i) = first(Inert) {
            return Some(i);
        }
        if all(&[NoTargets, Dormant])
            || all(&[Mark, Fixed, NoTargets])
            || all(&[FinalPayout, Fixed])
            || all(&[RevealRd, Fixed])
        {
            return Some(0);
        }
        // Drawing between reveals can change what the Runner learns.
        // Never auto-order a potential deck-out or an observed draw.
        if (all(&[CorpDraw, Fixed])
            && !self.observe_corp
            && self.deck >= hints.iter().filter(|&&h| h == CorpDraw).count())
            || (all(&[RunnerDraw, Fixed]) && !self.observe_runner)
        {
            return Some(0);
        }
        if all(&[OptionalCorpDraw, Fixed]) && !self.observe_corp {
            return Some(first(Fixed).unwrap_or(0));
        }
        if all(&[Assignment, MoveGrid, Fixed, NoTargets]) {
            if let Some(i) = hints.iter().position(|h| matches!(h, Fixed | NoTargets)) {
                return Some(i);
            }
            // Two upgrades can compete if moving one deletes a server
            // that would have been a legal destination for the other.
            let movers: Vec<_> = ready
                .iter()
                .copied()
                .filter(|&i| self.hints[i] == MoveGrid)
                .collect();
            if movers.len() < 2
                || self
                    .roots
                    .iter()
                    .all(|root| root.iter().any(|p| p.is_none_or(|i| !movers.contains(&i))))
            {
                return Some(0);
            }
        }
        let choice = hints
            .iter()
            .position(|h| matches!(h, Recover | SoloChoice))?;
        let independent = hints.iter().enumerate().all(|(i, &h)| {
            i == choice || h == Fixed || (h == NoTargets && hints[choice] == Recover)
        });
        independent.then_some(usize::from(choice == 0))
    }
}

#[cfg(test)]
mod tests {
    use super::{Hint::*, Resolution::*, *};

    #[test]
    fn reprice_between_resolutions_and_cancel_a_stale_schedule() {
        let mut window = Window {
            hints: vec![Unavailable, Fixed, Unknown],
            scheduled: vec![1, 2],
            ..Default::default()
        };
        assert_eq!(
            window.resolve(),
            Plan {
                result: Pick(1),
                cancel: false
            }
        );
        window.hints = vec![Unknown, Unknown];
        window.scheduled = vec![1];
        assert_eq!(
            window.resolve(),
            Plan {
                result: Offer(vec![0, 1]),
                cancel: true
            }
        );
        window.hints[0] = Unavailable;
        window.scheduled = vec![0, 1];
        assert_eq!(
            window.resolve(),
            Plan {
                result: Pick(1),
                cancel: true
            }
        );
        window.manual = true;
        assert_eq!(
            window.resolve(),
            Plan {
                result: Pick(0),
                cancel: false
            }
        );
    }

    #[test]
    fn a_deck_out_observer_or_mixed_reveal_keeps_the_order_open() {
        let mut window = Window {
            hints: vec![CorpDraw, CorpDraw],
            deck: 1,
            ..Default::default()
        };
        assert_eq!(window.resolve().result, Offer(vec![0, 1]));
        window.deck = 2;
        assert_eq!(window.resolve().result, Pick(0));
        window.observe_corp = true;
        assert_eq!(window.resolve().result, Offer(vec![0, 1]));
        window.observe_corp = false;
        window.hints[1] = RevealRd;
        assert_eq!(window.resolve().result, Offer(vec![0, 1]));
    }
}
