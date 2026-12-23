//! Corp instructions that manipulate R&D or defer to the standard install
//! pipeline. Looking at cards is not a public reveal. Only the acting
//! side gets the selection menu, and the chosen order survives a save.
use super::{Action, Effect, Game, Kind, Piece, Result, Uid, definition};
use crate::{Side::Corp, cards};
pub(crate) mod install;
pub(crate) mod modes;
use cards::{
    CorpEffect,
    Orders::{self, *},
    Origin::{self, *},
    orders::{Amount, Budget, Reordered, Rule},
};
pub(super) use install::install_at;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Mode(u8),
    Done,
    Amount(i16),
    Predict(Kind),
    Type(Kind),
    Revealed(Uid),
    Server(cards::Central),
    Gain(i16),
    Different,
    Decline,
    MoveTo(String),
    Restrict(cards::Class),
    SearchPile(Option<Origin>),
    HandOrBottom(bool),
    Shuffle,
}

pub(crate) fn central_face(server: cards::Central) -> u8 {
    match server {
        cards::Central::Hq => 1,
        cards::Central::Rd => 2,
        cards::Central::Archives => 3,
    }
}

pub(crate) fn local_roots(
    g: &Game,
    source: Uid,
    advanceable: bool,
) -> impl Iterator<Item = &Piece> {
    site(g, source)
        .into_iter()
        .flat_map(|s| &s.root)
        .filter(move |p| p.uid != source && (!advanceable || g.advanceable(p)))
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

fn other_roots<'a>(g: &'a Game, p: &'a Piece) -> impl Iterator<Item = &'a crate::Server> {
    g.servers.iter().filter(move |site| {
        crate::corp::install::fits(p, &site.id)
            && site.root.iter().all(|other| {
                p.uid != other.uid
                    && !crate::corp::Replacement::required(p.id.card(), other.id.card())
            })
    })
}

pub(crate) fn movable_upgrades(g: &Game) -> impl Iterator<Item = &Piece> {
    installed(g).filter(|p| {
        p.rezzed && p.id.card().kind == Kind::Upgrade && other_roots(g, p).next().is_some()
    })
}

fn printed(g: &Game, source: Uid) -> Option<&'static Rule> {
    definition(g.piece(source)?.id)?.order_rule
}

