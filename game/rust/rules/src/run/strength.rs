//! Use the same contributions for legal breaks and for seat projections.
//! Quoting a break needs only the total, so the observer can compile away.
use super::{Game, Piece, Uid, breakers, central, definition};
use trace7_cards::{Modifier, Pump, ice::Strength};

pub(crate) struct Context<'a> {
    pub(crate) game: &'a Game,
    pub(crate) card: &'a Piece,
}

impl Context<'_> {
    fn server(&self) -> Option<&crate::Server> {
        self.game
            .servers
            .iter()
            .find(|s| s.ice.iter().any(|ice| ice.uid == self.card.uid))
    }
}

impl Strength for Context<'_> {
    fn advancement(&self) -> i16 {
        self.card.advancement
    }
    fn viruses(&self) -> i16 {
        self.game.viruses(self.card)
    }
    fn power(&self) -> i16 {
        self.card.power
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
        (crate::runner::max_memory(self.game) - crate::runner::memory(self.game)).max(0)
    }
    fn heap_subtype(&self, subtype: &str) -> i16 {
        self.game
            .runner
            .discard
            .iter()
            .filter(|p| p.id.card().has_subtype(subtype))
            .count() as i16
    }
    fn protects_remote(&self) -> bool {
        self.server().is_some_and(|s| !central(&s.id))
    }
    fn server_name(&self) -> Option<&str> {
        self.server().map(|s| s.id.as_str())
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
            .flat_map(|s| &s.ice)
            .filter(|p| p.rezzed && self.game.ice_has_type(p, subtype))
            .count() as i16
    }
    fn hand(&self) -> usize {
        self.game.corp.hand.len()
    }
    fn tagged(&self) -> bool {
        self.game.runner.tags > 0
    }
    fn tags(&self) -> i16 {
        i16::from(self.game.runner.tags)
    }
    fn broke_with_clicks(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| r.clicks_to_break)
    }
    fn threat(&self) -> i16 {
        self.game.runner.points.max(self.game.corp.points)
    }
    fn grip(&self) -> i16 {
        self.game.runner.hand.len() as i16
    }
    fn programs(&self) -> i16 {
        self.game
            .rig
            .iter()
            .filter(|p| p.faceup && p.id.card().kind == crate::Kind::Program)
            .count() as i16
    }
    fn attacked_ice(&self) -> i16 {
        self.game
            .run
            .as_ref()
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
        usize::from(self.game.bad_pub)
    }
    fn corp_points(&self) -> i16 {
        self.game.corp.points
    }
    fn only_ice(&self) -> bool {
        self.server().is_some_and(|s| s.ice.len() == 1)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Source<'a> {
    Finale(&'static str),
    Printed,
    Card(crate::PrintId),
    Server(&'static str, &'a str),
    Run,
    Encounter,
}

pub fn strength(g: &Game, uid: Uid) -> Option<i16> {
    with_sources(g, g.piece(uid)?, |_, _| {})
}

pub(crate) fn with_sources(
    g: &Game,
    card: &Piece,
    mut observe: impl FnMut(Source<'_>, i16),
) -> Option<i16> {
    let rule = definition(card.id)?;
    // A variable-strength breaker can have no numeric printed value.
    // Its live strength still participates in encounters.
    let mut total = match card.id.card().strength {
        Some(base) => base,
        None if rule.strength.is_some() => 0,
        None => return None,
    };
    // The board lists the card's own contribution before external
    // modifiers, including the HQ finale's grid shift.
    if let Some(bonus) = rule.strength {
        let ctx = Context { game: g, card };
        let own = bonus(&ctx);
        total += own;
        if let Some(label) = rule.ice.and_then(|ice| ice.server_label)
            && let Some(site) = ctx.server()
        {
            observe(Source::Server(label(own), &site.id), own);
        } else if own != 0 {
            observe(Source::Printed, own);
        }
    }
    if rule.ice.is_some()
        && let Some(site) = (Context { game: g, card }).server()
    {
        for source in &g.corp.scored {
            for modifier in definition(source.id).into_iter().flat_map(|d| d.modifiers) {
                if let Modifier::IceStrengthOf(subtype, n) = modifier
                    && g.ice_has_type(card, subtype)
                {
                    total += *n;
                    observe(Source::Card(source.id), *n);
                }
            }
        }
        for source in site
            .root
            .iter()
            .filter(|p| p.rezzed && !g.suppressed(p.uid))
        {
            for modifier in definition(source.id)?.modifiers {
                let bonus = match modifier {
                    Modifier::IceStrengthHere(n) => *n,
                    Modifier::AdvancedIceStrengthHere(n) if card.advancement > 0 => *n,
                    _ => continue,
                };
                total += bonus;
                observe(Source::Card(source.id), bonus);
            }
        }
    }
    if g.heist.is_some() {
        total += crate::heist::systems::strength(g, card, &mut observe);
    }
    if let Some(run) = &g.run {
        if let Some(&(_, n)) = run
            .breaks
            .encounter_bonus
            .iter()
            .find(|(id, _)| *id == card.uid)
        {
            observe(Source::Encounter, n);
            total += n;
        }
        if let Some(&(_, n)) = run.breaks.bonuses.iter().find(|(id, _)| *id == card.uid) {
            observe(Source::Run, n);
            total += n;
        }
        let delta = if rule.ice.is_some() {
            for &(target, bonus) in &run.ice_strength {
                if target == card.uid {
                    observe(Source::Run, bonus);
                    total += bonus;
                }
            }
            if run.ice == Some(card.uid)
                && !(card.rezzed && rule.modifiers.contains(&Modifier::CannotLower))
            {
                -run.weakened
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
            let source = if rule.modifiers.contains(&Modifier::RunLongStrength) {
                Source::Run
            } else {
                Source::Encounter
            };
            observe(source, delta);
            total += delta;
        }
    }
    for source in g.rig.iter().filter(|p| p.faceup) {
        let Some(adjust) = definition(source.id).and_then(|d| d.modify_strength) else {
            continue;
        };
        let host = source.host;
        let amount = adjust(trace7_cards::ice::StrengthTarget {
            encountered: g
                .run
                .as_ref()
                .is_some_and(|r| r.phase == super::Window::EncounterIce && r.ice == Some(card.uid)),
            card: card.id.card(),
            host: host == Some(card.uid),
            protects_host_server: host.is_some_and(|uid| {
                (Context { game: g, card })
                    .server()
                    .is_some_and(|s| s.ice.iter().any(|p| p.uid == uid))
            }),
            viruses: g.viruses(source),
        });
        if amount != 0
            && !(amount < 0 && card.rezzed && rule.modifiers.contains(&Modifier::CannotLower))
        {
            observe(Source::Card(source.id), amount);
            total += amount;
        }
    }
    Some(total)
}
