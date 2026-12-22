//! Dividends are earned only by scoring, and can be spent at most once
//! per agenda at the end of each Corp turn. Queueing the next turn after
//! the benefit lets installs use the regular replacement and host rules.
use crate::{Action, Effect, Game, Kind, Piece, Result, Side::Corp, Uid, definition};
use trace7_cards::{
    CorpEffect::{self, *},
    Dividend::{self, *},
    Modifier,
};

pub(crate) fn load(p: &mut Piece) {
    let Some(rate) = definition(p.id).and_then(|d| {
        d.modifiers.iter().find_map(|m| match m {
            Modifier::AgendaPerExcess(n) => Some(*n),
            _ => None,
        })
    }) else {
        return;
    };
    let excess = (p.advancement - p.id.card().advancement.unwrap_or_default()).max(0);
    p.agenda = rate * excess;
}

fn installable(p: &Piece) -> bool {
    matches!(
        p.id.card().kind,
        Kind::Agenda | Kind::Asset | Kind::Ice | Kind::Upgrade
    )
}

fn eligible(g: &Game, benefit: Dividend) -> bool {
    // A facedown discard could be installable. Never distinguish its
    // actual type with a Smart timing stop or an automatic pass.
    g.manual_windows[Corp as usize]
        || match benefit {
            InstallFromArchives => g.corp.discard.iter().any(|p| !p.faceup || installable(p)),
            Advance(_) => g
                .servers
                .iter()
                .any(|s| !s.root.is_empty() || !s.ice.is_empty()),
            FindOperation | FindCard => true,
        }
}

fn picks(g: &Game, benefit: Dividend) -> impl Iterator<Item = Action> {
    let pile: &[Piece] = match benefit {
        InstallFromArchives => &g.corp.discard,
        FindCard | FindOperation => &g.corp.deck,
        Advance(_) => &[],
    };
    pile.iter()
        .filter(move |p| match benefit {
            InstallFromArchives => installable(p),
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
                let start = out.len();
                g.install_options(p, out);
                for a in &mut out[start..] {
                    if let Action::Install { cost, .. } = a {
                        *cost = 0;
                    }
                }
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
    // Smart timing skips the forced target only. The destination remains a
    // normal install choice, including replacement and ice cost previews.
    if benefit == InstallFromArchives && answer.is_none() && !g.manual_windows[Corp as usize] {
        let only = {
            let mut choices = picks(g, benefit);
            match (choices.next(), choices.next()) {
                (Some(Action::Select(uid)), None) => Some(uid),
                _ => None,
            }
        };
        if let Some(uid) = only {
            return g.ask(Corp, Corp, uid, Effect::Corp(FreeInstall));
        }
    }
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
            // The only advancement benefit resolves in the discard phase.
            // Scoring has already closed for this turn.
            let target = g.piece_mut(uid).ok_or("Missing installed card")?;
            target.advancement += i16::from(count);
            Ok(())
        }
        FindOperation => {
            let operation = g.take(uid)?;
            g.revealed.push(operation.id);
            g.corp.deck.insert(0, operation);
            Ok(())
        }
        FindCard => {
            let p = g.piece(uid).ok_or("Missing revealed card")?;
            let (print, can_install) = (p.id, installable(p));
            g.revealed.push(print);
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
        (SpendDividend(benefit), None) => {
            if eligible(g, benefit)
                && g.corp
                    .scored
                    .iter()
                    .any(|p| p.uid == source && p.agenda > 0)
            {
                g.ask(Corp, Corp, source, Effect::Corp(effect))?;
            }
        }
        (SpendDividend(benefit), Some(Action::Answer(true))) => {
            let p = g
                .corp
                .scored
                .iter_mut()
                .find(|p| p.uid == source && p.agenda > 0)
                .ok_or("Missing agenda counter")?;
            p.agenda -= 1;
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
