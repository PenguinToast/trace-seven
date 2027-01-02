//! Replacing a breach is distinct from changing the breached server.
//! The original site remains successful, but no access or breach is recorded.
//! Commit only after the answer, with the finalizer below any nested work.
use super::{active, breach, current};
use crate::{
    Action, Effect, Game, Kind, Result,
    Side::{Corp, Runner},
    Uid, definition, pay, runner,
};
use trace7_cards::selection::Instead::{self, *};
use trace7_cards::selection::breach::{Budget, Quote};

#[cfg(test)]
mod tests;

pub(crate) mod installed;
pub(super) use installed::offer;

const INVALID: &str = "Invalid breach replacement";
const TYPES: [Kind; 4] = [Kind::Asset, Kind::Ice, Kind::Operation, Kind::Upgrade];

impl super::Run {
    fn clear_replacements(&mut self) {
        self.breach.choices.clear();
        self.schedule = None;
    }

    /// A replacement can be paid for by a different installed copy from
    /// the run source. Its handle survives a last-counter self-trash.
    pub fn replacement_source(&self) -> Option<crate::Source> {
        // Before the explicit binding, only recorded positions retained it.
        self.breach
            .source
            .or_else(|| self.breach.owner?.origin.cause.source())
    }
}

impl Game {
    /// Commit a public replacement only after its optional offer is accepted.
    /// A run event owns its own effects across choices. An installed source
    /// instead receives a distinct activation on the successful run.
    pub(crate) fn record_breach_replacement(
        &mut self,
        source: Uid,
        target: Option<trace7_cards::Central>,
    ) {
        let Some(run) = self.run.as_ref().filter(|r| !r.is_interruption()) else {
            return;
        };
        let server = run.server.clone();
        let mut power = 0;
        if run.source == Some(source) {
            if let Some(started) = run.started
                && matches!(started.origin.cause, crate::Cause::Play(card) if card.uid == source)
            {
                self.queue.resume_event(started);
            } else if self.runner.discard.iter().any(|p| p.uid == source) {
                self.start_source(source, crate::Cause::CardOnly);
            } else {
                self.start_card(source);
            }
        } else {
            match installed::rule(self, source) {
                // A private replacement from the grip is only revealed by
                // its install. Never publish its old private handle.
                Some(trace7_cards::AlternativeBreach::Install(_)) | None => return,
                Some(trace7_cards::AlternativeBreach::OrderTop { power: n, .. }) => power = n,
                _ => {}
            }
        }
        let committed = self.piece(source).map(crate::Source::from);
        let replacement = self.record_occurrence(crate::Occurrence::BreachReplaced {
            server,
            target,
            power,
        });
        if let Some(run) = &mut self.run {
            run.breach.source = committed;
            run.breach.owner = replacement;
        }
        // The replacement names the copy that started the run. A later
        // cost cannot activate that card again after it left the rig.
        if matches!(
            self.queue.origin().map(|o| o.cause),
            Some(crate::Cause::CardOnly(_))
        ) {
            self.start_source(source, crate::Cause::PrintOnly);
        }
    }
}

fn commit(g: &mut Game, source: Uid) -> Result<()> {
    g.record_breach_replacement(source, None);
    current(g)?.clear_replacements();
    current(g)?.breach.replaced = true;
    g.queue.push(crate::effects::Task::finish_breach(g)?);
    Ok(())
}

enum RunOffer {
    Instruction(Instead),
    OtherRoot,
    Alternate(trace7_cards::Central, u8),
    Resource(crate::resource::Replacement),
}

/// The initiating copy competes with installed and grip replacements, even
/// when it has no decline button. The same check applies when it is chosen.
fn source_offer(g: &Game) -> Option<(Uid, RunOffer)> {
    let r = g.run.as_ref()?;
    if !r.successful_at_target(g)
        || (r.spec.target == trace7_cards::Target::Remote && super::central(&r.server))
    {
        return None;
    }
    let p = r.instruction_source(g)?;
    let source = p.uid;
    let d = definition(p.id)?;
    let offer = if let Some(rule) = d.run_notes.instead {
        RunOffer::Instruction(rule)
    } else if d
        .modifiers
        .contains(&trace7_cards::Modifier::OtherRootAccess)
    {
        RunOffer::OtherRoot
    } else if let Some((target, extra)) = r.replacement(g) {
        RunOffer::Alternate(target, extra)
    } else {
        RunOffer::Resource(crate::resource::replacement(d, &r.server)?)
    };
    Some((source, offer))
}

