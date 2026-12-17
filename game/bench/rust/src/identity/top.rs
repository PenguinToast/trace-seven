//! Look at the top three without moving a copy into HQ or changing order.
use crate::catalog::{Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::{self, Site};

pub(super) const ID: &str = "epiphany_analytica_nations_undivided";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Stage {
    Look,
    Destination(usize),
    Reveal(Site),
    Advance(Site),
    Order(CardId),
    Plaza(CardId, bool, bool),
}

pub(crate) fn power(g: &mut Game) -> bool {
    super::first_corp(g, ID)
}

pub(crate) fn order_plaza(g: &mut Game, id: CardId, give_tag: bool, gourmand: bool) -> bool {
    // Reserve the first-trash trigger before the ordinary trash hooks.
    // The card is in Archives by the time the order menu is presented.
    if !power(g) {
        return false;
    }
    g.identity.top = Some(Stage::Plaza(id, give_tag, gourmand));
    // As with a stolen agenda, retain the accessed copy through the
    // reaction. The old slot may now point to an unrelated card.
    let run = g.run.as_mut().unwrap();
    run.slot = None;
    run.stolen_focus = Some(id);
    g.phase = Phase::Identity;
    g.side = Side::Corp;
    true
}

pub(crate) fn on_steal(g: &mut Game, id: CardId) -> bool {
    if !power(g) {
        return false;
    }
    let trigger = match card(id).id.as_str() {
        "tomorrows_headline"
        | "next_big_thing"
        | "oracle_thinktank"
        | "sting"
        | "fujii_asset_retrieval"
        | "witch_hunt" => true,
        "send_a_message" => g.servers.iter().any(|s| s.ice.iter().any(|p| !p.rezzed)),
        "the_basalt_spire" => !g.discard[0].is_empty(),
        _ => false,
    };
    if trigger {
        g.identity.top = Some(Stage::Order(id));
        g.run.as_mut().unwrap().stolen_focus = Some(id);
        g.side = Side::Corp;
        g.phase = Phase::Identity;
        true
    } else {
        g.identity.power += 1;
        false
    }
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
        Stage::Order(_) | Stage::Plaza(..) => serde_json::Value::Null,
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
        Stage::Order(id) | Stage::Plaza(id, ..) => {
            let steal = matches!(stage, Stage::Order(_));
            let pick = Action {
                purpose: Some("order"),
                trigger: Some(if steal { "steal" } else { "trash" }),
                ..choice
            };
            out.push(Action {
                id: Some(id),
                runner_score: steal.then(|| g.scored[1].len() - 1),
                archives: (!steal).then(|| g.discard[0].len() - 1),
                ..pick
            });
            out.push(Action {
                id: Some(g.identities[0]),
                ..pick
            });
        }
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
            out.sort_by_key(|a| a.id);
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
        Stage::Plaza(id, give_tag, gourmand) => {
            g.side = Side::Runner;
            g.phase = Phase::Access;
            let pending_power = give_tag && a.archives.is_some();
            if !pending_power {
                g.identity.power += 1;
            }
            if give_tag {
                return crate::run::plaza_tag(g, id, gourmand, pending_power);
            }
            return crate::run::finish_trash_effects(g, id, gourmand);
        }
        Stage::Order(id) => {
            g.side = Side::Runner;
            g.phase = Phase::Access;
            g.run.as_mut().unwrap().stolen_focus = None;
            if a.runner_score.is_some() {
                g.identity.after_steal = true;
            } else {
                g.identity.power += 1;
            }
            return crate::run::after_steal(g, id);
        }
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
            servers::install(g, card)?;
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
            if g.identity.agendas.stoke_install && crate::corp::zwicky(g) {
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
    g.phase = Phase::Response;
    if std::mem::take(&mut g.identity.agendas.stoke_install) {
        return crate::corp::agendas::after_install(g);
    }
    crate::effects::after_corp_install(g)
}
