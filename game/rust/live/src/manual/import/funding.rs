//! The TS basic action spent its clicks and removed its copy from the
//! grip before presenting the credit split. Native funding reserves the
//! whole action and commits it exactly once when the split is complete.
//! Compare the same committed progress without mutating either position.
use super::{Checkpoint, ManualMatch, refs};
use serde_json::Value;
use trace7_archive::{
    Error, Node, Position,
    pieces::Pieces,
    resolution::{Owner, Resolution},
};
use trace7_rules::{
    Action, Game, Piece, Player, Pool, Side,
    pay::{FundingKind, Source},
    visibility::Board,
};

mod ledger;
mod question;
use ledger::{Debit, payments};

/// Re-check after automatic passes and prepared responses have settled.
/// Commands that did not need an alternative funding path still have to
/// agree with the complete historical payment sequence.
pub(super) fn verify(
    g: &Game,
    position: &Position,
    cp: &Checkpoint<'_>,
) -> Result<(), &'static str> {
    let ledger = Debit::load(position).map_err(|_| "funding-ledger")?;
    if !Debit::agrees(&ledger, g, true) {
        return Err("funding-debits");
    }
    let r = &cp.runtime.resolution;
    if g.funding.is_some() != (r.choice.choose == "funding-source")
        || g.funding.is_some() && !same_question(g, r)
    {
        return Err("funding-question");
    }
    Ok(())
}

/// A historical automatic allocation can require consent today and vice
/// versa. Retry only the same typed command with manual allocation enabled,
/// leaving all other automation intact. Every path still needs the complete
/// private checkpoint, independent debit verification and uniqueness.
pub(super) fn recover(
    game: &ManualMatch,
    played: &Value,
    cp: &Checkpoint<'_>,
    apply: impl Fn(&ManualMatch) -> Result<Vec<ManualMatch>, Error>,
) -> Result<Vec<ManualMatch>, Error> {
    let mut ordinary = apply(game)?;
    let retained = cp.runtime.resolution.choice.choose == "funding-source";
    if retained {
        for path in &mut ordinary {
            question::align(path, &cp.runtime.resolution);
        }
    }
    if ordinary.is_empty()
        || !retained
            && ordinary
                .iter()
                .all(|m| m.game.funding.is_none() && payments(&m.game).next().is_none())
    {
        return Ok(ordinary);
    }
    let evidence = PaymentEvidence {
        paid: Debit::load(cp.position)?,
        pieces: &cp.runtime.pieces,
        resolution: &cp.runtime.resolution,
        pool: cp.runner.credits,
        run: cp
            .root
            .get("run")
            .and_then(|r| r.get("credits"))
            .and_then(Node::as_i64),
    };
    if ordinary.iter().all(|m| {
        Debit::agrees(&evidence.paid, &m.game, true)
            && evidence.accounts_identified(&m.game)
            && evidence.matches(&m.game)
    }) {
        return Ok(ordinary);
    }
    let mut start = game.clone();
    start.set_manual_funding([true; 2]);
    let work = apply(&start)?;
    if !work.iter().any(|m| m.game.funding.is_some()) {
        return Ok(ordinary);
    }
    resolve(work, played, &evidence, game.game.manual_funding)
}

fn bill_for(g: &Game, played: &Value, paid: &[Debit]) -> bool {
    let Some(pending) = g.funding.as_deref() else {
        return false;
    };
    let target = match (played["kind"].as_str(), pending.kind()) {
        (Some("break"), FundingKind::Ability | FundingKind::Stealth) => &played["breaker"],
        (Some("install"), FundingKind::Install)
        | (Some("play"), FundingKind::Play)
        | (Some("advance"), FundingKind::Advance)
        | (Some("rez"), FundingKind::Rez) => &played["card"],
        (
            Some("ability" | "stealth-pump" | "counter-pump"),
            FundingKind::Ability | FundingKind::Stealth,
        ) => &played["source"],
        (Some("trash"), FundingKind::Trash) => {
            if played.get("credits").is_some_and(|v| *v != pending.cost)
                || played.get("source").is_some()
            {
                return false;
            }
            &played["card"]
        }
        (Some("steal"), FundingKind::Steal) => {
            return trace7_rules::run::viewed_access(g, g.side)
                .is_some_and(|p| refs::matches(g, &played["card"], p));
        }
        (Some("remove-tag"), FundingKind::RemoveTag) => {
            return pending.committed_action() == Some(&Action::RemoveTag);
        }
        (Some("bid"), FundingKind::Trace | FundingKind::Ordinary) => {
            return played["credits"] == pending.cost
                && played["contest"]
                    == if pending.kind() == FundingKind::Trace {
                        "trace"
                    } else {
                        "psi"
                    };
        }
        (Some("run"), FundingKind::Ordinary) => {
            return match pending.committed_action() {
                Some(Action::Run(site)) => played["server"] == site.as_str(),
                _ => Debit::covers(paid, g),
            };
        }
        // Only a separately proved charge can advance an incidental
        // invoice, for example one reached inside a prompted effect.
        _ => return Debit::covers(paid, g),
    };
    payment_target(g).is_some_and(|p| refs::matches(g, target, p))
}

