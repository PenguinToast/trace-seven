//! Run events use the same success trigger queue, access path, and
//! end-of-run cleanup as basic runs. Choices here own the event only.
use super::*;
use crate::rig;
mod board;
mod run_choices;
mod selection;
mod setup;
pub(crate) use crate::reactions::hq::sabotage_trash;
pub(crate) use board::finish_dive;
pub(crate) use run_choices::finish_aside;
pub(crate) use setup::completed as after_setup;

const INSTALL: &str = "install-at-a-1-credit-discount";
const DRAW: &str = "draw-2-cards";
const TAG: &str = "remove-1-tag";
const TRASH: &str = "get-4-credits-for-trashing";

fn return_aside(g: &mut Game) {
    if !g.effect.aside.is_empty() {
        g.effect.aside.sort_unstable_by_key(|p| p.order);
        for p in g.effect.aside.drain(..) {
            g.deal.corp.deck.insert(0, p.id);
        }
        operations::shuffle(g);
    }
}

pub(super) fn supported(name: &str) -> bool {
    matches!(
        name,
        "lie_low"
            | "ashen_epilogue"
            | "aircheck"
            | "trick_shot"
            | "beta_build"
            | "window_of_opportunity"
            | "spark_of_inspiration"
            | "rejig"
            | "spree"
            | "take_a_dive"
            | "burner"
            | "harmony_ar_therapy"
            | "meeting_of_minds"
            | "chrysopoeian_skimming"
            | "the_price"
            | "rigging_up"
            | "scrounge"
            | "charm_offensive"
            | "direct_access"
            | "chain_reaction"
            | "deep_dive"
            | "shred"
            | "always_have_a_backup_plan"
            | "maintenance_access"
            | "reprise"
            | "blueberry_diesel"
            | "privileged_access"
            | "joy_ride"
            | "illumination"
            | "khusyuk"
            | "chastushka"
            | "s_dobrado"
            | "concerto"
            | "katorga_breakout"
            | "bahia_bands"
            | "raindrops_cut_stone"
            | "running_hot"
            | "finality"
            | "in_the_groove"
    )
}

pub(super) fn choice_event(g: &Game, name: &str) -> bool {
    matches!(
        name,
        "lie_low"
            | "burner"
            | "harmony_ar_therapy"
            | "meeting_of_minds"
            | "chrysopoeian_skimming"
            | "the_price"
            | "rigging_up"
            | "scrounge"
            | "privileged_access"
            | "in_the_groove"
            | "running_hot"
            | "finality"
            | "chastushka"
    ) || (name == "always_have_a_backup_plan" && g.effect.mode == Some("offer-retry"))
        || name == "blueberry_diesel"
        || matches!(name, "chain_reaction" | "charm_offensive" | "deep_dive")
        || (name == "direct_access" && g.effect.direct)
        || (matches!(
            name,
            "beta_build" | "window_of_opportunity" | "spark_of_inspiration" | "rejig"
        ) && g.effect.mode != Some("run"))
        || (matches!(name, "aircheck" | "trick_shot") && g.effect.mode.is_some())
        || (name == "reprise" && g.effect.mode != Some("run"))
        || (g.run.is_some()
            && matches!(
                name,
                "bahia_bands"
                    | "kompromat"
                    | "katorga_breakout"
                    | "illumination"
                    | "pinhole_threading"
                    | "khusyuk"
                    | "into_the_depths"
            ))
}

fn auto_run(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    crate::run::initiate(
        g,
        Action {
            kind: "run",
            server: Some(server),
            ..Default::default()
        },
    )
}

pub(super) fn play(g: &mut Game, name: &str) -> Result<(), &'static str> {
    match name {
        "ashen_epilogue" => {
            if let Some((_, slot)) = &mut g.delayed.groove {
                *slot = None;
            }
            let piles = &mut g.deal.runner;
            let mut moved = std::mem::take(&mut piles.hand);
            moved.append(&mut g.discard[1]);
            moved.reverse();
            moved.append(&mut piles.deck);
            piles.deck = moved;
            shuffle_stack(g);
            let n = g.deal.runner.deck.len().min(5);
            g.servers.removed.extend(g.deal.runner.deck.drain(..n));
            return rig::economy::finish(g, 0, 5);
        }
        "in_the_groove" => {
            // finish puts this particular event into the heap. A later copy
            // on top of it must not inherit its delayed install prompts.
            g.delayed.groove = g.resolving.map(|id| (id, Some(g.discard[1].len())));
            finish(g)
        }
        "running_hot" | "finality" => {
            if crate::encounter::take(g, 1, true, Side::Runner, crate::encounter::Resume::Event)? {
                return Ok(());
            }
            return after_cost(g, name);
        }
        "maintenance_access" | "privileged_access" | "charm_offensive" => {
            return auto_run(g, "archives");
        }
        "joy_ride" | "khusyuk" | "illumination" => return auto_run(g, "rd"),
        "chastushka" | "burner" => return auto_run(g, "hq"),
        "blueberry_diesel" if g.deal.runner.deck.is_empty() => finish(g),
        "reprise"
            if g.servers
                .iter()
                .all(|s| s.ice.is_empty() && s.root.is_empty()) =>
        {
            g.effect.mode = Some("confirm")
        }
        "harmony_ar_therapy" if g.discard[1].is_empty() => selection::harmony(g, None),
        "beta_build" | "window_of_opportunity" | "spark_of_inspiration" | "rejig" => {
            return setup::begin(g, name);
        }
        "spree" => g.effect.power = 3,
        "aircheck" => {
            g.effect.credits = 4;
            g.effect.pool_locked = true;
        }
        "direct_access" if !g.identities.into_iter().all(crate::identity::can_blank) => {
            return Err("Unsupported Direct Access identity blanking");
        }
        "chain_reaction" => return board::chain(g),
        "deep_dive" => {
            let n = 8.min(g.deal.corp.deck.len());
            if n == 0 {
                finish(g);
            } else {
                g.effect.set_aside(g.deal.corp.deck.drain(..n));
            }
        }
        "trick_shot" => {
            g.effect.credits = 4;
            return auto_run(g, "rd");
        }
        "concerto" => {
            if !g.deal.runner.deck.is_empty() {
                let id = g.deal.runner.deck.remove(0);
                g.deal.runner.hand.push(id);
                g.effect.credits = card(id).cost.unwrap_or(0);
            }
        }
        "chrysopoeian_skimming" => {
            if g.deal
                .corp
                .hand
                .iter()
                .any(|&id| card(id).kind == Kind::Agenda)
            {
                g.side = Side::Corp
            } else {
                finish(g)
            }
        }
        "the_price" => {
            g.effect.heap_start = g.discard[1].len();
            let n = g.deal.runner.deck.len().min(4);
            g.discard[1].extend(g.deal.runner.deck.drain(..n));
            if n > 0
                && crate::encounter::reactions::grip_trash(
                    g,
                    g.effect.heap_start,
                    crate::encounter::Resume::Price,
                )?
            {
                return Ok(());
            }
            after_price(g)
        }
        "scrounge" => {
            let mut targets = vec![];
            installs(g, name, &mut targets);
            if targets.is_empty() {
                after_scrounge(g);
            }
        }
        "rigging_up" => install_or_finish(g, name),
        _ => {}
    }
    Ok(())
}

