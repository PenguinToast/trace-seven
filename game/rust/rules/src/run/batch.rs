//! A selected break uses the same paid activations and subroutine choices
//! as manual play. Preserve remaining targets across a payment prompt.
use super::*;
use trace7_cards::RunnerEffect;

const INVALID: &str = "Invalid subroutine selection";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Batch {
    ice: Uid,
    source: Uid,
    activation: Action,
    rows: Vec<usize>,
}

pub(crate) fn limit(g: &Game, r: &Run) -> usize {
    r.ice
        .and_then(|uid| g.piece(uid))
        .and_then(|p| definition(p.id))
        .map_or(0, |text| breakers::printed_limit(r, text.modifiers))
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
            || rows.len() > limit(g, run)
            || rows.windows(2).any(|pair| pair[0] >= pair[1])
            || rows
                .iter()
                .any(|&i| !run.subs.get(i).is_some_and(breakers::live))
        {
            return Err(INVALID);
        }
        let money = if let Action::Encounter(Choice::Break { uid, .. }) = action {
            crate::pay::ability(g, *uid)
        } else {
            available(g)
        };
        let capacity = |n: u8, cost: i16| {
            if cost == 0 {
                usize::MAX
            } else {
                (money / cost) as usize * usize::from(n)
            }
        };
        let (source, max) = match *action {
            Action::Encounter(Choice::Break { uid, cost, count }) => (uid, capacity(count, cost)),
            Action::Encounter(Choice::CreditBreak(cost)) => (ice, capacity(1, cost)),
            Action::Encounter(Choice::ClickBreak(cost)) => (
                ice,
                usize::from(g.runner.clicks.checked_div(cost).ok_or(INVALID)?),
            ),
            Action::Ability { uid, index } => {
                let a = definition(g.piece(uid).ok_or(INVALID)?.id)
                    .and_then(|d| d.abilities.get(index))
                    .ok_or(INVALID)?;
                let [Effect::Runner(RunnerEffect::BreakAny(n) | RunnerEffect::BreakHost(n))] =
                    a.effects
                else {
                    return Err(INVALID);
                };
                (uid, usize::from(*n))
            }
            _ => return Err(INVALID),
        };
        if rows.len() > max {
            return Err(INVALID);
        }
        rows.reverse();
        Ok(Self {
            ice,
            source,
            activation: action.clone(),
            rows,
        })
    }

    pub(crate) fn finish(mut self, g: &mut Game) -> Result<()> {
        loop {
            if let Some(funding) = &mut g.funding {
                funding.batch = Some(self);
                return Ok(());
            }
            let r = active(g)?;
            if r.ice != Some(self.ice) || g.side != Side::Runner {
                return Err(INVALID);
            }
            if r.phase == Window::Break {
                while active(g)?.phase == Window::Break {
                    let choice = self.rows.pop().map_or(Choice::Done, Choice::Sub);
                    apply(g, Action::Encounter(choice))?;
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
            if !g.actions().contains(&self.activation) {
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
            let pump = menu
                .into_iter()
                .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
                .unwrap();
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
