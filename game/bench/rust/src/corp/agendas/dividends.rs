//! Overadvancement payouts. Only copies that started this turn-end window
//! with counters participate. Declining one copy does not decline the rest.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Step {
    Spend,
    Target,
    Install(usize),
    Place(usize),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Choice {
    slot: usize,
    step: Step,
}

pub(crate) fn free(g: &Game) -> bool {
    matches!(
        g.identity.agendas.dividend,
        Some(Choice {
            step: Step::Place(_),
            ..
        })
    )
}

pub(crate) fn due(g: &Game, slot: usize) -> bool {
    g.identity
        .agendas
        .dividends
        .iter()
        .any(|&(i, n)| i == slot && n > 0)
}

pub(crate) fn fire(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.corp_score.ok_or("Missing dividend source")?;
    g.identity.agendas.dividend = Some(Choice {
        slot,
        step: Step::Spend,
    });
    g.servers.agenda = Some((g.scored[0][slot], Phase::End));
    g.phase = Phase::Agenda;
    g.side = Side::Corp;
    Ok(())
}

pub(super) fn finish(g: &mut Game) -> Result<(), &'static str> {
    g.servers.agenda = None;
    g.identity.agendas.dividend = None;
    g.phase = Phase::End;
    g.side = Side::Corp;
    crate::reactions::resume(g)
}

