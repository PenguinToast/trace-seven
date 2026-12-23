//! The board and its result caption link to the same authorized event.
use super::{Events, Game, Report, Side, Value};
use trace7_live::manual::{Finish, Receipt};

impl Report {
    pub(in super::super) fn caption_result(&mut self, row: Value) {
        self.result_caption = Some(self.rows.len());
        self.caption(row);
    }

    pub(in super::super) fn project_result(
        &mut self,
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
        let source = outcome
            .origin
            .filter(|origin| origin.cause.source().is_some())
            .map(|origin| {
                let entry = outcome
                    .receipt
                    .and_then(|id| events.journal.iter().find(|e| e.id == id));
                self.links.disclose(game, events, viewer, origin, entry)
            });
        if let Some(link) = link
            && matches!(outcome.detail, Finish::Agenda { .. })
        {
            view["agendaWin"]["at"] = link.at.into();
            view["agendaWin"]["event"] = link.reference(game);
        }
        if matches!(outcome.detail, Finish::Damage { .. })
            && let Some(print) = source.and_then(|s| s.print())
        {
            view["flatline"]["source"] = print.name().into();
        }
        // The board and terminal line share one authorization. The base
        // view supplies a public rule label only for a result with no
        // causal card or event. No action is imported from that view.
        let cause = link
            .map(|l| l.cause(game))
            .or_else(|| source.map(|s| s.linked_cause(game)))
            .or_else(|| view["resultCause"]["rule"].as_str().map(super::rule));
        let action = source.and_then(|s| s.action(game));
        if let Some(line) = self.result_caption.and_then(|i| self.rows.get_mut(i)) {
            if let Some(cause) = &cause {
                line["cause"] = cause.clone();
            }
            if let Some(action) = &action {
                line["action"] = action.clone();
            }
        }
        if let Some(cause) = cause {
            view["resultCause"] = cause;
        }
        if let Some(action) = action {
            view["resultAction"] = action;
        } else if let Some(board) = view.as_object_mut() {
            board.remove("resultAction");
        }
    }
}