fn offer_run_card(g: &mut Game) -> Result<bool> {
    let Some((source, offer)) = source_offer(g) else {
        return Ok(false);
    };
    // An instruction may still ask for consent. The other routes commit
    // immediately and must not return to a competing replacement on resume.
    if matches!(offer, RunOffer::OtherRoot | RunOffer::Alternate(..)) {
        current(g)?.clear_replacements();
    }
    let rule = match offer {
        RunOffer::Instruction(rule) => rule,
        RunOffer::OtherRoot => {
            super::routes::access_other_root(g, source)?;
            return Ok(true);
        }
        RunOffer::Alternate(target, extra) => {
            breach::begin_at(g, Some((target, extra)))?;
            return Ok(true);
        }
        RunOffer::Resource(replacement) => {
            commit(g, source)?;
            replacement.resolve(g, source)?;
            return Ok(true);
        }
    };
    g.start_card(source);
    let mut actor = Runner;
    match rule {
        PayForTagAccess => {
            let tags = g.effective_tags();
            let price = i16::try_from(tags);
            g.record_breach_replacement(source, None);
            let r = current(g)?;
            r.clear_replacements();
            r.breach.replaced = true;
            if let Ok(price) = price
                && price > 0
                && pay::ability(g, source) >= price
            {
                current(g)?.breach.direct_accesses = Some(tags);
                g.effects(Runner, source, &[Effect::ReplaceBreach(rule)])?;
                pay::ability_balance(g, source, price)?;
            } else {
                super::finish(g)?;
            }
            return Ok(true);
        }
        PlaceHqSample(count) => {
            commit(g, source)?;
            g.selected = g.sample_hq(count.into());
            let ids = g
                .selected
                .iter()
                .map(|&uid| g.piece(uid).map(|p| p.id).ok_or(INVALID))
                .collect::<Result<Vec<_>>>()?;
            g.reveal_group(Runner, ids, Some(crate::Location::Hand), false);
            if !g.selected.is_empty() {
                g.ask(
                    Runner,
                    Runner,
                    source,
                    Effect::ReplaceBreach(PlaceHq {
                        previous: None,
                        card: None,
                    }),
                )?;
            }
            return Ok(true);
        }
        TrashTopRd(count) => {
            commit(g, source)?;
            if count == 0 || g.corp.deck.is_empty() {
                g.shuffle(Corp);
                return Ok(true);
            }
        }
        ShuffleUnadvancedRoot if unadvanced_non_ice(g).next().is_none() => return Ok(false),
        Execute(rule) => {
            commit(g, source)?;
            super::instructions::start(g, source, rule)?;
            return Ok(true);
        }
        TrashRoot => {
            commit(g, source)?;
            g.trash_attacked_root(Runner)?;
            return Ok(true);
        }
        RevealAndTrash { .. } => commit(g, source)?,
        SwapPairs(None) => {
            commit(g, source)?;
            if g.servers.iter().flat_map(|s| &s.ice).nth(1).is_none() {
                return Ok(true);
            }
        }
        RevealToMill(base) => {
            commit(g, source)?;
            if copies(g).next().is_none() {
                mill(g, base)?;
                return Ok(true);
            }
        }
        OrderHand => {
            commit(g, source)?;
            if g.corp.hand.is_empty() {
                return Ok(true);
            }
            actor = Corp;
        }
        RemoveAdvancement { .. } => {
            commit(g, source)?;
            if advanced(g).next().is_none() {
                return Ok(true);
            }
        }
        RestoreAndTrash(count) => {
            commit(g, source)?;
            if g.corp.discard.len() < usize::from(count) {
                return Ok(true);
            }
            actor = Corp;
        }
        HeapProgram => {
            g.offer_free_install(source);
            if runner::heap_programs(g).next().is_none() {
                g.runner_state.cancel_install();
                return Ok(false);
            }
        }
        _ => {}
    }
    g.ask(actor, Runner, source, Effect::ReplaceBreach(rule))?;
    Ok(true)
}

fn unadvanced_non_ice(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.corp_targets()
        .filter(|p| p.id.card().kind != Kind::Ice && !p.rezzed && p.advancement == 0)
        .map(|p| p.uid)
}

pub(crate) fn copies(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    let source = g
        .run
        .as_ref()
        .and_then(|r| r.source)
        .and_then(|u| g.piece(u))
        .map(|p| p.id);
    g.runner
        .hand
        .iter()
        .filter(move |p| Some(p.id) == source && !g.selected.contains(&p.uid))
        .map(|p| p.uid)
}

