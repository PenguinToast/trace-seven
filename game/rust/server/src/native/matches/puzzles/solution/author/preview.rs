//! The private editor can describe a proposed shortcut without advancing
//! its cursor. The stored step is the authority. Its caption can describe
//! later choices that an interruption might prevent from ever resolving.
use super::super::{
    Command, Print,
    bundle::{Review, Selection},
};
use super::{Action, BoardChoice, Menu, Result, STALE, Step, Timing};
use crate::native::matches::{
    timeline::Decision,
    transcript::{card_list, join},
};
use serde_json::{Value, json};
use trace7_live::manual::view::{counter_message, printed_title, server_message};

pub(super) fn reply(menu: &Menu<'_>, timing: &Timing, input: &Action) -> Result<Value> {
    if let Some(step) = input.control(timing, menu.seat.side)? {
        // Preferences and queued-order cancellation validate on application.
        // Try them only on a copy. The client localizes the typed setting.
        step.control(menu.game)?
            .ok_or(STALE)?
            .apply(&mut menu.game.clone(), &mut timing.clone())?;
        return Ok(json!({"move":step}));
    }
    let (step, choice) = input.selection(menu)?;
    choice.check_scripted(menu.game, menu.seat.side)?;
    // Optional detail (e.g. a hidden grouped target) never controls which
    // legal replies can be recorded. Fall back to the ordinary offer.
    let message = caption(menu, &step, &choice).unwrap_or_else(|| {
        super::caption(&trace7_live::manual::view::action(
            menu.game.trusted_game(),
            &menu.game.menu(menu.seat.side)[choice.index],
        ))
    });
    Ok(json!({"move":step,"caption":message}))
}

fn share(account: &str, source: Option<&Print>, credits: i16) -> Value {
    let name = match source {
        Some(p) => numbered(printed_title(p.id), p.uid.as_deref()),
        None if account == "run" => json!({"key":"Run credits"}),
        None => json!({"key":"Credit pool"}),
    };
    json!({"key":"{0}₡ from {1}","args":{"0":credits,"1":name}})
}

fn numbered(title: Value, slot: Option<&str>) -> Value {
    let Some((_, path)) = slot.and_then(|s| s.split_once('.')) else {
        return title;
    };
    join(vec![title, json!({"key":"#{0}","args":{"0":path}})])
}

pub(super) fn caption(menu: &Menu<'_>, step: &Step, choice: &BoardChoice) -> Option<Value> {
    let game = menu.game;
    let g = game.trusted_game();
    let action = game.menu(menu.seat.side).get(choice.index)?;
    if let Command::Pay {
        account,
        source,
        remaining: Some(rest),
    } = &step.command
    {
        let mut parts = vec![share(account, source.as_ref(), step.credits?)];
        parts.extend(
            rest.iter()
                .map(|s| share(&s.account, s.source.as_ref(), s.credits)),
        );
        return Some(join(parts));
    }
    // A one-button option keeps its ordinary offer caption. The live
    // timeline already owns ordered picks, displacements and break quotes.
    if step.bundle.is_none() && !matches!(step.command, Command::Break { .. }) {
        return None;
    }
    let label = || Decision::selection_message(game, choice);
    let named = |card: &super::bundle::CopyRef| {
        let face = menu.location(&card.slot)?;
        Some(numbered(printed_title(face.print?), Some(&card.slot)))
    };
    match &step.bundle {
        Some(Selection::Archives(picks)) => Some(join(
            picks
                .iter()
                .map(|pick| pick.caption(named))
                .collect::<Option<_>>()?,
        )),
        Some(Selection::RunServer(site)) => Some(join(vec![
            label()?,
            json!({"key":"Run {0}","args":{"0":server_message(site)}}),
        ])),
        Some(Selection::ReviewPrograms(review)) => {
            let mut parts = vec![label()?, json!({"key":"Choose programs to trash"})];
            if let Review::Program(target) = review {
                parts.push(named(target)?);
            }
            Some(join(parts))
        }
        Some(Selection::IceHost(ice)) => {
            let (site, n) = ice.slot.split_once(".ice.")?;
            Some(join(vec![
                label()?,
                json!({"key":"Host"}),
                server_message(site),
                json!({"key":"ice {0}","args":{"0":n.parse::<usize>().ok()?}}),
            ]))
        }
        Some(Selection::RigHost(host)) => {
            let trace7_live::manual::Action::Install { uid, .. } = action else {
                return None;
            };
            let target = host.resolve(menu)?;
            let incoming = g.piece(*uid)?;
            let (_, cost) = g
                .rig_placement(incoming, true)
                .rig_hosts
                .into_iter()
                .find(|(id, _)| g.uid(*id) == target)?;
            Some(join(vec![
                json!({"key":"Install {0}","args":{"0":printed_title(incoming.id)}}),
                json!({"key":"Host"}),
                named(host)?,
                json!({"key":"{0}₡","args":{"0":cost}}),
            ]))
        }
        Some(Selection::GripBreak { ice, cards, subs }) => {
            let ids = cards
                .iter()
                .map(|c| menu.location(&c.slot)?.print)
                .collect::<Option<Vec<_>>>()?;
            let mut parts = vec![
                label()?,
                json!({"key":"Trash {0}","args":{"0":card_list(&ids)}}),
            ];
            if let Some(ice) = ice {
                let cost = g
                    .action_terms(action)
                    .grip_pump?
                    .combo?
                    .selection
                    .cost(subs)?;
                parts.push(printed_title(menu.location(&ice.slot)?.print?));
                parts.extend(subs.iter().map(|n| {
                    json!({"key":"Break {0}","args":{
                        "0":{"key":"#{0}","args":{"0":n+1}}
                    }})
                }));
                if cost.credits > 0 {
                    parts.push(json!({"key":"{0}₡","args":{"0":cost.credits}}));
                }
                if let Some((kind, n)) = cost.break_counter {
                    parts.push(counter_message(n, kind));
                }
            }
            Some(join(parts))
        }
        _ => label(),
    }
}
