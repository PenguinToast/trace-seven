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

fn picks(g: &Game, benefit: Dividend) -> impl Iterator<Item = &Piece> {
    let pile: &[Piece] = match benefit {
        InstallFromArchives => &g.corp.discard,
        FindCard | FindOperation => &g.corp.deck,
        Advance(_) => &[],
    };
    let installed = matches!(benefit, Advance(_)).then(|| g.installed_targets());
    pile.iter()
        .filter(move |p| match benefit {
            InstallFromArchives => installable(g, p),
            FindOperation => p.id.card().kind == Kind::Operation,
            _ => true,
        })
        .chain(installed.into_iter().flatten())
}

pub(super) fn options(g: &Game, source: Uid, effect: CorpEffect, out: &mut Vec<Action>) {
    match effect {
        SpendDividend(_) | ConfirmFreeInstall => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        ResolveDividend(benefit) => {
            let candidates = picks(g, benefit);
            match benefit {
                FindCard | FindOperation => super::select_by_print(candidates, out),
                Advance(_) | InstallFromArchives => {
                    out.extend(candidates.map(|p| Action::Select(p.uid)));
                }
            }
            if benefit == FindOperation {
                out.push(Action::Answer(false));
            }
        }
        FreeInstall | FreeRevealedInstall => {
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

fn resolve(g: &mut Game, source: Uid, benefit: Dividend, answer: Option<Action>) -> Result<()> {
    if answer.is_none() && picks(g, benefit).next().is_some() {
        return g.ask(Corp, Corp, source, Effect::Corp(ResolveDividend(benefit)));
    }
    // Both searches shuffle even when no card is found. The selected
    // physical copy is then revealed from the shuffled pile.
    let Some(Action::Select(uid)) = answer else {
        if matches!(benefit, FindCard | FindOperation) {
            g.shuffle(Corp);
        }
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
            let operation = g.shuffle_then_take(Corp, uid)?;
            g.reveal_by_corp(operation.id);
            g.corp.deck.insert(0, operation);
            Ok(())
        }
        FindCard => {
            g.shuffle(Corp);
            g.reveal_for_destination(uid)?;
            if g.piece(uid).is_some_and(|p| installable(g, p)) {
                g.ask(Corp, Corp, uid, Effect::Corp(ConfirmFreeInstall))
            } else {
                g.accept_revealed_to_hq(uid)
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
            g.ask(Corp, Corp, source, Effect::Corp(FreeRevealedInstall))?
        }
        (ConfirmFreeInstall, Some(Action::Answer(false))) => g.accept_revealed_to_hq(source)?,
        (
            FreeInstall | FreeRevealedInstall,
            Some(Action::Install {
                uid,
                server: Some(server),
                cost: 0,
            }),
        ) if uid == source => {
            // The effect determines disclosure. The pile only validates
            // that the selected copy is still where the effect left it.
            match (effect, g.location_before_move(uid)) {
                (FreeRevealedInstall, crate::Location::Deck) => {
                    g.install_revealed(uid, server, 0)?
                }
                (FreeInstall, crate::Location::Discard) => g.install_corp(uid, server, 0)?,
                _ => return Err("Invalid dividend source"),
            }
        }
        _ => return Err("Invalid dividend decision"),
    }
    Ok(())
}
