//! Cover only useful public opportunities declined by the Corp. A possible
//! hidden purge is represented by one public token for every facedown layout.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct CorpResponse {
    turn: u32,
    offers: Vec<Offer>,
    purge: bool,
    start: Option<BeforeIncome>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct BeforeIncome {
    generation: u64,
    grip: usize,
    stack: usize,
    credits: [i16; 2],
    rig: Vec<(u64, [i16; 5])>,
}

impl BeforeIncome {
    fn new(g: &Game) -> Self {
        Self {
            generation: g.generation,
            grip: g.runner.hand.len(),
            stack: g.runner.deck.len(),
            credits: [g.corp.credits, g.runner.credits],
            rig: g
                .rig
                .iter()
                .filter(|p| p.faceup)
                .map(|p| (p.handle, counters(p)))
                .collect(),
        }
    }
}

impl CorpResponse {
    fn quote(g: &Game, actions: &[Action], start: bool) -> Option<Self> {
        let purge = !start && priority::purge_bluff(g, "response");
        let mut offers = vec![];
        for action in actions {
            match *action {
                Action::Ability { uid, index } => {
                    let p = g.piece(uid)?;
                    let d = definition(p.id)?;
                    if start && !d.timing.carry_from_start
                        || !priority::smart_ability(g, uid, index, "response")
                    {
                        continue;
                    }
                    offers.push(Offer::Ability {
                        source: p.handle,
                        print: p.id,
                        index,
                        cost: d.ability(index)?.cost,
                        used: p.used,
                        counters: counters(p),
                    });
                }
                // Neither the presence nor the price of a facedown purge
                // can be part of the authorization seen by the Runner.
                Action::Rez { uid, .. }
                    if !start && !purge && priority::smart_rez(g, uid, "response") =>
                {
                    return None;
                }
                _ => {}
            }
        }
        (purge || !offers.is_empty()).then(|| Self {
            turn: g.serial,
            offers,
            purge,
            start: start.then(|| BeforeIncome::new(g)),
        })
    }
}

impl Game {
    pub(crate) fn remember_corp_response(&mut self) {
        if self.side == Corp
            && self.active == Runner
            && matches!(self.phase, Phase::Start | Phase::Response)
        {
            let mut actions = Vec::new();
            self.paid(Corp, &mut actions);
            self.corp_response_pass =
                CorpResponse::quote(self, &actions, self.phase == Phase::Start).map(Box::new);
        }
    }

    pub(crate) fn covered_corp_response(&self, actions: &[Action]) -> bool {
        self.continued_pass(actions).is_some()
    }

    /// A disappearing deadline does not revive a previously declined purge.
    /// Once the menu shrinks, gaining clicks can make that deadline new.
    pub(crate) fn narrow_corp_response(&mut self) {
        if self.corp_response_pass.is_some() {
            let mut offers = Vec::new();
            self.paid(Corp, &mut offers);
            self.corp_response_pass = self.continued_pass(&offers).map(Box::new);
        }
    }

    fn continued_pass(&self, actions: &[Action]) -> Option<CorpResponse> {
        let previous = self.corp_response_pass.as_deref()?;
        let now = CorpResponse::quote(self, actions, false)?;
        if let Some(start) = &previous.start {
            let mut current = BeforeIncome::new(self);
            // The start pass itself consumes exactly one decision.
            current.generation = current.generation.saturating_sub(1);
            if start != &current {
                return None;
            }
        }
        (previous.turn == now.turn
            && previous.purge == now.purge
            && (now.purge
                || self.purge_before("response")
                || previous.offers.len() == now.offers.len())
            && now.offers.iter().all(|a| previous.offers.contains(a)))
        .then_some(now)
    }
}
