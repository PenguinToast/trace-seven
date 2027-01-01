//! Use the same contributions for legal breaks and for seat projections.
//! Quoting a break needs only the total, so the observer can compile away.
mod projection;

use super::{Game, Piece, Uid, breakers, definition};
use crate::observation::{Card, Observation, Server, StrengthQuote};
use trace7_cards::{
    Modifier, Pump,
    ice::{Strength, StrengthTarget},
};

pub(crate) struct Context<'a> {
    pub(crate) game: &'a Game,
    pub(crate) card: &'a Piece,
    grip: usize,
    projected_heap: Option<&'a [crate::PrintId]>,
}

impl<'a> Context<'a> {
    pub(crate) fn new(game: &'a Game, card: &'a Piece) -> Self {
        Self {
            game,
            card,
            grip: game.runner.hand.len(),
            projected_heap: None,
        }
    }

    fn server(&self) -> Option<&crate::Server> {
        self.game
            .servers
            .iter()
            .find(|s| s.ice.iter().any(|ice| ice.uid == self.card.uid))
    }

    fn attack(&self) -> Option<&super::Run> {
        self.game.run.as_ref().map(super::Run::effect_owner)
    }
}

impl Strength for Context<'_> {
    fn printed_x(&self) -> i16 {
        self.game
            .ice_text(self.card)
            .and_then(|ice| ice.printed_x)
            .map_or(0, |value| value(self))
    }

    fn advancement(&self) -> i16 {
        self.game.advancement(self.card)
    }
    fn viruses(&self) -> i16 {
        self.game.viruses(self.card)
    }
    fn power(&self) -> i16 {
        self.card.power
    }
    fn run_event(&self) -> bool {
        self.attack()
            .and_then(|r| self.game.piece(r.source?))
            .is_some_and(|p| p.id.card().is_run_event())
    }
    fn corp_credits(&self) -> i16 {
        self.game.corp.credits
    }
    fn used_this_turn(&self) -> bool {
        self.card.used == Some(self.game.serial)
    }
    fn installed_this_turn(&self) -> bool {
        self.card.installed == self.game.serial
    }
    fn core(&self) -> i16 {
        i16::from(self.game.runner.core)
    }
    fn icebreakers(&self) -> i16 {
        breakers::amount(self.game, Pump::Icebreakers)
    }
    fn unused_memory(&self) -> i16 {
        (crate::runner::unused_memory(self.game)).max(0)
    }
    fn heap_subtype(&self, subtype: &str) -> i16 {
        if let Some(heap) = self.projected_heap {
            return heap
                .iter()
                .filter(|id| id.card().has_subtype(subtype))
                .count() as i16;
        }
        self.game
            .settled_discard(crate::Side::Runner)
            .filter(|p| p.id.card().has_subtype(subtype))
            .count() as i16
    }
    fn server_name(&self) -> Option<&str> {
        self.server().map(|s| s.id.as_str())
    }
    fn matching_stack(&self) -> u8 {
        self.game.run.as_ref().map_or(0, |r| r.matching_stack)
    }
    fn current_active(&self) -> bool {
        self.game.currents().next().is_some()
    }
    fn faceup_archived_operations(&self, subtype: &str) -> usize {
        self.game
            .corp
            .discard
            .iter()
            .filter(|p| {
                p.faceup
                    && p.id.card().kind == crate::Kind::Operation
                    && p.id.card().has_subtype(subtype)
            })
            .count()
    }
    fn protecting_count(&self) -> usize {
        self.server().map_or(0, |s| s.ice.len())
    }
    fn protecting_outermost(&self) -> bool {
        self.server()
            .and_then(|s| s.ice.last())
            .is_some_and(|ice| ice.uid == self.card.uid)
    }
    fn installed_subtype(&self, subtype: &str) -> i16 {
        self.game
            .rig
            .iter()
            .filter(|p| p.faceup && p.id.card().has_subtype(subtype))
            .count() as i16
    }
    fn rezzed_subtype(&self, subtype: &str) -> i16 {
        self.game
            .servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .filter(|p| p.rezzed && self.game.corp_has_type(p, subtype))
            .count() as i16
    }
    fn hand(&self) -> usize {
        self.game.corp.hand.len()
    }
    fn tagged(&self) -> bool {
        self.game.is_tagged()
    }
    fn tags(&self) -> u16 {
        self.game.effective_tags()
    }
    fn lost_click(&self) -> bool {
        self.attack()
            .is_some_and(|r| r.run_effects().click_lost > 0)
    }
    fn broke_with_clicks(&self) -> bool {
        self.attack()
            .is_some_and(|r| r.run_effects().clicks_to_break)
    }
    fn threat(&self) -> i16 {
        self.game.runner.points.max(self.game.corp.points)
    }
    fn grip(&self) -> i16 {
        self.grip as i16
    }
    fn programs(&self) -> i16 {
        self.game
            .rig
            .iter()
            .filter(|p| p.faceup && p.id.card().kind == crate::Kind::Program)
            .count() as i16
    }
    fn attacked_ice(&self) -> i16 {
        self.attack()
            .and_then(|r| self.game.server(&r.server))
            .map_or(0, |s| s.ice.len() as i16)
    }
    fn rezzed_assets(&self) -> usize {
        self.game
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && p.id.card().kind == crate::Kind::Asset)
            .count()
    }
    fn other_unrezzed_ice(&self) -> i16 {
        self.game
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| !p.rezzed && p.uid != self.card.uid)
            .count() as i16
    }
    fn bad_publicity(&self) -> usize {
        usize::from(self.game.effective_bad_pub())
    }
    fn corp_points(&self) -> i16 {
        self.game.corp.points
    }
    fn only_ice(&self) -> bool {
        self.server().is_some_and(|s| s.ice.len() == 1)
    }
}

