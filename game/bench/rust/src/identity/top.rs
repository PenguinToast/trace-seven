//! Look at the top three without moving a copy into HQ or changing order.
use crate::catalog::{Side, card};
use crate::game::{Action, Game, Phase};
use crate::servers::{self, Site};

pub(super) const ID: &str = "epiphany_analytica_nations_undivided";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Stage {
    Look,
    Destination(usize),
    Reveal(Site),
    Advance(Site),
}

pub(crate) fn power(g: &mut Game) -> bool {
    super::first_corp(g, ID)
}

pub(super) fn open(g: &mut Game) -> Result<(), &'static str> {
    g.identity.power = g
        .identity
        .power
        .checked_sub(1)
        .ok_or("Missing Epiphany power")?;
    if g.deal
        .corp
        .deck
        .iter()
        .take(3)
        .any(|&id| servers::can_install(g, id))
    {
        g.identity.top = Some(Stage::Look);
        g.phase = Phase::Identity;
    }
    Ok(())
}

pub(crate) fn focus(g: &Game) -> serde_json::Value {
    use serde_json::json;
    match g.identity.top.unwrap() {
        Stage::Look => json!({"id":ID,"counters":{"power":g.identity.power}}),
        Stage::Reveal(site) | Stage::Advance(site) => g
            .servers
            .get(site)
            .unwrap()
            .projection(true, Some(Side::Corp)),
        Stage::Destination(i) => {
            let id = g.deal.corp.deck[i];
            let mut face = json!({"id":card(id).id});
            if let Some(n) = servers::requirement(g, id) {
                face["advancement"] = json!(n);
            }
            face
        }
    }
}

pub(super) fn choices(g: &Game, stage: Stage, out: &mut Vec<Action>) {
    let choice = Action {
        kind: "choice",
        ..Default::default()
    };
    let install = Action {
        purpose: Some("install"),
        ..choice
    };
    match stage {
        Stage::Look => {
            for (slot, &id) in g.deal.corp.deck.iter().take(3).enumerate() {
                if servers::can_install(g, id) {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        deck_position: Some(slot + 1),
                        ..install
                    });
                }
            }
            out.sort_by_key(crate::menu::search_key);
            out.push(Action {
                mode: Some("decline"),
                ..install
            });
        }
        Stage::Destination(slot) => {
            servers::quotes(
                g,
                Action {
                    id: Some(g.deal.corp.deck[slot]),
                    ..install
                },
                out,
            );
            for a in out {
                a.id = None;
            }
        }
        Stage::Reveal(_) => out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            ..choice
        })),
        Stage::Advance(_) => {
            let select = Action {
                kind: "select",
                purpose: Some("advance"),
                ..Default::default()
            };
            for s in g.servers.iter() {
                for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                    for (i, p) in row.iter().enumerate() {
                        out.push(Action {
                            site: Some((s.id, ice, i)),
                            id: Some(p.id),
                            ..select
                        });
                    }
                }
            }
            for (i, p) in g.rig.pieces.iter().enumerate() {
                out.push(Action {
                    rig: Some(i),
                    id: Some(p.id),
                    ..select
                });
            }
        }
    }
}

pub(super) fn resolve(g: &mut Game, stage: Stage, a: Action) -> Result<(), &'static str> {
    g.identity.top = None;
    match stage {
        Stage::Look => {
            if let Some(pos) = a.deck_position {
                g.identity.top = Some(Stage::Destination(pos - 1));
            } else {
                g.phase = Phase::Response;
            }
        }
        Stage::Destination(slot) => {
            let card = Action {
                id: Some(g.deal.corp.deck[slot]),
                stack_slot: Some(slot),
                ..a
            };
            servers::epiphany_install(g, card)?;
        }
        Stage::Reveal(site) => {
            if a.answer.ok_or("Missing reveal answer")? {
                g.servers.get_mut(site).unwrap().seen = true;
                super::reveal(g);
                g.identity.top = Some(Stage::Advance(site));
            } else {
                return after_stoke(g);
            }
        }
        Stage::Advance(_) => {
            if crate::corp::zwicky(g) {
                return Err("Unsupported Zwicky draw during Stoke installation");
            }
            let amount = if let Some(slot) = a.rig {
                &mut g.rig.pieces[slot].advancement
            } else {
                &mut g
                    .servers
                    .get_mut(a.site.ok_or("Missing advancement target")?)
                    .unwrap()
                    .advancement
            };
            *amount = amount.checked_add(1).ok_or("Too many counters")?;
            g.credits[0] += 2;
            return after_stoke(g);
        }
    }
    Ok(())
}

fn after_stoke(g: &mut Game) -> Result<(), &'static str> {
    if crate::reactions::current(g, "install") {
        return crate::reactions::resume(g);
    }
    g.phase = Phase::Response;
    Ok(())
}