fn payment_target(g: &Game) -> Option<&Piece> {
    let pending = g.funding.as_deref()?;
    if pending.kind() == FundingKind::Trash {
        // A central access is deliberately omitted by Pending::target.
        // Only the actual paid action may refer to the current access.
        let Action::Encounter(trace7_rules::run::Choice::Trash(n)) = pending.committed_action()?
        else {
            return None;
        };
        return (*n == pending.cost && g.side == Side::Runner)
            .then(|| trace7_rules::run::viewed_access(g, Side::Runner))
            .flatten();
    }
    pending.target(g)
}

fn resolve(
    work: Vec<ManualMatch>,
    played: &Value,
    evidence: &PaymentEvidence<'_>,
    manual: [bool; 2],
) -> Result<Vec<ManualMatch>, Error> {
    resolve_bills(
        work,
        played,
        &evidence.paid,
        Boundary::Checkpoint(evidence),
        manual,
    )
}

enum Boundary<'a> {
    Checkpoint(&'a PaymentEvidence<'a>),
    #[cfg(any(test, feature = "replay-audit"))]
    Recorded {
        awaiting_payment: bool,
    },
}

/// For recordings with an obsolete install quote, require a settled bill
/// and all its debits, including exact bank handles. A zero quote must have
/// no charges on either side. Missing evidence cannot prove a nonzero fee.
#[cfg(feature = "replay-audit")]
pub fn proves_install_price(
    g: &Game,
    price: i16,
    position: &Position,
    account: impl Fn(&str) -> Option<String>,
) -> bool {
    let Ok(mut paid) = Debit::load(position) else {
        return false;
    };
    paid.iter_mut().all(|d| d.bind(&account).is_ok()) && install_charge(g, price, &paid)
}

#[cfg(any(test, feature = "replay-audit"))]
fn install_charge(g: &Game, price: i16, paid: &[Debit]) -> bool {
    g.funding.is_none()
        && paid.len() == payments(g).count()
        && Debit::agrees(paid, g, true)
        && payments(g).try_fold(price, |left, t| {
            (t.side == Side::Corp).then_some(left)?.checked_add(t.delta)
        }) == Some(0)
}

/// A compacted game has no private funding question or original handle
/// namespace. Translate the payer's recorded accounts against the prior
/// board before trying the same legal action with explicit allocation.
#[cfg(feature = "replay-audit")]
pub(super) fn recorded_payments(
    game: &ManualMatch,
    played: &Value,
    position: &Position,
    awaiting_payment: bool,
    account: impl Fn(&str) -> Option<String>,
    apply: impl Fn(&ManualMatch) -> Vec<ManualMatch>,
) -> Result<Vec<ManualMatch>, Error> {
    let ordinary = apply(game);
    if !ordinary.is_empty()
        && played["kind"] != "break"
        && ordinary
            .iter()
            .all(|m| m.game.funding.is_none() && payments(&m.game).next().is_none())
    {
        return Ok(ordinary);
    }
    let mut paid = Debit::load(position)?;
    if paid.is_empty() {
        return Ok(ordinary);
    }
    for debit in &mut paid {
        debit.bind(&account)?;
    }
    recorded_paths(game, played, awaiting_payment, &paid, ordinary, apply)
}