// Buffer Drive can remove one of the milled cards before the install offer.
// The remaining candidates still begin at the original heap boundary.
pub(crate) fn after_price(g: &mut Game) {
    g.phase = Phase::Effect;
    install_or_finish(g, "the_price")
}

fn install_or_finish(g: &mut Game, name: &str) {
    let mut targets = vec![];
    installs(g, name, &mut targets);
    if targets.is_empty() {
        finish(g)
    }
}

fn discount(name: &str) -> i16 {
    match name {
        "scrounge" => 0,
        "privileged_access" => 2,
        "bahia_bands" | "illumination" => 1,
        _ => 3,
    }
}

fn installs(g: &Game, name: &str, out: &mut Vec<Action>) {
    let heap = matches!(name, "the_price" | "privileged_access" | "scrounge");
    let source = if heap {
        &g.discard[1]
    } else {
        &g.deal.runner.hand
    };
    let discount = if name == "privileged_access" && g.effect.mode == Some(PROGRAM) {
        0
    } else {
        discount(name)
    };
    for (i, &id) in source.iter().enumerate().skip(g.effect.heap_start) {
        let kind = card(id).kind;
        if (name == "rigging_up" && !matches!(kind, Kind::Hardware | Kind::Program))
            || (name == "scrounge" && kind != Kind::Program)
            || (name == "privileged_access"
                && kind
                    != if g.effect.mode == Some(PROGRAM) {
                        Kind::Program
                    } else {
                        Kind::Resource
                    })
            || !rig::can_install_discount(g, id, discount)
        {
            continue;
        }
        out.push(Action {
            kind: "select",
            purpose: Some("install"),
            id: Some(id),
            heap: heap.then_some(i),
            hand: (!heap).then_some(i),
            credit_cost: Some((rig::price(g, id) - discount).max(0)),
            ..Default::default()
        });
    }
    if name != "scrounge" && (heap || name == "illumination") && !out.is_empty() {
        out.push(choice("decline", Some("install")))
    }
}

fn install(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    let id = if let Some(i) = a.heap {
        rig::remove_heap(g, i)
    } else if let Some(i) = a.hand {
        g.deal.runner.hand.remove(i)
    } else {
        return Err("Missing Runner install target");
    };
    let discount = if name == "privileged_access" && g.effect.mode == Some(PROGRAM) {
        0
    } else {
        discount(name)
    };
    rig::install_from_effect(g, id, discount)
}

pub(crate) fn success_prompt(g: &mut Game) -> Result<(), &'static str> {
    let name = card(g.resolving.ok_or("Missing run event")?).id.as_str();
    if name == "katorga_breakout" && g.discard[1].is_empty() {
        return Ok(());
    }
    if name == "into_the_depths" {
        g.modes_left = g.run.as_ref().unwrap().passed_ice.min(3);
    } else if name == "illumination" {
        let mut targets = vec![];
        installs(g, name, &mut targets);
        if targets.is_empty() {
            return Ok(());
        }
        g.modes_left = 3;
    } else {
        g.modes_left = 2;
    }
    g.phase = Phase::Effect;
    Ok(())
}

fn resume(g: &mut Game) -> Result<(), &'static str> {
    g.phase = Phase::Trigger;
    rig::resume_triggers(g)
}

pub(crate) fn before_breach(
    g: &mut Game,
    rule: crate::reactions::ReplaceBreach,
) -> Result<(), &'static str> {
    use crate::reactions::ReplaceBreach::*;
    match rule {
        Chastushka => sabotage(g, 4)?,
        Burner => selection::burner(g),
        Khusyuk => g.phase = Phase::Effect,
        Privileged => {
            crate::rig::tags::privileged(g)?;
        }
        _ => return Err("Unexpected breach event"),
    }
    Ok(())
}

