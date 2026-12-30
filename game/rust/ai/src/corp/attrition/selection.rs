//! Rank only prints offered by an active inspection, or publicly in the
//! heap. Possible replay sources come from the rig or authorized list.
use super::*;
use crate::accounts::enters_from_heap;
use trace7_rules::cards::{
    Access, Event, RunnerEffect, effects,
    selection::{Instead, RunnerPile, ToGrip},
};

/// The naming prompt is typed, but the operation that opens it has only
/// an opaque callback. Restrict this exception to discovering the play.
fn expels_heap_title(id: PrintId) -> bool {
    id.name() == "ark_lockdown"
}

enum Recovery {
    Any,
    Kind(Kind),
    Install(fn(PrintId) -> bool),
}

impl Recovery {
    fn from(id: PrintId) -> Option<Self> {
        let d = definition(id)?;
        if let Some(install) = d.heap_install {
            return Some(Self::Install(install.accepts));
        }
        if matches!(d.run_notes.instead, Some(Instead::HeapProgram))
            || d.ai.iter().any(|h| matches!(h, Hint::ReinstallProgram))
        {
            return Some(Self::Kind(Kind::Program));
        }
        d.play
            .iter()
            .copied()
            .chain(effects(id, Event::Played))
            .chain(d.abilities.iter().flat_map(|a| a.effects().iter().copied()))
            .find_map(|e| match e {
                Effect::ToGrip(ToGrip::Heap { .. })
                | Effect::ShuffleHandAndDiscard
                | Effect::RunnerPile(RunnerPile::Recycle(1..)) => Some(Self::Any),
                Effect::RunnerPile(RunnerPile::ReplayEvent { .. }) => Some(Self::Kind(Kind::Event)),
                Effect::Runner(
                    RunnerEffect::SearchTemporaryProgram | RunnerEffect::InstallProgramFromHeap,
                ) => Some(Self::Kind(Kind::Program)),
                _ => None,
            })
    }

    fn accepts(&self, id: PrintId) -> bool {
        match self {
            Self::Any => true,
            Self::Kind(kind) => id.card().kind == *kind,
            Self::Install(test) => test(id),
        }
    }
}

