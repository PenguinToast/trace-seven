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

    /// Returns Some(true) for a mismatch and None while waiting for a decision.
    pub(crate) fn commit(&mut self, g: &mut Game, a: Action) -> Result<Option<bool>, &'static str> {
        let n = a.contribution.ok_or("Missing psi amount")?;
        self.commit_amount(g, n)
    }

    pub(crate) fn commit_amount(
        &mut self,
        g: &mut Game,
        n: i16,
    ) -> Result<Option<bool>, &'static str> {
        let Some((different, receipts)) = self.allocate(g, n)? else {
            return Ok(None);
        };
        receipts.synchronous()?;
        Ok(Some(different))
    }

    /// Once funded, a psi game must settle all spend triggers before
    /// revealing the result. Never reopen either bid on a payment response.
    pub(crate) fn allocate(
        &mut self,
        g: &mut Game,
        n: i16,
    ) -> Result<Option<(bool, credits::Receipts)>, &'static str> {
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
        let Some(receipts) = credits::allocate(g, credits::Purpose::Other, runner, payment)? else {
            *self = Self::Funding(corp, runner);
            return Ok(None);
        };
        credits::corp_demand(g, runner);
        Ok(Some((corp != runner, receipts)))
    }
}
