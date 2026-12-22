//! Browser messages are authored against the same English keys and public
//! slots as engine/messages.ts. Never infer a name from the referee state.
mod cards;

use super::playback::messages::english;
use serde_json::{Value, json};
use trace7_live::manual::{
    Card, Game, Kind, ManualMatch, Payment, Phase, RowEffects, Side, card, id,
};

pub(super) fn msg(key: &str) -> Value {
    json!({"key":key})
}

pub(super) fn amount(key: &str, n: u64) -> Value {
    json!({"key":key,"args":{"0":n}})
}

pub(super) fn credits(n: u64) -> Value {
    amount("{0}₡", n)
}

fn slot(key: &str, part: Value) -> Value {
    json!({"key":key,"args":{"0":part}})
}

fn join(left: Value, right: Value, sep: &str) -> Value {
    json!({"key":"@join","args":{"0":left,"1":right,"separator":sep}})
}

fn parts(left: Value, right: Value) -> Value {
    join(left, right, " · ")
}

fn count(key: &str, n: u64) -> Value {
    json!({"key":key,"args":{"n":n}})
}

fn money(n: u64) -> Value {
    count(if n == 1 { "{n} credit" } else { "{n} credits" }, n)
}

fn clicks(n: u64) -> Value {
    count(if n == 1 { "{n} click" } else { "{n} clicks" }, n)
}

fn render(message: &Value) -> String {
    english(message).expect("authored browser message")
}

fn print(id_field: &Value) -> Option<&'static Card> {
    id_field.as_str().and_then(|s| id(s).ok()).map(card)
}

fn name(p: &Card) -> Value {
    // The display ID disambiguates titles shared with system cards.
    // Never pass an instance handle or a location as a design ID.
    json!({"key":"@card","args":{"0":p.title,"id":p.id}})
}

fn server(s: &str) -> Option<Value> {
    Some(match s {
        "hq" => msg("HQ"),
        "rd" => msg("R&D"),
        "archives" => msg("Archives"),
        "new" => msg("New remote"),
        _ => {
            let n = s.strip_prefix("remote")?;
            json!({"key":"Server {n}","args":{"n":n}})
        }
    })
}

pub(super) fn server_label(s: &str) -> String {
    server(s).as_ref().map(render).unwrap_or_else(|| s.into())
}

fn location(path: &Value) -> Option<Value> {
    let mut path = path.as_str()?.split('.');
    let site = server(path.next()?)?;
    let zone = match path.next()? {
        "root" => "root {0}",
        "ice" => "ice {0}",
        _ => return None,
    };
    Some(parts(
        site,
        amount(zone, path.next()?.parse::<u64>().ok()? + 1),
    ))
}

fn quote(a: &Value, message: Value) -> Value {
    let price = a["creditCost"]
        .as_u64()
        .map(credits)
        .unwrap_or_else(|| slot("{0}₡", "X".into()));
    parts(message, price)
}

// CR 9.8.3. A prefix, a row supplied by counters and an appended
// instruction can all coexist. The displayed row keeps its original
// position through a break, firing or change of instruction.
fn instruction(p: &Card, index: usize, total: usize, changes: RowEffects) -> Option<(Value, bool)> {
    let end = total.saturating_sub(changes.after);
    let row = index.saturating_sub(changes.before);
    let (label, granted) = if index < changes.before {
        ("Do 1 net damage. The Runner draws 1 card.", true)
    } else if index >= end {
        (
            "End the run unless the Runner trashes an installed card",
            true,
        )
    } else {
        match p.id.as_str() {
            "winchester" if row == 2 => ("Trace[3]. If successful, end the run.", true),
            "echo" => ("End the run.", true),
            "envelopment" if index + 1 < end => ("End the run.", true),
            "envelopment" => ("Trash this ice.", false),
            "starlit_knight" if row >= p.printed.labels.len() => ("End the run.", true),
            _ => (p.printed.labels.get(row)?.as_ref(), false),
        }
    };
    let bit = 1u64.checked_shl(index as u32).unwrap_or_default();
    let message = if changes.replaced & bit != 0 {
        slot(
            "{0} · 1 net damage instead.",
            slot("@card", "Bankhar".into()),
        )
    } else if changes.prevented & bit != 0 && label.to_ascii_lowercase().contains("end the run") {
        let prevented = msg("Can’t end the run this encounter.");
        if label == "End the run." {
            prevented
        } else {
            parts(msg(label), prevented)
        }
    } else {
        msg(label)
    };
    Some((message, granted))
}