#[cfg(any(test, feature = "replay-audit"))]
fn recorded_paths(
    game: &ManualMatch,
    played: &Value,
    awaiting_payment: bool,
    paid: &[Debit],
    mut ordinary: Vec<ManualMatch>,
    apply: impl Fn(&ManualMatch) -> Vec<ManualMatch>,
) -> Result<Vec<ManualMatch>, Error> {
    if ordinary.is_empty() && !awaiting_payment && !paid.is_empty() && played["kind"] == "break" {
        ordinary.extend(super::bundles::printed_break(game, played));
    }
    // A recorded install can mean either a pending replacement review or
    // keeping every layer. Retain each independently proved automatic path.
    // Retrying with manual funding may open a new discount choice before
    // the very debit that proves the automatic path.
    let count = ordinary.len();
    ordinary.retain(|m| {
        m.game.funding.is_some() == awaiting_payment && Debit::agrees(paid, &m.game, true)
    });
    if count != 0 && ordinary.len() == count {
        return Ok(ordinary);
    }
    let mut start = game.clone();
    start.set_manual_funding([true; 2]);
    ordinary.extend(resolve_bills(
        apply(&start),
        played,
        paid,
        Boundary::Recorded { awaiting_payment },
        game.game.manual_funding,
    )?);
    if ordinary.len() > 64 {
        return Err(Error::Unsupported);
    }
    Ok(ordinary)
}

fn resolve_bills(
    mut work: Vec<ManualMatch>,
    played: &Value,
    paid: &[Debit],
    boundary: Boundary<'_>,
    manual: [bool; 2],
) -> Result<Vec<ManualMatch>, Error> {
    let mut results = Vec::new();
    let mut remaining: usize = 512;
    let (checkpoint, retained) = match boundary {
        Boundary::Checkpoint(cp) => (Some(cp), cp.resolution.choice.choose == "funding-source"),
        #[cfg(any(test, feature = "replay-audit"))]
        Boundary::Recorded { awaiting_payment } => (None, awaiting_payment),
    };
    while let Some(mut next) = work.pop() {
        if let Some(evidence) = checkpoint.filter(|_| retained) {
            question::align(&mut next, evidence.resolution);
        }
        let g = &next.game;
        // Passing the ice can itself change balances. The enclosing
        // verifier checks those after its permitted automatic passes.
        // A planned break can have several completed pump or row payments
        // before an actual funding question. Stop at the first unpaid bill
        // once every observed debit has been consumed, never one bill earlier.
        let finished = g.funding.is_none()
            || retained
                && Debit::agrees(paid, g, true)
                && checkpoint.is_none_or(|cp| cp.matches(g));
        // Live checkpoints also validate the complete ledger after settling
        // automatic actions. A compacted move has no later private check.
        if !Debit::agrees(paid, g, finished && checkpoint.is_none()) {
            continue;
        }
        if finished {
            if retained == g.funding.is_some() {
                next.set_manual_funding(manual);
                results.push(next);
                if results.len() > 64 {
                    return Err(Error::Unsupported);
                }
            }
            continue;
        }
        if !bill_for(g, played, paid) || checkpoint.is_none() && !Debit::covers(paid, g) {
            continue;
        }
        if !manual[g.side as usize]
            && played["kind"] != "pay"
            && let Some(order) = Debit::automatic_order(paid, g)
        {
            if next.game.restore_funding_order(&order).is_err() {
                continue;
            }
            next.menu = next.game.actions();
        }
        let g = &next.game;
        // Only a single bill can be reconstructed from balance changes.
        // Across multiple activations use exact debits or keep alternatives
        // for the physical inventory and run verifier.
        let allocation = if played["kind"] == "install" && g.side == Side::Runner && paid.is_empty()
        {
            checkpoint.and_then(|cp| cp.split(g))
        } else {
            Debit::contribution(paid, g)
        };
        let menu = next.menu(g.side);
        for (i, action) in menu.iter().enumerate() {
            let Action::Funding(amount) = action else {
                continue;
            };
            if allocation.is_some_and(|expected| expected != *amount) {
                continue;
            }
            remaining = remaining.checked_sub(1).ok_or(Error::Unsupported)?;
            let mut branch = next.clone();
            if branch.apply_automatic(g.side, next.revision(), i).is_ok() {
                work.push(branch);
            }
        }
    }
    Ok(results)
}

struct PaymentEvidence<'a> {
    paid: Vec<Debit>,
    pieces: &'a Pieces<'a>,
    resolution: &'a Resolution<'a>,
    pool: i64,
    run: Option<i64>,
}

