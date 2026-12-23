//! Use the same contributions for legal breaks and for seat projections.
//! Quoting a break needs only the total, so the observer can compile away.
use super::{Game, Piece, Uid, breakers, definition};
use trace7_cards::{Modifier, Pump, ice::Strength};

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

    // A nested breach changes the access cursor without ending the
    // attack. A forced encounter still owns its own ice and boosts.
    fn attack(&self) -> Option<&super::Run> {
        let current = self.game.run.as_ref()?;
        Some(if current.ice.is_some() {
            current
        } else {
            current.attack().unwrap_or(current)
        })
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
            .is_some_and(|p| {
                p.id.card().kind == crate::Kind::Event && p.id.card().has_subtype("run")
            })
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
    fn virtual_resources(&self) -> usize {
        self.game
            .rig
            .iter()
            .filter(|p| {
                p.faceup
                    && p.id.card().kind == crate::Kind::Resource
                    && p.id.card().has_subtype("virtual")
            })
            .count()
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
        self.attack().map_or(0, |r| r.matching_stack)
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
        self.attack().is_some_and(|r| r.click_lost > 0)
    }
    fn broke_with_clicks(&self) -> bool {
        self.attack().is_some_and(|r| r.clicks_to_break)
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
    Contributor(&'a Piece),
    Server(&'static str, &'a str),
    Run,
    Encounter,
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

fn evaluate(
    ctx: Context<'_>,
    mut observe: impl FnMut(Source<'_>, i16),
    mut encounter_delta: Option<&mut i64>,
) -> Option<i16> {
    let (g, card) = (ctx.game, ctx.card);
    let rule = definition(card.id)?;
    // A variable-strength breaker can have no numeric printed value.
    // Its live strength still participates in encounters.
    // A tag-based printed value can already fill the signed stat range.
    // Add modifiers at full width before bounding the displayed result.
    let mut total = i32::from(match card.id.card().strength {
        Some(base) => base,
        None if rule.strength.is_some() => 0,
        None => return None,
    });
    // The board lists the card's own contribution before external
    // modifiers, including the HQ finale's grid shift.
    let blank = rule.ice.is_some() && g.silenced_by_host(card.uid);
    if let Some(bonus) = rule.protection.filter(|_| !blank)
        && let Some(site) = ctx.server()
    {
        let gain = bonus.bonus(&site.id);
        total += i32::from(gain);
        if gain != 0 {
            observe(Source::Printed, gain);
        }
    }
    if let Some(bonus) = rule.strength.filter(|_| !blank) {
        let own = bonus(&ctx);
        total += i32::from(own);
        if let Some(label) = rule.ice.and_then(|ice| ice.server_label)
            && let Some(site) = ctx.server()
        {
            observe(Source::Server(label(own), &site.id), own);
        } else if own != 0 {
            observe(Source::Printed, own);
        }
    }
    let breaker = card.id.card().has_subtype("icebreaker");
    if (card.virus > 0 && rule.ice.is_some()) || breaker {
        for source in g.rig.iter().filter(|p| p.faceup && !g.suppressed(p.uid)) {
            for modifier in definition(source.id).into_iter().flat_map(|d| d.modifiers) {
                let delta = match *modifier {
                    Modifier::IceStrengthPerVirus(rate) if rule.ice.is_some() => {
                        card.virus.saturating_mul(rate)
                    }
                    Modifier::BreakerStrengthOf(subtype, n)
                        if breaker && card.id.card().has_subtype(subtype) =>
                    {
                        n
                    }
                    _ => continue,
                };
                observe(Source::Contributor(source), delta);
                total += i32::from(delta);
            }
        }
    }
    let attack = ctx.attack();
    if breaker && attack.is_some_and(|r| r.derezzed_ice) {
        for source in &g.corp.scored {
            for modifier in definition(source.id).into_iter().flat_map(|d| d.modifiers) {
                if let Modifier::BreakerStrengthAfterIceDerez(delta) = *modifier {
                    total += i32::from(delta);
                    observe(Source::Contributor(source), delta);
                }
            }
        }
    }
    let intrinsic = total;
    {
        for p in g.hosted.iter().filter(|p| {
            p.faceup
                && p.host == Some(card.uid)
                && matches!(
                    p.id.card().kind,
                    crate::Kind::Event | crate::Kind::Operation
                )
        }) {
            for m in definition(p.id).into_iter().flat_map(|d| d.modifiers) {
                let n = match *m {
                    Modifier::HostStrength(n) => n,
                    Modifier::HostStrengthPerPower(rate) => rate * p.power,
                    _ => continue,
                };
                if n != 0 {
                    total += i32::from(n);
                    observe(Source::Contributor(p), n);
                }
            }
        }
    }
    let mut turn: i16 = g
        .runner_state
        .turn_strength
        .iter()
        .filter(|(uid, _)| *uid == card.uid)
        .map(|&(_, n)| n)
        .sum();
    if !g.runner_state.turn_pump.is_empty()
        && g.attached_modifier(card.uid, trace7_cards::Modifier::HostTurnPump)
    {
        turn += g
            .runner_state
            .turn_pump
            .iter()
            .filter(|&&(uid, _)| uid == card.uid)
            .map(|&(_, n)| n)
            .sum::<i16>();
    }
    for &(_, source) in g
        .power_boosts
        .iter()
        .filter(|(target, _)| *target == card.uid)
    {
        let added = g
            .corp_targets()
            .find(|p| p.uid == source)
            .map_or(0, |p| p.power);
        turn = turn.saturating_add(added.saturating_add(1));
    }
    if turn != 0 {
        observe(Source::Turn, turn);
        total += i32::from(turn);
    }
    if rule.ice.is_some()
        && let Some(site) = ctx.server()
    {
        if let Some((_, n)) =
            attack.and_then(|r| r.server_strength.iter().find(|(id, _)| *id == site.id))
        {
            total += i32::from(*n);
            observe(Source::Run, *n);
        }
        for source in g.corp_sources().filter(|p| !g.suppressed(p.uid)) {
            for modifier in definition(source.id).into_iter().flat_map(|d| d.modifiers) {
                if let Modifier::IceStrengthPerCredits { minimum, step } = *modifier
                    && g.corp.credits >= minimum
                    && let Some(n) = g.corp.credits.checked_div(step)
                {
                    total += i32::from(n);
                    observe(Source::Contributor(source), n);
                }
                if let Modifier::AllIceStrength(n) = modifier {
                    total += i32::from(*n);
                    observe(Source::Contributor(source), *n);
                }
                if let Modifier::IceStrengthOf(subtype, n) = modifier
                    && g.ice_has_type(card, subtype)
                {
                    total += i32::from(*n);
                    observe(Source::Contributor(source), *n);
                }
            }
        }
        for source in site
            .root
            .iter()
            .chain(&site.ice)
            .filter(|p| p.rezzed && !g.suppressed(p.uid))
        {
            for modifier in definition(source.id)?.modifiers {
                let bonus = match modifier {
                    Modifier::IceStrengthHere(n) => *n,
                    Modifier::AdvancedIceStrengthHere(n) if card.advancement > 0 => *n,
                    _ => continue,
                };
                total += i32::from(bonus);
                observe(Source::Contributor(source), bonus);
            }
        }
    }
    if g.heist.is_some() {
        total += i32::from(crate::heist::systems::strength(g, card, &mut observe));
    }
    if let Some(run) = attack {
        if let Some(&(_, n)) = run
            .breaks
            .encounter_bonus
            .iter()
            .find(|(id, _)| *id == card.uid)
        {
            observe(Source::Encounter, n);
            total += i32::from(n);
        }
        if !run.retained_boosts.is_empty()
            && g.attached_modifier(card.uid, trace7_cards::Modifier::HostRetainsBoost)
        {
            let amount = run
                .retained_boosts
                .iter()
                .filter(|&&(uid, _)| uid == card.uid)
                .map(|&(_, n)| n)
                .sum::<i16>();
            if amount != 0 {
                observe(Source::Run, amount);
                total += i32::from(amount);
            }
        }
        if let Some(&(_, count)) = run
            .breaks
            .grip_boosts
            .iter()
            .find(|(id, _)| *id == card.uid)
        {
            let n = count.saturating_mul(ctx.grip());
            observe(Source::Run, n);
            total += i32::from(n);
        }
        if let Some(&(_, n)) = run
            .breaks
            .event_bonuses
            .iter()
            .find(|(id, _)| *id == card.uid)
            && let Some(event) = run.source.and_then(|uid| g.piece(uid))
        {
            observe(Source::Contributor(event), n);
            total += i32::from(n);
        }
        if let Some(&(_, n)) = run.breaks.bonuses.iter().find(|(id, _)| *id == card.uid) {
            observe(Source::Run, n);
            total += i32::from(n);
        }
        let delta = if rule.ice.is_some() {
            if run.ice == Some(card.uid) {
                let bonus = run.pending_strength();
                if bonus != 0 {
                    observe(Source::Run, bonus);
                    total += i32::from(bonus);
                }
            }
            for &(target, bonus) in &run.ice_strength {
                if target == card.uid {
                    observe(Source::Run, bonus);
                    total += i32::from(bonus);
                }
            }
            if run.ice == Some(card.uid)
                && !(card.rezzed && !blank && rule.modifiers.contains(&Modifier::CannotLower))
            {
                let loss = i32::from(run.weakened) + if run.zero_intrinsic { intrinsic } else { 0 };
                crate::bounded_stat(-loss)
            } else {
                0
            }
        } else {
            run.boosts
                .iter()
                .find(|(uid, _)| *uid == card.uid)
                .map_or(0, |(_, n)| *n)
        };
        if delta != 0 {
            let source = if super::breakers::long_pump(g, card.uid) {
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
        let target = trace7_cards::ice::StrengthTarget {
            // Choosing which rows to break is still part of the encounter.
            encountered: attack.is_some_and(|r| {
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
        let value = |t| {
            let delta = adjust(t);
            if delta < 0 && card.rezzed && !blank && rule.modifiers.contains(&Modifier::CannotLower)
            {
                0
            } else {
                delta
            }
        };
        let amount = value(target);
        if let Some(change) = encounter_delta.as_deref_mut()
            && !target.encountered
            && rule.ice.is_some()
            && card.rezzed
        {
            let during = value(trace7_cards::ice::StrengthTarget {
                encountered: true,
                ..target
            });
            *change += i64::from(during) - i64::from(amount);
        }
        if amount != 0 {
            observe(Source::Contributor(source), amount);
            total += i32::from(amount);
        }
    }
    Some(crate::bounded_stat(total))
}