pub(super) fn subroutines(face: &mut Value, changes: RowEffects) {
    let Some(p) = print(&face["id"]) else { return };
    let Some(rows) = face.get_mut("subs").and_then(Value::as_array_mut) else {
        return;
    };
    let total = rows.len();
    for (i, row) in rows.iter_mut().enumerate() {
        let (message, granted) = instruction(p, i, total, changes)
            .unwrap_or_else(|| (amount("#{0}", i as u64 + 1), false));
        *row = json!({"label":render(&message),"labelMessage":message,
            "broken":row[0]==1,"fired":row[1]==1});
        if granted {
            row["granted"] = true.into();
        }
    }
}

fn account(payment: &Payment) -> Value {
    payment
        .source
        .map(name)
        .unwrap_or_else(|| msg("Run credits"))
}

// The engine exposes the current ice only through an existing board slot.
// Out-of-run resolutions have no attacked server, and an ice removed while
// priority was open must not turn the next inner piece into the target.
pub(super) fn current_ice(state: &Game) -> Option<(&'static str, usize)> {
    let r = state.run.as_ref()?;
    if let Some(e) = &r.encounter {
        return Some((e.site.0, e.site.2));
    }
    if state.phase != Phase::ApproachIce {
        return None;
    }
    Some((r.server, r.position.checked_sub(1)?))
}

fn ice<'a>(state: &Game, view: &'a Value) -> Option<&'a Value> {
    let (site, index) = current_ice(state)?;
    let server = view["servers"]
        .as_array()?
        .iter()
        .find(|s| s["id"] == site)?;
    server["ice"].get(index)
}

fn question(state: &Game, view: &Value) -> Option<Value> {
    let actions = view["actions"].as_array()?;
    let first = actions.first()?;
    let purpose = first["pickPurpose"].as_str().unwrap_or_default();
    let focus = print(&view["focus"]["id"]);
    let runner = state.side == Side::Runner;
    Some(match state.phase {
        Phase::Mulligan => {
            let size = view[state.side.name()]["hand"].as_array()?.len();
            if size == 5 {
                msg("Keep these five cards or redraw once?")
            } else {
                parts(msg("Keep hand"), amount("Redraw {0}", size as u64))
            }
        }
        Phase::Discard => amount(
            "Discard down to {0} cards",
            state.hand_limit(state.side) as u64,
        ),
        Phase::Access => slot("Access · {0}", name(focus?)),
        Phase::SelectAccess => {
            let (site, next, total) = state.access_order(state.side)?;
            let count = if let Some(total) = total {
                json!({"key":"Choose access {0} of {1}","args":{"0":next,"1":total}})
            } else {
                amount("Choose access {0}", next as u64)
            };
            parts(server(site)?, count)
        }
        Phase::Break if first["subIndex"].is_number() => slot(
            "Break a subroutine · {0}",
            name(print(&ice(state, view)?["id"])?),
        ),
        _ if state.phase.name() != "choice" => return None,
        _ if first["mode"].is_number()
            && let Some(pay) = state.payment(state.side) =>
        {
            json!({"key":"Pay {0} · How many from {1} ({2} available)?",
                "args":{"0":money(pay.owed as u64),"1":account(&pay),"2":pay.available}})
        }
        _ if purpose == "order" => msg("Resolve which ability first?"),
        _ if purpose == "replace" => {
            let optional = actions.iter().any(|a| a["mode"] == "decline");
            msg(match (runner, optional) {
                (false, true) => "Trash an existing card before installing?",
                (false, false) => "Trash ice to afford this install",
                (true, true) => "Trash a program before installing?",
                (true, false) => "Free memory · Trash a program",
            })
        }
        _ if let Some(p) = focus.and_then(|p| cards::prompt(state, view, p, purpose)) => p,
        _ if purpose == "run" && first["mode"].is_string() => msg("Choose a server to run"),
        _ if purpose == "install" && first["server"].is_string() => {
            slot("Where should {0} be installed?", name(focus?))
        }
        _ if purpose == "hostOnIce" => slot("Choose ice to host {0}", name(focus?)),
        _ if purpose == "moveUpgrade" => slot("Move {0}?", name(focus?)),
        _ if purpose == "install" => msg("Choose a card to install"),
        _ if first["mode"].is_number() => msg("Choose a number"),
        _ if purpose == "mode" => msg("Choose one effect"),
        _ => focus.map(name).unwrap_or_else(|| msg("Choose one effect")),
    })
}