pub(crate) fn after_success_tag(g: &mut Game, tag: SuccessTag) -> Result<(), &'static str> {
    g.side = Side::Runner;
    match tag {
        SuccessTag::Eye => g.run.as_mut().unwrap().central += 1,
        SuccessTag::Transfer(gain) => g.credits[1] += gain,
        SuccessTag::Privileged => {
            crate::run::finish(g);
            return Ok(());
        }
    }
    resume(g)
}

const PROGRAM: &str = "install-a-program";
const RESOURCE: &str = "install-a-resource";

pub(crate) fn begin_privileged(g: &mut Game) -> Result<(), &'static str> {
    g.phase = Phase::Effect;
    if g.points.iter().any(|&n| n >= 3) {
        g.modes_left = 2;
    } else {
        g.modes_left = 1;
        privileged_mode(g, RESOURCE)?;
    }
    Ok(())
}

fn privileged_mode(g: &mut Game, mode: &'static str) -> Result<(), &'static str> {
    g.effect.mode = Some(mode);
    let mut targets = vec![];
    installs(g, "privileged_access", &mut targets);
    if targets.is_empty() {
        return next_privileged(g);
    }
    Ok(())
}

pub(crate) fn next_privileged(g: &mut Game) -> Result<(), &'static str> {
    g.effect.first_mode = g.effect.mode.take();
    g.phase = Phase::Effect;
    g.modes_left -= 1;
    if g.modes_left == 0 {
        return crate::reactions::resume(g);
    }
    Ok(())
}

pub(crate) fn after_rigging(g: &mut Game) {
    if g.effect
        .installed
        .and_then(|target| target.slot(g))
        .is_some_and(|i| g.rig.pieces[i].power.unwrap_or(0) > 0)
    {
        g.phase = Phase::Effect;
        g.effect.mode = Some("charge");
    } else {
        finish(g)
    }
}

// The second choice is optional even if there was no legal install.
// Rebuild the heap after replacing or funding a program.
pub(crate) fn after_scrounge(g: &mut Game) {
    if g.discard[1]
        .iter()
        .any(|&id| card(id).kind == Kind::Program)
    {
        g.effect.mode = Some("bottom");
        g.phase = Phase::Effect;
    } else {
        finish(g);
    }
}

fn kompromat_ice(g: &Game) -> impl Iterator<Item = Action> + '_ {
    let server = g.run.as_ref().unwrap().server;
    g.servers
        .iter()
        .filter(move |s| s.id == server)
        .flat_map(move |s| {
            s.ice
                .iter()
                .enumerate()
                .filter(|(_, p)| p.rezzed)
                .map(move |(i, p)| Action {
                    kind: "select",
                    id: Some(p.id),
                    site: Some((server, true, i)),
                    ..Default::default()
                })
        })
}

pub(crate) fn kompromat(g: &mut Game) -> bool {
    if kompromat_ice(g).next().is_none() {
        return crate::identity::editorial::gain(g, crate::identity::editorial::Resume::Kompromat);
    }
    g.side = Side::Corp;
    g.phase = Phase::Effect;
    true
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    match name {
        "privileged_access" if g.effect.mode.is_none() => {
            out.extend(
                [RESOURCE, PROGRAM]
                    .into_iter()
                    .filter(|m| Some(*m) != g.effect.first_mode)
                    .map(|m| choice(m, Some("mode"))),
            );
        }
        "rigging_up" if g.effect.mode == Some("charge") => {
            out.extend([true, false].map(|yes| Action {
                kind: "choice",
                answer: Some(yes),
                ..Default::default()
            }))
        }
        "aircheck" | "trick_shot" => run_choices::second_options(g, out),
        "kompromat" => {
            out.extend(kompromat_ice(g));
            out.push(choice("decline", None));
        }
        "beta_build" | "window_of_opportunity" | "rejig" | "spark_of_inspiration" => {
            setup::options(g, name, out)
        }
        "direct_access" | "charm_offensive" | "chain_reaction" | "deep_dive" => {
            board::options(g, name, out)
        }
        "khusyuk" => run_choices::costs(g, out),
        "into_the_depths" => run_choices::modes(g, out),
        "scrounge" if g.effect.mode == Some("bottom") => {
            for (i, &id) in g.discard[1].iter().enumerate() {
                if card(id).kind == Kind::Program {
                    out.push(Action {
                        kind: "select",
                        purpose: Some("discard"),
                        id: Some(id),
                        heap: Some(i),
                        ..Default::default()
                    });
                }
            }
            out.push(choice("decline", Some("discard")));
        }
        "always_have_a_backup_plan" => out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        })),
        "burner" => selection::burner_options(g, out),
        "blueberry_diesel" => {
            out.extend(
                g.deal
                    .runner
                    .deck
                    .iter()
                    .take(2)
                    .enumerate()
                    .map(|(i, &id)| Action {
                        kind: "select",
                        id: Some(id),
                        stack_slot: Some(i),
                        deck_position: Some(i + 1),
                        purpose: Some("discard"),
                        ..Default::default()
                    }),
            );
            // Canonical print order preserves the original stack positions.
            out.sort_by_key(crate::menu::search_key);
            out.push(choice("decline", Some("discard")));
        }
        "reprise" if g.effect.mode.is_none() => {
            for s in g.servers.iter() {
                for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                    for (i, p) in row.iter().enumerate() {
                        out.push(Action {
                            kind: "select",
                            id: (p.rezzed || p.faceup()).then_some(p.id),
                            site: Some((s.id, ice, i)),
                            ..Default::default()
                        });
                    }
                }
            }
        }
        "reprise" => out.extend([true, false].map(|answer| Action {
            kind: "choice",
            purpose: Some("run"),
            answer: Some(answer),
            ..Default::default()
        })),
        "harmony_ar_therapy" => selection::harmony_options(g, out),
        "meeting_of_minds" => selection::meeting_options(g, out),
        "pinhole_threading" => crate::run::pinhole_targets(g, out),
        "chastushka" => sabotage_options(g, &g.effect.selected, g.modes_left, out),
        "lie_low" if g.effect.mode.is_some() => out.extend((0..=g.tags.min(2)).map(|n| Action {
            kind: "choice",
            contribution: Some(i16::from(n)),
            ..Default::default()
        })),
        "lie_low" => out.extend(["draw", "remove-tags"].map(|m| choice(m, Some("mode")))),
        "chrysopoeian_skimming" => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if card(id).kind == Kind::Agenda {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        hand: Some(i),
                        ..Default::default()
                    })
                }
            }
            out.push(choice("decline", None))
        }
        "bahia_bands" if g.effect.mode.is_none() => {
            for m in [DRAW, INSTALL, TAG, TRASH] {
                if Some(m) != g.effect.first_mode {
                    out.push(choice(m, Some("mode")))
                }
            }
        }
        "katorga_breakout" => {
            for (i, &id) in g.discard[1].iter().enumerate() {
                out.push(Action {
                    kind: "select",
                    id: Some(id),
                    heap: Some(i),
                    purpose: Some("recover"),
                    ..Default::default()
                })
            }
        }
        _ => installs(g, name, out),
    }
}

