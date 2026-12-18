//! Events choosing installed copies. A facedown Corp slot is a valid
//! target of Chain Reaction even when the Runner cannot see its print.
use super::*;

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    if name == "deep_dive" {
        run_choices::costs(g, out);
        if g.effect.dive_second {
            out.retain(|a| !a.corp_other.is_some_and(|i| g.effect.selected.contains(&i)));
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
            crate::servers::check_unblank(g)?;
            if a.answer.ok_or("Missing shuffle choice")? {
                let id = g.resolving.take().ok_or("Missing Direct Access")?;
                g.deal.runner.deck.insert(0, id);
                shuffle_stack(g);
            }
            // Both identity texts return after the shuffle decision, even
            // when the restoration does not exceed the remote limit.
            let id = g.identities[0];
            if matches!(
                card(id).id.as_str(),
                crate::identity::EARTH | "a_teia_ip_recovery"
            ) {
                crate::reactions::immediate(g, "unblanked", id);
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

// Each paid or free selection is an independent access outside a run.
// The shared queue handles trash costs, steals and intervening reactions.
fn dive(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if let Some(slot) = a.corp_other {
        let offset = crate::run::other_cards(g, Side::Corp).count() - g.effect.aside.len();
        let i = slot.checked_sub(offset).ok_or("Missing set-aside card")?;
        let id = *g.effect.aside.get(i).ok_or("Invalid Deep Dive position")?;
        if a.id != Some(id) || g.effect.selected.contains(&slot) {
            return Err("Invalid Deep Dive choice");
        }
        if g.effect.dive_second {
            g.clicks[1] = g.clicks[1].checked_sub(1).ok_or("No click for Deep Dive")?;
        }
        g.effect.aside_access = true;
        return crate::run::direct_access(g, "rd", i, id);
    }
    if !g.effect.dive_second || a != choice("decline", None) {
        return Err("Invalid decline of Deep Dive");
    }
    shuffle_back(g);
    Ok(())
}

pub(crate) fn finish_dive(g: &mut Game, remaining: Option<usize>) {
    g.run = None;
    g.effect.aside_access = false;
    g.side = Side::Runner;
    if !g.effect.dive_second
        && g.clicks[1] > 0
        && g.effect.aside.len() > usize::from(remaining.is_some())
    {
        g.effect.dive_second = true;
        // A stolen or trashed copy already left the set. Only an unmoved
        // copy needs exclusion. Its offset can change during reactions.
        if let Some(i) = remaining {
            let offset = crate::run::other_cards(g, Side::Corp).count() - g.effect.aside.len();
            g.effect.selected.push(offset + i);
        }
        g.phase = Phase::Effect;
        return;
    }
    shuffle_back(g);
}

fn shuffle_back(g: &mut Game) {
    if !g.effect.aside.is_empty() {
        for id in g.effect.aside.drain(..) {
            g.deal.corp.deck.insert(0, id);
        }
        operations::shuffle(g);
    }
    finish(g);
}