pub(super) fn prompt(state: &Game, side: Side, view: &mut Value) {
    if state.winner.is_none()
        && state.side == side
        && let Some(message) = question(state, view)
    {
        view["prompt"] = render(&message).into();
        view["promptMessage"] = message;
    }
}

fn progression(state: &Game, view: &Value) -> Option<Value> {
    let target = ice(state, view);
    Some(match state.phase {
        Phase::Jack if view["run"]["position"].as_u64()? > 1 => msg("Approach next ice"),
        Phase::Jack => slot("Approach {0}", server(view["run"]["server"].as_str()?)?),
        Phase::ApproachIce
            if state.side == Side::Corp && target.is_some_and(|f| f["rezzed"] != true) =>
        {
            msg("Leave unrezzed")
        }
        Phase::EncounterIce
            if state.side == Side::Runner
                && let Some(face) = target =>
        {
            let rows = face["subs"].as_array()?;
            let remaining = rows.iter().any(|s| s[0] == 0 && s[1] == 0);
            msg(if remaining {
                "Resolve remaining subroutines"
            } else {
                "Continue past ice"
            })
        }
        _ => msg("Pass priority"),
    })
}

fn pick(game: &ManualMatch, view: &Value, a: &Value) -> Option<Value> {
    let state = game.trusted_game();
    let purpose = a["pickPurpose"].as_str().unwrap_or_default();
    let p = print(&a["id"]);
    let focus = print(&view["focus"]["id"]);
    let source = focus.map_or("", |p| p.id.as_str());
    let site = a["server"].as_str().and_then(server);
    if let Some(sub) = a["subIndex"].as_u64() {
        let (site, slot_no) = current_ice(state)?;
        let ice = ice(state, view)?;
        let (message, _) = instruction(
            print(&ice["id"])?,
            sub as usize,
            ice["subs"].as_array()?.len(),
            state.row_effects(site, slot_no),
        )?;
        return Some(slot("↳ {0}", message));
    }
    if let Some(n) = a["mode"].as_u64() {
        return Some(if let Some(pay) = state.payment(state.side) {
            json!({"key":"{0}₡ from {1}","args":{"0":n,"1":account(&pay)}})
        } else if matches!(purpose, "psiBid" | "traceBid") {
            credits(n)
        } else if n == 0 && source == "devadatta_drone" {
            msg("None")
        } else {
            amount("{0}", n)
        });
    }
    if let Some(mode) = a["mode"].as_str() {
        if let Some(label) = cards::mode(source, mode) {
            return Some(label);
        }
        return Some(match mode {
            "decline" => msg("Decline"),
            "done" => msg("Done"),
            "end" => msg("End the run"),
            "take-tag" => msg("Take 1 tag"),
            "click" if a["clickCost"].is_number() => {
                slot("Spend {0}", clicks(a["clickCost"].as_u64()?))
            }
            "pay" if a["creditCost"].is_number() => {
                slot("Pay {0}", money(a["creditCost"].as_u64()?))
            }
            _ => server(mode)?,
        });
    }
    if let Some(yes) = a["answer"].as_bool() {
        return Some(msg(if yes { "Yes" } else { "No" }));
    }
    if let Some(access) = a["access"].as_str() {
        return Some(match access {
            "leave" => msg("Leave card"),
            "steal" => {
                let steal = slot("Steal {0}", name(focus?));
                if a["creditCost"].as_u64().is_some_and(|n| n > 0) {
                    quote(a, steal)
                } else {
                    steal
                }
            }
            "trash" if a["accessSource"].is_null() => quote(a, msg("Trash")),
            _ => name(print(&a["accessSource"])?),
        });
    }
    if let Some(p) = p {
        let title = name(p);
        if a["trigger"].is_string()
            && let Some(site) = location(&a["card"])
            && let Ok(id) = id(&p.id)
            && game
                .menu(state.side)
                .iter()
                .filter(|other| other.id == Some(id))
                .nth(1)
                .is_some()
        {
            return Some(parts(title, site));
        }
        return Some(title);
    }
    if let Some(place) = site.or_else(|| location(&a["card"])) {
        return Some(place);
    }
    if purpose == "access" {
        if a["card"].is_string() {
            return Some(msg("Facedown card"));
        }
        return Some(msg(match state.access_order(state.side)?.0 {
            "hq" => "Random card from HQ",
            "rd" => "Next card from R&D",
            _ => return None,
        }));
    }
    None
}

