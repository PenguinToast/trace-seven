//! A suspended damage batch contains physical IDs and the continuation.
//! Neither card callbacks nor an earlier menu survive a priority change.
use crate::{
    Action, Effect, Event, Game, Phase, Piece, PrintId, Result, Side, Uid, definition,
    effects::Task, pay, run,
};
use serde::{Deserialize, Serialize};
use trace7_cards::{
    behavior::Damage,
    prevention::{Choice, Cost, Facts, Offer},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum After {
    Continue,
    Ice {
        index: usize,
    },
    Repeat {
        owner: Side,
        event: Event,
        named: PrintId,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pending {
    pub(crate) source: Option<Uid>,
    pub(crate) kind: Damage,
    pub(crate) initial: usize,
    pub(crate) remaining: usize,
    pub(crate) selected: Option<Uid>,
    pub(crate) choosing_trash: bool,
    first: bool,
    asked: Vec<Uid>,
    resume: Phase,
    side: Side,
    after: After,
}

impl Pending {
    fn offer(&self, g: &Game, p: &Piece) -> Option<Offer> {
        if !p.faceup || self.asked.contains(&p.uid) {
            return None;
        }
        let rule = definition(p.id)?.prevention?;
        let mut offer = rule(Facts {
            kind: self.kind,
            during_run: g.run.is_some(),
            first: self.first,
            remaining: self.remaining,
            power: p.power,
            funds: pay::ability(g, p.uid),
            copies: g.rig.iter().filter(|q| q.faceup && q.id == p.id).count(),
            access: self.source.is_some() && self.source == g.run.as_ref().and_then(|r| r.access),
        })?;
        offer.limit = offer.limit.min(self.remaining);
        Some(offer)
    }

    fn sources<'a>(&'a self, g: &'a Game) -> impl Iterator<Item = (Uid, Offer)> + 'a {
        g.rig
            .iter()
            .filter_map(|p| self.offer(g, p).map(|o| (p.uid, o)))
    }

    pub(crate) fn selection<'a>(&self, g: &'a Game) -> Option<(&'a Piece, Offer)> {
        let uid = self.selected?;
        let p = g.rig.iter().find(|p| p.uid == uid)?;
        Some((p, self.offer(g, p)?))
    }

    pub(crate) fn actions(&self, g: &Game) -> Vec<Action> {
        if self.choosing_trash {
            return g.rig.iter().map(|p| Action::Select(p.uid)).collect();
        }
        if self.selected.is_none() {
            return self
                .sources(g)
                .map(|(uid, _)| Action::Select(uid))
                .collect();
        }
        let Some((_, offer)) = self.selection(g) else {
            return vec![];
        };
        match offer.choice {
            Choice::Automatic => vec![],
            Choice::Confirm => vec![Action::Answer(true), Action::Answer(false)],
            Choice::Amount | Choice::TrashAmount => {
                (0..=offer.limit).map(Action::Prevent).collect()
            }
        }
    }

    pub(crate) fn price(&self, g: &Game, action: &Action) -> Option<(Uid, i16)> {
        let (p, offer) = self.selection(g)?;
        let (Cost::Credits(unit) | Cost::TrashAndCredits(unit)) = offer.cost else {
            return None;
        };
        let n = match action {
            Action::Answer(true) => offer.limit,
            Action::Prevent(n) => *n,
            _ => return None,
        };
        (n > 0).then_some((p.uid, unit.checked_mul(i16::try_from(n).ok()?)?))
    }
}

impl Game {
    fn attempted(&mut self, kind: Damage) -> bool {
        let bit = match kind {
            Damage::Net => 1,
            Damage::Meat => 2,
            Damage::Core => 4,
        };
        let first = self.runner_state.damage_attempts & bit == 0;
        self.runner_state.damage_attempts |= bit;
        first
    }

    /// Paying damage as a cost counts as an attempt, but has no interrupts.
    pub(crate) fn damage_cost(&mut self, n: usize, kind: Damage) -> Result<()> {
        if n == 0 {
            return Ok(());
        }
        self.attempted(kind);
        self.suffer_damage(n, kind)?;
        if self.winner.is_none() {
            self.after_damage(kind)?
        }
        Ok(())
    }

    pub(crate) fn damage_from(&mut self, source: Uid, n: usize, kind: Damage) -> Result<()> {
        self.offer_damage(Some(source), n, kind, After::Continue)
    }

    pub(crate) fn offer_damage(
        &mut self,
        source: Option<Uid>,
        n: usize,
        kind: Damage,
        after: After,
    ) -> Result<()> {
        if n == 0 || self.winner.is_some() {
            return Ok(());
        }
        if self.prevention.is_some() {
            return Err("Another damage batch is pending");
        }
        let corp = source
            .and_then(|id| self.piece(id))
            .is_none_or(|p| p.id.card().side == Side::Corp);
        let initial = if corp {
            n.saturating_add(self.extra_damage(kind))
        } else {
            n
        };
        let pending = Pending {
            source,
            kind,
            initial,
            remaining: initial,
            first: self.attempted(kind),
            asked: vec![],
            selected: None,
            choosing_trash: false,
            resume: self.phase,
            side: self.side,
            after,
        };
        self.continue_prevention(pending)
    }

    fn stop_prevention(&mut self, pending: Pending) {
        self.side = Side::Runner;
        self.phase = Phase::Choice;
        self.prevention = Some(Box::new(pending));
    }

    pub(crate) fn continue_prevention(&mut self, mut pending: Pending) -> Result<()> {
        while pending.remaining > 0 {
            let candidate = {
                let mut sources = pending.sources(self);
                let Some(first) = sources.next() else { break };
                sources.next().is_none().then_some(first.0)
            };
            pending.selected = pending.selected.or(candidate);
            if let Some((p, offer)) = pending.selection(self)
                && offer.choice == Choice::Automatic
            {
                pending.asked.push(p.uid);
                pending.remaining -= offer.limit;
                pending.selected = None;
                continue;
            }
            self.stop_prevention(pending);
            return Ok(());
        }
        // Repeat work is queued below damage reactions, even when a reaction
        // itself opens a new decision or causes another damage batch.
        let before = self.queue.len();
        let report = if pending.remaining == 0 {
            Default::default()
        } else {
            let report = self.suffer_damage(pending.remaining, pending.kind)?;
            if self.winner.is_some() {
                return Ok(());
            }
            self.after_damage(pending.kind)?;
            if pending
                .source
                .and_then(|uid| self.piece(uid))
                .is_none_or(|p| p.id.card().side == Side::Corp)
            {
                self.trigger(self.corp.identity.uid, crate::Event::CorpDamageDealt)?;
            }
            report
        };
        match pending.after {
            After::Ice { index } => {
                run::after_damage(self, pending.source.ok_or("Missing ice")?, index, &report)?
            }
            After::Repeat {
                owner,
                event,
                named,
            } if report.hit(named) => self.queue.insert(
                before,
                Task::Apply {
                    owner,
                    source: pending.source.ok_or("Missing repeat source")?,
                    subject: None,
                    event: Some(event),
                    effect: Effect::Resolve(event),
                },
            ),
            _ => (),
        }
        Ok(())
    }

    pub(crate) fn answer_prevention(&mut self, action: Action) -> Result<()> {
        let mut pending = *self.prevention.take().ok_or("Missing damage batch")?;
        self.phase = pending.resume;
        self.side = pending.side;
        if pending.selected.is_none() {
            let Action::Select(uid) = action else {
                return Err("Choose damage prevention");
            };
            pending.selected = Some(uid);
            return self.continue_prevention(pending);
        }
        let (source, offer) = pending
            .selection(self)
            .ok_or("Damage prevention no longer available")?;
        let uid = source.uid;
        let n = match action {
            Action::Answer(true) if offer.cost == Cost::TrashInstalled => {
                pending.choosing_trash = true;
                self.stop_prevention(pending);
                return Ok(());
            }
            Action::Select(_) if pending.choosing_trash => offer.limit,
            Action::Answer(true) => offer.limit,
            Action::Answer(false) => 0,
            Action::Prevent(n) if n <= offer.limit => n,
            _ => return Err("Invalid damage prevention"),
        };
        let before = self.queue.len();
        if n > 0 {
            if let Some((source, price)) = pending.price(self, &action) {
                pay::ability_pay(self, source, price)?
            }
            match offer.cost {
                Cost::Free | Cost::Credits(_) => (),
                Cost::Power => {
                    let p = self.piece_mut(uid).ok_or("Missing power source")?;
                    p.spend_power(u8::try_from(n).map_err(|_| "Invalid power cost")?)?;
                    if p.power == 0 {
                        self.trash_by(Side::Runner, uid)?
                    }
                }
                Cost::TrashInstalled => {
                    let Action::Select(target) = action else {
                        return Err("Missing trash cost");
                    };
                    if target == uid {
                        self.trash_as_cost(uid)?
                    } else {
                        self.trash_by(Side::Runner, target)?
                    }
                }
                Cost::TrashAndMill | Cost::Trash | Cost::TrashAndCredits(_) => {
                    if offer.cost == Cost::TrashAndMill {
                        let count = u8::try_from(n).map_err(|_| "Invalid stack trash amount")?;
                        self.effects(Side::Runner, uid, &[Effect::TrashStack(count)])?;
                    }
                    self.trash_as_cost(uid)?;
                }
            }
        }
        pending.asked.push(uid);
        pending.remaining -= n;
        pending.selected = None;
        pending.choosing_trash = false;
        if self.winner.is_none() {
            self.queue.insert(before, Task::Prevent(Box::new(pending)))
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        id,
        test_support::{install, restore, table},
        view::view,
    };
    use Side::{Corp, Runner};

    #[test]
    fn ordering_prevention_preserves_the_original_batch_and_first_attempt() {
        let mut g = table();
        let suit = install(&mut g, "muresh_bodysuit");
        let plates = install(&mut g, "plascrete_carapace");
        g.piece_mut(plates).unwrap().power = 2;
        let hand = g.runner.hand.len();
        g.damage(3, Damage::Meat).unwrap();
        assert_eq!(g.actions(), [Action::Select(suit), Action::Select(plates)]);
        let mut g = restore(&g);
        g.apply(Action::Select(suit)).unwrap();
        let v = view(&g, Runner, &g.actions());
        assert_eq!(v["incomingDamage"]["amount"], 2);
        assert_eq!(v["incomingDamage"]["prevented"], 1);
        assert_eq!(v["actions"][2]["terms"]["detail"]["key"], "Trash this card");
        g = restore(&g);
        g.apply(Action::Prevent(2)).unwrap();
        assert_eq!(g.runner.hand.len(), hand);
        assert!(g.runner.discard.iter().any(|p| p.uid == plates));
        g.damage(1, Damage::Meat).unwrap();
        assert_eq!(g.runner.hand.len(), hand - 1);
    }

    #[test]
    fn a_paid_interrupt_suspends_funding_before_the_first_hit() {
        let mut g = table();
        install(&mut g, "net_shield");
        let recurring = install(&mut g, "mantle");
        g.piece_mut(recurring).unwrap().credits = 1;
        g.manual_funding[Runner as usize] = true;
        let hand = g.runner.hand.len();
        g.damage(1, Damage::Net).unwrap();
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.actions(), [Action::Funding(1), Action::Funding(0)]);
        let mut g = restore(&g);
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!(g.runner.hand.len(), hand);
        assert_eq!(g.runner.credits, 12);
        assert_eq!(g.piece(recurring).unwrap().credits, 0);
        g.damage(1, Damage::Net).unwrap();
        assert_eq!(g.runner.hand.len(), hand - 1);
    }

    #[test]
    fn an_access_interrupt_does_not_identify_a_hidden_rd_card_to_the_corp() {
        let mut g = table();
        install(&mut g, "recon_drone");
        g.apply(Action::Run("rd".into())).unwrap();
        let source = g.corp.deck[0].uid;
        g.run.as_mut().unwrap().access = Some(source);
        g.damage_from(source, 2, Damage::Net).unwrap();
        let waiting = view(&g, Corp, &[]);
        assert!(waiting["incomingDamage"]["source"].is_null());
        assert_eq!(waiting["actions"], serde_json::json!([]));
        let acting = view(&g, Runner, &g.actions());
        assert_eq!(acting["incomingDamage"]["source"], "hedge_fund");
        assert_eq!(acting["actions"][2]["mode"], 2);
    }

    #[test]
    fn preventing_a_named_hit_ends_the_terminal_operation_without_another_guess() {
        let mut g = table();
        install(&mut g, "net_shield");
        g.active = Corp;
        g.side = Corp;
        g.corp.clicks = 3;
        g.runner.points = 3;
        g.successful_last_turn = true;
        g.corp.credits = 12;
        let operation = id("complete_image").unwrap();
        g.corp.hand[0].id = operation;
        let uid = g.corp.hand[0].uid;
        let hand = g.runner.hand.len();
        g.apply(Action::Play {
            uid,
            cost: operation.card().cost.unwrap(),
        })
        .unwrap();
        g.apply(Action::Name(id("sure_gamble").unwrap())).unwrap();
        assert_eq!(g.side, Runner);
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.runner.hand.len(), hand);
        assert_eq!(g.runner.credits, 11);
        assert_eq!(g.phase, Phase::End);
        assert_eq!(g.corp.discard[0].uid, uid);
    }
    #[test]
    fn removing_a_tag_spends_only_the_eligible_credits_and_leaves_the_damage_ability_live() {
        let mut g = table();
        install(&mut g, "tech_trader");
        let source = install(&mut g, "crash_space");
        g.piece_mut(source).unwrap().credits = 2;
        g.runner.tags = 1;
        g.runner.credits = 0;
        assert_eq!(pay::ordinary(&g), 0);
        g.apply(Action::RemoveTag).unwrap();
        assert_eq!(g.runner.tags, 0);
        assert_eq!(g.piece(source).unwrap().credits, 0);
        let hand = g.runner.hand.len();
        g.damage(4, Damage::Meat).unwrap();
        assert!(!g.actions().contains(&Action::Prevent(4)));
        g.apply(Action::Prevent(3)).unwrap();
        assert_eq!(g.runner.credits, 1, "only the prevention paid a trash cost");
        assert_eq!(g.runner.hand.len(), hand - 1);
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
    }

    #[test]
    fn cybernetic_protection_does_not_waive_core_damage_costs() {
        let mut g = table();
        install(&mut g, "feedback_filter");
        install(&mut g, "chrome_parlor");
        let cage = install(&mut g, "brain_cage");
        g.trigger(cage, Event::Installed).unwrap();
        g.settle().unwrap();
        assert!(g.prevention.is_none());
        assert_eq!(g.runner.core, 0);
        let uid = g.runner.hand[0].uid;
        g.runner.hand[0].id = id("running_hot").unwrap();
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a,Action::Play {uid:p,..} if *p==uid))
            .unwrap();
        g.apply(play).unwrap();
        assert_eq!(g.runner.core, 1);
        assert!(g.prevention.is_none());
    }
}
