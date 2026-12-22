//! Use the same contributions for legal breaks and for seat projections.
//! Quoting a break needs only the total, so the observer can compile away.
use super::{Game, Piece, Uid, breakers, central, definition};
use trace7_cards::{Modifier, Pump, ice::Strength};

struct Context<'a> {
    game: &'a Game,
    card: &'a Piece,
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
        self.card.virus
    }
    fn power(&self) -> i16 {
        self.card.power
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
    fn only_ice(&self) -> bool {
        self.server().is_some_and(|s| s.ice.len() == 1)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Source<'a> {
    Printed,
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
    let mut total = card.id.card().strength?;
    let rule = definition(card.id)?;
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
    if let Some(run) = &g.run {
        let delta = if rule.ice.is_some() {
            if run.ice == Some(card.uid) {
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
    Some(total)
}
