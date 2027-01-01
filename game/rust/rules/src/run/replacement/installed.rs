//! Alternative breaches owned by installed cards or copies in the grip.
//! Collect physical copies once at the successful run, then recheck them
//! when selected. A decline continues the group. Committing consumes it.
use super::{
    Action, Effect, Game, INVALID, Result, Runner, Uid, active, breach, commit, current,
    definition, runner,
};
use crate::Piece;
use trace7_cards::AlternativeBreach::{self as Rule, *};

pub(crate) fn rule(g: &Game, uid: Uid) -> Option<Rule> {
    definition(g.piece(uid)?.id)?.alternative_breach
}

/// Capture only candidate handles. Costs and installation restrictions
/// are evaluated when the actual replacement window opens.
pub(in crate::run) fn grip_candidates(g: &Game, site: &str) -> Vec<u64> {
    g.runner
        .hand
        .iter()
        .filter_map(|p| {
            let rule = definition(p.id)?.alternative_breach?;
            matches!(rule, Install(server) if server.id() == site).then_some(p.handle)
        })
        .collect()
}

impl Game {
    /// Only the explicit order picker binds Select to a breach source.
    /// A later offer may use Select to choose a target instead.
    pub fn replacement_order(&self) -> Option<&[Uid]> {
        if self.phase != crate::Phase::Choice || self.prompt?.effect != Effect::ChooseReplacement {
            return None;
        }
        Some(&self.run.as_ref()?.breach.choices)
    }

    pub fn chosen_breach_server(&self, p: &Piece) -> Option<&str> {
        let (_, site, _) = self
            .runner_state
            .turn_effects
            .chosen_breach
            .iter()
            .find(|(uid, _, turn)| *uid == p.uid && self.serial == *turn)?;
        self.server(site).map(|s| s.id.as_str())
    }
}

fn available(g: &Game, p: &Piece, site: &str, hand: bool) -> bool {
    let Some(rule) = definition(p.id).and_then(|d| d.alternative_breach) else {
        return false;
    };
    if hand {
        return matches!(rule,Install(server) if server.id()==site) && runner::eligible_free(g, p);
    }
    if !p.faceup || g.suppressed(p.uid) {
        return false;
    }
    match rule {
        Install(_) => false,
        Payout => !super::super::central(site),
        OrderTop { power, .. } => site == "rd" && p.power >= i16::from(power),
        Position(n) => site == "rd" && n != 0 && !g.corp.deck.is_empty(),
        ReturnArchive => site == "archives" && g.corp.discard.iter().any(|q| q.faceup),
        GainFirstChosen(_) | DrawFirstChosen(_) => {
            g.chosen_breach_server(p) == Some(site)
                && g.this_turn
                    .successful
                    .servers()
                    .iter()
                    .filter(|s| s.as_str() == site)
                    .count()
                    == 1
        }
    }
}

pub(in crate::run) fn offer(g: &mut Game) -> Result<bool> {
    let grip = std::mem::take(&mut current(g)?.breach.grip_replacements);
    let r = active(g)?;
    if !r.successful {
        return Ok(false);
    }
    let mut choices = Vec::new();
    for p in &g.rig {
        if available(g, p, &r.server, false) {
            choices.push(p.uid);
        }
    }
    for p in &g.runner.hand {
        if grip.contains(&p.handle) && available(g, p, &r.server, true) {
            choices.push(p.uid);
        }
    }
    if choices.is_empty() {
        return super::offer_run_card(g);
    }
    if let Some((uid, _)) = super::source_offer(g) {
        choices.insert(0, uid);
    }
    current(g)?.breach.choices = choices;
    next(g)?;
    Ok(true)
}

pub(super) fn next(g: &mut Game) -> Result<()> {
    // Ordering consents to the sequence only. Each selected source still
    // owns its activation and any explicit acceptance, costs and targets.
    if let Some(mut plan) = current(g)?.schedule.take()
        && let Some(uid) = plan.next_replacement(g, &active(g)?.breach.choices)
    {
        if !plan.is_empty() {
            current(g)?.schedule = Some(plan);
        }
        return select(g, uid);
    }
    match active(g)?.breach.choices.as_slice() {
        [] => breach::begin(g),
        &[only] => select(g, only),
        _ => g.ask(
            Runner,
            Runner,
            g.runner.identity.uid,
            Effect::ChooseReplacement,
        ),
    }
}