fn mill(g: &mut Game, base: u8) -> Result<()> {
    let revealed = std::mem::take(&mut g.selected);
    let count = usize::from(base) + revealed.len();
    let ids = revealed
        .into_iter()
        .map(|uid| g.piece(uid).map(|p| p.id).ok_or(INVALID))
        .collect::<Result<Vec<_>>>()?;
    g.reveal_group(Runner, ids, Some(crate::Location::Hand), false);
    for _ in 0..count {
        let Some(uid) = g.corp.deck.first().map(|p| p.uid) else {
            break;
        };
        g.trash_installed(None, uid)?;
    }
    Ok(())
}

fn advanced(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.run
        .as_ref()
        .and_then(|r| g.server(&r.server))
        .into_iter()
        .flat_map(|site| site.target_order())
        .filter(|p| p.advancement > 0)
        .map(|p| p.uid)
}

fn budget(g: &Game, source: Uid, rule: Instead) -> Budget {
    Budget {
        credits: if rule == PayToDrain {
            pay::ability(g, source)
        } else {
            0
        },
        clicks: g.runner.clicks,
        corp_credits: g.corp.credits,
        hq: g.corp.hand.len(),
        ice: g
            .run
            .as_ref()
            .and_then(|r| g.server(&r.server))
            .map_or(0, |s| s.ice.len()),
    }
}

// Resolution has already removed the prompt. Use the captured source for
// the same ability funding pool as the original decision and any resume.
fn quote(g: &Game, source: Uid, rule: Instead, action: &Action) -> Option<Quote> {
    let amount = match action {
        Action::Runner(runner::Choice::Amount(n)) => Some(*n),
        Action::Answer(true) => None,
        _ => return None,
    };
    rule.breach_quote(budget(g, source, rule), amount)
}

impl Game {
    pub fn breach_quote(&self, action: &Action) -> Option<Quote> {
        let prompt = self.prompt?;
        let Effect::ReplaceBreach(rule) = prompt.effect else {
            return None;
        };
        quote(self, prompt.source, rule, action)
    }
}

pub fn maximum(g: &Game, rule: Instead) -> i16 {
    match rule {
        PayForTagAccess => g
            .run
            .as_ref()
            .and_then(|r| i16::try_from(r.breach.direct_accesses?).ok())
            .unwrap_or(0),
        Transfer { limit, .. } => g.corp.credits.min(i16::from(limit)),
        RemoveAdvancement {
            limit,
            target: Some(uid),
        } => g
            .piece(uid)
            .map_or(0, |p| p.advancement.min(i16::from(limit))),
        _ => g
            .prompt
            .and_then(|p| rule.amount_limit(budget(g, p.source, rule)))
            .unwrap_or(0),
    }
}

pub(crate) fn options(g: &Game, rule: Instead, out: &mut Vec<Action>) {
    let amount = |n| Action::Runner(runner::Choice::Amount(n));
    let max = maximum(g, rule);
    match rule {
        PayForTagAccess => out.extend((0..=max).map(amount)),
        Transfer { tags: 0, .. } => {
            out.extend((0..=max).map(amount));
            out.push(Action::Answer(false));
        }
        Transfer { .. } => {
            out.push(Action::Answer(false));
            out.extend((0..=max).rev().map(amount));
        }
        TrashPerClick | PayToDrain => {
            out.push(Action::Answer(false));
            out.extend((0..=max).map(amount));
        }
        HeapProgram => {
            out.extend(runner::heap_programs(g).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
        }
        TrashTopRd(count) => {
            // Private choices retain all copies while concealing the order.
            let mut top: Vec<_> = g.corp.deck.iter().take(usize::from(count)).collect();
            top.sort_by_key(|p| p.id.name());
            out.extend(top.into_iter().map(|p| Action::Select(p.uid)));
        }
        ShuffleUnadvancedRoot => {
            out.extend(unadvanced_non_ice(g).map(Action::Select));
            out.push(Action::Answer(false));
        }
        PlaceHqSample(_) => {}
        PlaceHq { card: None, .. } => out.extend(g.selected.iter().copied().map(Action::Select)),
        PlaceHq { card: Some(_), .. }
        | InstallFromStack { .. }
        | RevealHq
        | ShuffleRoot
        | OrderRd(_) => out.extend([Action::Answer(true), Action::Answer(false)]),
        RevealAndTrash { .. } => out.extend(runner::type_choices(&TYPES)),
        RestoreAndTrash(_) => out.extend(
            g.corp
                .discard
                .iter()
                .filter(|p| !g.selected.contains(&p.uid))
                .map(|p| Action::Select(p.uid)),
        ),
        SwapPairs(first) => {
            out.extend(
                g.servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| Some(p.uid) != first)
                    .map(|p| Action::Select(p.uid)),
            );
            out.push(Action::Answer(false));
        }
        RevealToMill(_) => {
            out.extend(copies(g).map(Action::Select));
            out.push(Action::Answer(false));
        }
        OrderHand => out.extend(
            g.corp
                .hand
                .iter()
                .filter(|p| !g.selected.contains(&p.uid))
                .map(|p| Action::Select(p.uid)),
        ),
        RemoveAdvancement { target: None, .. } => {
            out.extend(advanced(g).map(Action::Select));
            out.push(Action::Answer(false));
        }
        RemoveAdvancement {
            target: Some(_), ..
        } => out.extend((0..=max).map(amount)),
        Execute(_) | TrashRoot => {}
    }
}

