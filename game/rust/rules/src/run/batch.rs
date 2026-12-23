//! A selected break uses the same paid activations and subroutine choices
//! as manual play. Preserve remaining targets across a payment prompt.
use super::*;
use trace7_cards::ability::Encounter as Interaction;

const INVALID: &str = "Invalid subroutine selection";

/// While paying pumps, keep the authorized activation count and the
/// subsequent break terms. A changed price must never buy a different break.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Pumps {
    remaining: i16,
    price: i16,
    per: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Batch {
    ice: Uid,
    source: Uid,
    activation: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pumps: Option<Pumps>,
    rows: Vec<usize>,
}

fn activation(g: &Game, uid: Uid, cost: i16, count: u8) -> Result<Choice> {
    let p = g.piece(uid).ok_or(INVALID)?;
    Ok(if g.preferred_break(p).is_some() {
        Choice::Alternate { uid, cost }
    } else {
        Choice::Break { uid, cost, count }
    })
}

fn reacts(g: &Game, ice: Uid) -> bool {
    g.piece(ice).is_some_and(|p| {
        g.matches_trigger(p, Event::EachBreak) || g.matches_trigger(p, Event::EachPrintedBreak)
    })
}

/// Reach the same payment boundaries as a manual break when an earlier
/// activation can change the credits available for the following one.
pub(super) fn split_full(g: &mut Game, uid: Uid) -> Result<bool> {
    let r = active(g)?;
    let ice = r.ice.ok_or(INVALID)?;
    let p = g.piece(uid).ok_or(INVALID)?;
    let action = if let Some((index, _)) = breakers::tool_activation(g, p) {
        Action::Ability { uid, index }
    } else {
        let b = breaker(g, p.id).ok_or(INVALID)?;
        if r.grip_fee.is_none()
            && !reacts(g, ice)
            && b.pump.counter().is_none()
            && !matches!(b.payment, trace7_cards::ice::BreakPayment::Virus(_))
        {
            return Ok(false);
        }
        let plan = break_plan(g, uid).ok_or(INVALID)?;
        Action::Encounter(if plan.times > 0 {
            Choice::Pump {
                uid,
                cost: b.pump_cost,
                amount: breakers::amount(g, b.pump),
            }
        } else {
            activation(g, uid, plan.price, plan.per)?
        })
    };
    let rows = r
        .subs
        .iter()
        .enumerate()
        .filter_map(|(i, s)| breakers::live(s).then_some(i))
        .collect();
    let batch = Batch::new(g, &action, &g.uid(ice), rows)?;
    apply(g, action)?;
    batch.finish(g)?;
    Ok(true)
}

impl Batch {
    pub(crate) fn new(
        g: &Game,
        action: &Action,
        target: &str,
        mut rows: Vec<usize>,
    ) -> Result<Self> {
        let run = active(g)?;
        let ice = run.ice.ok_or(INVALID)?;
        if g.side != Side::Runner
            || g.phase != Phase::Run
            || run.phase != Window::EncounterIce
            || g.uid(ice) != target
            || rows.is_empty()
            || rows.windows(2).any(|pair| pair[0] >= pair[1])
            || rows
                .iter()
                .any(|&i| !run.subs.get(i).is_some_and(breakers::live))
        {
            return Err(INVALID);
        }
        let mut pumps = None;
        let (source, max) = match *action {
            Action::Encounter(Choice::Pump { uid, .. }) => {
                let plan = break_plan(g, uid).filter(|p| p.times > 0).ok_or(INVALID)?;
                pumps = Some(Pumps {
                    remaining: plan.times,
                    price: plan.price,
                    per: plan.per,
                });
                (uid, plan.max)
            }
            Action::Encounter(Choice::Break { uid, .. }) => {
                let p = g.piece(uid).ok_or(INVALID)?;
                if g.preferred_break(p).is_some() {
                    return Err(INVALID);
                }
                let plan = break_plan(g, uid).filter(|p| p.times == 0).ok_or(INVALID)?;
                if breaker(g, p.id).is_some_and(|b| b.fixed_batch)
                    && rows.len() != plan.max
                    && !rows.len().is_multiple_of(usize::from(plan.per))
                {
                    return Err(INVALID);
                }
                (uid, plan.max)
            }
            Action::Encounter(Choice::Alternate { uid, cost }) => {
                // Both primary and alternate may match a dual-subtype ice.
                // The alternate always buys a single row at its own price.
                let available = crate::pay::ability(g, uid);
                (
                    uid,
                    available
                        .checked_div(cost)
                        .map_or(usize::MAX, |n| n as usize),
                )
            }
            Action::Encounter(Choice::PerRow { uid, count, .. }) => {
                if rows.len() != usize::from(count) {
                    return Err(INVALID);
                }
                (uid, rows.len())
            }
            Action::Encounter(Choice::Interface(uid)) => {
                let printed = g.manual_interface(uid, false).ok_or(INVALID)?;
                if !matches!(printed.cost, trace7_cards::ice::InterfaceCost::TrashGrip(_)) {
                    return Err(INVALID);
                }
                (uid, usize::from(printed.amount))
            }
            Action::Encounter(Choice::CreditBreak(cost)) => (
                ice,
                available(g)
                    .checked_div(cost)
                    .map_or(usize::MAX, |n| n as usize),
            ),
            Action::Encounter(Choice::ClickBreak(cost)) => (
                ice,
                usize::from(g.runner.clicks.checked_div(cost).ok_or(INVALID)?)
                    * usize::from(encounter::ice(g)?.1.break_count),
            ),
            Action::Ability { uid, index } => {
                let a = definition(g.piece(uid).ok_or(INVALID)?.id)
                    .and_then(|d| d.abilities.get(index))
                    .ok_or(INVALID)?;
                let Some(
                    Interaction::BreakType { count, .. }
                    | Interaction::Break { count, .. }
                    | Interaction::Interface(count),
                ) = a.encounter()
                else {
                    return Err(INVALID);
                };
                let max = breakers::tool_plan(g, g.piece(uid).ok_or(INVALID)?, a)
                    .map_or(usize::from(count), |plan| plan.max);
                (uid, max)
            }
            _ => return Err(INVALID),
        };
        if rows.len() > max || !g.break_limits(source).permits(run, &rows) {
            return Err(INVALID);
        }
        rows.reverse();
        Ok(Self {
            ice,
            source,
            activation: action.clone(),
            pumps,
            rows,
        })
    }