impl PaymentEvidence<'_> {
    fn accounts_identified(&self, g: &Game) -> bool {
        if self.paid.is_empty() {
            // A modern default can coincidentally spend the same totals
            // in another order. If any temporary or stored credits were
            // involved, compare *all* legal splits when no ledger survives.
            return !payments(g).any(|t| t.pool != Pool::Credits);
        }
        self.paid.iter().all(Debit::identified)
    }

    fn card(&self, g: &Game, p: &Piece) -> Option<i64> {
        let uid = g.handle(p);
        let saved = self.pieces.piece(&uid)?;
        if saved.id != p.id.name() || saved.uid != uid {
            return None;
        }
        match self.pieces.counters(saved)?.get("credit") {
            Some(n) => n.as_i64(),
            None => Some(0),
        }
    }

    fn split(&self, g: &Game) -> Option<i16> {
        let bill = g.funding.as_ref()?;
        let parts = bill.sources[bill.assigned.len()..]
            .iter()
            .map(|a| {
                let balance = match a.source {
                    Source::Card(uid) => self.card(g, g.piece(uid)?)?,
                    Source::Run => self.run?,
                    Source::Pool => self.pool,
                };
                Some((
                    a.name(g),
                    a.total.checked_sub(i16::try_from(balance).ok()?)?,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        let amount = parts.first()?.1;
        bill.plan(g, amount, &parts).ok()?;
        Some(amount)
    }

    fn matches(&self, g: &Game) -> bool {
        let retained = self.resolution.choice.choose == "funding-source";
        if retained != g.funding.is_some()
            || self.pool != i64::from(g.runner.credits)
            || g.run
                .as_ref()
                .is_some_and(|r| self.run.is_some_and(|n| n != i64::from(r.credits)))
        {
            return false;
        }
        if retained && !same_question(g, self.resolution) {
            return false;
        }
        g.rig
            .iter()
            .chain(&g.runner.resolving)
            .chain([&g.runner.identity])
            .all(|p| {
                self.card(g, p)
                    .is_some_and(|amount| amount == i64::from(p.credits))
            })
    }
}

fn same_question(g: &Game, r: &Resolution<'_>) -> bool {
    question::check(g, r).is_ok()
}

pub(super) fn staged(g: &Game) -> Option<(&Piece, &'static str)> {
    use trace7_rules::visibility::Reserved;
    let board = Board {
        g,
        seat: Side::Runner,
    };
    Some(match board.reserved(Side::Runner)? {
        Reserved::Playing(piece) => (piece, "other"),
        Reserved::Installing(piece) => (piece, "installing"),
    })
}

pub(super) fn clicks(g: &Game, cp: &Checkpoint<'_>, seat: &Player) -> Result<i64, &'static str> {
    checked_clicks(g, &cp.runtime.resolution, seat)
}

fn checked_clicks(g: &Game, r: &Resolution<'_>, seat: &Player) -> Result<i64, &'static str> {
    let clicks = i64::from(seat.clicks);
    if !std::ptr::eq(seat, &g.runner) {
        return Ok(clicks);
    }
    if g.side == Side::Runner
        && g.funding.as_ref().is_some_and(|p| {
            matches!(
                p.kind(),
                FundingKind::Ability | FundingKind::Stealth | FundingKind::Trash
            )
        })
        && !same_question(g, r)
    {
        return Err("funding-ability");
    }
    let Some((piece, _)) = staged(g) else {
        return Ok(clicks);
    };
    let funding = g.funding.as_ref().ok_or("funding")?;
    let (owner, step) = match funding.kind() {
        FundingKind::Play => ("play", "playing"),
        FundingKind::Install => ("installation", "cost"),
        _ => return Err("funding-kind"),
    };
    let action = r.active.last().ok_or("funding-owner")?;
    let target = g.handle(piece);
    // Mirror the TS interruption contract. A valid account selection still
    // cannot complete a different play or a later stage of the same card.
    if action.owner != Owner::Mechanic(owner)
        || action.progress.get(step).and_then(Node::as_str) != Some("credits")
        || action.progress.get("p").and_then(link) != Some(target.as_str())
        || action
            .progress
            .get("fee")
            .is_some_and(|fee| fee.as_i64() != Some(i64::from(funding.cost)))
    {
        return Err("funding-owner");
    }
    question::check(g, r)?;
    // Same typed cost as runner::play, including Double discounts.
    seat.clicks
        .checked_sub(g.play_clicks(piece.id))
        .map(i64::from)
        .ok_or("funding-clicks")
}

fn link(n: &Node) -> Option<&str> {
    n.get("$piece")?.as_str()
}

#[cfg(test)]
mod tests;
