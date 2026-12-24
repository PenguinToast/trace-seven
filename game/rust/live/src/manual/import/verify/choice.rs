//! A selected card may still occupy its original pile. Two pending
//! destinations can therefore have identical inventories. Use the private
//! continuation's live reference, never its print or the order of offers.
use super::{Check, Game, Node, Piece, Side};
use trace7_archive::resolution::Resolution;
use trace7_rules::{
    Effect, Phase,
    cards::{CorpEffect, Orders, Origin, Selection, selection::Sift},
    corp_extra::orders::{deferred_order, deferred_order_print, install},
    id,
    run::Window,
    runner::Pending,
};

fn selected(g: &Game, saved: &Resolution<'_>, role: &str, card: &Piece) -> Check {
    let link = saved.selection.get(role).ok_or("selection-role")?;
    selected_copy(g, saved, link, card)
}

fn selected_copy<'a>(g: &Game, saved: &Resolution<'a>, link: &'a Node, card: &Piece) -> Check {
    let key = saved
        .resolve(link)
        .ok()
        .and_then(|node| node.get("$piece"))
        .and_then(Node::as_str)
        .ok_or("selection-reference")?;
    // Snapshot rows can have the very same uid as the live row. Only
    // the exact key checked against the pile by Inventory::copy counts.
    (key == g.handle(card))
        .then_some(())
        .ok_or("selection-copy")
}

/// A deferred order leaves the entire inspected prefix in place, even
/// after choosing the next position. The private order, not the unchanged
/// pile or a list of print names, identifies the selected copies.
pub(in crate::manual::import) fn deferred_prefix<'g>(
    g: &'g Game,
    saved: &Resolution<'_>,
) -> Result<&'g [Piece], &'static str> {
    let missing = "rd-order";
    let prompt = g.prompt.ok_or(missing)?;
    let source = g.piece(prompt.source).ok_or(missing)?;
    let instruction = deferred_order_print(g, prompt.source).ok_or(missing)?;
    if g.phase != Phase::Choice
        || saved.choice.choose != "arrange-rd"
        || saved.choice.card != Some(instruction.name())
    {
        return Err(missing);
    }
    let count = match prompt.effect {
        Effect::OrderRd { side, count } if side == g.side => {
            selected(g, saved, "source", source)?;
            count
        }
        // A sift's order is addressed by the two completed movements,
        // not an installed source. Both printed roles are mandatory.
        Effect::SiftRd {
            count,
            step: Sift::Arrange { trashed, added },
        } if g.side == Side::Corp
            && saved.selection.get("source").is_none()
            && saved.selection.get("trashed").and_then(Node::as_str) == Some(trashed.name())
            && saved.selection.get("added").and_then(Node::as_str) == Some(added.name()) =>
        {
            count
        }
        _ => return Err(missing),
    };
    let prefix = g.corp.deck.get(..usize::from(count)).ok_or(missing)?;
    let links = |role| {
        saved
            .selection
            .get(role)
            .and_then(|n| saved.resolve(n).ok())
            .and_then(Node::as_array)
            .ok_or(missing)
    };
    let top = links("top")?;
    let order = links("order")?;
    if top.len() != prefix.len() || order.len() != g.selected.len() || order.len() >= top.len() {
        return Err(missing);
    }
    for (link, piece) in top.iter().zip(prefix) {
        selected_copy(g, saved, link, piece)?;
    }
    for (i, (link, uid)) in order.iter().zip(&g.selected).enumerate() {
        if g.selected[..i].contains(uid) {
            return Err(missing);
        }
        let piece = prefix.iter().find(|p| p.uid == *uid).ok_or(missing)?;
        selected_copy(g, saved, link, piece)?;
    }
    Ok(prefix)
}

