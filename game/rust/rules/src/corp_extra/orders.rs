//! Corp instructions that manipulate R&D or defer to the standard install
//! pipeline. Looking at cards is not a public reveal. Only the acting
//! side gets the selection menu, and the chosen order survives a save.
use super::{Action, Cost, Effect, Event, Game, Kind, Piece, Result, Uid, definition};
use crate::{Side::Corp, cards, corp::install::fits, effects::Task};
use cards::{
    CorpEffect,
    Orders::{self, *},
    Origin::{self, *},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Amount(i16),
    Predict(Kind),
    MoveTo(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Repeat {
    Credit,
    Draw,
    Install,
    Play,
    Advance,
    Trash,
    Purge,
    Expend,
    Ability(u64, usize),
}

// Only a deck that observes repeated actions keeps this history. Check for
// active observers when the effect resolves, after any install reactions.
pub(crate) fn record(g: &mut Game, action: &Action) {
    if g.repeats.is_none() {
        return;
    }
    let key = match action {
        Action::Credit => Repeat::Credit,
        Action::Draw => Repeat::Draw,
        Action::Install { .. } => Repeat::Install,
        Action::Play { .. } => Repeat::Play,
        Action::Advance(_) => Repeat::Advance,
        Action::Trash(_) => Repeat::Trash,
        Action::Purge => Repeat::Purge,
        Action::Ability { uid, index } => {
            let Some(p) = g.piece(*uid) else { return };
            if g.corp.hand.iter().any(|q| q.uid == *uid) {
                Repeat::Expend
            } else {
                Repeat::Ability(p.handle, *index)
            }
        }
        _ => return,
    };
    if let Some(history) = &mut g.repeats {
        history.push(key);
        if history.iter().filter(|&&k| k == key).count() == 3 {
            g.queue.push(Task::ThirdAction);
        }
    }
}

pub(crate) fn notify(g: &mut Game, event: Event) -> Result<()> {
    let ids: Vec<Uid> = g
        .servers
        .iter()
        .flat_map(|s| s.root.iter())
        .filter(|p| p.rezzed && cards::effects(p.id, event).next().is_some())
        .map(|p| p.uid)
        .collect();
    for uid in ids.into_iter().rev() {
        g.trigger(uid, event)?
    }
    Ok(())
}

pub(crate) fn abilities(g: &Game, p: &Piece, out: &mut Vec<Action>) {
    let Some(def) = definition(p.id) else { return };
    for (index, ability) in def.abilities.iter().enumerate() {
        let allowed = match ability.cost {
            Cost::Click(n) => n <= g.corp.clicks,
            Cost::ClickPower(n) => g.corp.clicks > 0 && p.power >= i16::from(n),
            Cost::ClickCredits(n) => g.corp.clicks > 0 && g.corp.credits >= n,
            _ => false,
        };
        if allowed && (!ability.once || p.used != Some(g.serial)) {
            out.push(Action::Ability { uid: p.uid, index });
        }
    }
}

fn site(g: &Game, source: Uid) -> Option<&crate::Server> {
    g.servers
        .iter()
        .find(|s| s.root.iter().any(|q| q.uid == source))
}
fn installed(g: &Game) -> impl Iterator<Item = &Piece> {
    g.servers.iter().flat_map(|s| s.root.iter().chain(&s.ice))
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
        Destination(origin) => {
            if let Some(p) = g.piece(source) {
                let start = out.len();
                g.install_options(p, out);
                if origin == HandOrArchives {
                    for a in &mut out[start..] {
                        if let Action::Install { cost, .. } = a {
                            *cost = 0;
                        }
                    }
                }
            }
        }
        PayForRecovery | RemoveTags(_) => {
            let max = if order == PayForRecovery {
                g.corp.credits.min(g.runner.tags.into())
            } else {
                g.runner.tags.into()
            };
            out.extend((0..=max).map(|n| CorpChoice(Choice::Amount(n))));
        }
        Recover(n) => out.extend(
            g.runner
                .scored
                .iter()
                .filter(|p| p.id.card().points == Some(n))
                .map(|p| Select(p.uid)),
        ),
        Place(_) | Distribute(_) => out.extend(
            installed(g)
                .filter(|p| matches!(order, Place(_)) || g.advanceable(p))
                .map(|p| Select(p.uid)),
        ),
        PairDerez => {
            if site(g, source).is_some_and(|s| {
                s.ice.is_empty() && s.root.iter().any(|p| p.uid == source && p.rezzed)
            }) {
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
        AdvanceLocal { .. } => {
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
            if !g.corp.deck.is_empty() {
                use Kind::*;
                out.extend(
                    [
                        Agenda, Asset, Ice, Operation, Upgrade, Program, Resource, Hardware, Event,
                        Identity,
                    ]
                    .map(|k| CorpChoice(Choice::Predict(k))),
                );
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

fn install(g: &mut Game, uid: Uid, origin: Origin) -> Result<()> {
    match origin {
        Hand => {
            let serial = g.serial;
            g.piece_mut(uid).ok_or("Missing card")?.cannot_score = Some(serial);
        }
        Score => {
            let i = g
                .runner
                .scored
                .iter()
                .position(|p| p.uid == uid)
                .ok_or("Missing stolen agenda")?;
            let mut p = g.runner.scored.remove(i);
            g.runner.points -= p
                .score_value
                .or(p.id.card().points)
                .ok_or("Missing agenda value")?;
            p.score_value = None;
            p.agenda = 0;
            p.advancement = 0;
            p.used = None;
            g.corp.resolving.push(p);
            g.effects(Corp, uid, &[rule(AfterRecovery)])?;
        }
        _ => {}
    }
    ask(g, uid, Destination(origin))
}

fn extra_draw(g: &mut Game, source: Uid, looked: bool) -> Result<()> {
    if site(g, source).is_some_and(|s| s.ice.is_empty()) {
        ask(g, source, DrawIfBare(looked))?;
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
    extra_draw(g, source, true)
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
        (ThreatTag(n), None) => {
            if g.corp.points.max(g.runner.points) >= n.into() {
                g.tag(1)?;
            }
        }
        (AfterRecovery, None) => {
            if g.runner.tags > 0 && installed(g).any(|p| p.uid == source) {
                g.piece_mut(source).ok_or(missing)?.advancement += 1;
            }
        }
        (InstallFrom(origin), Some(Select(uid))) => return install(g, uid, origin),
        (
            Destination(_),
            Some(Action::Install {
                uid,
                server: Some(server),
                cost,
            }),
        ) => return g.install_corp(uid, server, cost),
        (RevealAndAdvance(gain), Some(Answer(true))) => {
            let p = g.piece_mut(source).ok_or(missing)?;
            p.runner_seen = true;
            let print = p.id;
            g.revealed.push(print);
            g.effects(Corp, source, &[rule(Place(1)), Effect::Gain(gain)])?;
        }
        (AdvanceLocal { base, bonus }, Some(Select(uid))) => {
            let amount = base + if g.installed_hq { 0 } else { bonus };
            g.piece_mut(uid).ok_or(missing)?.advancement += i16::from(amount);
        }
        (Place(n), Some(Select(uid))) => {
            g.piece_mut(uid).ok_or(missing)?.advancement += i16::from(n)
        }
        (Distribute(n), Some(Select(uid))) => {
            g.piece_mut(uid).ok_or(missing)?.advancement += 1;
            if n > 1 {
                return ask(g, source, Distribute(n - 1));
            }
        }
        (ChooseTagOrTake(_), Some(Answer(true))) => g.tag(1)?,
        (ChooseTagOrTake(n), Some(Answer(false))) => return ask(g, source, RemoveTags(n)),
        (RemoveTags(n), Some(CorpChoice(Choice::Amount(count)))) => {
            let take = (n * count).min(g.runner.credits);
            g.runner.tags -= count as u8;
            g.runner.credits -= take;
            g.corp.credits += take;
        }
        (PayForRecovery, Some(CorpChoice(Choice::Amount(n)))) => {
            g.pay(Corp, n)?;
            g.runner.tags -= n as u8;
            return ask(g, source, Recover(n));
        }
        (Recover(_), Some(Select(uid))) => return install(g, uid, Score),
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
        (PairDerez, Some(Select(uid))) => {
            for id in [source, uid] {
                let p = g.piece_mut(id).ok_or(missing)?;
                p.rezzed = false;
                p.faceup = false;
                p.runner_seen = true;
            }
        }
        (Look(_), None) if g.corp.deck.is_empty() => return extra_draw(g, source, false),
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
        (Look(_), Some(Answer(false))) => return extra_draw(g, source, false),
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
            g.corp.credits += gain;
        }
        (_, None) => return ask(g, source, order),
        (_, Some(Answer(false))) => {}
        _ => return Err("Invalid Corp instruction"),
    }
    Ok(())
}
