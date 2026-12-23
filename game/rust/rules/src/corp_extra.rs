//! Corp paid abilities, optional triggers and grouped selections. The queue
//! contains the remaining instructions, including any subsequent choices.
use crate::{Action, Effect, Event, Game, Kind, Piece, Result, Side::Corp, Uid, definition};
use trace7_cards::{
    CorpEffect::{self, *},
    Cost,
    orders::Search,
};

/// The agenda's own text and all matching observers resolve in a single
/// Corp window, before the Runner's score reactions. Match local observers
/// to the server the agenda left, even if a later effect moves a card.
pub(crate) fn score_reactions(
    g: &mut Game,
    agenda: Uid,
    origin: Option<usize>,
    first: bool,
) -> Result<()> {
    let mut sources = Vec::new();
    let mut observers = Vec::new();
    let mut add = |p: &Piece, event| {
        if g.matches_trigger(p, event) {
            sources.push(p.uid);
            if event != Event::Scored {
                observers.push((p.uid, event));
            }
        }
    };
    add(
        g.piece(agenda).ok_or("Missing scored agenda")?,
        Event::Scored,
    );
    add(&g.corp.identity, Event::Scored);
    for (i, site) in g.servers.iter().enumerate() {
        for p in site.root.iter().filter(|p| p.rezzed) {
            add(p, Event::AgendaScored);
            if first {
                add(p, Event::FirstAgenda);
            }
            if Some(i) == origin {
                add(p, Event::ScoredFromServer);
            }
        }
    }
    for p in &g.corp.scored {
        add(p, Event::AgendaScored);
    }
    g.order_triggers(Event::Scored, sources, observers)
}

fn paid_sources(g: &Game) -> impl Iterator<Item = &Piece> {
    std::iter::once(&g.corp.identity).chain(
        g.servers
            .iter()
            .flat_map(|site| site.root.iter().chain(&site.ice))
            .filter(|p| p.rezzed && !g.suppressed(p.uid))
            .chain(g.scored_sources()),
    )
}

pub(crate) fn paid_options(g: &Game, out: &mut Vec<Action>) {
    for source in paid_sources(g) {
        crate::eligibility::offer(g, source, out);
    }
}

fn paid_ability(g: &Game, uid: Uid, index: usize) -> Option<&'static trace7_cards::Ability> {
    let source = paid_sources(g).find(|p| p.uid == uid)?;
    crate::eligibility::paid(g, source, index)
}

pub(crate) fn is_paid(g: &Game, uid: Uid, index: usize) -> bool {
    paid_ability(g, uid, index).is_some()
}

pub(crate) fn paid(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let ability = paid_ability(g, uid, index).ok_or("Expected a paid Corp ability")?;
    if ability.once {
        let serial = g.serial;
        g.piece_mut(uid).ok_or("Missing ability source")?.used = Some(serial);
    }
    if ability.requirement == Some(trace7_cards::ability::Requirement::OncePerRun) {
        g.run.as_mut().ok_or("Missing run")?.activated.push(uid);
    }
    let source = g.piece(uid).ok_or("Missing ability source")?;
    let cash_out = ability.cash_out_effect(g.ability_counters(source));
    match ability.cost {
        Cost::Pay(n) => g.pay(Corp, n)?,
        Cost::Power(n) => g
            .piece_mut(uid)
            .ok_or("Missing power source")?
            .spend_power(n)?,
        Cost::TrashAfterSelection => {}
        Cost::TrashAndAdvance(n) => {
            if n > 0 {
                g.piece_mut(uid)
                    .ok_or("Missing ability source")?
                    .spend_advancement(n)?;
            }
            crate::run::before_paid_trash(g, uid);
            g.trash(uid)?;
        }
        Cost::Advancement(n) => g
            .piece_mut(uid)
            .ok_or("Missing ability source")?
            .spend_advancement(n)?,
        Cost::Agenda(n) => g.spend_agenda(uid, n)?,
        Cost::ForfeitSelf => {
            // Forfeit reactions must finish before the paid consequence.
            g.effects(Corp, uid, ability.effects())?;
            return g.forfeit(uid);
        }
        Cost::RemoveSelf => {
            let mut p = g.take(uid)?;
            p.rezzed = false;
            p.faceup = true;
            g.corp.removed.push(p);
        }
        Cost::TrashTarget => {
            g.effects(Corp, uid, ability.effects())?;
            return selection::apply(
                g,
                uid,
                None,
                trace7_cards::Selection::Installed { margin: 0 },
            );
        }
        Cost::RemoveTag => {
            g.effects(Corp, uid, ability.effects())?;
            return g.remove_tags_by(Corp, 1);
        }
        _ => return Err("Unavailable paid ability"),
    }
    if let Some(effect) = cash_out {
        g.effects(Corp, uid, &[effect])
    } else {
        g.effects(Corp, uid, ability.effects())
    }
}

