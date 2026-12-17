//! Humanoid Resources pays the trash cost (including any Ob search)
//! before drawing, then installs one card at a time. Replacement choices
//! finish the current install before the next hand is quoted.
use super::*;
use crate::{effects, servers};

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Card(u8),
    Server {
        count: u8,
        hand: usize,
        source: CardId,
    },
    Operation,
}

pub(super) fn focus(g: &Game, p: Prompt, q: Choice) -> Value {
    if g.phase == Phase::Replace {
        return g.servers.replacement_focus(g);
    }
    let mut face = json!({"id":card(p.id).id});
    if matches!(q, Choice::Server { .. })
        && let Some(n) = servers::requirement(g, p.id)
    {
        face["advancement"] = json!(n);
    }
    face
}

pub(crate) fn after_trash(g: &mut Game, id: CardId) {
    g.credits[0] += 4;
    draw(g, 3);
    if g.winner.is_none() {
        offer(g, id, 0);
    }
}

pub(super) fn offer(g: &mut Game, id: CardId, count: u8) {
    // Janaína returns to HQ and can install herself. Unlike Humanoid
    // Resources, her single install has no follow-up operation.
    let single = card(id).id == "janaina_jk_dumont_kindelan";
    let next = if count < if single { 1 } else { 2 }
        && g.deal
            .corp
            .hand
            .iter()
            .any(|&id| servers::can_install(g, id))
    {
        Choice::Card(count)
    } else if single {
        g.phase = Phase::Response;
        return;
    } else {
        let mut options = Vec::new();
        effects::operation_options(g, &mut options, true);
        if options.is_empty() {
            g.phase = Phase::Response;
            return;
        }
        Choice::Operation
    };
    Prompt {
        id,
        site: None,
        first: None,
        resume: Phase::Response,
        step: Step::Humanoid(next),
    }
    .open(g);
}

pub(super) fn choices(g: &Game, p: Prompt, q: Choice, out: &mut Vec<Action>) {
    let choice = Action {
        kind: "choice",
        purpose: Some("install"),
        ..Action::default()
    };
    match q {
        Choice::Card(_) => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if servers::can_install(g, id) {
                    out.push(Action {
                        kind: "select",
                        hand: Some(i),
                        id: Some(id),
                        credit_cost: (card(id).kind != Kind::Ice).then_some(0),
                        ..choice
                    });
                }
            }
            out.push(Action {
                mode: Some("decline"),
                ..choice
            });
        }
        Choice::Server { .. } => {
            let start = out.len();
            servers::quotes(
                g,
                Action {
                    id: Some(p.id),
                    ..choice
                },
                out,
            );
            for a in &mut out[start..] {
                a.id = None;
            }
        }
        Choice::Operation => effects::operation_options(g, out, true),
    }
}

pub(super) fn answer(g: &mut Game, p: Prompt, q: Choice, a: Action) -> Result<(), &'static str> {
    p.restore(g);
    match q {
        Choice::Card(count) => {
            if let Some(hand) = a.hand {
                Prompt {
                    id: g.deal.corp.hand[hand],
                    step: Step::Humanoid(Choice::Server {
                        count,
                        hand,
                        source: p.id,
                    }),
                    ..p
                }
                .open(g);
            } else {
                offer(g, p.id, 2);
            }
        }
        Choice::Server {
            count,
            hand,
            source,
        } => {
            let identity = card(g.identities[0]).id.as_str();
            if identity == crate::identity::BANGUN && card(p.id).kind == Kind::Agenda
                || identity == "a_teia_ip_recovery"
                    && a.server
                        .is_some_and(|s| s == "new" || s.starts_with("remote"))
            {
                return Err("Unsupported simultaneous Humanoid Resources install trigger");
            }
            // Effect installs pay the normal ice fee but no action click.
            g.phase = Phase::Effect;
            servers::install(
                g,
                Action {
                    id: Some(p.id),
                    hand: Some(hand),
                    ..a
                },
            )?;
            if g.phase == Phase::Replace {
                g.servers.prompt = Some(p);
            } else {
                offer(g, source, count + 1);
            }
        }
        Choice::Operation if a.hand.is_some() => effects::play_operation(g, a)?,
        Choice::Operation => {}
    }
    Ok(())
}

/// A Runner trigger can interrupt the next install/operation prompt.
pub(crate) fn between_installs(g: &Game) -> bool {
    matches!(
        g.servers.prompt,
        Some(Prompt {
            step: Step::Humanoid(Choice::Card(_) | Choice::Operation),
            ..
        })
    )
}

pub(crate) fn after_replacement(g: &mut Game) -> bool {
    let Some(Prompt {
        step: Step::Humanoid(Choice::Server { count, source, .. }),
        ..
    }) = g.servers.prompt
    else {
        return false;
    };
    if g.phase != Phase::Replace {
        g.servers.prompt = None;
        offer(g, source, count + 1);
    }
    true
}
