//! Corp instructions that manipulate R&D or defer to the standard install
//! pipeline. Looking at cards is not a public reveal. Only the acting
//! side gets the selection menu, and the chosen order survives a save.
use super::{Action, Effect, Game, Kind, Piece, Result, Uid, definition};
use crate::{Side::Corp, cards, corp::install::fits};
use cards::{
    CorpEffect,
    Orders::{self, *},
    Origin::{self, *},
    orders::{Amount, Benefit, Budget, Installed, Reordered, Rule},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Amount(i16),
    Predict(Kind),
    MoveTo(String),
}

fn site(g: &Game, source: Uid) -> Option<&crate::Server> {
    g.servers
        .iter()
        .find(|s| s.root.iter().any(|q| q.uid == source))
}
fn installed(g: &Game) -> impl Iterator<Item = &Piece> {
    g.servers.iter().flat_map(|s| s.root.iter().chain(&s.ice))
}

/// Paid agenda abilities can place counters on either player's installed
/// cards. Check exactly the same pool for both the offer and the action.
pub(crate) fn placement_targets(
    g: &Game,
    target: trace7_cards::orders::Placement,
) -> impl Iterator<Item = &Piece> {
    use trace7_cards::orders::Placement::*;
    installed(g).chain(&g.rig).filter(move |p| match target {
        Installed => true,
        Advanceable => g.advanceable(p),
        AdvanceableIce => p.id.card().kind == crate::Kind::Ice && g.advanceable(p),
        PreviouslyInstalled => p.installed != g.serial && g.advanceable(p),
    })
}

fn printed(g: &Game, source: Uid) -> Option<&'static Rule> {
    definition(g.piece(source)?.id)?.order_rule
}

pub(crate) fn amount(g: &Game, source: Uid) -> Option<(&'static Amount, Budget)> {
    let printed = definition(g.piece(source)?.id)?.amount?;
    let budget = Budget {
        credits: g.corp.credits,
        bad_pub: i16::from(g.bad_pub),
        tags: g.runner.tags.into(),
        runner_credits: g.runner.credits,
    };
    Some((printed, budget))
}

pub(crate) fn choose_amount(g: &mut Game, source: Uid) -> Result<()> {
    let (printed, budget) = amount(g, source).ok_or("Missing amount instruction")?;
    if !printed.confirm_zero && (printed.limit)(budget) == 0 {
        return commit_amount(g, source, 0);
    }
    g.ask(Corp, Corp, source, rule(ChooseAmount))
}

fn commit_amount(g: &mut Game, source: Uid, n: i16) -> Result<()> {
    let (printed, budget) = amount(g, source).ok_or("Missing amount instruction")?;
    if !(0..=(printed.limit)(budget)).contains(&n) {
        return Err("Invalid amount");
    }
    let quote = (printed.quote)(budget, n);
    let tags = g
        .runner
        .tags
        .checked_sub(quote.remove_tags)
        .ok_or("Missing tag")?;
    if let Some(price) = quote.pay {
        g.pay(Corp, price)?;
    }
    g.runner.tags = tags;
    if printed.play_cost {
        if !g.corp.hand.iter().any(|p| p.uid == source) {
            return Err("Missing operation in HQ");
        }
        let card = g.take(source)?;
        g.play_card(card)?;
    }
    g.effects(Corp, source, &quote.then)
}

fn install_options(g: &Game, origin: Origin, out: &mut Vec<Action>) {
    let pick = |p: &Piece| {
        if fits(p, "new") {
            Some(Action::Select(p.uid))
        } else {
            None
        }
    };
    match origin {
        Hand => out.extend(g.corp.hand.iter().filter_map(pick)),
        HandOrArchives => out.extend(g.corp.hand.iter().chain(&g.corp.discard).filter_map(pick)),
        Top(n) => out.extend(g.corp.deck.iter().take(n.into()).filter_map(pick)),
        Score => return,
    }
    out.push(Action::Answer(false));
}

