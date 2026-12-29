//! Buy a quantity of counters as one payment.
use super::{Choice, INVALID, Pending, finish, interrupt};
use crate::{Action, Game, Result, Uid, pay};

pub(super) fn purchase(g: &mut Game, source: Uid) -> Result<()> {
    g.ability_text(g.piece(source).ok_or(INVALID)?)
        .and_then(|d| d.power_purchase)
        .ok_or(INVALID)?;
    interrupt(g, Pending::BuyPower { source })
}

pub(super) fn options(g: &Game, source: Uid, out: &mut Vec<Action>) {
    out.extend((0..=pay::ability(g, source)).map(|n| Action::Runner(Choice::Amount(n))));
}

pub(super) fn resume(g: &mut Game, source: Uid, choice: &Choice) -> Result<()> {
    let Choice::Amount(n) = *choice else {
        return Err(INVALID);
    };
    finish(g)?;
    if n == 0 {
        return Ok(());
    }
    let target = g.piece(source).ok_or(INVALID)?.installation_id();
    let at = g.before_cost();
    pay::ability_pay(g, source, n)?;
    super::After::PowerPurchase { target, amount: n }.paid(g, at)
}
