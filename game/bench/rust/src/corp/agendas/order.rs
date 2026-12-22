//! Corp score effects. The shared score window restores the parent only
//! after both seats have finished, including any nested prompts.
use super::*;
use crate::reactions;

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(super) enum Question {
    Salvo(usize),
    Malapert(
        #[cfg_attr(
            feature = "checkpoint",
            serde(deserialize_with = "crate::checkpoint::site")
        )]
        Site,
        bool,
    ),
}

fn award(g: &mut Game) -> Result<CardId, &'static str> {
    let award = reactions::scoring(g)?;
    g.phase = award.parent;
    Ok(award.id)
}

fn site(a: Action) -> Result<Site, &'static str> {
    a.site.ok_or("Missing installed score listener")
}

pub(crate) fn printed(g: &mut Game, _: Action) -> Result<(), &'static str> {
    let id = award(g)?;
    resolve_scored(g, id)
}

fn prompt(g: &mut Game, id: CardId, q: Question) {
    g.servers.agenda = Some((id, g.phase));
    g.phase = Phase::Agenda;
    g.side = Side::Corp;
    g.identity.agendas.question = Some(q);
}

pub(crate) fn salvo(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let id = award(g)?;
    let i = a.corp_score.ok_or("Missing Salvo Testing copy")?;
    prompt(g, id, Question::Salvo(i));
    Ok(())
}

pub(crate) fn precision(g: &mut Game, _: Action) -> Result<(), &'static str> {
    award(g)?;
    crate::identity::recover(g)
}

pub(crate) fn poetri(g: &mut Game, _: Action) -> Result<(), &'static str> {
    let id = award(g)?;
    install(g, id, Pick::Top(None))
}

pub(crate) fn issuaq(g: &mut Game, _: Action) -> Result<(), &'static str> {
    award(g)?;
    g.identity.power += 1;
    g.goals[0] -= 1;
    if g.points[0] >= i16::from(g.goals[0]) {
        g.phase = Phase::Finished;
        g.winner = Some(Side::Corp);
        g.reason = Some("points");
        return Ok(());
    }
    reactions::resume(g)
}

pub(crate) fn lamplighter(g: &mut Game, a: Action) -> Result<(), &'static str> {
    award(g)?;
    roots::rewards::lamplighter(g, site(a)?)
}

pub(crate) fn phat(g: &mut Game, a: Action) -> Result<(), &'static str> {
    award(g)?;
    roots::phat(g, site(a)?, g.phase)
}

pub(crate) fn power(g: &mut Game, a: Action) -> Result<(), &'static str> {
    award(g)?;
    roots::rewards::charge(g, site(a)?)?;
    reactions::resume(g)
}

pub(crate) fn djupstad(g: &mut Game, _: Action) -> Result<(), &'static str> {
    award(g)?;
    if crate::encounter::take(
        g,
        1,
        true,
        Side::Corp,
        crate::encounter::Resume::Score(g.phase),
    )? {
        return Ok(());
    }
    reactions::resume(g)
}

pub(crate) fn magistrate(g: &mut Game, _: Action) -> Result<(), &'static str> {
    award(g)?;
    g.credits[1] = (g.credits[1] - 3).max(0);
    reactions::resume(g)
}

pub(crate) fn vera(g: &mut Game, a: Action) -> Result<(), &'static str> {
    award(g)?;
    if g.deal.runner.hand.is_empty() {
        return reactions::resume(g);
    }
    roots::vera_score(g, site(a)?);
    Ok(())
}

pub(crate) fn powers(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let id = award(g)?;
    install(g, id, Pick::Powers(site(a)?, None))
}

pub(crate) fn tucana(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let id = award(g)?;
    research::offer(g, id, Some(research::Tucana::Root(site(a)?)));
    Ok(())
}

pub(crate) fn malapert(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let id = award(g)?;
    if g.deal.corp.deck.is_empty() {
        return reactions::resume(g);
    }
    prompt(g, id, Question::Malapert(site(a)?, false));
    Ok(())
}

fn install(g: &mut Game, id: CardId, pick: Pick) -> Result<(), &'static str> {
    let mut options = Vec::new();
    pick.choices(g, &mut options);
    if options.len() <= 1 {
        return reactions::resume(g);
    }
    g.identity.agendas.install = Some(pick);
    g.servers.agenda = Some((id, g.phase));
    g.phase = Phase::Agenda;
    g.side = Side::Corp;
    Ok(())
}

impl Question {
    pub(super) fn focus(self, g: &Game) -> Value {
        match self {
            Self::Salvo(i) => {
                let c = card(g.scored[0][i]);
                json!({"id": c.id,"advancement": c.advancement})
            }
            Self::Malapert(site, _) => g
                .servers
                .get(site)
                .unwrap()
                .projection(true, Some(Side::Corp)),
        }
    }
    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        match self {
            Self::Salvo(_) => out.extend([true, false].map(|yes| Action {
                answer: Some(yes),
                ..choice
            })),
            Self::Malapert(_, false) => out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                ..choice
            })),
            Self::Malapert(_, true) => {
                let start = out.len();
                for (i, &t) in g.deal.corp.deck.iter().enumerate() {
                    if card(t).kind != Kind::Agenda {
                        out.push(Action {
                            kind: "select",
                            id: Some(t),
                            stack_slot: Some(i),
                            ..choice
                        });
                    }
                }
                out[start..].sort_by_key(|a| a.id);
                out.push(Action {
                    mode: Some("decline"),
                    ..choice
                });
            }
        }
    }
    pub(super) fn answer(self, g: &mut Game, a: Action, resume: Phase) -> Result<(), &'static str> {
        let (id, _) = g.servers.agenda.take().unwrap();
        g.phase = resume;
        match self {
            Self::Salvo(_) => {
                if a.answer == Some(true)
                    && crate::encounter::take(
                        g,
                        1,
                        true,
                        Side::Corp,
                        crate::encounter::Resume::Score(resume),
                    )?
                {
                    return Ok(());
                }
            }
            Self::Malapert(site, false) => {
                if a.answer == Some(true) {
                    if g.deal
                        .corp
                        .deck
                        .iter()
                        .any(|&t| card(t).kind != Kind::Agenda)
                    {
                        prompt(g, id, Self::Malapert(site, true));
                        return Ok(());
                    }
                    shuffle(g);
                }
            }
            Self::Malapert(_, true) => {
                if let Some(slot) = a.stack_slot {
                    if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
                        return Err("Unsupported Hyoubu reveal on score");
                    }
                    let t = g.deal.corp.deck.remove(slot);
                    g.deal.corp.hand.push(t);
                }
                shuffle(g);
            }
        }
        reactions::resume(g)
    }
}