pub(crate) fn select(g: &mut Game, uid: Uid) -> Result<()> {
    let r = current(g)?;
    let i = r
        .breach
        .choices
        .iter()
        .position(|&u| u == uid)
        .ok_or(INVALID)?;
    r.breach.choices.remove(i);
    if r.source == Some(uid) {
        if !super::offer_run_card(g)? {
            next(g)?;
        }
        return Ok(());
    }
    let rule = rule(g, uid).ok_or(INVALID)?;
    g.start_card(uid);
    let effect = match rule {
        GainFirstChosen(n) => Effect::Gain(n),
        DrawFirstChosen(n) => Effect::Draw(n),
        _ => return g.ask(Runner, Runner, uid, Effect::OfferReplacement(rule)),
    };
    commit(g, uid)?;
    g.effects(Runner, uid, &[effect])
}

pub(crate) fn options(g: &Game, uid: Uid, rule: Rule, out: &mut Vec<Action>) {
    match rule {
        Install(_) | OrderTop { .. } => out.push(Action::Answer(true)),
        Payout | Position(_) => {
            out.push(Action::Answer(false));
            let (start, max) = match rule {
                Payout => (0, g.piece(uid).map_or(0, |p| p.credits)),
                Position(n) => (1, usize::from(n).min(g.corp.deck.len()) as i16),
                _ => return,
            };
            out.extend((start..=max).map(|n| Action::Runner(runner::Choice::Amount(n))));
            return;
        }
        ReturnArchive => out.extend(
            g.corp
                .discard
                .iter()
                .filter(|p| p.faceup)
                .map(|p| Action::Select(p.uid)),
        ),
        _ => return,
    }
    out.push(Action::Answer(false));
}

pub(crate) fn answer(g: &mut Game, source: Uid, offer: Rule, action: Action) -> Result<()> {
    if rule(g, source) != Some(offer) {
        return Err(INVALID);
    }
    if action == Action::Answer(false) {
        return next(g);
    }
    commit(g, source)?;
    match (offer, action) {
        (OrderTop { power, count }, Action::Answer(true)) => {
            g.spend_power(source, power)?;
            g.effects(
                Runner,
                source,
                &[Effect::OrderRd {
                    side: Runner,
                    count,
                }],
            )?;
            if g.piece(source).is_some_and(|p| p.power == 0) {
                g.trigger(source, crate::Event::Emptied)?;
            }
            Ok(())
        }
        (Install(_), Action::Answer(true)) => {
            let p = g
                .runner
                .hand
                .iter()
                .find(|p| p.uid == source)
                .ok_or(INVALID)?;
            g.reveal_one(crate::Side::Runner, p.id, Some(crate::Location::Hand));
            runner::install_free(g, source)
        }
        (Payout, Action::Runner(runner::Choice::Amount(n))) if n >= 0 => {
            g.effects(Runner, source, &[Effect::Take(n)])
        }
        (Position(limit), Action::Runner(runner::Choice::Amount(n)))
            if n > 0 && n <= i16::from(limit) =>
        {
            super::super::interrupt(g, "rd", true, crate::run::Relation::SameAttack)?;
            let r = current(g)?;
            r.breach.single_access = true;
            r.breach.total = 1;
            r.breach.remaining = 1;
            breach::access_at(g, super::super::Choice::Central, Some((n - 1) as usize))
        }
        (ReturnArchive, Action::Select(uid))
            if g.corp.discard.iter().any(|p| p.faceup && p.uid == uid) =>
        {
            let mut card = g.take(uid)?;
            g.rotate(&mut card);
            card.faceup = false;
            g.corp.deck.insert(0, card);
            Ok(())
        }
        _ => Err(INVALID),
    }
}
