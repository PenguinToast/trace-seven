//! Collect the Corp's score matches in intrinsic, identity, installed
//! (ice before root at each server) and score-area order. The shared frame
//! already owns the originating phase and the pending Runner matches.
use super::*;
use crate::reactions::{self, Source, Window, triggers};

#[derive(Clone, Copy, Debug)]
pub(super) enum Question {
    Salvo(usize),
    Malapert(Site, bool),
}

pub(in crate::corp) fn collect(
    g: &Game,
    window: &mut Window,
    server: &str,
    id: CardId,
    first: bool,
    issuaq: bool,
) -> Result<(), &'static str> {
    if triggers(id).score {
        window.push(
            Source::corp_score(g, g.scored[0].len() - 1)?,
            "score",
            printed,
        );
    }
    let identity = triggers(g.identities[0]);
    if identity.on_score && (!identity.when_score || issuaq) {
        window.push(Source::identity(g, Side::Corp), "score", fire);
    }
    for (site, piece) in roots::rewards::listeners(g) {
        let rules = triggers(piece.id);
        if !rules.on_score {
            continue;
        }
        if rules.when_score
            && !match card(piece.id).id.as_str() {
                "phat_gioan_baotixita" | "the_red_room" => first,
                "djupstad_grid"
                | "malapert_data_vault"
                | "tucana"
                | "perfect_recall"
                | "lamplighter" => site.0 == server,
                _ => return Err("Unknown installed score condition"),
            }
        {
            continue;
        }
        window.push(Source::installed(g, site)?, "score", fire);
    }
    for (i, &agenda) in g.scored[0].iter().enumerate() {
        // Non-agendas such as Word can be worth points here. Their
        // installed-only score conditions no longer hold.
        if card(agenda).kind == Kind::Agenda && triggers(agenda).on_score {
            window.push(Source::corp_score(g, i)?, "score", fire);
        }
    }
    Ok(())
}

fn printed(g: &mut Game, _: Action) -> Result<(), &'static str> {
    let award = reactions::scoring(g)?;
    g.phase = award.parent;
    resolve_scored(g, award.id)
}

fn prompt(g: &mut Game, id: CardId, q: Question) {
    g.servers.agenda = Some((id, g.phase));
    g.phase = Phase::Agenda;
    g.side = Side::Corp;
    g.identity.agendas.question = Some(q);
}

fn fire(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let award = reactions::scoring(g)?;
    let id = award.id;
    g.phase = award.parent;
    match (a.corp_score, a.site) {
        (Some(i), _) => {
            if card(g.scored[0][i]).id != "salvo_testing" {
                return Err("Unknown scored agenda listener");
            }
            prompt(g, id, Question::Salvo(i));
            return Ok(());
        }
        (None, None) => match card(g.identities[0]).id.as_str() {
            "haas_bioroid_precision_design" => return crate::identity::recover(g),
            "poetri_luxury_brands_all_the_rage" => return install(g, id, Pick::Top(None)),
            "issuaq_adaptics_sustaining_diversity" => {
                g.identity.power += 1;
                g.goals[0] -= 1;
                if g.points[0] >= i16::from(g.goals[0]) {
                    g.phase = Phase::Finished;
                    g.winner = Some(Side::Corp);
                    g.reason = Some("points");
                    return Ok(());
                }
            }
            _ => return Err("Unknown score identity"),
        },
        (None, Some(site)) => match card(g.servers.get(site).unwrap().id).id.as_str() {
            "lamplighter" => return roots::rewards::lamplighter(g, site),
            "phat_gioan_baotixita" => return roots::phat(g, site, g.phase),
            "perfect_recall" | "the_red_room" => roots::rewards::charge(g, site)?,
            "djupstad_grid" => {
                if crate::encounter::take(
                    g,
                    1,
                    true,
                    Side::Corp,
                    crate::encounter::Resume::Score(g.phase),
                )? {
                    return Ok(());
                }
            }
            "magistrate_revontulet" => g.credits[1] = (g.credits[1] - 3).max(0),
            "vera_ivanovna_shuyskaya" if !g.deal.runner.hand.is_empty() => {
                roots::vera_score(g, site);
                return Ok(());
            }
            "vera_ivanovna_shuyskaya" => {}
            "the_powers_that_be" => return install(g, id, Pick::Powers(site, None)),
            "tucana" => {
                research::offer(g, id, Some(research::Tucana::Root(site)));
                return Ok(());
            }
            "malapert_data_vault" => {
                if !g.deal.corp.deck.is_empty() {
                    prompt(g, id, Question::Malapert(site, false));
                    return Ok(());
                }
            }
            _ => return Err("Unknown score trigger"),
        },
    }
    reactions::resume(g)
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