pub(in crate::manual::import) fn compare(g: &Game, saved: &Resolution<'_>) -> Check {
    let missing = "selection-state";
    if g.prompt.is_some_and(|p| {
        matches!(
            p.effect,
            Effect::OrderRd { .. }
                | Effect::SiftRd {
                    step: Sift::Arrange { .. },
                    ..
                }
        ) && deferred_order_print(g, p.source).is_some()
    }) || saved.choice.choose == "arrange-rd"
        && saved
            .choice
            .card
            .and_then(|name| id(name).ok())
            .is_some_and(deferred_order)
    {
        return deferred_prefix(g, saved).map(drop);
    }
    match saved.choice.choose {
        // Named host-ice questions can move an existing program. The
        // anonymous install prompt always refers to the incoming copy.
        "host-ice" if saved.choice.card.is_none() => {
            use trace7_rules::{Action, runner::Choice};
            let Some(Pending::Host { incoming }) = g.runner_pending.as_ref() else {
                return Err(missing);
            };
            if g.side != Side::Runner
                || saved.selection.get("hostIce").and_then(Node::as_bool) != Some(true)
                || !g.legal_actions().iter().any(|a| {
                    matches!(a, Action::Runner(Choice::Host(uid)) if
                        g.piece(*uid).is_some_and(|p| p.id.card().side == Side::Corp))
                })
            {
                return Err(missing);
            }
            selected(g, saved, "p", incoming)
        }
        "trash-for-memory" if saved.choice.card.is_none() => {
            let Some(Pending::Memory {
                incoming,
                replacing,
                ..
            }) = g.runner_pending.as_ref()
            else {
                return Err(missing);
            };
            let rows = saved
                .selection
                .get("replacing")
                .and_then(|n| saved.resolve(n).ok())
                .and_then(Node::as_array)
                .ok_or("install-replacing")?;
            if g.side != Side::Runner || rows.len() != replacing.len() {
                return Err("install-replacing");
            }
            for (link, &uid) in rows.iter().zip(replacing) {
                selected_copy(g, saved, link, g.piece(uid).ok_or(missing)?)?;
            }
            selected(g, saved, "p", incoming)
        }
        "install-destination" | "remote-destination" => {
            let remote = saved.choice.choose == "remote-destination";
            let uid = match g.phase {
                Phase::Run if !remote => {
                    let run = g
                        .run
                        .as_ref()
                        .filter(|r| r.phase == Window::InstallAt)
                        .ok_or(missing)?;
                    run.installing.ok_or(missing)?
                }
                Phase::Choice => {
                    let prompt = g.prompt.ok_or(missing)?;
                    match prompt.effect {
                        Effect::Corp(CorpEffect::Orders(Orders::DestinationFor {
                            source, ..
                        })) if !remote || install::terms(g, source).remote => {}
                        Effect::Corp(CorpEffect::FreeInstall | CorpEffect::FreeRevealedInstall)
                            if !remote => {}
                        _ => return Err(missing),
                    }
                    prompt.source
                }
                _ => return Err(missing),
            };
            selected(
                g,
                saved,
                if remote { "q" } else { "p" },
                g.piece(uid).ok_or(missing)?,
            )
        }
        "install-faceup" => {
            // The installation already rotated its handle. The continuation
            // is bound to the installed copy, never its previous hand slot.
            let prompt = g
                .prompt
                .filter(|p| {
                    g.phase == Phase::Choice
                        && g.side == Side::Corp
                        && saved.choice.card == Some(g.corp.identity.id.name())
                        && p.effect == Effect::Corp(CorpEffect::SelectCards(Selection::OfferFaceup))
                })
                .ok_or(missing)?;
            let installed = g
                .corp_targets()
                .find(|p| p.uid == prompt.source)
                .ok_or(missing)?;
            selected(g, saved, "t", installed)
        }
        "install-or-add-to-hq" => {
            let prompt = g
                .prompt
                .filter(|p| {
                    g.phase == Phase::Choice
                        && p.effect == Effect::Corp(CorpEffect::ConfirmFreeInstall)
                })
                .ok_or(missing)?;
            selected(g, saved, "t", g.piece(prompt.source).ok_or(missing)?)
        }
        "install-or-add-to-grip" => {
            let Some(Pending::Searched { source, found, .. }) = &g.runner_pending else {
                return Err(missing);
            };
            selected(g, saved, "p", g.piece(*source).ok_or(missing)?)?;
            selected(g, saved, "t", found)
        }
        "install-in-remote" => {
            // This question names the next pile, *not* the card just
            // retrieved. It cannot disambiguate a previous search.
            let prompt = g.prompt.ok_or(missing)?;
            let Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(origin))) = prompt.effect
            else {
                return Err(missing);
            };
            let zone = match origin {
                Origin::Hand => "hand",
                Origin::Archives => "discard",
                _ => return Err(missing),
            };
            if g.side != Side::Corp
                || g.phase != Phase::Choice
                || !install::terms(g, prompt.source).remote
                || saved.selection.get("zone").and_then(Node::as_str) != Some(zone)
            {
                return Err("selection-zone");
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
