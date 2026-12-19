//! Psi games interrupting the approach-server or success step of a run.
use super::*;
use crate::encounter::psi::Bid;
const SEIS: &str = "adrian_seis";

#[derive(Clone, Copy, Debug)]
pub(super) enum State {
    Bid(Bid),
    Trash,
    Jack,
}

impl Prompt {
    pub(crate) fn success_psi(self) -> bool {
        matches!(
            self.step,
            Step::Contest(_) | Step::Paying(AfterPayment::Psi(_))
        ) && card(self.id).id == SEIS
    }
}

pub(super) fn open(g: &mut Game, site: Site, id: CardId) {
    Prompt {
        id,
        site: Some(site),
        resume: Phase::ApproachServer,
        first: None,
        step: Step::Contest(State::Bid(Bid::Corp)),
    }
    .open(g);
}

// Keep the position calculated before the trash. A nested Ob search can
// change the ICE count before Letheia resumes and offers the Runner a choice.
pub(crate) fn after_letheia(
    g: &mut Game,
    id: CardId,
    site: Site,
    position: usize,
) -> Result<(), &'static str> {
    let run = g.run.as_mut().ok_or("Missing Letheia run")?;
    if run.server != site.0 {
        return Err("Unsupported redirect during Letheia");
    }
    run.position = position;
    Prompt {
        id,
        site: Some(site),
        resume: Phase::ApproachServer,
        first: None,
        step: Step::Contest(State::Jack),
    }
    .open(g);
    g.side = Side::Runner;
    Ok(())
}

impl State {
    pub(super) fn focus(self, g: &Game, p: Prompt) -> Value {
        match self {
            Self::Bid(bid) => bid.focus(g),
            Self::Trash => g
                .servers
                .get(p.site.unwrap())
                .unwrap()
                .projection(false, None),
            Self::Jack => Value::Null,
        }
    }

    pub(super) fn choices(self, g: &Game, out: &mut Vec<Action>) {
        if let Self::Bid(bid) = self {
            return bid.options(g, out);
        }
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            purpose: matches!(self, Self::Jack).then_some("jackOut"),
            ..Default::default()
        }));
    }

    pub(super) fn answer(self, g: &mut Game, mut p: Prompt, a: Action) -> Result<(), &'static str> {
        let site = p.site.unwrap();
        match self {
            Self::Bid(mut bid) => {
                let n = a.contribution.ok_or("Missing psi amount")?;
                let Some((different, receipts)) = bid.allocate(g, n)? else {
                    p.step = Step::Contest(Self::Bid(bid));
                    p.open(g);
                    g.side = Side::Runner;
                    return Ok(());
                };
                // Keep the contest and its original timing while either
                // seat resolves the payment. A flatline cancels the result.
                return p.settle(g, receipts, AfterPayment::Psi(different));
            }
            Self::Trash if a.answer == Some(true) => {
                let position = g.servers.iter().find(|s| s.id == site.0).unwrap().ice.len();
                p.restore(g);
                use crate::identity::ob;
                let Some(old) = ob::trash(g, site, ob::After::Letheia(site, position))? else {
                    return Ok(());
                };
                return after_letheia(g, old.id, site, position);
            }
            Self::Jack => {
                p.restore(g);
                g.side = Side::Runner;
                if a.answer == Some(true) {
                    g.run.as_mut().unwrap().withdrawal = true;
                    crate::run::finish(g);
                } else {
                    return crate::reactions::resume(g);
                }
                return Ok(());
            }
            Self::Trash => (),
        }
        p.restore(g);
        g.side = Side::Runner;
        crate::reactions::resume(g)
    }
}

pub(super) fn paid(g: &mut Game, mut p: Prompt, different: bool) -> Result<(), &'static str> {
    if p.success_psi() {
        let site = p.site.ok_or("Missing successful psi source")?;
        let run = g.run.as_mut().ok_or("Missing successful psi run")?;
        run.adrian = Some(different);
        run.roots.retain(|&i| (i == site.2) == different);
    } else if different {
        p.step = Step::Contest(State::Trash);
        p.open(g);
        return Ok(());
    }
    crate::reactions::resume(g)
}