    // Recheck a suspended payment before debiting. A pump can remain a
    // legal standalone action even after the original plan becomes stale.
    pub(crate) fn validate(&self, g: &Game, action: &Action) -> Result<()> {
        if self.activation != *action || active(g)?.ice != Some(self.ice) {
            return Err(INVALID);
        }
        let rows = self.rows.iter().rev().copied().collect();
        let current = Self::new(g, action, &g.uid(self.ice), rows)?;
        if self.source != current.source || self.pumps != current.pumps {
            return Err(INVALID);
        }
        Ok(())
    }

    pub(crate) fn finish(mut self, g: &mut Game) -> Result<()> {
        loop {
            if let Some(crate::runner::Pending::InterfaceCost(payment)) = &mut g.runner_pending {
                payment.batch = Some(self);
                return Ok(());
            }
            if let Some(crate::runner::Pending::SpendVirus(payment)) = &mut g.runner_pending {
                payment.batch = Some(self);
                return Ok(());
            }
            if let Some(funding) = &mut g.funding {
                funding.batch = Some(self);
                return Ok(());
            }
            let r = active(g)?;
            if r.ice != Some(self.ice) || g.side != Side::Runner {
                return Err(INVALID);
            }
            if let Some(pumps) = &mut self.pumps {
                let plan = break_plan(g, self.source).ok_or(INVALID)?;
                if plan.times >= pumps.remaining
                    || plan.price != pumps.price
                    || plan.per != pumps.per
                    || self.rows.len() > plan.max
                {
                    return Err(INVALID);
                }
                if plan.times > 0 {
                    pumps.remaining = plan.times;
                } else {
                    // Never fall through to FullBreak, even when all rows
                    // are affordable. Only the selected indices are signed.
                    self.activation =
                        Action::Encounter(activation(g, self.source, pumps.price, pumps.per)?);
                    self.pumps = None;
                }
            } else if r.phase == Window::Break {
                while active(g)?.phase == Window::Break {
                    let choice = self.rows.pop().map_or(Choice::Done, Choice::Sub);
                    apply(g, Action::Encounter(choice))?;
                }
                // A mandatory final row is applied without a second prompt.
                let run = active(g)?;
                if self
                    .rows
                    .last()
                    .is_some_and(|i| run.subs[*i].broken && run.subs[*i].by == Some(self.source))
                {
                    self.rows.pop();
                }
            } else {
                // A lone remaining row is broken automatically.
                let i = self.rows.pop().ok_or(INVALID)?;
                if !r
                    .subs
                    .get(i)
                    .is_some_and(|s| s.broken && s.by == Some(self.source))
                {
                    return Err(INVALID);
                }
            }
            if self.rows.is_empty() {
                return Ok(());
            }
            if reacts(g, self.ice) {
                g.settle()?;
                // A paid activation stands even if its consequence makes
                // the next one impossible. Do not charge the stale quote.
                if !g.actions().contains(&self.activation) {
                    return Ok(());
                }
            } else if !g.actions().contains(&self.activation) {
                return Err(INVALID);
            }
            apply(g, self.activation.clone())?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::{install, restore, table},
        view,
    };

    fn encounter(ice: &str, device: &str) -> (Game, String, Uid) {
        let mut g = table();
        let ice = install(&mut g, ice);
        let uid = install(&mut g, device);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            if active(&g).unwrap().phase == Window::EncounterIce {
                let target = g.uid(ice);
                return (g, target, uid);
            }
            g.apply(Action::Continue).unwrap();
        }
        panic!("No encounter");
    }