pub(crate) fn amount(g: &Game, source: Uid) -> Option<(&'static Amount, Budget)> {
    let printed = definition(g.piece(source)?.id)?.amount?;
    let rate = definition(g.piece(source)?.id)?
        .modifiers
        .iter()
        .find_map(|m| match m {
            trace7_cards::Modifier::RunTollPerPower { credits, .. } => Some(*credits),
            _ => None,
        })
        .unwrap_or(0);
    let budget = Budget {
        power: g.piece(source)?.power,
        run_fee: if rate == 0 {
            0
        } else {
            site(g, source).map_or(0, |s| crate::run::fees::quote(g, s).credits)
        },
        run_fee_per_power: rate,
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

pub(super) fn options(g: &Game, source: Uid, order: Orders, out: &mut Vec<Action>) {
    use Action::{Answer, CorpChoice, Select};
    match order {
        Modes(progress) => modes::options(g, source, progress, out),
        ShuffleOneFromHq => out.extend(g.corp.hand.iter().map(|p| Select(p.uid))),
        InstallFrom(origin) | InstallSeveral { origin, .. } => {
            install::options(g, source, origin, out);
            if origin == Search {
                out.push(CorpChoice(Choice::Shuffle));
            }
        }
        DestinationFor { source: by } => install::destinations(g, by, source, out),
        AdvanceForTag { .. } => out.extend([Answer(true), Answer(false)]),
        KeepHidden => out.extend(g.corp.hand.iter().map(|p| Select(p.uid))),
        DivideDiscount { total, full } => {
            let preferred = total.min(full);
            let minimum = (full - g.corp.credits).max(0);
            out.push(CorpChoice(Choice::Amount(preferred)));
            out.extend(
                (minimum..=total)
                    .filter(|n| *n != preferred)
                    .map(|n| CorpChoice(Choice::Amount(n))),
            );
        }
        AddAgenda(source) => {
            use cards::orders::AgendaSource;
            let (pile, limit, hidden) = match source {
                AgendaSource::Hand { max_points } => (&g.corp.hand, max_points, false),
                AgendaSource::FacedownArchives { unchanged } => {
                    if unchanged && g.added_archives {
                        return;
                    }
                    (&g.corp.discard, i16::MAX, true)
                }
            };
            out.extend(
                pile.iter()
                    .filter(|p| {
                        (!hidden || !p.faceup)
                            && p.id.card().kind == Kind::Agenda
                            && p.id.card().points.unwrap_or(0) <= limit
                    })
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
        PlaceCounters(_, max) => {
            out.extend((0..=i16::from(max)).map(|n| CorpChoice(Choice::Amount(n))));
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
        BlockBreaks => {
            if let Some(Rule::BreakRestriction(classes)) = printed(g, source) {
                out.extend(
                    classes
                        .iter()
                        .copied()
                        .map(|class| CorpChoice(Choice::Restrict(class))),
                );
            }
        }
        ChooseUpgrade => out.extend(movable_upgrades(g).map(|p| Select(p.uid))),
        Move { .. } | MoveUpgrade => {
            if let Some(p) = site(g, source).and_then(|_| g.piece(source)) {
                out.extend(other_roots(g, p).map(|s| CorpChoice(Choice::MoveTo(s.id.clone()))));
                if matches!(order, Move { optional: true }) {
                    out.push(Answer(false));
                }
            }
        }
        ChooseCentral => out.extend(
            [Some(Hand), Some(Deck), Some(Archives), None]
                .into_iter()
                .map(|zone| CorpChoice(Choice::SearchPile(zone))),
        ),
        RevealAgenda(zone) => {
            let pile = match zone {
                Hand => &g.corp.hand,
                Deck => &g.corp.deck,
                Archives => &g.corp.discard,
                _ => return,
            };
            let mut cards: Vec<_> = pile
                .iter()
                .filter(|p| p.id.card().kind == Kind::Agenda)
                .collect();
            if zone != Hand {
                cards.sort_by_key(|p| p.id.name());
            }
            out.extend(cards.into_iter().map(|p| Select(p.uid)));
            if zone == Deck {
                out.push(Answer(false));
            }
        }
        PlaceRevealed => {
            out.extend([false, true].map(|bottom| CorpChoice(Choice::HandOrBottom(bottom))))
        }
        AdvanceLocal => {
            use trace7_cards::orders::LocalCards::*;
            let Some(Rule::AdvanceLocal { targets, .. }) = printed(g, source) else {
                return;
            };
            match targets {
                IceAndRoot => {
                    if let Some(s) = site(g, source) {
                        out.extend(s.ice.iter().chain(&s.root).map(|p| Select(p.uid)));
                    }
                }
                OtherRoot | AdvanceableRoot => out.extend(
                    local_roots(g, source, matches!(targets, AdvanceableRoot))
                        .map(|p| Select(p.uid)),
                ),
            }
        }
        ReturnResource => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == Kind::Resource)
                .map(|p| Select(p.uid)),
        ),
        DistinctReward { credits, .. } => {
            out.push(CorpChoice(Choice::Gain(credits)));
            let resumed = g.prompt.as_ref().map_or(g.phase, |d| d.resume);
            if !matches!(resumed, crate::Phase::End | crate::Phase::Discard) {
                out.push(CorpChoice(Choice::Different));
            }
            if g.pool_version >= 6 {
                out.push(CorpChoice(Choice::Decline));
            }
        }
        SecretCentral => {
            use cards::Central::*;
            out.extend([Hq, Rd, Archives].map(|id| CorpChoice(Choice::Server(id))));
        }
        TrashRevealedType => {
            if let Some(&(_, kind)) = g
                .run
                .as_ref()
                .and_then(|r| r.card_types.iter().find(|(uid, _)| *uid == source))
            {
                out.extend(
                    g.runner
                        .hand
                        .iter()
                        .filter(|p| p.id.card().kind == kind)
                        .map(|p| CorpChoice(Choice::Revealed(p.uid))),
                );
                if !out.is_empty() {
                    out.push(Answer(false));
                }
            }
        }
        ChooseCardType => {
            use Kind::*;
            let kinds: &[Kind] = if g.pool_version < 6 {
                &[Event, Program, Hardware, Resource]
            } else {
                &[
                    Event, Hardware, Program, Resource, Agenda, Asset, Ice, Operation, Upgrade,
                    Identity,
                ]
            };
            out.extend(kinds.iter().map(|&k| CorpChoice(Choice::Type(k))));
        }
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
            && !matches!(e, InstallFrom(Top(_) | Deck | Search)))
    {
        return Ok(());
    }
    g.ask(Corp, Corp, source, rule(e))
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
        (Modes(progress), None) => return modes::offer(g, source, progress),
        (Modes(progress), Some(CorpChoice(Choice::Mode(index)))) => {
            return modes::select(g, source, progress, index);
        }
        (Modes(progress), Some(CorpChoice(Choice::Done)))
            if modes::optional(g, source, progress) =>
        {
            return Ok(());
        }
        (ShuffleOneFromHq, Some(Select(uid))) => {
            let mut card = g.take(uid)?;
            card.faceup = false;
            g.rotate(&mut card);
            g.corp.deck.push(card);
            g.shuffle(Corp);
        }
        (BlockBreaks, Some(CorpChoice(Choice::Restrict(class)))) => {
            if !g.blocked_breaks.contains(&class) {
                g.blocked_breaks.push(class);
            }
        }
        (InstallFrom(Deck), Some(Answer(false))) => g.shuffle(Corp),
        (InstallFrom(Search), Some(CorpChoice(Choice::Shuffle))) => g.shuffle(Corp),
        (DivideDiscount { .. }, Some(CorpChoice(Choice::Amount(chosen)))) => {
            return g.finish_discounted_install(chosen);
        }
        (DiscountedRez(amount), None) => return install::rez(g, source, amount, None),
        (ConfirmAdditionalRez(amount), Some(Answer(yes))) => {
            return install::rez(g, source, amount, Some(yes));
        }
        (AfterInstall { target }, None) => return install::after(g, source, target),
        (InstallFrom(origin), Some(Select(uid))) => return install::choose(g, source, uid, origin),
        (InstallSeveral { origin, left }, Some(Select(uid))) => {
            if left > 1 {
                g.effects(
                    Corp,
                    source,
                    &[rule(InstallSeveral {
                        origin,
                        left: left - 1,
                    })],
                )?;
            }
            return install::choose(g, source, uid, origin);
        }
        (OfferRez, Some(Answer(true))) => {
            let id = g.piece(source).ok_or(missing)?.id;
            if g.rez_minimum(id, 0).is_ok() {
                g.begin_rez(source, 0)?;
            }
        }
        (AdvanceForTag { target }, Some(Answer(true))) => {
            if g.runner.tags == 0 {
                return Err("No tag to remove");
            }
            g.remove_tags_by(Corp, 1)?;
            g.piece_mut(target).ok_or(missing)?.advancement += 1;
        }
        (KeepHidden, Some(Select(uid))) => {
            g.revealed
                .extend(g.corp.hand.iter().filter(|p| p.uid != uid).map(|p| p.id));
        }
        (
            DestinationFor { source: by },
            Some(Action::Install {
                uid,
                server: Some(server),
                ..
            }),
        ) => return install_at(g, by, uid, server),
        (AdvanceLocal, Some(Select(uid))) => {
            let Some(Rule::AdvanceLocal {
                cost,
                counters,
                trash,
                ..
            }) = printed(g, source)
            else {
                return Err("Missing advancement terms");
            };
            let amount = counters(g.installed_hq);
            g.pay(Corp, *cost)?;
            if *trash {
                g.queue.push(crate::effects::Task::AdvanceInstalled {
                    uid,
                    counters: amount,
                });
                crate::run::before_paid_trash(g, source);
                g.trash_by(Corp, source)?;
            } else {
                g.piece_mut(source).ok_or(missing)?.used = Some(g.serial);
                g.piece_mut(uid).ok_or(missing)?.advancement += amount;
            }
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
        (AddAgenda(source), Some(Select(uid))) => {
            // This is not scoring. The card enters face up, without its
            // printed on-score effect, but its ongoing text is active.
            let from_archives =
                matches!(source, cards::orders::AgendaSource::FacedownArchives { .. });
            let mut agenda = g.take(uid)?;
            agenda.faceup = true;
            g.enter_score_area(agenda, Corp, from_archives)?;
            if g.corp.points >= g.goal_for(Corp) {
                g.win(Corp, "points");
            }
        }
        (PlaceCounters(counter, max), Some(CorpChoice(Choice::Amount(n))))
            if (0..=i16::from(max)).contains(&n) =>
        {
            match counter {
                cards::orders::Counter::Power => g.add_power(source, n)?,
                cards::orders::Counter::Advancement => {
                    g.piece_mut(source).ok_or(missing)?.advancement += n
                }
            }
        }
        (ChooseAmount, None) => {
            return choose_amount(g, source);
        }
        (ChooseAmount, Some(CorpChoice(Choice::Amount(n)))) => {
            return commit_amount(g, source, n);
        }
        (Recover(_), Some(Select(uid))) => return install::choose(g, source, uid, Score),
        (ReturnResource, Some(Select(uid))) => {
            let mut p = g.detach(uid)?;
            p.faceup = false;
            g.rotate(&mut p);
            g.runner.deck.insert(0, p);
        }
        (ChooseUpgrade, Some(Select(uid))) => return ask(g, uid, MoveUpgrade),
        (ChooseCentral, Some(CorpChoice(Choice::SearchPile(zone)))) => {
            if let Some(zone) = zone {
                return ask(g, source, RevealAgenda(zone));
            }
        }
        (RevealAgenda(zone), Some(Select(uid))) => {
            if zone == Deck {
                g.shuffle(Corp);
            }
            let id = g.piece(uid).ok_or(missing)?.id;
            g.revealed.push(id);
            return ask(g, uid, PlaceRevealed);
        }
        (RevealAgenda(Deck), Some(Answer(false))) => g.shuffle(Corp),
        (PlaceRevealed, Some(CorpChoice(Choice::HandOrBottom(bottom)))) => {
            let mut p = g.take(source)?;
            g.rotate(&mut p);
            p.faceup = false;
            if bottom {
                g.corp.deck.push(p);
            } else {
                g.corp.hand.push(p);
            }
        }
        (Move { .. } | MoveUpgrade, Some(CorpChoice(Choice::MoveTo(destination)))) => {
            let p = g.take(source)?;
            g.server_mut(&destination).ok_or(missing)?.root.push(p);
            g.trigger(source, crate::Event::UpgradeMoved)?;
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
        (DistinctReward { credits, .. }, Some(CorpChoice(Choice::Gain(_)))) => {
            g.card_gain(source, Corp, credits)?;
        }
        (DistinctReward { .. }, Some(CorpChoice(Choice::Decline))) => {}
        (DistinctReward { credits, .. }, Some(CorpChoice(Choice::Different))) => {
            g.gain_clicks(Corp, 1)?;
            g.side = Corp;
            g.phase = crate::Phase::Action;
            g.combined = true;
            g.different_action = true;
            if g.actions().is_empty() {
                g.corp.clicks -= 1;
                g.different_action = false;
                g.card_gain(source, Corp, credits)?;
                g.after_action()?;
            }
        }
        (SecretCentral, Some(CorpChoice(Choice::Server(id)))) => g.secret_server = Some(id),
        (RevealCentral, None) => {
            let server = g.secret_server.take().unwrap_or(cards::Central::Hq);
            g.corp.identity.face = central_face(server);
            if g.run.as_ref().is_some_and(|r| r.server == server.id()) && !g.corp.deck.is_empty() {
                return ask(g, source, TrashTopToRecover);
            }
        }
        (TrashTopToRecover, Some(Answer(true))) => {
            let uid = g.corp.deck.first().ok_or("Missing R&D card")?.uid;
            g.enqueue(
                Corp,
                source,
                Some(crate::Event::SuccessfulCentral),
                &[Effect::Corp(CorpEffect::ToHq(
                    cards::orders::Search::Recover,
                ))],
            );
            g.trash_installed(None, uid)?;
        }
        (TrashRevealedType, None) => {
            // Reveal the grip even if the declared type is absent. The menu
            // identifies prints rather than disclosing private hand handles.
            g.revealed.extend(g.runner.hand.iter().map(|p| p.id));
            return ask(g, source, order);
        }
        (TrashRevealedType, Some(CorpChoice(Choice::Revealed(uid)))) => g.trash(uid)?,
        (ChooseCardType, Some(CorpChoice(Choice::Type(kind)))) => {
            let r = g.run.as_mut().ok_or("Missing encounter")?;
            r.card_types.retain(|&(uid, _)| uid != source);
            r.card_types.push((source, kind));
        }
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