pub(super) fn options(g: &Game, source: Uid, order: Orders, out: &mut Vec<Action>) {
    use Action::{Answer, CorpChoice, Select};
    match order {
        InstallFrom(origin) => install_options(g, origin, out),
        DestinationFor { source: by } => {
            let free = matches!(printed(g, by), Some(Rule::Install { free: true, .. }));
            if let Some(p) = g.piece(source) {
                out.extend(
                    g.install_destinations(p)
                        .map(|(server, cost)| Action::Install {
                            uid: p.uid,
                            server: Some(server.to_owned()),
                            cost: if free { 0 } else { cost },
                        }),
                );
            }
        }
        ChooseAmount => {
            if let Some((printed, budget)) = amount(g, source) {
                out.extend((0..=(printed.limit)(budget)).map(|n| CorpChoice(Choice::Amount(n))));
            }
        }
        Recover(n) => out.extend(
            g.runner
                .scored
                .iter()
                .filter(|p| p.id.card().points == Some(n))
                .map(|p| Select(p.uid)),
        ),
        PlaceOn { target, .. } => out.extend(placement_targets(g, target).map(|p| Select(p.uid))),
        Place(_) | Distribute(_) => out.extend(
            installed(g)
                .filter(|p| matches!(order, Place(_)) || g.advanceable(p))
                .map(|p| Select(p.uid)),
        ),
        DerezWithSource => {
            if installed(g).any(|p| p.uid == source && p.rezzed) {
                out.extend(
                    installed(g)
                        .filter(|p| p.rezzed && p.uid != source)
                        .map(|p| Select(p.uid)),
                );
                out.push(Answer(false));
            }
        }
        Move => {
            if site(g, source).is_some() {
                out.extend(
                    g.servers
                        .iter()
                        .filter(|s| s.root.iter().all(|p| p.uid != source))
                        .map(|s| CorpChoice(Choice::MoveTo(s.id.clone()))),
                );
                out.push(Answer(false));
            }
        }
        AdvanceLocal => {
            if let Some(s) = site(g, source) {
                out.extend(s.ice.iter().chain(&s.root).map(|p| Select(p.uid)));
            }
        }
        ReturnResource => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == Kind::Resource)
                .map(|p| Select(p.uid)),
        ),
        Predict(_) => {
            if !g.corp.deck.is_empty()
                && let Some(Rule::Prediction { kinds, .. }) = printed(g, source)
            {
                out.extend(kinds.iter().map(|&k| CorpChoice(Choice::Predict(k))));
                out.push(Answer(false));
            }
        }
        Arrange(n) => out.extend(
            g.corp
                .deck
                .iter()
                .take(n.into())
                .filter(|p| !g.selected.contains(&p.uid))
                .map(|p| Select(p.uid)),
        ),
        _ => out.extend([Answer(true), Answer(false)]),
    }
}

fn rule(e: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(e))
}
fn ask(g: &mut Game, source: Uid, e: Orders) -> Result<()> {
    let mut choices = Vec::new();
    options(g, source, e, &mut choices);
    if choices.is_empty()
        || (choices == [Action::Answer(false)]
            && !g.manual_windows[Corp as usize]
            && !matches!(e, InstallFrom(Top(_))))
    {
        return Ok(());
    }
    g.ask(Corp, Corp, source, rule(e))
}

fn install(g: &mut Game, source: Uid, uid: Uid, origin: Origin) -> Result<()> {
    if origin == Score {
        let p = g.take_scored(crate::Side::Runner, uid)?;
        g.corp.resolving.push(p);
    }
    ask(g, uid, DestinationFor { source })
}

/// Use the same legal destination and deferred benefits whether the
/// player picks the server or the triggering event supplies it.
pub(super) fn install_at(g: &mut Game, source: Uid, target: Uid, server: String) -> Result<()> {
    let piece = g.piece(target).ok_or("Missing install target")?;
    let (_, mut cost) = g
        .install_destinations(piece)
        .find(|(id, _)| *id == server)
        .ok_or("Invalid install destination")?;
    if let Some(Rule::Install { free, after, .. }) = printed(g, source) {
        if *free {
            cost = 0;
        }
        if after.is_some() {
            // An installation can suspend for replacements and reactions.
            g.effects(Corp, source, &[rule(AfterInstall { target })])?;
        }
    }
    g.install_corp(target, server, cost)
}

fn after_install(g: &mut Game, source: Uid, target: Uid) -> Result<()> {
    let Some(Rule::Install { after: Some(f), .. }) = printed(g, source) else {
        return Err("Missing post-install instruction");
    };
    if !installed(g).any(|p| p.uid == target) {
        return Ok(());
    }
    let result = f(Installed {
        tags: g.runner.tags,
    });
    let serial = g.serial;
    let p = g.piece_mut(target).ok_or("Missing installed card")?;
    match result {
        Some(Benefit::PreventScore) => p.cannot_score = Some(serial),
        Some(Benefit::Advance(n)) => p.advancement += n,
        None => {}
    }
    Ok(())
}