    fn pump_action(g: &Game) -> Action {
        g.actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
            .unwrap()
    }

    #[test]
    fn counter_tools_charge_once_per_batch_and_reject_a_stale_full_break() {
        let (mut g, ice, uid) = encounter("pharos", "endurance");
        g.piece_mut(uid).unwrap().power = 4;
        let full = Action::Encounter(Choice::FullBreak {
            uid,
            cost: 0,
            boost: 0,
        });
        let manual = Action::Ability { uid, index: 0 };
        assert!(g.actions().contains(&full));
        assert_eq!(
            view::action(&g, &full)["breakCounter"],
            serde_json::json!({"type":"power","count":4})
        );
        assert_eq!(view::action(&g, &manual)["breakQuote"]["max"], 3);
        let mut poorer = restore(&g);
        poorer.piece_mut(uid).unwrap().power = 3;
        assert!(!poorer.actions().contains(&full));
        assert!(poorer.apply(full.clone()).is_err());
        assert!(
            poorer
                .apply_break(manual.clone(), &ice, vec![0, 1, 2])
                .is_err()
        );
        assert_eq!(poorer.piece(uid).unwrap().power, 3);
        poorer.apply_break(manual, &ice, vec![0, 2]).unwrap();
        assert_eq!(poorer.piece(uid).unwrap().power, 1);
        assert!(!active(&poorer).unwrap().subs[1].broken);
        g.apply(full).unwrap();
        assert_eq!(g.piece(uid).unwrap().power, 0);
        assert!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .all(|s| s.broken && s.by == Some(uid))
        );
    }

    #[test]
    fn quoted_boosts_buy_only_the_selected_row_even_when_a_full_break_is_available() {
        for (breaker, boost, price) in [("cleaver", 8, 1), ("battering_ram", 4, 2)] {
            let (mut g, ice, uid) = encounter("hadrians_wall", breaker);
            let pump = pump_action(&g);
            let before = g.runner.credits;
            let quote = view::action(&g, &pump);
            assert_eq!(
                quote["breakQuote"],
                serde_json::json!({
                    "ice": ice, "eligible":[0,1], "boost":boost, "price":price, "per":2, "max":2
                })
            );
            assert!(quote["fullBreakActivation"].is_null());
            let full = g
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
                .unwrap();
            assert!(g.apply_break(full, &ice, vec![1]).is_err());
            g.apply_break(pump.clone(), &ice, vec![1]).unwrap();
            let mut g = restore(&g);
            assert_eq!(g.runner.credits, before - boost - price);
            assert!(view::action(&g, &pump)["breakQuote"].is_null());
            assert!(g.apply_break(pump, &ice, vec![0]).is_err());
            let r = active(&g).unwrap();
            assert_eq!(r.subs[1].by, Some(uid));
            assert!(!r.subs[0].broken);
            assert_eq!(strength(&g, uid), strength(&g, r.ice.unwrap()));
        }
    }

    #[test]
    fn a_legal_standalone_boost_cannot_start_an_unaffordable_or_incompatible_plan() {
        let (mut g, ice, _) = encounter("pharos", "cleaver");
        let pump = pump_action(&g);
        g.runner.credits = 4;
        assert!(g.actions().contains(&pump));
        assert!(view::action(&g, &pump)["breakQuote"].is_null());
        assert!(g.apply_break(pump.clone(), &ice, vec![1]).is_err());
        g.runner.credits = 5;
        assert_eq!(view::action(&g, &pump)["breakQuote"]["max"], 2);
        assert!(
            !g.actions()
                .iter()
                .any(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
        );
        assert!(g.apply_break(pump.clone(), &ice, vec![0, 1, 2]).is_err());
        assert_eq!(g.runner.credits, 5);
        g.apply_break(pump, &ice, vec![1, 2]).unwrap();
        assert_eq!(g.runner.credits, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, true]
        );

        let (mut g, ice, _) = encounter("hadrians_wall", "echelon");
        let pump = pump_action(&g);
        assert!(view::action(&g, &pump)["breakQuote"].is_null());
        assert!(g.apply_break(pump, &ice, vec![1]).is_err());
    }

    #[test]
    fn selective_pumps_and_break_each_resume_their_own_payment() {
        let (mut g, ice, uid) = encounter("pharos", "cleaver");
        let pump = pump_action(&g);
        g.runner.credits = 4;
        current(&mut g).unwrap().credits = 2;
        g.manual_funding[Side::Runner as usize] = true;
        g.apply_break(pump, &ice, vec![1]).unwrap();
        for (cost, part, power) in [(2, 1, 3), (2, 0, 4), (1, 1, 5)] {
            g = restore(&g);
            assert_eq!(g.funding.as_ref().unwrap().cost, cost);
            assert_eq!(strength(&g, uid), Some(power));
            assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));

            let mut stale = g.clone();
            current(&mut stale).unwrap().subs[1].fired = true;
            assert!(stale.apply(Action::Funding(part)).is_err());
            assert_eq!(stale.runner.credits, g.runner.credits);
            assert_eq!(active(&stale).unwrap().credits, active(&g).unwrap().credits);
            g.apply(Action::Funding(part)).unwrap();
        }
        assert!(g.funding.is_none());
        assert_eq!(g.runner.credits, 1);
        assert_eq!(active(&g).unwrap().credits, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    #[test]
    fn manual_splits_resume_only_the_signed_rows_and_charge_once_per_activation() {
        let (mut g, target, _) = encounter("bran_1_0", "cleaver");
        loop {
            let menu = g.actions();
            if menu
                .iter()
                .any(|a| matches!(a, Action::Encounter(Choice::Break { .. })))
            {
                break;
            }
            let pump = pump_action(&g);
            g.apply(pump).unwrap();
        }
        g.runner.credits = 4;
        current(&mut g).unwrap().credits = 2;
        g.manual_funding[Side::Runner as usize] = true;
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Break { .. })))
            .unwrap();
        let before = g.generation;
        assert!(g.apply_break(action.clone(), "other", vec![0]).is_err());
        for bad in [vec![], vec![1, 0], vec![1, 1], vec![3]] {
            assert!(g.apply_break(action.clone(), &target, bad).is_err());
            assert_eq!(g.generation, before);
            assert_eq!(g.runner.credits, 4);
        }
        let mut partial = g.clone();
        partial
            .apply_break(action.clone(), &target, vec![1])
            .unwrap();
        partial.apply(Action::Funding(1)).unwrap();
        assert_eq!(active(&partial).unwrap().phase, Window::EncounterIce);
        assert_eq!(
            active(&partial)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, false]
        );
        assert!(
            partial
                .apply_break(action.clone(), &target, vec![1])
                .is_err()
        );

        g.apply_break(action, &target, vec![0, 1, 2]).unwrap();
        assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));
        let mut g = restore(&g);
        g.apply(Action::Funding(0)).unwrap();
        assert!(g.funding.is_some());
        assert_eq!(g.runner.credits, 3);
        let mut g = restore(&g);
        g.apply(Action::Funding(1)).unwrap();
        assert!(g.funding.is_none());
        assert!(active(&g).unwrap().subs.iter().all(|s| s.broken));
        assert_eq!(g.runner.credits, 3);
        assert_eq!(active(&g).unwrap().credits, 1);
    }

    #[test]
    fn hq_limit_applies_to_the_offer_and_counter_payment() {
        let (mut g, target, uid) = encounter("afshar", "endurance");
        g.piece_mut(uid).unwrap().power = 3;
        let action = Action::Ability { uid, index: 0 };
        assert_eq!(view::action(&g, &action)["breakQuote"]["max"], 1);
        assert!(g.apply_break(action.clone(), &target, vec![0, 1]).is_err());
        assert_eq!(g.piece(uid).unwrap().power, 3);
        g.apply_break(action, &target, vec![1]).unwrap();
        assert_eq!(g.piece(uid).unwrap().power, 1);
        assert!(active(&g).unwrap().subs[1].broken);
        assert!(!active(&g).unwrap().subs[0].broken);
    }

    #[test]
    fn click_break_cannot_overdraw() {
        let (mut g, target, _) = encounter("bran_1_0", "endurance");
        let action = Action::Encounter(Choice::ClickBreak(1));
        g.runner.clicks = 2;
        assert!(
            g.apply_break(action.clone(), &target, vec![0, 1, 2])
                .is_err()
        );
        g.apply_break(action, &target, vec![0, 2]).unwrap();
        assert_eq!(g.runner.clicks, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [true, false, true]
        );
    }
}