pub(crate) mod dividends;
pub mod orders;
pub(crate) mod selection;

impl Game {
    pub(crate) fn has_purge_effect(&self) -> bool {
        self.runner.identity.virus > 0
            || self.corp.identity.virus > 0
            || self.installed().any(|p| p.virus > 0)
            || self
                .rig
                .iter()
                .any(|p| p.faceup && self.matches_trigger(p, Event::Purged))
            || (!self.purged
                && self
                    .corp
                    .scored
                    .iter()
                    .any(|p| self.matches_trigger(p, Event::Purged)))
    }

    pub(crate) fn purge(&mut self) -> Result<()> {
        self.runner.identity.virus = 0;
        self.corp.identity.virus = 0;
        for p in self.rig.iter_mut().chain(
            self.servers
                .iter_mut()
                .flat_map(|s| s.ice.iter_mut().chain(&mut s.root)),
        ) {
            p.virus = 0;
        }
        if !std::mem::replace(&mut self.purged, true) {
            self.scored_reactions(Event::Purged, false)?;
        }
        crate::runner::notify(self, Event::Purged)
    }
}

fn resource(p: &Piece) -> bool {
    p.faceup && p.id.card().kind == Kind::Resource
}

fn targets(g: &Game, effect: CorpEffect) -> impl Iterator<Item = &Piece> {
    let choices: &[Piece] = match effect {
        TrashFromHand
        | DiscardAny
        | ShuffleFromHand(_)
        | ShuffleUpToFromHand(_)
        | RedrawFromHand => &g.corp.hand,
        ReturnToGrip(_) | TrashRig { .. } => &g.rig,
        OptionalAgendaCounter | Forfeit { .. } => &g.corp.scored,
        Recycle(_) | BottomFromArchives(_) | OptionalRecover => &g.corp.discard,
        ToHq(s) if s.from_archives() => &g.corp.discard,
        OptionalTrashResource | OptionalTrashTrojan | TrashResources { .. } => &g.rig,
        RevealNonAgenda | ToHq(_) => &g.corp.deck,
        _ => &[],
    };
    choices.iter().filter(move |p| {
        !g.selected.contains(&p.uid)
            && match effect {
                OptionalTrashResource => p.id.card().kind == Kind::Resource,
                TrashResources { .. } => resource(p),
                OptionalTrashTrojan => {
                    p.id.card().kind == Kind::Program && p.id.card().has_subtype("trojan")
                }
                RevealNonAgenda => p.id.card().kind != Kind::Agenda,
                ToHq(Search::Agenda) | OptionalAgendaCounter => p.id.card().kind == Kind::Agenda,
                _ => true,
            }
    })
}

fn score_abilities(g: &Game, source: Uid) -> impl Iterator<Item = Uid> {
    let excluded = g.piece(source).map(|p| p.id);
    g.corp.scored.iter().filter_map(move |p| {
        // An agenda copying another score may not copy its own print,
        // even if a second physical copy of it is in the score area.
        let rule = definition(p.id)?;
        (Some(p.id) != excluded && rule.triggers.iter().any(|t| t.on == Event::Scored))
            .then_some(p.uid)
    })
}

