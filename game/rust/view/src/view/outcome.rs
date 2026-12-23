use crate::{DamageType, Finish, Outcome, Side};

pub(super) fn project(g: &crate::Game, winner: crate::GameResult, out: &mut serde_json::Value) {
    out["winner"] = winner.name().into();
    if let Some(reason) = &g.reason {
        out["reason"] = super::win_label(reason).unwrap_or(reason).into();
        out["winCondition"] = reason.as_str().into();
        if let Some(result) = g.outcome.as_deref() {
            describe(result, out, reason);
        }
    }
}

/// Public facts do not require the journal. Private card actions and
/// receipt numbers are projected separately against the seat transcript.
pub(super) fn describe(outcome: &Outcome, view: &mut serde_json::Value, reason: &str) {
    use serde_json::json;
    let rule = match &outcome.detail {
        Finish::Agenda {
            source,
            previous,
            from,
        } => {
            let mut award = json!({"source":source.name(),"previous":previous});
            if let Some(server) = from.origin(Side::Corp) {
                award["from"] = server.into();
            }
            view["agendaWin"] = award;
            "points"
        }
        Finish::FailedDraw(count) => {
            view["failedDraw"] = (*count).into();
            "draw"
        }
        Finish::Damage {
            kind,
            amount,
            grip,
            tags,
        } => {
            let ty = match kind {
                DamageType::Meat => "meat",
                DamageType::Core => "core",
                DamageType::Net => "net",
            };
            view["flatline"] =
                json!({"kind":"damage","type":ty,"amount":amount,"grip":grip,"tags":tags});
            "damage"
        }
        Finish::HandSize(limit) => {
            view["flatline"] = json!({"kind":"handSize","limit":limit});
            "discard"
        }
        Finish::Other => match reason {
            "points" | "concession" => reason,
            "turnEnded" => "turn",
            "puzzleSolved" => "puzzle",
            _ => "effect",
        },
    };
    view["resultCause"] = if outcome.origin.is_some_and(|o| o.cause.source().is_some()) {
        json!({"kind":"hidden"})
    } else {
        json!({"kind":"rule","rule":rule})
    };
}
