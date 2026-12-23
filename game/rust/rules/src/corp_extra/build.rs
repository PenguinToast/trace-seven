//! Repeated installs use the regular installation transaction. Eligibility
//! is recomputed after each placement and any resulting rez or trash.
use super::{Action, Corp, CorpEffect, Effect, Game, Piece, Result, Uid, orders::install};
use trace7_cards::{
    Origin,
    orders::Build::{self, *},
};

fn targets(g: &Game, source: Uid, rule: Build) -> impl Iterator<Item = &Piece> {
    let spec = install::terms(g, source);
    let pile = if matches!(rule, Protect { .. }) {
        &g.corp.hand
    } else {
        &g.corp.deck
    };
    pile.iter().filter(move |p| {
        (match rule {
            Protect { left, .. } => left > 0,
            Top(row) => row.contains(&Some(p.uid)),
            Search(price) => p.id.card().cost == Some(price),
            _ => false,
        }) && install::eligible(g, spec, p)
    })
}

pub(super) fn options(g: &Game, source: Uid, rule: Build, out: &mut Vec<Action>) {
    if matches!(rule, OfferTop(_) | OfferSearch(_)) {
        out.push(Action::Answer(true));
    } else if matches!(rule, Search(_) | Top(_)) {
        super::select_by_print(targets(g, source, rule), out);
    } else {
        out.extend(targets(g, source, rule).map(|p| Action::Select(p.uid)));
    }
    out.push(Action::Answer(false));
}

fn effect(rule: Build) -> Effect {
    Effect::Corp(CorpEffect::Build(rule))
}

pub(super) fn resolve(
    g: &mut Game,
    source: Uid,
    rule: Build,
    answer: Option<Action>,
) -> Result<()> {
    if answer.is_none() {
        if matches!(rule, OfferSearch(_)) && g.corp.identity.used == Some(g.serial) {
            return Ok(());
        }
        if matches!(rule, OfferTop(_) | OfferSearch(_)) || targets(g, source, rule).next().is_some()
        {
            return g.ask(Corp, Corp, source, effect(rule));
        }
    }
    match (rule, answer) {
        (OfferTop(n), Some(Action::Answer(true))) => {
            let top = std::array::from_fn(|i| {
                if i < usize::from(n) {
                    g.corp.deck.get(i).map(|p| p.uid)
                } else {
                    None
                }
            });
            resolve(g, source, Top(top), None)
        }
        (OfferSearch(cost), Some(Action::Answer(true))) => {
            g.corp.identity.used = Some(g.serial);
            resolve(g, source, Search(cost), None)
        }
        (Search(_), Some(Action::Select(uid))) => {
            // Remove the selected copy before shuffling, even if a later
            // additional rez cost forces the card to stay unrezzed.
            install::choose(g, source, uid, Origin::Search)
        }
        (Search(_), _) => {
            g.shuffle(Corp);
            Ok(())
        }
        (Protect { left, refill }, Some(Action::Select(uid))) => {
            g.effects(
                Corp,
                source,
                &[effect(Protect {
                    left: left - 1,
                    refill,
                })],
            )?;
            install::choose(g, source, uid, Origin::Hand)
        }
        (Protect { refill, .. }, _) => {
            g.draw(Corp, usize::from(refill).saturating_sub(g.corp.hand.len()))
        }
        (Top(mut row), Some(Action::Select(uid))) => {
            for slot in &mut row {
                if *slot == Some(uid) {
                    *slot = None;
                }
            }
            g.effects(Corp, source, &[effect(Top(row))])?;
            install::choose(g, source, uid, Origin::Top(3))
        }
        (Top(row), _) => {
            for uid in row.into_iter().flatten() {
                if g.corp.deck.iter().any(|p| p.uid == uid) {
                    g.trash_installed(Some(Corp), uid)?;
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
