//! The board and its result caption link to the same authorized event.
use super::{Cause, Events, Game, Report, Side, Value, json};
use trace7_live::manual::Receipt;
use trace7_live::manual::{Finish, Origin};

pub(super) fn action(g: &Game, origin: Origin, uid: &str) -> Option<Value> {
    let (kind, source) = match origin.cause {
        Cause::Card(p) => ("ability", p),
        Cause::Play(p) => ("play", p),
        Cause::Subroutine(p) => ("subroutine", p),
        Cause::Access(_)
        | Cause::CardOnly(_)
        | Cause::PrintOnly(_)
        | Cause::Expend(_)
        | Cause::Rule(_) => {
            return None;
        }
    };
    Some(
        json!({"kind":kind,"key":g.journal_action(origin.invocation),"id":source.print.name(),"uid":uid}),
    )
}

impl Report {
    pub(in super::super) fn bind_result_line(&mut self, game: &Game, view: &Value) {
        let Some(outcome) = game.outcome.as_deref() else {
            return;
        };
        let Some(line) = self.rows.last_mut().filter(|r| r["kind"] == "result") else {
            return;
        };
        if let Some(link) = outcome
            .receipt
            .and_then(|id| self.links.active.get(&Receipt::Event(id)))
        {
            line["cause"] = link.cause(game);
        } else if let Some(cause) = view.get("resultCause") {
            line["cause"] = cause.clone();
        }
        if let Some(action) = view.get("resultAction") {
            line["action"] = action.clone();
        }
    }

    pub(in super::super) fn project_result(
        &self,
        events: &Events<'_>,
        game: &Game,
        viewer: Side,
        view: &mut Value,
    ) {
        let Some(outcome) = game.outcome.as_deref() else {
            return;
        };
        let link = outcome
            .receipt
            .and_then(|id| self.links.active.get(&Receipt::Event(id)));
        if let Some(link) = link {
            view["resultCause"] = link.cause(game);
            if matches!(outcome.detail, Finish::Agenda { .. }) {
                view["agendaWin"]["at"] = link.at.into();
                view["agendaWin"]["event"] = link.reference(game);
            }
        }
        let Some(origin) = outcome.origin else { return };
        let Some(card) = origin.cause.source() else {
            return;
        };
        // An additional play cost may be lethal before the card is played.
        // Both players know the cost's print, never its private hand handle.
        if origin.cause.print_only() {
            if matches!(outcome.detail, Finish::Damage { .. }) {
                view["flatline"]["source"] = card.print.name().into();
            }
            return;
        }
        let uid = events.handle(card);
        let play = matches!(origin.cause, Cause::Play(_))
            .then(|| {
                self.links
                    .active
                    .get(&Receipt::Invocation(origin.invocation))
            })
            .flatten();
        if play.is_none() && !events.knows_origin(viewer, origin) {
            return;
        }
        if matches!(outcome.detail, Finish::Damage { .. }) {
            view["flatline"]["source"] = card.print.name().into();
        }
        if link.is_none() {
            let mut cause = super::card_cause(origin, card, uid);
            if let Some(play) = play {
                cause["playEvent"] = play.reference(game);
            }
            view["resultCause"] = cause;
        }
        if let Some(action) = action(game, origin, uid) {
            view["resultAction"] = action;
        }
    }
}