/// The legal move list doubles as authorization. No client-supplied identifier
/// is ever passed to a zone mutation without Game::apply checking this list.
pub(crate) fn options(g: &Game, source: Uid, effect: CorpEffect, out: &mut Vec<Action>) {
    match effect {
        SpendDividend(_) | ResolveDividend(_) | ConfirmFreeInstall | FreeInstall => {
            return dividends::options(g, source, effect, out);
        }
        Orders(rule) => return orders::options(g, source, rule, out),
        SelectCards(rule) => return selection::options(g, source, rule, out),
        RepeatScore { optional } => {
            out.extend(score_abilities(g, source).map(Action::Select));
            if optional {
                out.push(Action::Answer(false));
            }
            return;
        }
        OptionalDerez | DerezToLockBioroids => {
            out.extend(derez_targets(g, source).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
            return;
        }
        AdvanceIce(_) | OptionalAdvance { .. } => {
            out.extend(advance_targets(g, effect).map(|p| Action::Select(p.uid)));
            if matches!(effect, OptionalAdvance { .. }) {
                out.push(Action::Answer(false));
            }
            return;
        }
        _ => {}
    }
    if matches!(
        effect,
        OptionalSearchNonAgenda | OptionalTagForCredits { .. }
    ) {
        out.extend([Action::Answer(true), Action::Answer(false)]);
        return;
    }
    if matches!(effect, ToHq(s) if !s.from_archives()) || effect == RevealNonAgenda {
        // A search is a private list of copies, never a peek at deck order.
        let mut choices: Vec<_> = targets(g, effect).collect();
        choices.sort_by_key(|p| p.id.name());
        out.extend(choices.into_iter().map(|p| Action::Select(p.uid)));
    } else {
        out.extend(targets(g, effect).map(|p| Action::Select(p.uid)));
    }
    if !matches!(
        effect,
        TrashFromHand
            | Forfeit { .. }
            | TrashRig { .. }
            | ShuffleFromHand(_)
            | ReturnToGrip(_)
            | TrashResources {
                optional: false,
                ..
            }
    ) && !matches!(effect, ToHq(search) if !search.optional(g.pool_version))
    {
        out.push(Action::Answer(false));
    }
}

/// Shared by seat projection, staged picks and authenticated submissions.
/// A single ordinary target has no group, even when it uses the same move.
pub(crate) fn group_limit(g: &Game, effect: CorpEffect) -> Option<usize> {
    Some(match effect {
        DiscardAny | ShuffleUpToFromHand(None) | RedrawFromHand => g.corp.hand.len(),
        ReturnToGrip(n) => g.rig.len().min(usize::from(n)),
        TrashRig { count, .. } => g.rig.len().min(usize::from(count)),
        Forfeit { count, .. } if count > 1 => g.corp.scored.len().min(usize::from(count)),
        TrashResources { count, .. } if count > 1 => g
            .rig
            .iter()
            .filter(|p| resource(p))
            .take(usize::from(count))
            .count(),
        ShuffleFromHand(n) | ShuffleUpToFromHand(Some(n)) => g.corp.hand.len().min(usize::from(n)),
        ToHq(Search::Many { count, .. } | Search::UpTo(count)) => {
            g.corp.deck.len().min(usize::from(count))
        }
        BottomFromArchives(1) => return None,
        Recycle(n) | BottomFromArchives(n) => g.corp.discard.len().min(usize::from(n)),
        _ => return None,
    })
}

/// Some effects move a card to HQ *before* shuffling. Preserve this order
/// because each move to a private zone generates a fresh handle.
fn to_hq(g: &mut Game, effect: CorpEffect, found: impl IntoIterator<Item = Piece>) {
    let search = effect == RevealNonAgenda || matches!(effect, ToHq(s) if !s.from_archives());
    let direct = matches!(
        effect,
        ToHq(Search::Unrestricted | Search::Agenda | Search::UpTo(_))
    ) || g.pool_version < 5;
    if search && !direct {
        g.shuffle(Corp);
    }
    for mut p in found {
        if matches!(
            effect,
            RevealNonAgenda
                | ToHq(Search::Reveal | Search::Agenda | Search::Many { reveal: true, .. })
        ) {
            g.revealed.push(p.id);
        }
        p.faceup = false;
        g.rotate(&mut p);
        g.corp.hand.push(p);
    }
    if search && direct {
        g.shuffle(Corp);
    }
}

/// All targets stay in the original zone until the whole group is confirmed.
/// This permits restoring a partial selection without exposing the size or order
/// of hidden movements to the other seat. Empty optional recycling still shuffles.
fn group(g: &mut Game, source: Uid, effect: CorpEffect, answer: Option<Action>) -> Result<()> {
    let limit = match effect {
        TrashFromHand
        | BottomFromArchives(1)
        | TrashResources { count: 1, .. }
        | Forfeit { count: 1, .. } => 1,
        _ => group_limit(g, effect).ok_or("Expected grouped Corp instruction")?,
    };
    let done = match answer {
        Some(Action::Select(uid)) => {
            g.selected.push(uid);
            false
        }
        Some(Action::Answer(false)) => true,
        None => false,
        _ => return Err("Invalid group selection"),
    };
    if !done && g.selected.len() < limit && targets(g, effect).next().is_some() {
        let chooser = if matches!(effect, TrashRig { .. }) {
            crate::Side::Runner
        } else {
            Corp
        };
        return g.ask(chooser, Corp, source, Effect::Corp(effect));
    }
    if let TrashRig { publicity, .. } = effect {
        let chosen = std::mem::take(&mut g.selected);
        if !chosen.is_empty() && publicity > 0 {
            g.effects(Corp, source, &[Effect::BadPublicity(publicity)])?;
        }
        for uid in chosen {
            if g.rig.iter().any(|p| p.uid == uid) {
                g.trash_installed(Some(crate::Side::Runner), uid)?;
            }
        }
        return Ok(());
    }
    if let Forfeit {
        count,
        repeat_on_full,
    } = effect
    {
        let chosen = std::mem::take(&mut g.selected);
        // The queue is a stack. All forfeiture reactions resolve before
        // the list of surviving printed score abilities is offered.
        if repeat_on_full && chosen.len() == usize::from(count) {
            g.effects(
                Corp,
                source,
                &[Effect::Corp(RepeatScore { optional: false })],
            )?;
        }
        return g.forfeit_group(&chosen);
    }
    if matches!(effect, ReturnToGrip(_)) {
        return g.return_selected(Corp, source);
    }
    if matches!(effect, TrashResources { .. }) {
        for uid in std::mem::take(&mut g.selected) {
            g.trash_installed(Some(Corp), uid)?;
        }
        return Ok(());
    }
    if matches!(effect, ToHq(_)) {
        // Move the chosen physical copies together. Neither player receives
        // information about the next card before the final selection.
        let mut found = Vec::with_capacity(g.selected.len());
        for uid in std::mem::take(&mut g.selected) {
            found.push(g.take(uid)?);
        }
        to_hq(g, effect, found);
        return Ok(());
    }
    let redraw = effect == RedrawFromHand;
    let count = g.selected.len();
    let shuffle = redraw
        || matches!(
            effect,
            ShuffleFromHand(_) | Recycle(_) | ShuffleUpToFromHand(_)
        );
    for uid in std::mem::take(&mut g.selected) {
        if effect == TrashFromHand {
            g.trash_from_hq(uid)?;
            continue;
        }
        let mut p = g.take(uid)?;
        p.faceup = false;
        g.rotate(&mut p);
        if shuffle {
            // A move to the deck puts the piece on top before shuffling.
            g.corp.deck.insert(0, p);
        } else if matches!(effect, BottomFromArchives(_)) {
            g.corp.deck.push(p);
        } else {
            g.discard_card(p);
        }
    }
    if shuffle {
        g.shuffle(Corp);
    }
    if redraw && count > 0 {
        g.draw(Corp, count)?;
    }
    Ok(())
}

fn derez_targets(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .flat_map(|s| s.root.iter().chain(&s.ice))
        .filter(move |p| p.uid != source && p.rezzed)
}

fn advance_targets(g: &Game, effect: CorpEffect) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .flat_map(|s| s.root.iter().chain(&s.ice))
        .filter(move |p| match effect {
            AdvanceIce(_) => p.id.card().kind == Kind::Ice,
            OptionalAdvance { .. } => g.advanceable(p),
            _ => false,
        })
}

