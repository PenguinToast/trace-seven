//! Events choosing installed copies. A facedown Corp slot is a valid
//! target of Chain Reaction even when the Runner cannot see its print.
use super::*;

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    if name == "deep_dive" {
        run_choices::costs(g, out);
        if let Some(&first) = g.effect.selected.first() {
            out.retain(|a| a.corp_other != Some(first));
            out.push(choice("decline", None));
        }
        return;
    }
    if name == "direct_access" {
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        }));
        return;
    }
    let charm = name == "charm_offensive";
    let select = Action {
        kind: "select",
        purpose: (!charm).then_some("trash"),
        ..Default::default()
    };
    if g.side.is_corp() {
        out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
            rig: Some(i),
            id: Some(p.id),
            ..select
        }));
        return;
    }
    for s in g.servers.iter() {
        for (ice, pile) in [(true, &s.ice), (false, &s.root)] {
            for (i, p) in pile.iter().enumerate() {
                let site = (s.id, ice, i);
                if g.effect.sites.contains(&site)
                    || charm && (!p.rezzed || !g.run.as_ref().unwrap().charm.contains(&p.id))
                {
                    continue;
                }
                out.push(Action {
                    site: Some(site),
                    id: (p.rezzed || p.faceup()).then_some(p.id),
                    ..select
                });
            }
        }
    }
    if charm {
        out.push(choice("decline", None));
    }
}

fn trash(g: &mut Game, site: crate::servers::Site) -> Result<(), &'static str> {
    let target = g.servers.get(site).ok_or("Missing installed target")?;
    if target.rezzed
        && matches!(
            card(target.id).id.as_str(),
            "vaporframe_fabricator" | "nanoetching_matrix" | "calvin_b4l3y"
        )
    {
        return Err("Unsupported rezzed asset trash event");
    }
    if g.rig.pieces.iter().any(|p| p.host == Some(site))
        || g.servers.iter().any(|s| {
            s.root.iter().any(|p| {
                p.rezzed
                    && matches!(
                        card(p.id).id.as_str(),
                        "hostile_architecture" | "storgotic_resonator"
                    )
            })
        })
    // The Runner trashes this card. Ob requires a Corp trash.
    {
        return Err("Unsupported installed trash trigger from event");
    }
    crate::servers::roots::trash_installed(g, site);
    g.rig.trashed = true;
    crate::identity::runner_trash(g)
}

pub(super) fn resolve(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    match name {
        "deep_dive" => return dive(g, a),
        "direct_access" => {
            if a.answer.ok_or("Missing shuffle choice")? {
                let id = g.resolving.take().ok_or("Missing Direct Access")?;
                g.deal.runner.deck.insert(0, id);
                shuffle_stack(g);
            }
        }
        "charm_offensive" => {
            if let Some(site) = a.site {
                trash(g, site)?;
            }
            crate::run::finish(g);
            return Ok(());
        }
        _ if g.side.is_corp() => {
            crate::servers::roots::corp_trash(g, a.rig.ok_or("Missing Runner target")?)?
        }
        _ => {
            let site = a.site.ok_or("Missing Corp target")?;
            if g.effect.sites.is_empty() {
                g.effect.sites.push(site);
                return Ok(());
            }
            let first = g.effect.sites.pop().unwrap();
            let mut next = site;
            if next.0 == first.0 && next.1 == first.1 && next.2 > first.2 {
                next.2 -= 1;
            }
            trash(g, first)?;
            trash(g, next)?;
            if !g.rig.pieces.is_empty() {
                g.side = Side::Corp;
                return Ok(());
            }
        }
    }
    finish(g);
    Ok(())
}

// Do not synthesize a run for Deep Dive. In particular, leave the current
// server, temporary run credits and successful-run triggers untouched.
fn dive(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if let Some(slot) = a.corp_other {
        let id = a.id.ok_or("Missing Deep Dive card")?;
        if !matches!(card(id).kind, Kind::Ice | Kind::Operation)
            || card(id).trash.is_some()
            || !g.rig.pieces.is_empty()
            || !matches!(
                card(g.identities[1]).id.as_str(),
                "zahya_sadeghi_versatile_smuggler" | "the_catalyst_convention_breaker"
            )
        {
            return Err("Unsupported Deep Dive non-run access effect");
        }
        let second = !g.effect.selected.is_empty();
        if second {
            g.clicks[1] = g.clicks[1].checked_sub(1).ok_or("No click for Deep Dive")?;
        }
        g.effect.selected.push(slot);
        g.effect.dive = Some((id, 1 + u8::from(second)));
        g.phase = Phase::Access;
        return Ok(());
    }
    if g.effect.dive.take().is_some()
        && g.effect.selected.len() == 1
        && g.clicks[1] > 0
        && g.effect.aside.len() > 1
    {
        g.phase = Phase::Effect;
        return Ok(());
    }
    for id in g.effect.aside.drain(..) {
        g.deal.corp.deck.insert(0, id);
    }
    operations::shuffle(g);
    finish(g);
    Ok(())
}
