//! A buffered press is a proposal to execute an independently offered
//! action again. Never carry a choice key across revisions. A repeated
//! press needs the same instruction, policy, installation and rules step.
use crate::{Action, Game, Piece, run::RunOwner};
use serde::Serialize;

impl Game {
    /// Private comparison material for the acting seat. The signed command
    /// still authorizes one action at one head. Exclude presentation, menu
    /// order and balances that can change while the unit price stays fixed.
    pub fn repeat_terms<'a>(&'a self, action: &'a Action) -> Option<impl Serialize + 'a> {
        let source = match *action {
            Action::Credit | Action::RemoveTag => None,
            Action::Advance(uid) => Some(self.piece(uid)?),
            Action::Ability { uid, index } => {
                let p = self.piece(uid)?;
                let ability = self.printed_ability(p, index)?.ability;
                if !ability.single_click
                    && !(ability.quote)(self.ability_counters(p)).repeating_quick(ability.cost)
                {
                    return None;
                }
                Some(p)
            }
            _ => return None,
        };
        // A forced encounter can reuse the same ice and even return to
        // the same parent. Both entering it and returning interrupt a burst.
        let run = self.run.as_ref().map(|r| {
            (
                r.encounter_owner(),
                r.run_effects().encounters,
                &r.server,
                r.phase,
                r.position,
                r.ice.and_then(|id| self.piece(id)).map(Piece::version),
            )
        });
        Some((
            self.side,
            self.active,
            self.serial,
            self.phase,
            self.window(),
            RunOwner::last_opened(self),
            run,
            source.map(Piece::version),
            self.execution_terms(action),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, restore, table};

    fn identity(g: &Game, action: &Action) -> Vec<u8> {
        assert!(g.actions().contains(action), "{action:?} {:?}", g.actions());
        serde_json::to_vec(&g.repeat_terms(action).unwrap()).unwrap()
    }

    #[test]
    fn repeat_terms_expire_on_reinstall_or_reentering_the_same_ice() {
        let mut g = table();
        let leech = install(&mut g, "leech");
        let ice = install(&mut g, "palisade");
        let breaker = install(&mut g, "corroder");
        g.piece_mut(leech).unwrap().virus = 3;
        g.apply(Action::Run("hq".into())).unwrap();
        let weaken = Action::Ability {
            uid: leech,
            index: 0,
        };
        for _ in 0..20 {
            if g.actions().contains(&weaken) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let start = identity(&g, &weaken);
        g.apply(weaken.clone()).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.piece(leech).unwrap().virus, 2);
        assert_eq!(identity(&g, &weaken), start);
        let mut fresh = g.clone();
        fresh.piece_mut(leech).unwrap().incarnation += 1;
        assert_ne!(identity(&fresh, &weaken), start);
        let parent = g.run.as_ref().unwrap().encounter_owner();
        crate::run::encounter_ice(&mut g, ice).unwrap();
        g.settle().unwrap();
        let mut nested = restore(&g);
        let child = identity(&nested, &weaken);
        assert_ne!(child, start);
        // Break the child's end-the-run row so play returns to the
        // parent's still-unbroken copy of that row.
        nested
            .apply(Action::Encounter(crate::run::Choice::FullBreak {
                uid: breaker,
                cost: 1,
                boost: 0,
            }))
            .unwrap();
        for _ in 0..16 {
            if parent.is_current(&nested) {
                break;
            }
            nested.apply(Action::Continue).unwrap();
        }
        assert!(parent.is_current(&nested));
        let back = identity(&nested, &weaken);
        assert_ne!(back, child);
        assert_ne!(back, start);
    }

    #[test]
    fn repeat_terms_follow_the_live_tag_price_and_the_actors_funding_choice() {
        let mut g = table();
        g.corp.identity.id = crate::id("sync_everything_everywhere").unwrap();
        g.corp.identity.face = 1;
        g.runner.tags = 2;
        let a = Action::RemoveTag;
        let start = identity(&g, &a);
        g.manual_funding[g.side as usize] = true;
        assert_ne!(identity(&g, &a), start);
        g.manual_funding[g.side as usize] = false;
        g.apply(a.clone()).unwrap();
        for _ in 0..6 {
            if g.actions().contains(&a) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(identity(&g, &a), start);
        assert_eq!(g.remove_tag_price(), 2);
        g.corp.identity.face = 0;
        assert_eq!(g.remove_tag_price(), 3);
        assert_ne!(identity(&g, &a), start);
        assert!(g.repeat_terms(&Action::Draw).is_none());
    }
}
