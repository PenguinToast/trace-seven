//! Corp installation costs. A split discount is committed before choosing
//! funding; any unused discount still belongs to the subsequent rez.
use super::{Action, CardId, Game, Site, Value, card, roots};
use std::ops::RangeInclusive;

fn sources(g: &Game) -> impl Iterator<Item = (Site, i16)> {
    roots::sources(g)
        .filter(|(_, p)| p.credit > 0 && card(p.id).id == "cybersand_harvester")
        .map(|(site, p)| (site, i16::from(p.credit)))
}

pub(super) fn affordable(g: &Game, fee: i16) -> bool {
    fee <= g.credits[0]
        || sources(g).map(|(_, n)| i32::from(n)).sum::<i32>() >= i32::from(fee - g.credits[0])
}

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone)]
pub(super) struct Payment {
    discount: Option<i16>,
    // Replacements are finished and no ability can intervene until debit.
    // Sources therefore stay at their original sites during every prompt.
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::accounts")
    )]
    accounts: Vec<(Site, i16)>,
    cursor: usize,
    owed: i16,
    available: i32,
}

impl Payment {
    pub(super) fn source(&self) -> Site {
        self.accounts[self.cursor].0
    }

    fn range(&self) -> RangeInclusive<i16> {
        let balance = self.accounts[self.cursor].1;
        let later = self.available - i32::from(balance);
        (i32::from(self.owed) - later).max(0) as i16..=self.owed.min(balance)
    }

    pub(super) fn options(&self, out: &mut Vec<Action>) {
        out.extend(self.range().rev().map(choice));
    }

    fn settle(mut self, g: &mut Game, mut answer: Option<i16>) -> Result<bool, &'static str> {
        while self.owed > 0 && self.cursor < self.accounts.len() {
            let range = self.range();
            let used = if let Some(n) = answer.take() {
                n
            } else if range.start() == range.end() {
                *range.start()
            } else {
                g.servers.payment = Some(Box::new(self));
                return Ok(false);
            };
            self.owed -= used;
            self.available -= i32::from(self.accounts[self.cursor].1);
            self.accounts[self.cursor].1 = used;
            self.cursor += 1;
        }
        // As in Payments.debit, expose no partial debits between choices.
        if self.owed > g.credits[0] {
            return Err("Insufficient Corp install funding");
        }
        for &(site, used) in &self.accounts[..self.cursor] {
            let p = g.servers.get_mut(site).unwrap();
            p.credit -= used as u8;
            p.extra.spent_credit = p.credit == 0;
        }
        g.credits[0] -= self.owed;
        Ok(true)
    }
}

pub(crate) fn focus(g: &Game) -> Option<Value> {
    let site = g.servers.payment.as_ref()?.source();
    Some(
        g.servers
            .get(site)?
            .projection(site.0.starts_with("remote"), None),
    )
}

pub(super) fn start(g: &mut Game, fee: i16, discount: Option<i16>) -> Result<bool, &'static str> {
    if fee == 0 {
        return Ok(true);
    }
    let accounts: Vec<_> = sources(g).collect();
    let available =
        i32::from(g.credits[0]) + accounts.iter().map(|(_, n)| i32::from(*n)).sum::<i32>();
    if available < i32::from(fee) || g.servers.payment.is_some() {
        return Err("Invalid Corp install funding");
    }
    Payment {
        discount,
        accounts,
        available,
        cursor: 0,
        owed: fee,
    }
    .settle(g, None)
}

pub(super) fn resume(g: &mut Game, amount: i16) -> Result<bool, &'static str> {
    if !g
        .servers
        .payment
        .as_ref()
        .is_some_and(|p| p.range().contains(&amount))
    {
        return Err("Invalid Corp install contribution");
    }
    g.servers.payment.take().unwrap().settle(g, Some(amount))
}

fn choice(n: i16) -> Action {
    Action {
        kind: "choice",
        contribution: Some(n),
        ..Default::default()
    }
}

pub(crate) fn discounts(g: &Game, id: CardId, fee: i16, max: i16, out: &mut Vec<Action>) {
    if let Some(payment) = &g.servers.payment {
        return payment.options(out);
    }
    // TS defaultDiscount saves the discount for rez when hosted credits
    // cover installation, without wasting more than the printed rez price.
    let hosted = sources(g).map(|(_, n)| n).sum::<i16>();
    let first = fee
        .min(max)
        .min((fee - hosted).max(max - card(id).cost.unwrap_or(0)).max(0));
    out.push(choice(first));
    out.extend(
        (0..=max)
            .filter(|&n| n != first && affordable(g, fee - n))
            .map(choice),
    );
}

/// None suspends the original split-discount prompt. On re-entry the answer
/// is a source contribution, never a new discount selection.
pub(crate) fn split(
    g: &mut Game,
    fee: i16,
    max: i16,
    answer: i16,
) -> Result<Option<i16>, &'static str> {
    if let Some(p) = &g.servers.payment {
        let discount = p.discount.ok_or("Missing reserved install discount")?;
        return Ok(resume(g, answer)?.then_some(discount));
    }
    if !(0..=max).contains(&answer) {
        return Err("Invalid shared install discount");
    }
    Ok(start(g, (fee - answer).max(0), Some(answer))?.then_some(answer))
}
