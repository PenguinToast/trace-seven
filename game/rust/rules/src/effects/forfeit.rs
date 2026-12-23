//! Both seats select from their own score area. Retain the physical choices
//! until the whole payment is known, including across a save or interruption.
use super::*;
use cards::Forfeit;

fn eligible(g: &Game, request: Forfeit) -> impl Iterator<Item = Uid> + '_ {
    g.player(request.actor())
        .forfeitable_agendas()
        .map(|p| p.uid)
        .filter(|uid| !g.selected.contains(uid))
}

pub(super) fn remaining(g: &Game, request: Forfeit) -> usize {
    let left = request.count().saturating_sub(g.selected.len());
    eligible(g, request).take(left).count()
}

impl Game {
    /// The selection, its price and its continuation all belong to the same
    /// invocation. Also bind a partial group's actual size when signing it.
    pub(crate) fn forfeit_terms(
        &self,
        source: Uid,
        request: Forfeit,
        decline: bool,
    ) -> Option<(Source, cards::forfeit::Outcome, Option<Effect>)> {
        let p = self.piece(source)?;
        let paid = if decline {
            0
        } else {
            self.selected.len() + remaining(self, request)
        };
        let outcome = cards::forfeit::Outcome { request, paid };
        let next = definition(self.ability_print(p)).and_then(|d| (d.after_forfeit)(outcome));
        Some((p.into(), outcome, next))
    }
}

pub(super) fn options(g: &Game, request: Forfeit, out: &mut Vec<Action>) {
    out.extend(eligible(g, request).map(Action::Select));
    if request.may_decline() {
        out.push(Action::Answer(false));
    }
}

pub(super) fn resolve(
    g: &mut Game,
    owner: Side,
    source: Uid,
    request: Forfeit,
    answer: Option<Action>,
) -> Result<()> {
    let declined = match answer {
        Some(Action::Select(uid)) if eligible(g, request).any(|id| id == uid) => {
            g.selected.push(uid);
            false
        }
        Some(Action::Answer(false)) if request.may_decline() => true,
        None => false,
        _ => return Err("Invalid forfeiture"),
    };
    if !declined && remaining(g, request) > 0 {
        return g.ask(request.actor(), owner, source, Effect::Forfeit(request));
    }

    let (_, outcome, next) = g
        .forfeit_terms(source, request, declined)
        .ok_or("Missing forfeiture source")?;
    let chosen = std::mem::take(&mut g.selected);
    if matches!(request, Forfeit::Cost(_) | Forfeit::Committed(_)) && chosen.is_empty() {
        return Err("Missing forfeiture cost");
    }
    if chosen.len() != outcome.paid
        || chosen.len() > request.count()
        || chosen
            .iter()
            .any(|&id| g.score_owner(id) != Some(request.actor()))
    {
        return Err("Invalid forfeiture group");
    }
    // Bind the result before changing either score. The queue is a stack,
    // so each actual departure and its reactions precede the follow-up.
    if let Some(next) = next {
        g.effects(owner, source, &[next])?;
    }
    if owner == Corp && request.actor() == Corp {
        for &uid in &chosen {
            g.rez_card_payment(source, uid, crate::AdditionalRez::Forfeit);
        }
    }
    g.forfeit_group(&chosen)
}
