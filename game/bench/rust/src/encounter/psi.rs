//! A sealed Corp bid must not change either pool or the visible option set.
//! Both bids are committed before either side begins paying.
use super::*;
use crate::rig::credits;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum Bid {
    #[default]
    Corp,
    Runner(i16),
    Funding(i16, i16),
}

/// The bids themselves can be discarded as soon as payment commits.
/// Choose the continuation now, but never run it before the spend window.
pub(crate) struct Committed {
    pub(crate) different: bool,
    pub(crate) receipts: credits::Receipts,
}

impl Committed {
    pub(crate) fn then(
        self,
        g: &mut Game,
        phase: Phase,
        matched: fn(&mut Game) -> Result<(), &'static str>,
        differed: fn(&mut Game) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        self.receipts
            .then(g, phase, if self.different { differed } else { matched })
    }
}

impl Bid {
    pub(crate) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        if matches!(self, Self::Funding(..)) {
            out.extend(credits::choices(g).map(|n| Action {
                contribution: Some(n),
                ..choice
            }));
        } else {
            let available = if matches!(self, Self::Corp) {
                g.credits[0]
            } else {
                credits::money(g, credits::Purpose::Other)
            };
            out.extend((0..=2.min(available)).map(|n| Action {
                purpose: Some("psiBid"),
                contribution: Some(n),
                ..choice
            }));
        }
    }

    pub(crate) fn focus(self, g: &Game) -> Value {
        if matches!(self, Self::Funding(..)) {
            credits::focus(g, || Value::Null)
        } else {
            Value::Null
        }
    }

    /// None means a second bid or another funding choice is still due.
    pub(crate) fn commit(
        &mut self,
        g: &mut Game,
        a: Action,
    ) -> Result<Option<Committed>, &'static str> {
        let n = a.contribution.ok_or("Missing psi amount")?;
        self.commit_amount(g, n)
    }

    pub(crate) fn commit_amount(
        &mut self,
        g: &mut Game,
        n: i16,
    ) -> Result<Option<Committed>, &'static str> {
        let (corp, runner, payment) = match *self {
            Self::Corp => {
                *self = Self::Runner(n);
                return Ok(None);
            }
            Self::Runner(corp) => {
                g.credits[0] -= corp;
                (corp, n, None)
            }
            Self::Funding(corp, runner) => (corp, runner, Some(n)),
        };
        let Some(receipts) = credits::allocate_toll(g, runner, payment)? else {
            *self = Self::Funding(corp, runner);
            return Ok(None);
        };
        Ok(Some(Committed {
            different: corp != runner,
            receipts,
        }))
    }
}