impl Choice {
    fn name(self, g: &Game) -> &'static str {
        card(g.scored[0][self.slot]).id.as_str()
    }

    fn pile(self, g: &Game) -> &[CardId] {
        if self.name(g) == "project_ingatan" {
            &g.discard[0]
        } else {
            &g.deal.corp.deck
        }
    }

    pub(super) fn focus_source(self, g: &Game) -> crate::tensor::focus::Source {
        use crate::tensor::focus::Source;
        match self.step {
            Step::Install(i) | Step::Place(i) if self.name(g) == "project_ingatan" => {
                Source::Archive(i)
            }
            Step::Install(_) | Step::Place(_) => Source::Deck,
            Step::Spend | Step::Target => Source::Score(self.slot),
        }
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        if let Step::Install(i) | Step::Place(i) = self.step {
            let id = self.pile(g)[i];
            let mut focus = json!({"id":card(id).id});
            if self.name(g) == "project_ingatan" && !g.archives_public[i] {
                focus["facedown"] = json!(true);
            }
            if let Some(n) = servers::requirement(g, id) {
                focus["advancement"] = json!(n);
            }
            return focus;
        }
        let mut focus = g.servers.agenda_focus();
        let n = g
            .identity
            .agendas
            .dividends
            .iter()
            .find(|&&(i, _)| i == self.slot)
            .unwrap()
            .1;
        focus["counters"] = json!({"agenda":n});
        focus
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        let select = Action {
            kind: "select",
            ..choice
        };
        match self.step {
            Step::Spend | Step::Install(_) => out.extend([true, false].map(|yes| Action {
                answer: Some(yes),
                ..choice
            })),
            Step::Place(i) => {
                let start = out.len();
                servers::quotes(
                    g,
                    Action {
                        id: Some(self.pile(g)[i]),
                        purpose: Some("install"),
                        ..choice
                    },
                    out,
                );
                for a in &mut out[start..] {
                    a.credit_cost = Some(0);
                    a.id = None;
                }
            }
            Step::Target => match self.name(g) {
                "sericulture_expansion" => {
                    let pick = Action {
                        purpose: Some("advance"),
                        ..select
                    };
                    out.extend(roots::installed(g).map(|(site, id)| Action {
                        site: Some(site),
                        id: Some(id),
                        ..pick
                    }));
                    out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
                        rig: Some(i),
                        id: Some(p.id),
                        ..pick
                    }));
                }
                "project_ingatan" => {
                    for (i, &id) in g.discard[0].iter().enumerate() {
                        if servers::can_install(g, id) {
                            out.push(Action {
                                id: Some(id),
                                archives: Some(i),
                                purpose: Some("install"),
                                credit_cost: Some(0),
                                ..select
                            });
                        }
                    }
                }
                _ => {
                    let start = out.len();
                    for (i, &id) in g.deal.corp.deck.iter().enumerate() {
                        if self.name(g) == "off_the_books" || card(id).kind == Kind::Operation {
                            out.push(Action {
                                stack_slot: Some(i),
                                id: Some(id),
                                ..select
                            });
                        }
                    }
                    out[start..].sort_by_key(crate::menu::search_key);
                    // Embedded Reporting filters by type. Off the Books
                    // searches all of R&D and must take a card if possible.
                    if out.len() > start
                        && (g.menu_pool.is_none() || self.name(g) == "embedded_reporting")
                    {
                        out.push(Action {
                            mode: Some("decline"),
                            ..choice
                        });
                    }
                }
            },
        }
    }

    pub(super) fn answer(mut self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        self.step = match self.step {
            Step::Spend => {
                if a.answer != Some(true) {
                    return finish(g);
                }
                g.identity
                    .agendas
                    .dividends
                    .iter_mut()
                    .find(|(i, _)| *i == self.slot)
                    .unwrap()
                    .1 -= 1;
                self.step = Step::Target;
                let mut options = Vec::new();
                self.options(g, &mut options);
                if options.is_empty() {
                    if self.name(g) == "embedded_reporting" {
                        shuffle(g);
                    }
                    return finish(g);
                }
                Step::Target
            }
            Step::Target if self.name(g) == "sericulture_expansion" => {
                let n = if let Some(site) = a.site {
                    &mut g.servers.get_mut(site).unwrap().advancement
                } else {
                    &mut g.rig.pieces[a.rig.unwrap()].advancement
                };
                *n = n.checked_add(2).ok_or("Too many advancement counters")?;
                return finish(g);
            }
            Step::Target if self.name(g) == "project_ingatan" => Step::Place(a.archives.unwrap()),
            Step::Target => {
                let Some(i) = a.stack_slot else {
                    shuffle(g);
                    return finish(g);
                };
                let i = research::shuffle_copy(g, i);
                crate::identity::reveal(g);
                if self.name(g) == "embedded_reporting" {
                    let id = g.deal.corp.deck.remove(i);
                    g.deal.corp.deck.insert(0, id);
                    return finish(g);
                }
                if !servers::can_install(g, g.deal.corp.deck[i]) {
                    g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
                    return finish(g);
                }
                Step::Install(i)
            }
            Step::Install(i) => {
                if a.answer == Some(false) {
                    g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
                    return finish(g);
                }
                Step::Place(i)
            }
            Step::Place(i) => {
                let archives = self.name(g) == "project_ingatan";
                let id = self.pile(g)[i];
                g.phase = Phase::Effect;
                return servers::agenda_install(
                    g,
                    Action {
                        id: Some(id),
                        archives: archives.then_some(i),
                        stack_slot: (!archives).then_some(i),
                        ..a
                    },
                    Placement::Dividend {
                        revealed: !archives,
                    },
                );
            }
        };
        g.identity.agendas.dividend = Some(self);
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn off_the_books_requires_a_copy_but_filtered_reporting_can_still_decline() {
    use crate::{catalog::id, menu::test_game, menu_pool::Pool};
    let mut g = test_game(Side::Corp, &[], 3, 5);
    let target = Choice {
        slot: 0,
        step: Step::Target,
    };
    let operation = id("hedge_fund").unwrap();
    for (agenda, pool, can_decline) in [
        ("off_the_books", None, true),
        ("off_the_books", Some(Pool::Open), false),
        ("embedded_reporting", Some(Pool::Open), true),
    ] {
        g.menu_pool = pool;
        g.scored[0] = vec![id(agenda).unwrap()];
        g.deal.corp.deck = vec![operation; 2];
        let mut options = Vec::new();
        target.options(&g, &mut options);
        assert_eq!(options[0].stack_slot, Some(0));
        assert_eq!(options[1].stack_slot, Some(1));
        assert_eq!(options.last().unwrap().mode == Some("decline"), can_decline);
        g.deal.corp.deck.clear();
        options.clear();
        target.options(&g, &mut options);
        assert!(options.is_empty());
    }
}
