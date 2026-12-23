//! Dividends are earned only by scoring, and can be spent at most once
//! per agenda at the end of each Corp turn. Queueing the next turn after
//! the benefit lets installs use the regular replacement and host rules.
use crate::{Action, Effect, Game, Kind, Piece, Result, Side::Corp, Uid};
use trace7_cards::{
    CorpEffect::{self, *},
    Dividend::{self, *},
};

fn installable(g: &Game, p: &Piece) -> bool {
    g.install_destinations(p).next().is_some()
}

fn picks(g: &Game, benefit: Dividend) -> impl Iterator<Item = Action> {
    let pile: &[Piece] = match benefit {
        InstallFromArchives => &g.corp.discard,
        FindCard | FindOperation => &g.corp.deck,
        Advance(_) => &[],
    };
    pile.iter()
        .filter(move |p| match benefit {
            InstallFromArchives => installable(g, p),
            FindOperation => p.id.card().kind == Kind::Operation,
            _ => true,
        })
        .chain(
            g.servers
                .iter()
                .filter(move |_| matches!(benefit, Advance(_)))
                .flat_map(|s| s.root.iter().chain(&s.ice)),
        )
        .map(|p| Action::Select(p.uid))
}

pub(super) fn options(g: &Game, source: Uid, effect: CorpEffect, out: &mut Vec<Action>) {
    match effect {
        SpendDividend(_) | ConfirmFreeInstall => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        ResolveDividend(benefit) => {
            out.extend(picks(g, benefit));
            if benefit == FindOperation {
                out.push(Action::Answer(false));
            }
        }
        FreeInstall => {
            if let Some(p) = g.piece(source) {
                // Waive the price before testing affordability. A free
                // outer install is legal even if the Corp has no credits.
                out.extend(
                    g.install_destinations(p)
                        .map(|(server, _)| Action::Install {
                            uid: p.uid,
                            server: Some(server.into_owned()),
                            cost: 0,
                        }),
                );
            }
        }
        _ => {}
    }
}

fn add_to_hand(g: &mut Game, source: Uid) -> Result<()> {
    let mut found = g.take(source)?;
    found.faceup = false;
    g.rotate(&mut found);
    g.corp.hand.push(found);
    Ok(())
}

fn resolve(g: &mut Game, source: Uid, benefit: Dividend, answer: Option<Action>) -> Result<()> {
    if answer.is_none() && picks(g, benefit).next().is_some() {
        return g.ask(Corp, Corp, source, Effect::Corp(ResolveDividend(benefit)));
    }
    // Both searches shuffle even when no card is found. The selected
    // physical copy is then revealed from the shuffled pile.
    if matches!(benefit, FindCard | FindOperation) {
        g.shuffle(Corp);
    }
    let Some(Action::Select(uid)) = answer else {
        return Ok(());
    };
    match benefit {
        InstallFromArchives => g.ask(Corp, Corp, uid, Effect::Corp(FreeInstall)),
        Advance(count) => {
            g.place_advancement(uid, i16::from(count))?;
            g.prevent_score(source, uid);
            Ok(())
        }
        FindOperation => {
            let operation = g.take(uid)?;
            g.reveal_by_corp(operation.id);
            g.corp.deck.insert(0, operation);
            Ok(())
        }
        FindCard => {
            let p = g.piece(uid).ok_or("Missing revealed card")?;
            let (print, can_install) = (p.id, installable(g, p));
            g.reveal_by_corp(print);
            if can_install {
                g.ask(Corp, Corp, uid, Effect::Corp(ConfirmFreeInstall))
            } else {
                add_to_hand(g, uid)
            }
        }
    }
}

pub(super) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: CorpEffect,
) -> Result<()> {
    match (effect, answer) {
        (SpendDividend(_), None) => {
            // Paying the counter is legal independently of a later target.
            // In particular do not signal what is facedown in Archives.
            if g.corp
                .scored
                .iter()
                .any(|p| p.uid == source && p.agenda > 0)
            {
                g.ask(Corp, Corp, source, Effect::Corp(effect))?;
            }
        }
        (SpendDividend(benefit), Some(Action::Answer(true))) => {
            g.spend_agenda(source, 1)?;
            resolve(g, source, benefit, None)?;
        }
        (SpendDividend(_), Some(Action::Answer(false))) => {}
        (ResolveDividend(benefit), answer) => resolve(g, source, benefit, answer)?,
        (ConfirmFreeInstall, Some(Action::Answer(true))) => {
            g.ask(Corp, Corp, source, Effect::Corp(FreeInstall))?
        }
        (ConfirmFreeInstall, Some(Action::Answer(false))) => add_to_hand(g, source)?,
        (
            FreeInstall,
            Some(Action::Install {
                uid,
                server: Some(server),
                cost: 0,
            }),
        ) if uid == source => {
            g.install_corp(uid, server, 0)?;
        }
        _ => return Err("Invalid dividend decision"),
    }
    Ok(())
}