fn visible<'a>(view: &'a Value, path: &Value) -> Option<&'a Value> {
    let mut segments = path.as_str()?.split('.');
    let first = segments.next()?;
    let mut v = match first {
        "rig" | "corp" | "runner" => &view[first],
        _ => view["servers"]
            .as_array()?
            .iter()
            .find(|s| s["id"] == first)?,
    };
    for key in segments {
        v = if v.is_array() {
            v.get(key.parse::<usize>().ok()?)?
        } else {
            v.get(key)?
        };
    }
    Some(v)
}

fn ability(state: &Game, view: &Value, a: &Value) -> Option<Value> {
    let p = print(&a["id"])?;
    if let Some(n) = a["breakCount"].as_u64() {
        let what = if n >= 999 {
            msg("Break any number")
        } else {
            amount(
                if n == 1 {
                    "Break {0}"
                } else {
                    "Break up to {0}"
                },
                n,
            )
        };
        if a["creditCost"].is_number() {
            return Some(quote(a, what));
        }
        if a["kind"] == "runner-ability" {
            return Some(parts(what, clicks(if p.id == "ansel_2_0" { 2 } else { 1 })));
        }
    }
    if a["dynamic"] == "pump" {
        let boost = state.pump_amount(&p.id)?;
        let effect = amount("+{0} strength", boost as u64);
        let cost = credits(a["creditCost"].as_u64()?);
        return Some(if state.phase == Phase::EncounterIce {
            parts(effect, cost)
        } else {
            let retained = view["run"].is_object()
                && visible(view, &a["card"])
                    .and_then(|p| p["hosted"].as_array())
                    .is_some_and(|children| children.iter().any(|v| v["id"] == "gamedragon_pro"));
            let duration = msg(if retained {
                "this run"
            } else {
                "expires immediately"
            });
            json!({"key":"@join","args":{"0":effect,"1":cost,"2":duration,"separator":" · "}})
        });
    }
    if a["dynamic"] == "auto-pump-and-break" {
        let target = name(print(&ice(state, view)?["id"])?);
        let effect = slot("Fully break {0}", target);
        return Some(quote(a, effect));
    }
    cards::ability(p, view, a)
}

fn action(game: &ManualMatch, view: &Value, a: &Value) -> Option<Value> {
    let state = game.trusted_game();
    let p = print(&a["id"]);
    Some(match a["kind"].as_str()? {
        "keep" => msg("Keep hand"),
        "mulligan" => msg("Redraw hand"),
        "credit" => msg("Gain 1 credit"),
        "draw" => amount("Draw {0} card", state.draw_count(state.side) as u64),
        "end-turn" => msg("End turn"),
        "jack-out" => msg("Jack out"),
        "continue" => progression(state, view)?,
        "remove-tag" => quote(a, msg("Remove a tag")),
        "purge" => msg("Purge virus counters · 3 clicks"),
        "score" => slot("Score {0}", name(p?)),
        "rez" => quote(a, slot("Rez {0}", name(p?))),
        "trash-resource" => quote(a, slot("Trash {0}", name(p?))),
        "advance" => quote(a, slot("Advance {0}", name(p?))),
        "expend" => {
            if let Some(p) = p {
                slot("Expend {0} for 1 credit", name(p))
            } else {
                let piece = visible(view, &a["card"])?;
                parts(
                    slot("Reveal and trash {0}", name(print(&piece["id"])?)),
                    credits(1),
                )
            }
        }
        "play" => {
            let p = p?;
            let verb = if matches!(p.kind, Kind::Event | Kind::Operation) {
                "Play {0}"
            } else {
                "Install {0}"
            };
            let mut effect = slot(verb, name(p));
            if let Some(site) = a["server"].as_str() {
                effect = join(effect, server(site)?, " → ");
            }
            quote(a, effect)
        }
        "run" => {
            let mut effect = slot("Run {0}", server(a["server"].as_str()?)?);
            if a["creditCost"].as_u64().is_some_and(|n| n > 0) {
                effect = quote(a, effect);
            }
            if let Some(n) = a["clickCost"].as_u64() {
                effect = parts(effect, count("{n} clicks", n));
            }
            effect
        }
        "select" | "choice" => pick(game, view, a)?,
        "ability" | "dynamic-ability" | "runner-ability" => ability(state, view, a)?,
        _ => return None,
    })
}