/// A success mode can pause at a replacement, payment or first draw.
/// Consume the mode only once its action has actually completed.
pub(crate) fn after_run_mode(g: &mut Game) -> Result<(), &'static str> {
    if g.winner.is_some() {
        return Ok(());
    }
    g.phase = Phase::Effect;
    g.effect.mode = None;
    g.modes_left -= 1;
    if g.modes_left == 0 {
        return resume(g);
    }
    if card(g.resolving.unwrap()).id == "illumination" {
        let mut targets = vec![];
        installs(g, "illumination", &mut targets);
        if targets.is_empty() {
            return resume(g);
        }
    }
    Ok(())
}

fn bahia(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.effect.mode == Some(INSTALL) {
        return install(g, "bahia_bands", a);
    }
    {
        let mode = a.mode.ok_or("Missing Bahia Bands mode")?;
        g.effect.first_mode = Some(mode);
        match mode {
            DRAW => return crate::rig::bahia_draw(g),
            INSTALL => {
                let mut targets = vec![];
                installs(g, "bahia_bands", &mut targets);
                if !targets.is_empty() {
                    g.effect.mode = Some(INSTALL);
                    return Ok(());
                }
            }
            TAG if g.tags > 0 => {
                g.tags -= 1;
                return crate::rig::untag::resolve(g, crate::rig::untag::Resume::Bahia);
            }
            TAG => {}
            TRASH => g.effect.credits = 4,
            _ => return Err("Invalid Bahia Bands mode"),
        }
    }
    g.modes_left -= 1;
    if g.modes_left == 0 {
        return resume(g);
    }
    Ok(())
}

pub(crate) fn after_cost(g: &mut Game, name: &str) -> Result<(), &'static str> {
    g.side = Side::Runner;
    g.effect = Pending::default();
    match name {
        "finality" => return auto_run(g, "rd"),
        "chastushka" => crate::run::finish(g),
        "running_hot" => {
            g.clicks[1] += 3;
            finish(g)
        }
        _ => return Err("Missing sabotage continuation"),
    }
    Ok(())
}

fn sabotage(g: &mut Game, n: usize) -> Result<(), &'static str> {
    g.effect.mode = Some("sabotage");
    g.modes_left = n;
    g.side = Side::Corp;
    g.phase = Phase::Effect;
    if g.deal.corp.hand.is_empty() {
        return trash_sabotage(g);
    }
    Ok(())
}

pub(crate) fn sabotage_options(g: &Game, picked: &[usize], amount: usize, out: &mut Vec<Action>) {
    for (i, &id) in g.deal.corp.hand.iter().enumerate() {
        if !picked.contains(&i) {
            out.push(Action {
                kind: "select",
                id: Some(id),
                hand: Some(i),
                purpose: Some("trash"),
                ..Default::default()
            });
        }
    }
    if picked.len() + g.deal.corp.deck.len() >= amount {
        out.push(choice("decline", Some("trash")));
    }
}

fn trash_sabotage(g: &mut Game) -> Result<(), &'static str> {
    let picked = std::mem::take(&mut g.effect.selected);
    sabotage_trash(g, &picked, g.modes_left, |g| after_cost(g, "chastushka"))
}