impl Seat<'_> {
    /// With no click left to replenish cash, deduct the best public
    /// attack that spending on a nonlethal shot could newly allow.
    fn selection_pressure(&self, fee: i64, clicks: i64, benefit: f64) -> Option<Value> {
        let after = self.credits - fee;
        if after < 0 || self.breaks_reserve(after, None) {
            return None;
        }
        let risk = if self.clicks == clicks {
            self.funding_after(after, fee, 1)
        } else {
            0.
        };
        (benefit > risk).then_some(Value::new(benefit).contest(-risk))
    }

    fn selection_value(&self, print: PrintId, heap: bool) -> i64 {
        if !heap {
            // Drawing during damage can defeat a second hit.
            if effects(print, Event::NetOrMeatDamageTrash).any(|e| matches!(e, Effect::Draw(1..)))
                && self.view.runner.deck > 0
            {
                return -1;
            }
            if enters_from_heap(print) && !self.heap_locked() {
                let follow = self.view.active.is_corp()
                    && self.clicks > 0
                    && self.hand.iter().filter_map(|p| p.id).any(|id| {
                        if !expels_heap_title(id) {
                            return false;
                        }
                        let fee = i64::from(id.card().cost.unwrap_or_default());
                        self.selection_pressure(fee, 1, 0.8).is_some()
                    });
                // Do not set up an encounter install if we would
                // refuse the subsequent exclusion on this board.
                if !follow || self.selection_value(print, true) < 8 {
                    return 0;
                }
            }
        }
        let Some(d) = definition(print) else {
            return 2;
        };
        if self.rig().any(|p| !p.suppressed && p.id == Some(print)) {
            return 1;
        }
        if let Some(breaker) = d.breaker {
            let missing = self.view.servers.iter().flat_map(|s| &s.ice).any(|ice| {
                matches_class(ice, breaker.class)
                    && !self
                        .rig()
                        .filter(|p| !p.suppressed)
                        .any(|p| self.breaker_price(p, ice).is_some())
            });
            let last = self.opponent.is_some()
                && self.memory.knowledge.copies(self.opponent, print) <= u16::from(!heap);
            return (if missing { 10 } else { 5 }) + 2 * i64::from(last);
        }
        if Self::tagged_mill(d)
            || crate::runner::manual_answer(d)
            || d.bypass.is_some()
            || d.prevention.is_some()
            || Recovery::from(print).is_some()
            || d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::BlockFastScore
                        | Modifier::ExtraBreach(..)
                        | Modifier::FirstBreachHq(_)
                )
            })
            || d.ai.iter().any(|h| {
                matches!(
                    h,
                    Hint::ExtraAccess | Hint::Setup(trace7_rules::cards::ai::Setup::GrowingAccess)
                )
            })
            || d.abilities
                .iter()
                .any(|a| a.central_access_target().is_some())
            || d.play_runs().any(|s| {
                s.run.credits > 0
                    || s.run.ice_rez_limit.is_some()
                    || s.run.extra_access != Access::None
            })
        {
            return 8;
        }
        if income(d) || matches!(d.run_notes.instead, Some(Instead::Transfer { .. })) {
            6
        } else {
            2
        }
    }

    pub(super) fn heap_exclusion(&self) -> Option<(usize, Value)> {
        let v = self.view;
        if v.runner.discard.is_empty() {
            return None;
        }
        let menu = &v.offers;
        let name = |a: &Offer| a.pick_purpose == Some(PickPurpose::NameHeap);
        let naming = menu.iter().any(name);
        let play = menu.iter().position(|a| {
            a.kind == OfferKind::Play && legal(a) && a.id.is_some_and(expels_heap_title)
        });
        if !naming && (play.is_none() || self.heap_locked()) {
            return None;
        }
        let known = self.rig().filter(|p| !p.suppressed).filter_map(|p| p.id);
        let possible = self
            .opponent
            .into_iter()
            .flat_map(|l| l.keys().copied())
            .filter(|&id| self.memory.knowledge.copies(self.opponent, id) > 0);
        let recovery: Vec<_> = known.chain(possible).filter_map(Recovery::from).collect();
        let (score, best) = v
            .runner
            .discard
            .iter()
            .filter_map(|p| {
                let id = p.id?;
                if naming && !menu.iter().any(|a| name(a) && a.id == Some(id)) {
                    return None;
                }
                let usable =
                    enters_from_heap(id) || recovery.iter().any(|source| source.accepts(id));
                let score = self.selection_value(id, true);
                Some((if usable { score } else { score / 3 }, id))
            })
            .max_by_key(|(score, _)| *score)?;
        if naming {
            return menu
                .iter()
                .position(|a| name(a) && a.id == Some(best))
                .map(neutral);
        }
        if score < 8 {
            return None;
        }
        let i = play?;
        let a = &menu[i];
        let value = self.selection_pressure(
            cost(a),
            action_clicks(a),
            if score >= 12 { 0.9 } else { 0.8 },
        )?;
        Some((i, value))
    }

    pub(super) fn select_damage(&self) -> Option<(usize, Value)> {
        let v = self.view;
        let menu = &v.offers;
        if !v
            .corp
            .active_identity
            .and_then(definition)
            .is_some_and(|d| d.modifiers.contains(&Modifier::ChooseFirstNet))
        {
            return None;
        }
        if let Some(i) = menu.iter().position(|a| {
            a.pick_purpose == Some(PickPurpose::InspectGrip) && a.answer == Some(true)
        }) {
            return Some(neutral(i));
        }
        if let Some(i) = menu
            .iter()
            .enumerate()
            .filter(|(_, a)| a.pick_purpose == Some(PickPurpose::DamageTrash))
            .max_by_key(|(_, a)| a.id.map(|id| self.selection_value(id, false)))
            .map(|(i, _)| i)
        {
            return Some(neutral(i));
        }
        if v.corp.net_selection_used || v.runner.hand_size == 0 || self.net_guard(1) > 0 {
            return None;
        }
        let shot = menu.iter().position(|a| {
            a.kind == OfferKind::Play && legal(a) && rules(a).is_some_and(single_net_hit)
        })?;
        // Choosing between several held cards costs more than a random refill.
        let recovery = if v.runner.hand_size > 1 { 2.25 } else { 1. };
        let a = &menu[shot];
        let value = self.selection_pressure(cost(a), action_clicks(a), 0.4 * recovery)?;
        Some((shot, value))
    }
}