fn wording(game: &ManualMatch, view: &Value, a: &Value) -> (Value, Option<Value>) {
    // Card-specific modes without a public message keep the old literal
    // caption. Never treat a dynamically assembled title as a catalog key.
    let value =
        action(game, view, a).unwrap_or_else(|| slot("@legacy", super::board::caption(a).into()));
    if a["kind"] == "play"
        && let Some(warning) = print(&a["id"]).and_then(|p| cards::warning(game.trusted_game(), p))
    {
        (parts(value, warning.clone()), Some(warning))
    } else {
        (value, None)
    }
}

pub(super) fn caption(game: &ManualMatch, view: &Value, a: &Value) -> String {
    render(&wording(game, view, a).0)
}

pub(super) fn label(game: &ManualMatch, view: &Value, a: &mut Value) {
    let (value, warning) = wording(game, view, a);
    if let Some(warning) = warning {
        a["secondary"] = true.into();
        a["playWarning"] = render(&warning).into();
        a["playWarningMessage"] = warning;
    }
    a["label"] = render(&value).into();
    a["labelMessage"] = value;
}

#[cfg(test)]
mod tests {
    use super::super::board;
    use super::*;
    use trace7_live::manual::registered;

    #[test]
    fn only_the_deciding_seat_gets_a_prompt_and_both_seats_see_priority() {
        let mut game = ManualMatch::new(
            "opening",
            registered("starter-corp").unwrap(),
            registered("starter-runner").unwrap(),
        )
        .unwrap();
        for side in [Side::Corp, Side::Runner] {
            let view = board::view(&game, side);
            assert_eq!(view["prompt"], "Keep these five cards or redraw once?");
            assert_eq!(view["promptMessage"]["key"], view["prompt"]);
            let waiting = board::view(&game, side.other());
            assert!(waiting.get("prompt").is_none() && waiting.get("promptMessage").is_none());
            game.apply(side, game.revision(), 0).unwrap();
        }
        for side in [Side::Corp, Side::Runner] {
            assert_eq!(board::view(&game, side)["window"], "start-window");
        }
    }

    #[test]
    fn variable_rows_keep_their_positions_when_prefixed_or_replaced() {
        let mut face = json!({"id":"envelopment","subs":[[1,0],[0,1],[0,0],[0,0],[0,0]]});
        subroutines(
            &mut face,
            RowEffects {
                before: 1,
                after: 1,
                replaced: 2,
                prevented: 4,
            },
        );
        let rows = &face["subs"];
        assert_eq!(rows[0]["broken"], true);
        assert_eq!(
            rows[0]["label"],
            "Do 1 net damage. The Runner draws 1 card."
        );
        assert_eq!(rows[1]["fired"], true);
        assert_eq!(rows[1]["label"], "Bankhar · 1 net damage instead.");
        assert_eq!(rows[2]["label"], "Can’t end the run this encounter.");
        assert_eq!(rows[3]["label"], "Trash this ice.");
        assert!(rows[3].get("granted").is_none());
        assert_eq!(rows[4]["granted"], true);
        assert_eq!(
            rows[4]["label"],
            "End the run unless the Runner trashes an installed card"
        );
    }
}