pub(super) fn resolve(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    match name {
        "aircheck" | "trick_shot" => return run_choices::second(g, a),
        "kompromat" => {
            if let Some(site) = a.site {
                if !kompromat_ice(g).any(|q| q == a) {
                    return Err("Invalid Kompromat target");
                }
                let ice = g.servers.get_mut(site).unwrap();
                ice.derez();
                ice.seen = true;
                return rig::hosts::after_derez(g, site, |g| {
                    g.side = Side::Runner;
                    crate::run::finish(g);
                    Ok(())
                });
            } else if a == choice("decline", None) {
                if crate::identity::editorial::gain(
                    g,
                    crate::identity::editorial::Resume::Kompromat,
                ) {
                    return Ok(());
                }
            } else {
                return Err("Missing Kompromat selection");
            }
            g.side = Side::Runner;
            crate::run::finish(g);
            return Ok(());
        }
        "beta_build" | "window_of_opportunity" | "rejig" | "spark_of_inspiration" => {
            return setup::resolve(g, name, a);
        }
        "direct_access" | "charm_offensive" | "chain_reaction" | "deep_dive" => {
            return board::resolve(g, name, a);
        }
        "scrounge" if g.effect.mode == Some("bottom") => {
            if a.mode != Some("decline") {
                let slot = a.heap.ok_or("Expected a heap program")?;
                let id = rig::remove_heap(g, slot);
                g.deal.runner.deck.push(id);
            }
        }
        "scrounge" => return install(g, name, a),
        "always_have_a_backup_plan" => {
            if a.answer.ok_or("Missing run retry decision")? {
                g.effect.mode = None;
                let server = g.run.as_ref().ok_or("Missing first run")?.server;
                return crate::run::second_run(g, server);
            }
            crate::run::finish(g);
            return Ok(());
        }
        "khusyuk" => return run_choices::aside(g, a),
        "into_the_depths" => return run_choices::depths(g, a),
        "burner" => return selection::place(g, a),
        "blueberry_diesel" => {
            if let Some(i) = a.stack_slot {
                let id = g.deal.runner.deck.remove(i);
                g.deal.runner.deck.push(id);
            }
            return crate::rig::finish_draw_event(g, 0, 2);
        }
        "reprise" if g.effect.mode.is_none() => {
            let site = a.site.ok_or("Missing Reprise target")?;
            let p = crate::servers::roots::uninstall(g, site);
            g.deal.corp.hand.push(p.id);
            g.effect.mode = Some("confirm");
            return Ok(());
        }
        "reprise" => {
            if a.answer.ok_or("Missing optional run")? {
                g.effect.mode = Some("run");
                return Ok(());
            }
        }
        "harmony_ar_therapy" => {
            selection::harmony(g, a.heap);
            return Ok(());
        }
        "meeting_of_minds" => return selection::meeting(g, a),
        "pinhole_threading" => return crate::run::pinhole_select(g, a),
        "chastushka" => {
            if let Some(i) = a.hand {
                g.effect.selected.push(i);
                if g.effect.selected.len() < g.modes_left.min(g.deal.corp.hand.len()) {
                    return Ok(());
                }
            }
            return trash_sabotage(g);
        }
        "lie_low" => {
            if let Some(n) = a.contribution {
                g.tags -= n as u8;
                if n > 0 {
                    return crate::rig::untag::resolve(g, crate::rig::untag::Resume::Event);
                }
            } else if a.mode == Some("draw") {
                return crate::rig::economy::finish(g, 0, 4);
            } else if g.tags > 0 {
                g.effect.mode = a.mode;
                return Ok(());
            }
        }
        "chrysopoeian_skimming" if a.hand.is_some() => {
            crate::identity::reveal(g);
            g.clicks[1] += 1;
            return rig::economy::finish(g, 0, 1);
        }
        "katorga_breakout" => {
            let i = a.heap.ok_or("Missing heap recovery target")?;
            let id = rig::remove_heap(g, i);
            g.deal.runner.hand.push(id);
            return resume(g);
        }
        "bahia_bands" => return bahia(g, a),
        "illumination" => {
            if a.mode == Some("decline") {
                return resume(g);
            }
            return install(g, name, a);
        }
        "rigging_up" if g.effect.mode == Some("charge") => {
            if a.answer.ok_or("Missing charge decision")? {
                let i = g
                    .effect
                    .installed
                    .and_then(|target| target.slot(g))
                    .ok_or("Missing charge target")?;
                let p = &mut g.rig.pieces[i];
                let n = p.power.as_mut().ok_or("Missing power counter")?;
                *n = n.checked_add(1).ok_or("Power overflow")?;
            }
        }
        "privileged_access" if g.effect.mode.is_none() => {
            let mode = a
                .mode
                .filter(|m| matches!(*m, PROGRAM | RESOURCE) && Some(*m) != g.effect.first_mode)
                .ok_or("Invalid Privileged Access mode")?;
            return privileged_mode(g, mode);
        }
        "privileged_access" if a.mode == Some("decline") => {
            return next_privileged(g);
        }
        "the_price" | "rigging_up" | "privileged_access" if a.mode != Some("decline") => {
            return install(g, name, a);
        }
        _ => {}
    }
    finish(g);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    fn pick(g: &mut Game, legal: impl Fn(&Action) -> bool) {
        let mut actions = vec![];
        g.actions(&mut actions);
        let action = actions
            .iter()
            .find(|a| legal(a))
            .unwrap_or_else(|| panic!("No matching {:?} action among {actions:?}", g.phase));
        g.apply(*action).unwrap();
    }

    #[test]
    fn skimming_reveal_refunds_once_then_waits_for_the_runners_first_draw() {
        let mut g = test_game(Side::Runner, &["chrysopoeian_skimming"], 4, 5);
        g.identities[0] = id(crate::identity::HYOUBU).unwrap();
        rig::place(&mut g, id("the_class_act").unwrap(), 0, None).unwrap();
        let event = g.deal.runner.hand[0];
        let agenda = id("superconducting_hub").unwrap();
        let [bottom, drawn] = ["hermes", "sure_gamble"].map(|name| id(name).unwrap());
        g.deal.corp.hand = vec![agenda];
        g.deal.runner.deck = vec![bottom, drawn];
        pick(&mut g, |a| a.kind == "play");
        assert_eq!((g.side, g.clicks[1]), (Side::Corp, 3));
        let credits = g.credits[0];
        let mut decline = g.clone();
        pick(&mut decline, |a| a.mode == Some("decline"));
        // Looking at R&D is not a Corp reveal.
        assert_eq!(decline.credits[0], credits);
        crate::identity::reveal(&mut decline);
        assert_eq!(decline.credits[0], credits + 1);
        assert_eq!(decline.clicks[1], 3);
        assert!(!decline.deal.runner_drawn);
        assert_eq!(decline.discard[1], [event]);

        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        assert_eq!(g.credits[0], credits + 1);
        assert_eq!((g.clicks[1], g.resolving), (4, Some(event)));
        assert!(g.discard[1].is_empty() && g.deal.runner.hand.is_empty());
        pick(&mut g, |a| a.deck_position == Some(1));
        assert_eq!(g.deal.corp.hand, [agenda]);
        assert_eq!(g.deal.runner.hand, [drawn]);
        assert_eq!(g.deal.runner.deck, [bottom]);
        crate::identity::reveal(&mut g);
        assert_eq!(g.credits[0], credits + 1);
        assert_eq!((g.clicks[1], g.resolving), (4, None));
        assert_eq!(g.discard[1], [event]);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
    }

    #[test]
    fn epilogue_removes_the_event_only_after_the_interrupted_draw() {
        let mut g = test_game(Side::Runner, &["ashen_epilogue"], 4, 10);
        rig::place(&mut g, id("the_class_act").unwrap(), 0, None).unwrap();
        let event = g.deal.runner.hand[0];
        pick(&mut g, |a| a.kind == "play");
        assert_eq!(g.servers.removed.len(), 5);
        assert_eq!(g.resolving, Some(event));
        assert!(g.deal.runner.hand.is_empty());
        let deck = g.deal.runner.deck.clone();
        pick(&mut g, |a| a.deck_position == Some(1));
        assert_eq!(g.deal.runner.hand, deck[1..6]);
        assert_eq!(g.deal.runner.deck.last(), deck.first());
        assert_eq!(g.servers.removed.len(), 6);
        assert_eq!(g.servers.removed.last(), Some(&event));
        assert!(g.discard[1].is_empty() && g.resolving.is_none());
    }

    #[test]
    fn beta_build_shuffles_only_after_the_private_choice_even_without_a_target() {
        let mut g = test_game(Side::Runner, &["beta_build"], 4, 5);
        g.deal.runner.deck = vec![id("conduit").unwrap(), id("joy_ride").unwrap()];
        g.samples = Some(vec![]);
        pick(&mut g, |a| a.kind == "play");
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu, [choice("decline", Some("install"))]);
        assert!(g.samples.as_ref().unwrap().is_empty());
        g.apply(menu[0]).unwrap();
        assert_eq!(g.samples.as_ref().unwrap(), &[2]);
        pick(&mut g, |a| a.mode == Some("hq"));
        assert!(g.run.is_some());
    }

    #[test]
    fn direct_access_keeps_deck_rules_and_starter_identities_registered() {
        for (corp, runner) in [
            (
                "ampere_cybernetics_for_anyone",
                "tao_salonga_telepresence_magician",
            ),
            (
                "ampere_cybernetics_for_anyone",
                "nova_initiumia_catalyst_impetus",
            ),
            (
                "the_syndicate_profit_over_principle",
                "the_catalyst_convention_breaker",
            ),
        ] {
            let mut g = test_game(Side::Runner, &["direct_access"], 4, 5);
            let identities = [id(corp).unwrap(), id(runner).unwrap()];
            g.identities = identities;
            pick(&mut g, |a| a.kind == "play");
            assert_eq!(g.identities, identities);
            assert_eq!(crate::identity::corp(&g), "");
            assert_eq!(crate::identity::text(&g, Side::Runner), "");
            pick(&mut g, |a| a.mode == Some("archives"));
            for _ in 0..12 {
                if g.effect.direct {
                    break;
                }
                pick(&mut g, |a| a.kind == "continue");
            }
            assert!(g.effect.direct);
            pick(&mut g, |a| a.answer == Some(true));
            assert_eq!(crate::identity::corp(&g), corp);
            assert_eq!(crate::identity::text(&g, Side::Runner), runner);
        }
    }

    #[test]
    fn direct_access_suspends_gamenet_during_runner_credit_loss() {
        let mut g = test_game(Side::Runner, &["direct_access"], 4, 5);
        g.identities = [
            id(crate::identity::GAMENET).unwrap(),
            id("rene_loup_arcemont_party_animal").unwrap(),
        ];
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.mode == Some("hq"));
        let before = g.credits;
        crate::rig::credits::corp_loss(&mut g, 1);
        assert_eq!(g.credits, [before[0], before[1] - 1]);
        assert!(crate::reactions::Source::active_identity(&g, Side::Runner).is_none());
    }

    #[test]
    fn direct_access_suspends_the_goal_modifier_but_keeps_issuaqs_counters() {
        let mut g = test_game(Side::Runner, &["direct_access"], 4, 5);
        g.identities = [
            id(crate::identity::ISSUAQ).unwrap(),
            id("mercury_chrome_libertador").unwrap(),
        ];
        g.identity.power = 2;
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        assert_eq!(g.goal(Side::Corp), 5);
        pick(&mut g, |a| a.kind == "play");
        assert_eq!(g.goal(Side::Corp), 7);
        pick(&mut g, |a| a.mode == Some("hq"));
        for _ in 0..12 {
            if g.phase == Phase::Access {
                break;
            }
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.access == Some("leave"));
        assert!(g.effect.direct);
        assert_eq!(g.goal(Side::Corp), 7);
        for answer in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(answer));
            assert_eq!(branch.identity.power, 2);
            assert_eq!(branch.goal(Side::Corp), 5);
            assert_eq!(branch.goal(Side::Runner), 7);
        }
    }

    #[test]
    fn direct_access_keeps_both_identities_blank_through_the_return_choice() {
        let mut g = test_game(Side::Runner, &["direct_access"], 4, 5);
        let mirror = crate::identity::mirror::ID;
        let mercury = "mercury_chrome_libertador";
        g.identities = [id(mirror).unwrap(), id(mercury).unwrap()];
        g.deal.corp.hand = vec![id("hedge_fund").unwrap(), id("whitespace").unwrap()];
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.mode == Some("hq"));
        // Mercury would otherwise offer a second access on this breach.
        for _ in 0..12 {
            if g.phase == Phase::Access {
                break;
            }
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.access == Some("leave"));
        assert_eq!(crate::identity::corp(&g), "");
        assert_eq!(crate::identity::text(&g, Side::Runner), "");
        for answer in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(answer));
            assert_eq!(crate::identity::corp(&branch), mirror);
            assert_eq!(crate::identity::text(&branch, Side::Runner), mercury);
            assert!(!branch.effect.direct);
        }
    }

    #[test]
    fn direct_access_suspends_the_toll_and_does_not_flip_earth_on_success() {
        let mut g = test_game(Side::Runner, &["direct_access"], 4, 5);
        g.identities = [
            id(crate::identity::EARTH).unwrap(),
            id("mercury_chrome_libertador").unwrap(),
        ];
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.identity.flipped = true;
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.mode == Some("hq"));
        for _ in 0..12 {
            if g.phase == Phase::Access {
                break;
            }
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.access == Some("leave"));
        assert_eq!(crate::identity::corp(&g), "");
        assert_eq!(crate::identity::run_cost(&g, "remote1"), 0);
        pick(&mut g, |a| a.answer == Some(false));
        assert!(g.identity.flipped);
        assert_eq!(crate::identity::run_cost(&g, "remote1"), 6);
    }

    fn shuffle_prompt(corp: &str) -> Game {
        let mut g = test_game(Side::Runner, &["direct_access"], 4, 12);
        g.identities = [id(corp).unwrap(), id(crate::identity::ZAHYA).unwrap()];
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.mode == Some("archives"));
        for _ in 0..12 {
            if g.effect.direct {
                break;
            }
            pick(&mut g, |a| a.kind == "continue");
        }
        assert!(g.run.is_none() && g.effect.direct);
        #[cfg(feature = "listener-audit")]
        {
            g.listener_tape = Some(vec![]);
        }
        g
    }

    fn remote(g: &mut Game, name: &'static str, root: &[&str], ice: &[&str]) {
        let mut piece = |name: &&str| {
            g.servers.installed_count += 1;
            crate::servers::Installed {
                instance: g.servers.installed_count,
                id: id(name).unwrap(),
                rezzed: *name != "envelopment",
                advancement: 0,
                power: 0,
                credit: 0,
                extra: Default::default(),
                serial: g.serial,
                seen: false,
                faceup_agenda: false,
            }
        };
        g.servers.sites.push(crate::servers::Server {
            id: name,
            root: root.iter().map(&mut piece).collect(),
            ice: ice.iter().map(piece).collect(),
        });
    }

    fn keep_menu(g: &Game, expected: &[&'static str]) {
        assert_eq!((g.phase, g.side), (Phase::Identity, Side::Corp));
        assert_eq!(
            crate::verify::PromptView::project(g).id(),
            Some(g.identities[0])
        );
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(
            menu,
            expected
                .iter()
                .map(|s| choice(s, Some("targetServer")))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn direct_access_restores_earth_before_choosing_and_resumes_both_shuffle_answers() {
        let mut base = shuffle_prompt(crate::identity::EARTH);
        base.identity.flipped = true;
        remote(&mut base, "remote2", &["la_costa_grid"], &[]);
        remote(&mut base, "remote3", &[], &["envelopment"]);
        let event = id("direct_access").unwrap();
        let cards = base.deal.runner.deck.len();
        for shuffle in [false, true] {
            let mut g = base.clone();
            pick(&mut g, |a| a.answer == Some(shuffle));
            keep_menu(&g, &["remote2", "remote3"]);
            assert_eq!(crate::identity::corp(&g), crate::identity::EARTH);
            assert_eq!(
                crate::identity::text(&g, Side::Runner),
                crate::identity::ZAHYA
            );
            assert_eq!(crate::identity::run_cost(&g, "remote2"), 6);
            assert_eq!(crate::identity::focus_face(&g, g.identities[0]), Some(1));
            assert_eq!(g.resolving, (!shuffle).then_some(event));
            assert_eq!(g.deal.runner.deck.len(), cards + usize::from(shuffle));
            assert!(g.discard[1].is_empty());
            pick(&mut g, |a| a.mode == Some("remote2"));
            assert_eq!(g.discard[0], [id("envelopment").unwrap()]);
            assert_eq!(g.archives_public, [false]);
            assert_eq!(g.discard[1], if shuffle { vec![] } else { vec![event] });
            assert!(g.resolving.is_none() && g.identity.remotes.is_none());
            #[cfg(feature = "listener-audit")]
            assert_eq!(
                g.listener_tape
                    .as_ref()
                    .unwrap()
                    .iter()
                    .filter(|s| s.starts_with("fire:unblanked:"))
                    .count(),
                1
            );
            for side in [Side::Runner, Side::Corp] {
                assert_eq!((g.phase, g.side), (Phase::Response, side));
                pick(&mut g, |a| a.kind == "continue");
            }
            pick(&mut g, |a| a.kind == "run" && a.server == Some("remote2"));
        }
    }

    #[test]
    fn direct_access_teia_keeps_two_then_game_trashes_all_losses_as_one_batch() {
        let mut g = shuffle_prompt("a_teia_ip_recovery");
        remote(
            &mut g,
            "remote2",
            &["calvin_b4l3y", "daniela_jorge_inacio"],
            &["kessleroid"],
        );
        remote(&mut g, "remote4", &[], &["envelopment"]);
        remote(&mut g, "remote6", &["nanoetching_matrix"], &["envelopment"]);
        remote(&mut g, "remote9", &[], &["envelopment"]);
        // The rig was installed in reverse order. Trash follows the servers.
        for (server, name) in [("remote6", "hush"), ("remote2", "botulus")] {
            rig::place(&mut g, id(name).unwrap(), 0, Some((server, true, 0))).unwrap();
        }
        let credits = g.credits;
        let hand = g.deal.runner.hand.clone();
        pick(&mut g, |a| a.answer == Some(false));
        keep_menu(&g, &["remote2", "remote4", "remote6", "remote9"]);
        pick(&mut g, |a| a.mode == Some("remote9"));
        keep_menu(&g, &["remote2", "remote4", "remote6"]);
        assert!(g.discard.iter().all(Vec::is_empty));
        pick(&mut g, |a| a.mode == Some("remote4"));
        assert_eq!(
            g.discard[0],
            [
                "calvin_b4l3y",
                "daniela_jorge_inacio",
                "kessleroid",
                "nanoetching_matrix",
                "envelopment"
            ]
            .map(|s| id(s).unwrap())
        );
        assert_eq!(g.archives_public, [true, true, true, true, false]);
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.discard[1], ["botulus", "hush"].map(|s| id(s).unwrap()));
        assert_eq!(g.deal.runner.hand, hand);
        assert_eq!(g.servers.installed_trash, None);
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(
            menu.iter().map(|a| a.archives).collect::<Vec<_>>(),
            [Some(0), Some(3)]
        );
        for first in menu {
            assert_eq!(first.trigger, Some("trash"));
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
            assert_eq!(branch.credits, credits);
            assert_eq!(
                branch.discard[1].last(),
                Some(&id("direct_access").unwrap())
            );
            assert_eq!(
                branch
                    .servers
                    .iter()
                    .skip(3)
                    .map(|s| s.id)
                    .collect::<Vec<_>>(),
                ["remote4", "remote9"]
            );
        }
    }

    #[test]
    fn direct_access_suspends_thule_for_one_run_but_still_records_the_steal() {
        let thule = "thule_subsea_safety_below";
        let tao = "tao_salonga_telepresence_magician";
        let mut g = test_game(Side::Runner, &["direct_access"], 4, 5);
        g.identities = [id(thule).unwrap(), id(tao).unwrap()];
        g.deal.corp.hand = vec![id("ontological_dependence").unwrap(); 2];
        let steal = |g: &mut Game| {
            for _ in 0..12 {
                if g.phase == Phase::Access {
                    break;
                }
                pick(g, |a| a.kind == "continue");
            }
            pick(g, |a| a.access == Some("steal"));
        };
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.mode == Some("hq"));
        steal(&mut g);
        assert_eq!(g.rig.stolen_at, Some(g.serial));
        assert_eq!(
            (g.points[1], g.core, g.clicks[1], g.credits[1]),
            (2, 0, 3, 4)
        );
        assert!(g.run.is_none() && g.effect.direct);
        assert_eq!(crate::identity::corp(&g), "");
        assert_eq!(crate::identity::text(&g, Side::Runner), "");

        // Thule reacts to every theft, including a second one this turn.
        for shuffle in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(shuffle));
            assert_eq!(crate::identity::corp(&branch), thule);
            assert_eq!(crate::identity::text(&branch, Side::Runner), tao);
            for _ in 0..2 {
                pick(&mut branch, |a| a.kind == "continue");
            }
            pick(&mut branch, |a| a.kind == "run" && a.server == Some("hq"));
            steal(&mut branch);
            assert_eq!((branch.phase, branch.points[1]), (Phase::AccessChoice, 4));
            pick(&mut branch, |a| a.answer == Some(true));
            assert_eq!(
                (branch.core, branch.clicks[1], branch.credits[1]),
                (0, 1, 2)
            );
        }
    }

    #[test]
    fn direct_access_blanks_every_corp_and_zahya_through_the_shuffle_choice() {
        use crate::catalog::{Kind, card, count};
        for identity in (1..=count() as u16).map(card) {
            if identity.side == Side::Corp && identity.kind == Kind::Identity {
                blank_hq_run(&identity.id);
            }
        }
    }

    fn blank_hq_run(corp: &str) {
        let runner = "zahya_sadeghi_versatile_smuggler";
        let event = id("direct_access").unwrap();
        let mut g = test_game(Side::Runner, &["direct_access"], 4, 5);
        g.identities = [id(corp).unwrap(), id(runner).unwrap()];
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        pick(&mut g, |a| a.kind == "play");
        assert_eq!(crate::identity::corp(&g), "");
        pick(&mut g, |a| a.mode == Some("hq"));
        for _ in 0..12 {
            if g.phase == Phase::Access {
                break;
            }
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.access == Some("leave"));
        // A central access normally offers Zahya's payout at run end.
        assert!(g.run.is_none() && g.effect.direct);
        assert_eq!(crate::identity::corp(&g), "");
        assert_eq!(crate::identity::text(&g, Side::Runner), "");
        for shuffle in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(shuffle));
            assert_eq!(branch.deal.runner.deck.contains(&event), shuffle);
            assert_eq!(branch.discard[1].contains(&event), !shuffle);
            assert_eq!(crate::identity::corp(&branch), corp);
            assert_eq!(crate::identity::text(&branch, Side::Runner), runner);
        }
    }
}
