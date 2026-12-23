//! A selected card may still occupy its original pile. Two pending
//! destinations can therefore have identical inventories. Use the private
//! continuation's live reference, never its print or the order of offers.
use super::{Check, Game, Node, Piece, Side};
use trace7_archive::resolution::Resolution;
use trace7_rules::{
    Effect, Phase,
    cards::{CorpEffect, Orders, Origin},
    corp_extra::orders::install,
    run::Window,
    runner::Pending,
};

fn selected(g: &Game, saved: &Resolution<'_>, role: &str, card: &Piece) -> Check {
    let link = saved.selection.get(role).ok_or("selection-role")?;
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

pub(super) fn compare(g: &Game, saved: &Resolution<'_>) -> Check {
    let missing = "selection-state";
    match saved.choice.choose {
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
                        Effect::Corp(CorpEffect::FreeInstall) if !remote => {}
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