pub(crate) fn resume(g: &mut Game, source: Uid, rule: Instead, a: Action) -> Result<()> {
    if active(g)?.source != Some(source) {
        return Err(INVALID);
    }
    let quoted = quote(g, source, rule, &a);
    if !active(g)?.breach.replaced {
        if a == Action::Answer(false) {
            if rule == HeapProgram {
                g.runner_state.cancel_install();
            }
            return installed::next(g);
        }
        commit(g, source)?;
    }
    if let Some(terms) = quoted {
        use crate::resolution::cost::optional;
        let credits = terms.outcome.credits().filter(|n| *n > 0);
        let checkpoint = optional(credits, |g, n| pay::ability_pay(g, source, n))
            .and(optional(terms.outcome.clicks(), |g, n| {
                g.spend_instruction(Runner, n)
            }))
            .pay(g)?;
        return checkpoint
            .defer_effects(g, |g| g.effects(Runner, source, &terms.outcome.effects()));
    }
    use runner::Choice::Amount;
    match (rule, a) {
        (PayForTagAccess, Action::Runner(Amount(n))) if (0..=maximum(g, rule)).contains(&n) => {
            let r = current(g)?;
            r.breach.direct_accesses = Some(n as u16);
            r.breach.remaining = n as usize;
            r.breach.target = None;
            r.breach.owner = None;
            r.breach.source = None;
            if r.server == "archives" {
                for card in &mut g.corp.discard {
                    card.faceup = true;
                }
            }
            breach::next(g)
        }
        (
            Transfer {
                multiplier, tags, ..
            },
            Action::Runner(Amount(n)),
        ) if (0..=maximum(g, rule)).contains(&n) => {
            let terms = trace7_cards::economy::Transfer::immediate(n, multiplier.into());
            g.credit_transfer(Runner, source, None, terms)?;
            g.tag_from(source, tags.into())
        }
        (SwapPairs(None), Action::Answer(false)) => Ok(()),
        (SwapPairs(None), Action::Select(uid)) => g.ask(
            Runner,
            Runner,
            source,
            Effect::ReplaceBreach(SwapPairs(Some(uid))),
        ),
        (SwapPairs(Some(first)), second @ (Action::Select(_) | Action::Answer(false))) => {
            if let Action::Select(second) = second {
                runner::swap_ice(g, crate::Side::Runner, first, second)?;
            }
            g.ask(
                Runner,
                Runner,
                source,
                Effect::ReplaceBreach(SwapPairs(None)),
            )
        }
        (RevealToMill(base), Action::Answer(false)) => mill(g, base),
        (RevealToMill(base), Action::Select(uid)) => {
            g.selected.push(uid);
            if copies(g).next().is_some() {
                g.ask(Runner, Runner, source, Effect::ReplaceBreach(rule))
            } else {
                mill(g, base)
            }
        }
        (OrderHand, Action::Select(uid)) => {
            g.selected.push(uid);
            if g.selected.len() < g.corp.hand.len() {
                return g.ask(Corp, Runner, source, Effect::ReplaceBreach(rule));
            }
            for uid in std::mem::take(&mut g.selected).into_iter().rev() {
                g.place_hand_on_deck(uid)?;
                g.ordered_placement(Corp, Corp, false, None);
            }
            Ok(())
        }
        (RemoveAdvancement { target: None, .. }, Action::Answer(false)) => Ok(()),
        (
            RemoveAdvancement {
                limit,
                target: None,
            },
            Action::Select(uid),
        ) => g.ask(
            Runner,
            Runner,
            source,
            Effect::ReplaceBreach(RemoveAdvancement {
                limit,
                target: Some(uid),
            }),
        ),
        (
            RemoveAdvancement {
                target: Some(uid), ..
            },
            Action::Runner(Amount(n)),
        ) => g.place_advancement(uid, -n),
        (HeapProgram, Action::Select(uid)) => runner::install_heap_program(g, uid),
        (OrderRd(count), Action::Answer(true)) => g.effects(
            Runner,
            source,
            &[Effect::OrderRd {
                side: Runner,
                count,
            }],
        ),
        (
            PlaceHq {
                previous,
                card: None,
            },
            Action::Select(uid),
        ) => {
            let index = g.selected.iter().position(|q| *q == uid).ok_or(INVALID)?;
            g.selected.remove(index);
            g.ask(
                Runner,
                Runner,
                source,
                Effect::ReplaceBreach(PlaceHq {
                    previous,
                    card: Some(uid),
                }),
            )
        }
        (
            PlaceHq {
                previous,
                card: Some(uid),
            },
            Action::Answer(top),
        ) => {
            if !g.corp.hand.iter().any(|p| p.uid == uid) {
                return Err(INVALID);
            }
            g.hand_to_deck(uid, !top)?;
            g.ordered_placement(Corp, Runner, !top, None);
            if !g.selected.is_empty() && previous.is_none() {
                g.ask(
                    Runner,
                    Runner,
                    source,
                    Effect::ReplaceBreach(PlaceHq {
                        previous: Some((uid, top)),
                        card: None,
                    }),
                )
            } else {
                g.selected.clear();
                Ok(())
            }
        }
        (RevealHq, Action::Answer(true)) => g.effects(Runner, source, &[Effect::RevealHq]),
        (TrashTopRd(count), Action::Select(uid))
            if g.corp
                .deck
                .iter()
                .take(usize::from(count))
                .any(|p| p.uid == uid) =>
        {
            // Trash reactions finish before shuffling, even if they pause.
            g.effects(Runner, source, &[Effect::ShuffleDeck(Corp)])?;
            g.trash_by(Runner, uid)
        }
        (ShuffleUnadvancedRoot, Action::Select(uid))
            if unadvanced_non_ice(g).any(|target| target == uid) =>
        {
            g.effects(Runner, source, &[Effect::ShuffleDeck(Corp)])?;
            let mut p = g.detach(uid)?;
            p.faceup = false;
            p.rezzed = false;
            g.corp.deck.insert(0, p);
            Ok(())
        }
        (ShuffleRoot, Action::Answer(true)) => shuffle_root(g),
        (RevealAndTrash { count, reward }, Action::Runner(runner::Choice::Type(kind)))
            if TYPES.contains(&kind) =>
        {
            let mut hits = Vec::new();
            let mut ids = Vec::new();
            for uid in g.sample_hq(count.into()) {
                let print = g.piece(uid).ok_or(INVALID)?.id;
                ids.push(print);
                if print.card().kind == kind {
                    hits.push(uid);
                }
            }
            if !ids.is_empty() {
                g.reveal_group(Corp, ids, Some(crate::Location::Hand), true);
            }
            g.effects(Runner, source, &[Effect::Gain(reward * hits.len() as i16)])?;
            for uid in hits {
                g.trash_by(Runner, uid)?;
            }
            Ok(())
        }
        (RestoreAndTrash(count), Action::Select(uid)) => {
            g.selected.push(uid);
            if g.selected.len() < usize::from(count) {
                return g.ask(Corp, Runner, source, Effect::ReplaceBreach(rule));
            }
            for uid in std::mem::take(&mut g.selected) {
                g.return_to_hand(uid)?;
            }
            g.trash_random_hq(Corp, count.into())
        }
        _ => Err(INVALID),
    }
}

impl Game {
    /// Successful-run instructions and breach replacements target the
    /// entire root, including cards installed on another root card.
    pub(crate) fn trash_attacked_root(&mut self, actor: crate::Side) -> Result<()> {
        let Some(site) = self.server(&active(self)?.server) else {
            return Ok(());
        };
        let targets = site
            .root_contents()
            .filter(|p| actor != Runner || !self.runner_trash_blocked(p))
            .map(|p| p.uid)
            .collect();
        self.trash_corp_group(actor, targets, false)
    }
}

fn shuffle_root(g: &mut Game) -> Result<()> {
    let site = g.server(&active(g)?.server).ok_or(INVALID)?;
    let mut targets: Vec<_> = site
        .root_contents()
        .filter(|p| !g.fixed_installation(p))
        .map(|p| p.uid)
        .collect();
    g.descendants_first(&mut targets);
    for uid in targets {
        let mut p = g.detach(uid)?;
        p.faceup = false;
        p.rezzed = false;
        g.corp.deck.insert(0, p);
    }
    g.shuffle(Corp);
    Ok(())
}