pub(crate) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: CorpEffect,
) -> Result<()> {
    match effect {
        SpendDividend(_) | ResolveDividend(_) | ConfirmFreeInstall | FreeInstall => {
            return dividends::apply(g, source, answer, effect);
        }
        Orders(rule) => return orders::apply(g, source, answer, rule),
        SelectCards(rule) => return selection::apply(g, source, answer, rule),
        OptionalDerez | DerezToLockBioroids => {
            if answer.is_none() && derez_targets(g, source).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                g.derez(uid)?;
                if effect == DerezToLockBioroids {
                    g.bioroid_lock = Some(g.serial);
                }
            }
        }
        LoseRunnerCredits(n) => {
            g.lose_credits(crate::Side::Runner, n);
        }
        OptionalTagForCredits {
            minimum,
            credits,
            tags,
        } => {
            if answer.is_none()
                && g.runner.points.max(g.corp.points) >= i16::from(minimum)
                && g.corp.credits >= credits
            {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if matches!(answer, Some(Action::Answer(true))) {
                g.pay(Corp, credits)?;
                g.tag(tags)?;
            }
        }
        EndRun => crate::run::finish(g)?,
        PreventSuccess => g.run.as_mut().ok_or("Missing run")?.prevent_success = true,
        Purge => g.purge()?,
        ClearPower => {
            g.piece_mut(source)
                .ok_or("Missing power counter source")?
                .power = 0;
        }
        ChangePower(amount) => {
            let p = g.piece_mut(source).ok_or("Missing hosted counter source")?;
            if amount < 0 {
                p.power_spent |= p.power > 0;
            }
            p.power = p
                .power
                .checked_add(amount)
                .ok_or("Power counter limit")?
                .max(0);
        }
        AdvanceIce(_) | OptionalAdvance { .. } => {
            let count = match effect {
                AdvanceIce(n) => n,
                OptionalAdvance { minimum }
                    if g.piece(source).is_some_and(|p| p.advancement < minimum) =>
                {
                    return Ok(());
                }
                _ => 1,
            };
            if answer.is_none() && advance_targets(g, effect).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                g.piece_mut(uid)
                    .ok_or("Missing advancement target")?
                    .advancement += i16::from(count);
            }
        }
        RepeatScore { .. } => {
            if answer.is_none() && score_abilities(g, source).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                // Only this ability resolves. No new score or points event.
                g.trigger(uid, Event::Scored)?;
            }
        }
        OptionalAgendaCounter => {
            if answer.is_none() && targets(g, effect).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                g.change_agenda_counters(uid, Corp, 1)?;
            }
        }
        TrashFromHand
        | Forfeit { .. }
        | DiscardAny
        | Recycle(_)
        | ShuffleFromHand(_)
        | ShuffleUpToFromHand(_)
        | RedrawFromHand
        | ReturnToGrip(_)
        | TrashResources { .. }
        | TrashRig { .. }
        | BottomFromArchives(_)
        | ToHq(Search::Many { .. } | Search::UpTo(_)) => {
            return group(g, source, effect, answer);
        }
        OptionalSearchNonAgenda if answer.is_none() => {
            return g.ask(Corp, Corp, source, Effect::Corp(effect));
        }
        OptionalSearchNonAgenda if matches!(answer, Some(Action::Answer(true))) => {
            return apply(g, source, None, RevealNonAgenda);
        }
        OptionalTrashResource
        | OptionalTrashTrojan
        | OptionalRecover
        | RevealNonAgenda
        | ToHq(_) => {
            if answer.is_none() && targets(g, effect).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            let choice = if let Some(Action::Select(uid)) = answer {
                Some(uid)
            } else {
                None
            };
            if matches!(effect, OptionalTrashResource | OptionalTrashTrojan) {
                if let Some(uid) = choice {
                    g.trash_by(Corp, uid)?;
                }
            } else {
                let card = choice.map(|uid| g.take(uid)).transpose()?;
                to_hq(g, effect, card);
            }
        }
        OptionalSearchNonAgenda => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