#[derive(Clone, Copy)]
pub enum Source<'a> {
    Finale(&'static str),
    Printed,
    Turn,
    Card(crate::PrintId),
    Contributor(&'a Piece, Option<super::BoostDuration>),
    Server(&'static str, &'a str),
    Run,
    Encounter,
}

impl Source<'_> {
    /// Attribution and expiry are independent. An increase supplied by a
    /// named event expires with the run just like a breaker’s own pump.
    pub fn duration(self) -> Option<super::BoostDuration> {
        use super::BoostDuration;
        match self {
            Self::Run => Some(BoostDuration::Run),
            Self::Turn => Some(BoostDuration::Turn),
            Self::Encounter => Some(BoostDuration::Encounter),
            Self::Contributor(_, duration) => duration,
            _ => None,
        }
    }
}

pub fn strength(g: &Game, uid: Uid) -> Option<i16> {
    with_sources(g, g.piece(uid)?, |_, _| {})
}

pub fn with_sources(g: &Game, card: &Piece, observe: impl FnMut(Source<'_>, i16)) -> Option<i16> {
    observed_strength(g, card, observe, None)
}

/// Evaluate a known face with the grip and heap projected for a pending
/// play or replacement. No payment or movement is committed here.
pub fn strength_for_piles(
    g: &Game,
    card: &Piece,
    grip: usize,
    heap: &[crate::PrintId],
) -> Option<i16> {
    evaluate(
        Context {
            game: g,
            card,
            grip,
            projected_heap: Some(heap),
        },
        |_, _| {},
        None,
    )
}

/// Forecast only the change caused by encounter-dependent public modifiers.
/// Pending boosts and already-active modifiers are included in live strength.
pub(crate) fn observed_strength(
    g: &Game,
    card: &Piece,
    observe: impl FnMut(Source<'_>, i16),
    encounter_delta: Option<&mut i64>,
) -> Option<i16> {
    evaluate(Context::new(g, card), observe, encounter_delta)
}

fn printed(
    id: crate::PrintId,
    ctx: &dyn Strength,
    blank: bool,
    mut observe: impl FnMut(Source<'_>, i16),
) -> Option<i32> {
    let rule = definition(id)?;
    // A variable-strength breaker can have no numeric printed value.
    // Its live strength still participates in encounters.
    // A tag-based printed value can already fill the signed stat range.
    // Add modifiers at full width before bounding the displayed result.
    let mut total = i32::from(match id.card().strength {
        Some(base) => base,
        None if rule.strength.is_some() => 0,
        None => return None,
    });
    // The board lists the card's own contribution before external
    // modifiers, including the HQ finale's grid shift.
    if let Some(bonus) = rule.protection.filter(|_| !blank) {
        let gain = bonus.bonus(ctx.server_name(), || ctx.advancement());
        total += i32::from(gain);
        if gain != 0 {
            observe(Source::Printed, gain);
        }
    }
    if let Some(bonus) = rule.strength.filter(|_| !blank) {
        let own = bonus(ctx);
        total += i32::from(own);
        if let Some(label) = rule.ice.and_then(|ice| ice.server_label)
            && let Some(site) = ctx.server_name()
        {
            observe(Source::Server(label(own), site), own);
        } else if own != 0 {
            observe(Source::Printed, own);
        }
    }
    Some(total)
}

fn virus_bonus(modifier: Modifier, viruses: i16) -> Option<i16> {
    if let Modifier::IceStrengthPerVirus(rate) = modifier {
        Some(viruses.saturating_mul(rate))
    } else {
        None
    }
}

fn host_bonus(modifier: Modifier, power: i16) -> Option<i16> {
    match modifier {
        Modifier::HostStrength(n) => Some(n),
        Modifier::HostStrengthPerPower(rate) => Some(rate * power),
        _ => None,
    }
}

fn server_bonus(modifier: Modifier, advanced: bool) -> Option<i16> {
    match modifier {
        Modifier::IceStrengthHere(n) => Some(n),
        Modifier::AdvancedIceStrengthHere(n) if advanced => Some(n),
        _ => None,
    }
}

fn global_bonus(
    modifier: Modifier,
    credits: i16,
    has_type: impl FnOnce(&str) -> bool,
) -> Option<i16> {
    match modifier {
        Modifier::IceStrengthPerCredits { minimum, step } if credits >= minimum => {
            credits.checked_div(step)
        }
        Modifier::AllIceStrength(n) => Some(n),
        Modifier::IceStrengthOf(subtype, n) if has_type(subtype) => Some(n),
        _ => None,
    }
}

/// Price the same public source before and during the encounter. Apply
/// immunity to each value independently, before taking the difference.
fn contribution(
    adjust: fn(StrengthTarget) -> i16,
    target: StrengthTarget,
    can_lower: impl Fn() -> bool,
    pending: Option<&mut i64>,
) -> (i16, Option<super::BoostDuration>) {
    let value = |encountered| {
        let delta = adjust(StrengthTarget {
            encountered,
            ..target
        });
        if delta < 0 && !can_lower() { 0 } else { delta }
    };
    let amount = value(target.encountered);
    if !target.encountered
        && let Some(change) = pending
    {
        *change += i64::from(value(true)) - i64::from(amount);
    }
    let duration = (amount != 0 && target.encountered && value(false) != amount)
        .then_some(super::BoostDuration::Encounter);
    (amount, duration)
}

fn evaluate(
    ctx: Context<'_>,
    mut observe: impl FnMut(Source<'_>, i16),
    mut encounter_delta: Option<&mut i64>,
) -> Option<i16> {
    let (g, card) = (ctx.game, ctx.card);
    let rule = definition(card.id)?;
    let mut total = printed(card.id, &ctx, g.suppressed(card.uid), &mut observe)?;
    let breaker = card.id.card().has_subtype("icebreaker");
    if (card.virus > 0 && rule.ice.is_some()) || breaker {
        for source in g.rig.iter().filter(|p| p.faceup) {
            for modifier in definition(source.id).into_iter().flat_map(|d| d.modifiers) {
                let delta = match *modifier {
                    Modifier::BreakerStrengthOf(subtype, n)
                        if breaker && card.id.card().has_subtype(subtype) =>
                    {
                        n
                    }
                    _ if rule.ice.is_some() => {
                        let Some(value) = virus_bonus(*modifier, card.virus) else {
                            continue;
                        };
                        value
                    }
                    _ => continue,
                };
                if g.suppressed(source.uid) {
                    break;
                }
                observe(Source::Contributor(source, None), delta);
                total += i32::from(delta);
            }
        }
    }
    let attack = ctx.attack();
    if breaker && attack.is_some_and(|r| r.run_effects().derezzed_ice) {
        for (source, modifier) in g.agenda_modifiers() {
            if let Modifier::BreakerStrengthAfterIceDerez(delta) = modifier {
                total += i32::from(delta);
                observe(
                    Source::Contributor(source, Some(super::BoostDuration::Run)),
                    delta,
                );
            }
        }
    }
    let intrinsic = total;
    {
        for p in g
            .hosted
            .iter()
            .filter(|p| p.is_condition() && p.host == Some(card.uid))
        {
            for m in g.live_text(p).into_iter().flat_map(|d| d.modifiers) {
                let Some(n) = host_bonus(*m, p.power) else {
                    continue;
                };
                if n != 0 {
                    total += i32::from(n);
                    observe(Source::Contributor(p, None), n);
                }
            }
        }
    }
    let mut turn: i16 = g
        .runner_state
        .turn_effects
        .strength
        .iter()
        .filter(|(uid, _)| *uid == card.uid)
        .map(|&(_, n)| n)
        .sum();
    for &(uid, count) in &g.runner_state.turn_effects.grip {
        if uid == card.uid && g.attached_modifier(uid, Modifier::HostTurnPump) {
            turn = turn.saturating_add(count.saturating_mul(ctx.grip()));
        }
    }
    for pump in g
        .runner_state
        .turn_effects
        .pumps
        .iter()
        .filter(|p| p.target == card.uid)
    {
        let source = match pump.duration(g) {
            Some(super::BoostDuration::Turn) => {
                turn += pump.amount;
                continue;
            }
            Some(super::BoostDuration::Run) => Source::Run,
            Some(super::BoostDuration::Encounter) => Source::Encounter,
            _ => continue,
        };
        total += i32::from(pump.amount);
        observe(source, pump.amount);
    }
    for grant in &g.turn_effects.power_boosts {
        turn = turn.saturating_add(grant.bonus(g, card.uid));
    }
    if turn != 0 {
        observe(Source::Turn, turn);
        total += i32::from(turn);
    }
    if rule.ice.is_some()
        && let Some(site) = ctx.server()
    {
        if let Some((_, n)) = attack.and_then(|r| {
            r.run_effects()
                .server_strength
                .iter()
                .find(|(id, _)| *id == site.id)
        }) {
            total += i32::from(*n);
            observe(Source::Run, *n);
        }
        for source in g.corp_sources() {
            for modifier in definition(g.ability_print(source))
                .into_iter()
                .flat_map(|d| d.modifiers)
            {
                let Some(delta) =
                    global_bonus(*modifier, g.corp.credits, |name| g.ice_has_type(card, name))
                else {
                    continue;
                };
                if g.suppressed(source.uid) {
                    break;
                }
                total += i32::from(delta);
                observe(Source::Contributor(source, None), delta);
            }
        }
        for source in site
            .root
            .iter()
            .chain(&site.ice)
            .filter(|p| p.rezzed && !g.suppressed(p.uid))
        {
            for modifier in definition(source.id)?.modifiers {
                let Some(bonus) = server_bonus(*modifier, card.advancement > 0) else {
                    continue;
                };
                total += i32::from(bonus);
                observe(Source::Contributor(source, None), bonus);
            }
        }
    }
    if g.heist.is_some() {
        total += i32::from(crate::heist::systems::strength(g, card, &mut observe));
    }
    if let Some(window) = &g.run {
        let run = window.run_effects();
        let history = window.break_history();
        if let Some(&(_, n)) = window
            .allowances
            .encounter_bonus
            .iter()
            .find(|(id, _)| *id == card.uid)
        {
            let duration = if g.attached_modifier(card.uid, Modifier::HostRetainsBoost) {
                Source::Run
            } else {
                Source::Encounter
            };
            observe(duration, n);
            total += i32::from(n);
        }
        let retained = window.host_boosts(card.uid);
        if retained != 0 && g.attached_modifier(card.uid, Modifier::HostRetainsBoost) {
            observe(Source::Run, retained);
            total += i32::from(retained);
        }
        if let Some(&(_, count)) = history.grip_boosts.iter().find(|(id, _)| *id == card.uid) {
            let n = count.saturating_mul(ctx.grip());
            observe(Source::Run, n);
            total += i32::from(n);
        }
        if let Some(&(_, n)) = history.event_bonuses.iter().find(|(id, _)| *id == card.uid)
            && let Some(event) = window.effect_owner().source.and_then(|uid| g.piece(uid))
        {
            observe(
                Source::Contributor(event, Some(super::BoostDuration::Run)),
                n,
            );
            total += i32::from(n);
        }
        if let Some(&(_, n)) = history.bonuses.iter().find(|(id, _)| *id == card.uid) {
            observe(Source::Run, n);
            total += i32::from(n);
        }
        let delta = if rule.ice.is_some() {
            if window.ice == Some(card.uid) {
                let bonus = window.pending_strength();
                if bonus != 0 {
                    observe(Source::Encounter, bonus);
                    total += i32::from(bonus);
                }
            }
            for &(target, bonus) in &run.ice_strength {
                if target == card.uid {
                    observe(Source::Run, bonus);
                    total += i32::from(bonus);
                }
            }
            if window.ice == Some(card.uid) && !g.cannot_lower(card) {
                let loss =
                    i32::from(window.weakened) + if window.zero_intrinsic { intrinsic } else { 0 };
                crate::bounded_stat(-loss)
            } else {
                0
            }
        } else {
            window
                .boosts
                .iter()
                .find(|(uid, _)| *uid == card.uid)
                .map_or(0, |(_, n)| *n)
        };
        if delta != 0 {
            let source = if g.pump_retention(card.uid).is_some() {
                Source::Run
            } else {
                Source::Encounter
            };
            observe(source, delta);
            total += i32::from(delta);
        }
    }
    for source in g.rig.iter().filter(|p| p.faceup) {
        let Some(adjust) = definition(source.id).and_then(|d| d.modify_strength) else {
            continue;
        };
        if g.suppressed(source.uid) {
            continue;
        }
        let host = source.host;
        let target = StrengthTarget {
            // Choosing which rows to break is still part of the encounter.
            encountered: g.run.as_ref().is_some_and(|r| {
                r.ice == Some(card.uid)
                    && matches!(r.phase, super::Window::EncounterIce | super::Window::Break)
            }),
            card: card.id.card(),
            host: host == Some(card.uid),
            hosted: card.host == Some(source.uid),
            protects_host_server: host.is_some_and(|uid| {
                ctx.server()
                    .is_some_and(|s| s.ice.iter().any(|p| p.uid == uid))
            }),
            viruses: g.viruses(source),
        };
        let pending = encounter_delta
            .as_deref_mut()
            .filter(|_| rule.ice.is_some() && card.rezzed);
        let (amount, duration) = contribution(adjust, target, || !g.cannot_lower(card), pending);
        if amount != 0 {
            observe(Source::Contributor(source, duration), amount);
            total += i32::from(amount);
        }
    }
    Some(crate::bounded_stat(total))
}
