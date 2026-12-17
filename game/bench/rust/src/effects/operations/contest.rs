use super::*;

pub(crate) fn operation_options(g: &Game, out: &mut Vec<Action>, include_terminal: bool) {
    let start = out.len();
    for (i, &id) in g.deal.corp.hand.iter().enumerate() {
        let p = card(id);
        if p.kind == Kind::Operation
            && (include_terminal || !p.subtypes.iter().any(|s| s == "terminal"))
            && !(g.delayed.lockdown.is_some() && p.subtypes.iter().any(|s| s == "lockdown"))
            && p.cost.unwrap_or(0) <= g.credits[0]
            && crate::menu::play_clicks(g, p) - 1 <= g.clicks[0]
            && (crate::menu::available(g, &p.id) || p.id == "petty_cash" && g.delayed.first_action)
        {
            out.push(Action {
                kind: "select",
                id: Some(id),
                hand: Some(i),
                purpose: Some("playOperation"),
                ..Default::default()
            });
        }
    }
    if out.len() > start {
        out.push(choice("decline", Some("playOperation")));
    }
}

pub(crate) fn play_operation(g: &mut Game, a: Action) -> Result<(), &'static str> {
    // Card text waives the basic action click, but extra costs (e.g. Double),
    // credit prices and triggers at play time still use the normal path.
    g.clicks[0] += 1;
    g.phase = Phase::Response;
    g.operation(a)
}

pub(super) fn commandment(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let first = g.effect.first_mode == Some("first");
    let Some(id) = a.id else {
        after_commandment(g, first);
        return Ok(());
    };
    if card(id).subtypes.iter().any(|s| s == "terminal")
        || card(g.identities[0]).id == "nuvem_sa_law_of_the_land"
    {
        return Err("Unsupported terminal operation or simultaneous play triggers");
    }
    let parent = g.resolving.take().ok_or("Missing mandate")?;
    // Keep the parent's address through the bonus decision, even when
    // its child enters the public pile permanently or becomes a lockdown.
    if g.delayed.operation_parents.is_empty() {
        g.delayed.commandment_slot = Some(crate::run::other_cards(g, Side::Corp).count());
    }
    g.delayed.operation_parents.push((parent, first));
    g.effect = Pending::default();
    play_operation(g, a)?;
    // Basic economy operations resolve without using the effects state machine.
    if g.winner.is_none()
        && g.resolving.is_none()
        && g.effect.payment.is_none()
        && let Some((id, first)) = g.delayed.operation_parents.pop()
    {
        g.resolving = Some(id);
        after_commandment(g, first);
    }
    Ok(())
}

pub(super) fn trace(g: &mut Game) -> Result<(), &'static str> {
    if g.rig.pieces.iter().any(|p| card(p.id).id == "flip_switch") {
        return Err("Unsupported Flip Switch on Scapenet");
    }
    if g.credits[0] == 0 {
        return bid(g, 0);
    }
    Ok(())
}

pub(super) fn options(g: &Game, out: &mut Vec<Action>) {
    if g.effect.mode == Some("target") {
        for (i, piece) in g.rig.pieces.iter().enumerate() {
            if card(piece.id)
                .subtypes
                .iter()
                .any(|s| matches!(s.as_str(), "chip" | "virtual"))
            {
                out.push(Action {
                    kind: "select",
                    id: Some(piece.id),
                    rig: Some(i),
                    ..Default::default()
                });
            }
        }
    } else {
        out.extend((0..=g.credits[g.side as usize]).map(|n| Action {
            kind: "choice",
            contribution: Some(n),
            ..Default::default()
        }));
    }
}

fn bid(g: &mut Game, n: i16) -> Result<(), &'static str> {
    let credits = &mut g.credits[g.side as usize];
    if !(0..=*credits).contains(&n) {
        return Err("Invalid Scapenet bid");
    }
    *credits -= n;
    if g.side.is_corp() {
        g.effect.credits = n;
        g.side = Side::Runner;
        if g.credits[1] == 0 {
            return bid(g, 0);
        }
        return Ok(());
    }
    let base = if g.identity.digital {
        1
    } else {
        card(g.identities[1]).link.unwrap_or(0)
    };
    let link = i32::from(base)
        + g.rig
            .pieces
            .iter()
            .filter(|p| card(p.id).id == "cybertrooper_talut")
            .count() as i32;
    if 7 + i32::from(g.effect.credits) > i32::from(n) + link {
        g.side = Side::Corp;
        g.effect.mode = Some("target");
        let mut targets = vec![];
        options(g, &mut targets);
        if !targets.is_empty() {
            return Ok(());
        }
    }
    finish(g);
    Ok(())
}

pub(super) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.effect.mode != Some("target") {
        return bid(g, a.contribution.ok_or("Missing Scapenet bid")?);
    }
    let i = a.rig.ok_or("Missing Scapenet target")?;
    let p = &g.rig.pieces[i];
    if p.cupellation.is_some() || !g.rig.faceup_hosted(p).is_empty() {
        return Err("Unsupported Scapenet hosted cards");
    }
    let id = crate::rig::remove_source(g, i);
    g.servers.removed.push(id);
    if g.rig.memory() > g.rig.max_memory() {
        return Err("Unsupported Scapenet memory overflow");
    }
    finish(g);
    Ok(())
}