fn after_order(g: &mut Game, source: Uid, looked: bool) -> Result<()> {
    if let Some(Rule::Reorder(f)) = printed(g, source)
        && let Some(server) = site(g, source)
        && let Some(next) = f(Reordered {
            looked,
            protected: !server.ice.is_empty(),
        })
    {
        ask(g, source, next)?;
    }
    Ok(())
}

fn arrange(g: &mut Game, source: Uid, n: u8) -> Result<()> {
    let count = usize::from(n).min(g.corp.deck.len());
    if g.selected.len() + 1 < count {
        return ask(g, source, Arrange(n));
    }
    // Bring the chosen cards to the front without disturbing the tail.
    for id in std::mem::take(&mut g.selected).into_iter().rev() {
        let p = g.take(id)?;
        g.corp.deck.insert(0, p);
    }
    after_order(g, source, true)
}

pub(super) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    order: Orders,
) -> Result<()> {
    use Action::{Answer, CorpChoice, Select};
    let missing = "Missing Corp effect target";
    match (order, answer) {
        (AfterInstall { target }, None) => return after_install(g, source, target),
        (InstallFrom(origin), Some(Select(uid))) => return install(g, source, uid, origin),
        (
            DestinationFor { source: by },
            Some(Action::Install {
                uid,
                server: Some(server),
                ..
            }),
        ) => return install_at(g, by, uid, server),
        (AdvanceLocal, Some(Select(uid))) => {
            let Some(Rule::AdvanceLocal { cost, counters, .. }) = printed(g, source) else {
                return Err("Missing advancement terms");
            };
            let amount = counters(g.installed_hq);
            g.pay(Corp, *cost)?;
            g.piece_mut(source).ok_or(missing)?.used = Some(g.serial);
            g.piece_mut(uid).ok_or(missing)?.advancement += amount;
        }
        (Place(n) | PlaceOn { count: n, .. }, Some(Select(uid))) => {
            g.piece_mut(uid).ok_or(missing)?.advancement += i16::from(n)
        }
        (Distribute(n), Some(Select(uid))) => {
            g.piece_mut(uid).ok_or(missing)?.advancement += 1;
            if n > 1 {
                return ask(g, source, Distribute(n - 1));
            }
        }
        (ChooseAmount, None) => {
            return choose_amount(g, source);
        }
        (ChooseAmount, Some(CorpChoice(Choice::Amount(n)))) => {
            return commit_amount(g, source, n);
        }
        (Recover(_), Some(Select(uid))) => return install(g, source, uid, Score),
        (ReturnResource, Some(Select(uid))) => {
            let mut p = g.detach(uid)?;
            p.faceup = false;
            g.rotate(&mut p);
            g.runner.deck.insert(0, p);
        }
        (Move, Some(CorpChoice(Choice::MoveTo(destination)))) => {
            let p = g.take(source)?;
            g.server_mut(&destination).ok_or(missing)?.root.push(p);
        }
        (DerezWithSource, Some(Select(uid))) => {
            for id in [source, uid] {
                let p = g.piece_mut(id).ok_or(missing)?;
                p.rezzed = false;
                p.faceup = false;
                p.runner_seen = true;
            }
        }
        (Look(_), None) if g.corp.deck.is_empty() => return after_order(g, source, false),
        (InstallFrom(Top(n)), None) => {
            g.corp_look
                .extend(g.corp.deck.iter().take(n.into()).map(|p| p.id));
            return ask(g, source, order);
        }
        (Look(n), Some(Answer(true))) => {
            g.corp_look
                .extend(g.corp.deck.iter().take(n.into()).map(|p| p.id));
            return arrange(g, source, n);
        }
        (Look(_), Some(Answer(false))) => return after_order(g, source, false),
        (Arrange(n), Some(Select(uid))) => {
            g.selected.push(uid);
            return arrange(g, source, n);
        }
        (DrawIfBare(_), Some(Answer(true))) => g.draw(Corp, 1)?,
        (Predict(gain), Some(CorpChoice(Choice::Predict(kind)))) => {
            let p = g.corp.deck.first().ok_or(missing)?;
            g.corp_look.push(p.id);
            if p.id.card().kind == kind {
                return ask(g, p.uid, Reveal(gain));
            }
        }
        (Reveal(gain), Some(Answer(true))) => {
            let print = g.piece(source).ok_or(missing)?.id;
            g.revealed.push(print);
            g.gain(Corp, gain)?;
        }
        (_, None) => return ask(g, source, order),
        (_, Some(Answer(false))) => {}
        _ => return Err("Invalid Corp instruction"),
    }
    Ok(())
}
