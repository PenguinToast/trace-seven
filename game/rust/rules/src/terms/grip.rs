//! A grip pump grants one paid activation. Only a live quote against the
//! same ice can be chained to a second activation or a virus-funded break.
use super::encounter::BreakTerms;
use crate::{
    Action, Game, Piece, PrintId, Uid,
    installation::CardVersion,
    run::{self, Choice, EncounterOwner, Window},
    runner,
};
use serde::Serialize;
use trace7_cards::ice::{BreakLimit, BreakPayment};

#[derive(Debug, Serialize)]
pub struct GripPump {
    source: Uid,
    pub amount: i16,
    pub combo: Option<Combo>,
    // Private identity of the offered activation, including when the same
    // ice and its printed rows are encountered twice in one run.
    #[serde(skip)]
    owner: Option<EncounterOwner>,
    #[serde(skip)]
    version: CardVersion,
    #[serde(skip)]
    ability: PrintId,
}

#[derive(Debug, Serialize)]
pub struct Combo {
    pub ice: Uid,
    pub cards: usize,
    // Preserve the existing signed representation. The rate on selection
    // is authoritative for display and for every follow-up activation.
    per: BreakLimit,
    viruses: u8,
    pub selection: BreakTerms,
}

pub enum GripFollow {
    Activate,
    PickRows,
}

impl Combo {
    fn new(g: &Game, p: &Piece, amount: i16) -> Option<Self> {
        let run = g.run.as_ref().filter(|r| r.phase == Window::EncounterIce)?;
        let ice = run.ice?;
        let breaker = run::breaker(g, p.id)?;
        let BreakPayment::Virus(viruses) = breaker.payment else {
            return None;
        };
        if amount <= 0 || !g.pump_can_help(p) || g.preferred_break(p).is_some() {
            return None;
        }
        let plan = run::plan_with_pump(g, p, breaker, amount)?;
        let cards = usize::try_from(plan.times).ok()?;
        if cards == 0 || cards > g.runner.hand.len() || plan.boost != 0 {
            return None;
        }
        let selection = plan.selection(g, run, p.uid);
        (selection.max != 0).then_some(Self {
            ice,
            cards,
            per: plan.per,
            viruses,
            selection,
        })
    }
}

impl GripPump {
    fn owner(g: &Game) -> Option<EncounterOwner> {
        EncounterOwner::current(g)
    }

    pub(super) fn new(g: &Game, p: &Piece, amount: i16) -> Box<Self> {
        Box::new(Self {
            source: p.uid,
            amount,
            combo: Combo::new(g, p, amount),
            owner: Self::owner(g),
            version: p.version(),
            ability: g.ability_print(p),
        })
    }

    /// A private payment prompt can hide the encounter window. Bind to
    /// the installation and encounter independently of the current prompt.
    fn recipient<'a>(&self, g: &'a Game) -> Option<&'a Piece> {
        self.version.in_rig(g, self.source).filter(|p| {
            p.faceup && g.ability_print(p) == self.ability && Self::owner(g) == self.owner
        })
    }

    pub fn current(&self, g: &Game) -> bool {
        self.recipient(g).is_some()
    }

    pub fn accepts(&self, g: &Game, ice: &str, cards: usize, rows: &[usize]) -> bool {
        self.combo
            .as_ref()
            .is_some_and(|q| q.cards == cards && g.uid(q.ice) == ice && q.selection.accepts(rows))
    }

    /// The next live menu must still offer the same source, price, counter
    /// payment and rows. Any new payment or reaction stops automation.
    pub fn follow(
        &self,
        g: &Game,
        action: &Action,
        remaining: usize,
        rows: &[usize],
    ) -> Option<GripFollow> {
        let q = self.combo.as_ref()?;
        let run = g.run.as_ref()?;
        let p = self.recipient(g)?;
        if run.phase != Window::EncounterIce || run.ice != Some(q.ice) {
            return None;
        }
        if remaining > 0 {
            let Action::Ability { uid, .. } = *action else {
                return None;
            };
            if uid != p.uid {
                return None;
            }
            let next = g.action_terms(action).grip_pump?;
            let quote = next.combo?;
            return (next.amount == self.amount
                && quote.cards == remaining
                && quote.selection.rate == q.selection.rate
                && quote.selection.accepts(rows))
            .then_some(GripFollow::Activate);
        }
        let step = match *action {
            Action::Encounter(Choice::Break { uid, cost, .. })
                if uid == p.uid && cost == q.selection.rate.credits =>
            {
                GripFollow::PickRows
            }
            Action::Encounter(Choice::FullBreak {
                uid,
                cost,
                boost: 0,
            }) if uid == p.uid && cost == q.selection.rate.credits && run.subs.len() == 1 => {
                GripFollow::Activate
            }
            _ => return None,
        };
        let plan = run::break_plan(g, p.uid)?;
        let live = plan.selection(g, run, p.uid);
        if g.preferred_break(p).is_some()
            || plan.times != 0
            || live.rate != q.selection.rate
            || !live.accepts(rows)
        {
            return None;
        }
        Some(step)
    }

    pub fn payment(&self, g: &Game, action: &Action, card: &str) -> bool {
        let Some(runner::Pending::TrashGrip { source: uid, .. }) = g.runner_pending.as_ref() else {
            return false;
        };
        let Action::Runner(runner::Choice::Pick(selected)) = *action else {
            return false;
        };
        *uid == self.source
            && self.current(g)
            && g.runner
                .hand
                .iter()
                .any(|p| p.uid == selected && g.handle(p) == card)
    }
}
