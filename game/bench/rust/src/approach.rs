//! Manual priority on the way to the next piece of ice.
use crate::catalog::{Side, card};
use crate::game::{Action, Game, Phase};
use crate::servers::{Installed, Site};
use serde_json::Value;
pub(crate) mod barrier;
pub(crate) mod brasilia;
pub(crate) mod harmonic;
pub(crate) mod mitra;
pub(crate) mod sacrifice;
pub(crate) use sacrifice::AfterTrash;

/// Moving an installed copy retains its identity, hosted cards and counters.
pub(crate) fn outermost(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let server = g.run.as_ref().ok_or("Missing run")?.server;
    let origin = g
        .servers
        .sites
        .iter_mut()
        .find(|s| s.id == site.0)
        .ok_or("Missing Tributary server")?;
    let ice = origin.ice.remove(site.2);
    let dest = g.servers.sites.iter_mut().find(|s| s.id == server).unwrap();
    let target = (server, true, dest.ice.len());
    dest.ice.push(ice);
    g.run.as_mut().unwrap().position = dest.ice.len();
    for p in &mut g.rig.pieces {
        if p.host == Some(site) {
            p.host = Some(target);
        } else if let Some((id, _, k)) = &mut p.host
            && *id == site.0
            && *k > site.2
        {
            *k -= 1;
        }
    }
    g.servers
        .sites
        .retain(|s| !s.id.starts_with("remote") || !s.root.is_empty() || !s.ice.is_empty());
    Ok(())
}

/// Exchange whole pieces with their hosted programs attached. A pass
/// reaction can still show the encounter, including settled rows and
/// temporary effects. Rebase only the bonuses supplied by its location.
pub(crate) fn swap_ice(g: &mut Game, first: Site, second: Site) {
    let bonus = |g: &Game, site: Site| {
        let server = g.servers.iter().find(|s| s.id == site.0).unwrap();
        server.ice_bonus(g, site.2) + server.rime_bonus(g) + crate::rig::hosts::modifier(g, site)
    };
    let exchanged = |site| {
        if site == first {
            second
        } else if site == second {
            first
        } else {
            site
        }
    };
    let live = g
        .run
        .as_ref()
        .and_then(|r| r.encounter.as_ref())
        .filter(|e| {
            g.servers
                .get(e.site)
                .is_some_and(|p| p.instance == e.instance)
        })
        .map(|e| (exchanged(e.site), bonus(g, e.site)));
    let a = g.servers.get(first).unwrap().clone();
    let b = g.servers.get(second).unwrap().clone();
    *g.servers.get_mut(first).unwrap() = b;
    *g.servers.get_mut(second).unwrap() = a;
    for p in &mut g.rig.pieces {
        p.host = p.host.map(exchanged);
    }
    if let Some((site, before)) = live {
        let delta = bonus(g, site) - before;
        let e = g.run.as_mut().unwrap().encounter.as_mut().unwrap();
        e.site = site;
        e.bonus += delta;
    }
}

pub(crate) fn grant(g: &mut Game, instance: u32) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    if r.extra_rows(instance) >= 31 {
        return Err("Too many Thunderbolt subroutines");
    }
    r.boosted_ice.push(instance);
    r.thunderbolt.push(instance);
    Ok(())
}

// The active rez occurrence owns the return, including the side to which
// priority belongs. A child may interrupt a single rez or a whole group.
fn interrupt_instruction(g: &mut Game, site: Option<Site>) -> Result<bool, &'static str> {
    let Some(parent) = crate::reactions::interrupt_parent(g, "rez") else {
        return Ok(false);
    };
    let supported = match parent {
        Phase::Initiation => {
            g.side == Side::Runner
                && g.run
                    .as_ref()
                    .is_some_and(|r| site.is_none_or(|s| r.server == s.0))
                && crate::reactions::resolving(g, "runStart")
        }
        Phase::Trigger => {
            g.side == Side::Runner
                && g.run.as_ref().is_some_and(|r| r.ended)
                && crate::reactions::resolving(g, "runEnd")
        }
        // Corp operations carry their own rez instruction and no run.
        Phase::Effect => g.run.is_none(),
        Phase::ApproachIce | Phase::Agenda => true,
        _ => false,
    };
    if parent != g.phase || !supported {
        return Err("Unsupported interrupted ice rez");
    }
    if g.servers.rez_offer.is_some() || g.servers.rez_resume.is_some() {
        return Err("Overlapping ice rez prompts");
    }
    g.servers.rez_resume = Some(parent);
    g.servers.rez_offer = site;
    g.phase = Phase::IceRez;
    g.side = Side::Corp;
    Ok(true)
}

// Uniqueness moved the first Laboratory pick to Archives before its
// printed rez instruction was published. Its source stays on the frame.
pub(crate) fn retired_rez(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.archives.ok_or("Missing retired ice source")?;
    if g.phase != Phase::Initiation
        || crate::reactions::running_archive(g) != Some(slot)
        || g.archives_public.get(slot) != Some(&true)
        || !interrupt_instruction(g, None)?
    {
        return Err("Invalid retired ice rez");
    }
    Ok(())
}

fn retired_source(g: &Game) -> Option<usize> {
    if g.servers.rez_offer.is_none()
        && g.servers.rez_resume == Some(Phase::Initiation)
        && crate::reactions::current(g, "rez")
    {
        return crate::reactions::running_archive(g);
    }
    None
}

fn open_ice_prompt(g: &mut Game, site: Site, direct_agenda: bool) -> Result<(), &'static str> {
    if interrupt_instruction(g, Some(site))? {
        return Ok(());
    }
    // Only direct agenda and ordinary approach calls own an unframed answer.
    if g.servers.rez_offer.is_some() || g.servers.rez_resume.is_some() {
        return Err("Overlapping ice rez prompts");
    }
    match g.phase {
        Phase::ApproachIce => g.phase = Phase::IceRez,
        Phase::Agenda if direct_agenda => {}
        _ => return Err("Unsupported unframed ice rez"),
    }
    g.servers.rez_offer = Some(site);
    Ok(())
}

pub(crate) fn finish_ice_prompt(g: &mut Game) -> Result<(), &'static str> {
    let interrupted = g.servers.rez_resume.is_some();
    restore_ice_prompt(g)?;
    if interrupted {
        crate::reactions::returned(g)?;
    }
    Ok(())
}

// An answered prompt can emit another occurrence. Restore its priority
// first so the child can keep that parent suspended until it completes.
fn restore_ice_prompt(g: &mut Game) -> Result<(), &'static str> {
    g.servers.rez_offer = None;
    if let Some(phase) = g.servers.rez_resume.take() {
        if crate::reactions::interrupt_parent(g, "rez") != Some(phase) {
            return Err("Unknown interrupted rez parent");
        }
        crate::reactions::restore_interrupt(g, "rez")?;
    } else {
        g.phase = Phase::ApproachIce;
        g.side = Side::Corp;
    }
    Ok(())
}

pub(crate) fn on_rez(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if crate::rig::hosts::suppressed(g, site) {
        return Ok(());
    }
    let p = g.servers.get_mut(site).ok_or("Missing rezzed ice")?;
    let name = card(p.id).id.as_str();
    // Stavka's trash is optional even when rezzed away from the attacked
    // server. In particular, Ob can install it on an entirely different one.
    if name == "stavka" {
        return sacrifice::offer(g, site);
    }
    match name {
        "envelopment" => {
            // Derez retains the counters. Leave one row for the printed
            // trash instruction after loading the additional four.
            p.power = p
                .power
                .checked_add(4)
                .filter(|&n| u32::from(n) < crate::encounter::SubMask::BITS)
                .ok_or("Unsupported number of ice subroutines")?;
        }
        "cloud_eater" => p.extra.cloud_eater_rez = Some(g.serial),
        "trebuchet" => {
            if crate::identity::editorial::bad_pub(g) {
                return Err("Unsupported Trebuchet publicity prevention");
            }
        }
        "grubber" if !site.0.starts_with("remote") => {
            use crate::identity::editorial::{Resume, gain};
            if gain(g, Resume::Rez) {
                return Ok(());
            }
        }
        "logjam" => {
            let mut kinds = Vec::new();
            for (&id, &public) in g.discard[0].iter().zip(&g.archives_public) {
                let kind = card(id).kind;
                if public && !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            p.advancement += 1 + kinds.len() as u8;
        }
        _ => {}
    }
    if name == "lycian_multi_munition" {
        g.servers.get_mut(site).unwrap().extra.lycian_types = 0;
        return open_ice_prompt(g, site, true);
    }
    // The attacked-server condition uses duringRun. The run is still
    // retained for run-end reactions, but is no longer an attack.
    if !g
        .run
        .as_ref()
        .is_some_and(|r| !r.ended && !r.standalone && r.server == site.0)
    {
        return Ok(());
    }
    // Send a Message holds the breach open while the Corp resolves
    // the free rez. Its own agenda prompt owns any follow-up question.
    let message = g.phase == Phase::Agenda
        && g.servers
            .agenda_id()
            .is_some_and(|id| card(id).id == "send_a_message");
    match name {
        "flyswatter" => crate::rig::purge(g)?,
        "wave" | "unsmiling_tsarevna" => return open_ice_prompt(g, site, message),
        "pulse" => g.clicks[1] = g.clicks[1].saturating_sub(1),
        "bumi_1_0" if !trojans(g).is_empty() => {
            return open_ice_prompt(g, site, message);
        }
        "ping" => {
            // A framed rez owns the whole packet, regardless of which
            // player answers first. Only a direct approach needs a marker.
            let framed = crate::reactions::interrupt_parent(g, "rez").is_some();
            let approach = g.phase == Phase::ApproachIce;
            if crate::identity::take_tag(g)? && !framed {
                if !approach {
                    return Err("Unsupported nested tag bonus on rez");
                }
                g.servers.rez_offer = Some(site);
            }
        }
        "ablative_barrier"
            if g.points.iter().any(|&x| x >= 3)
                && g.deal.corp.hand.iter().chain(&g.discard[0]).any(|&id| {
                    card(id).kind != crate::catalog::Kind::Agenda
                        && crate::servers::can_install(g, id)
                }) =>
        {
            return open_ice_prompt(g, site, true);
        }
        "klevetnik" if g.rig.has_kind(crate::catalog::Kind::Resource) => {
            return open_ice_prompt(g, site, false);
        }
        "anemone" | "hafrun" if !g.deal.corp.hand.is_empty() => {
            return open_ice_prompt(g, site, false);
        }
        "hakarl_1_0" => sacrifice::offer(g, site)?,
        _ => {}
    }
    Ok(())
}

pub(crate) fn rez_focus_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source;
    if let Some(prompt) = mitra::current(g) {
        // Only the initial question focuses the installed upgrade. The swap
        // prompt follows its trash and carries no source face.
        return match prompt {
            mitra::Prompt::Offer(site) => Some(Source::Site(site)),
            mitra::Prompt::Swap => None,
        };
    }
    if brasilia::prompt(g).is_some() || g.servers.barrier_source.is_some() {
        return None;
    }
    if crate::reactions::current(g, "passIce") {
        return crate::reactions::running_rig(g).map(Source::Rig);
    }
    if g.servers.mic.is_some() {
        return g.reactions.paid_source();
    }
    g.servers
        .rez_offer
        .map(Source::Site)
        .or_else(|| retired_source(g).map(Source::Archive))
}

pub(crate) fn rez_focus(g: &Game) -> Value {
    if crate::reactions::ordering(g) {
        return Value::Null;
    }
    if let Some(prompt) = mitra::current(g) {
        return prompt.focus(g);
    }
    if let Some(p) = brasilia::prompt(g) {
        return p.focus(g);
    }
    if let Some(source) = g.servers.barrier_source {
        return barrier::focus(g, source);
    }
    if crate::reactions::current(g, "passIce")
        && let Some(slot) = crate::reactions::running_rig(g)
    {
        return crate::rig::credits::installed_focus(g, slot);
    }
    if g.servers.mic.is_some() {
        return serde_json::json!({"id":"m_i_c"});
    }
    if let Some(slot) = retired_source(g) {
        return serde_json::json!({"id":card(g.discard[0][slot]).id});
    }
    let site = g.servers.rez_offer.unwrap();
    let mut face = g
        .servers
        .get(site)
        .unwrap()
        .projection(site.0.starts_with("remote"), Some(Side::Corp));
    let server = g.servers.iter().find(|s| s.id == site.0).unwrap();
    face["strength"] = serde_json::json!(server.ice_strength(g, site.2, server.rime_bonus(g)));
    if let Some(run) = &g.run
        && !crate::rig::hosts::attached(g, site, "hush")
    {
        for _ in 0..run.extra_rows(g.servers.get(site).unwrap().instance) {
            face["subs"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!([0, 0]));
        }
    }
    crate::rig::hosts::project_ice(g, site, &mut face, &mut g.rig.projection());
    face
}

fn trojans(g: &Game) -> Vec<Action> {
    g.rig
        .pieces
        .iter()
        .enumerate()
        .filter(|(_, p)| card(p.id).subtypes.iter().any(|s| s == "trojan"))
        .map(|(i, p)| Action {
            kind: "select",
            id: Some(p.id),
            rig: Some(i),
            purpose: Some("trash"),
            ..Action::default()
        })
        .collect()
}

pub(crate) fn rez_options(g: &Game, out: &mut Vec<Action>) {
    if let Some(prompt) = mitra::current(g) {
        return prompt.options(g, out);
    }
    if let Some(p) = brasilia::prompt(g) {
        return p.options(g, out);
    }
    if crate::reactions::current(g, "passIce") {
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        }));
        return;
    }
    if g.servers.mic.is_some() {
        out.extend(["spend", "resolve"].map(|mode| Action {
            kind: "choice",
            mode: Some(mode),
            purpose: Some("mode"),
            click_cost: (mode == "spend").then_some(1),
            ..Default::default()
        }));
        return;
    }
    if retired_source(g).is_some()
        || g.servers
            .rez_offer
            .is_some_and(|s| card(g.servers.get(s).unwrap().id).id == "lycian_multi_munition")
    {
        // Manual order uses all nonempty subsets of barrier, sentry,
        // code gate. Internally the two latter flags are reversed.
        out.extend([1, 4, 5, 2, 3, 6, 7].map(|mask| Action {
            kind: "choice",
            ice_type: Some(mask),
            ..Default::default()
        }));
        return;
    }
    let site = g.servers.rez_offer.unwrap();
    if card(g.servers.get(site).unwrap().id).id == "biawak" {
        return biawak_choices(g, site, approach_price(g, site).unwrap(), out);
    }
    if card(g.servers.get(site).unwrap().id).id == "ablative_barrier" {
        return barrier::options(g, site, out);
    }
    if harmonic::options(g, &card(g.servers.get(site).unwrap().id).id, out) {
        return;
    }
    if liability(g, site) {
        out.extend([true, false].map(|publicity| Action {
            kind: "choice",
            first_option: Some(publicity),
            ..Default::default()
        }));
        return;
    }
    if matches!(
        card(g.servers.get(site).unwrap().id).id.as_str(),
        "stavka" | "hakarl_1_0"
    ) {
        sacrifice::options(g, site, out);
        return;
    }
    if card(g.servers.get(site).unwrap().id).id == "klevetnik" {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if card(p.id).kind == crate::catalog::Kind::Resource {
                out.push(Action {
                    kind: "select",
                    rig: Some(i),
                    id: Some(p.id),
                    ..Default::default()
                });
            }
        }
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            ..Default::default()
        });
        return;
    }
    if card(g.servers.get(g.servers.rez_offer.unwrap()).unwrap().id).id == "bumi_1_0" {
        out.extend(trojans(g));
        out.push(Action {
            kind: "choice",
            purpose: Some("trash"),
            mode: Some("decline"),
            ..Action::default()
        });
        return;
    }
    if card(g.servers.get(g.servers.rez_offer.unwrap()).unwrap().id).id == "unsmiling_tsarevna" {
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Action::default()
        }));
        return;
    }
    if g.servers.hafrun_disable {
        out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
            kind: "select",
            id: Some(p.id),
            rig: Some(i),
            ..Action::default()
        }));
        return;
    }
    for (hand, &id) in g.deal.corp.hand.iter().enumerate() {
        out.push(Action {
            kind: "select",
            id: Some(id),
            hand: Some(hand),
            purpose: Some("trash"),
            ..Action::default()
        });
    }
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: Some("trash"),
        ..Action::default()
    });
}

pub(crate) fn rez_choice(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut menu = vec![];
    rez_options(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid ice rez choice");
    }
    if let Some(prompt) = mitra::current(g) {
        return prompt.choose(g, a);
    }
    if let Some(p) = brasilia::prompt(g) {
        return p.resolve(g, a);
    }
    if crate::reactions::current(g, "passIce") {
        let slot = crate::reactions::running_rig(g).ok_or("Missing pass source")?;
        if a.answer.ok_or("Missing click decision")? {
            g.clicks[1] += 1;
            if g.rig.run_click.replace(g.serial) == Some(g.serial) {
                let id = crate::rig::remove_source(g, slot);
                g.deal.runner.hand.push(id);
            }
        }
        return crate::reactions::resume(g);
    }
    if let Some(timing) = g.servers.mic.take() {
        g.reactions.clear_paid_source();
        if a.mode == Some("spend") {
            g.clicks[1] -= 1;
            g.phase = timing.resume;
            g.side = Side::Corp;
        } else {
            return crate::rig::Stop::Window(timing, Side::Corp).attempt(g);
        }
        return Ok(());
    }
    if let Some(mask) = a.ice_type {
        // Marks on a retired piece are not active in Archives and do not
        // survive a move. Never set them on another installation.
        if let Some(site) = g.servers.rez_offer {
            g.servers.get_mut(site).unwrap().extra.lycian_types = mask;
        }
        return finish_ice_prompt(g);
    }
    let site = g.servers.rez_offer.unwrap();
    if card(g.servers.get(site).unwrap().id).id == "biawak" {
        let cost = approach_price(g, site).ok_or("Missing Biawak quote")?;
        g.servers.rez_offer = None;
        g.phase = Phase::ApproachIce;
        return pay_biawak(g, site, cost, a, RezCost::Normal);
    }
    if card(g.servers.get(site).unwrap().id).id == "ablative_barrier" {
        return barrier::choose(g, site, a);
    }
    if matches!(
        card(g.servers.get(site).unwrap().id).id.as_str(),
        "wave" | "bloop"
    ) {
        return harmonic::resolve(g, site, a);
    }
    if liability(g, site) {
        g.servers.rez_offer = None;
        g.phase = Phase::ApproachIce;
        let fee = quote(g, site, g.servers.get(site).unwrap())
            .and_then(|a| a.credit_cost)
            .ok_or("Missing liability rez cost")?;
        let extra = if a.first_option.ok_or("Missing liability option")? {
            RezCost::Normal
        } else {
            RezCost::RemoveTag
        };
        return fund_rez(g, site, fee, extra);
    }
    if matches!(
        card(g.servers.get(site).unwrap().id).id.as_str(),
        "stavka" | "hakarl_1_0"
    ) {
        return sacrifice::answer_rez(g, site, a);
    }
    if card(g.servers.get(site).unwrap().id).id == "klevetnik" {
        if let Some(i) = a.rig {
            crate::rig::mute(g, i)?;
        }
    } else if card(g.servers.get(site).unwrap().id).id == "bumi_1_0" {
        if let Some(i) = a.rig {
            crate::servers::roots::corp_trash(g, i)?;
        }
    } else if a.answer == Some(true) {
        let run = g.run.as_mut().unwrap();
        let instance = g.servers.get(site).unwrap().instance;
        if !run.restricted_ice.contains(&instance) {
            run.restricted_ice.push(instance);
        }
        g.credits[1] += 2;
    } else if let Some(slot) = a.rig {
        g.run.as_mut().unwrap().no_break.push(slot);
        g.servers.hafrun_disable = false;
    } else if let Some(hand) = a.hand {
        return crate::reactions::hq::trash(g, &[hand], false, after_hq_trash);
    }
    finish_ice_prompt(g)
}

fn after_hq_trash(g: &mut Game) -> Result<(), &'static str> {
    let site = g.servers.rez_offer.ok_or("Missing HQ-trash ice")?;
    let ice = g.servers.get(site).ok_or("Missing rezzed ice")?;
    match card(ice.id).id.as_str() {
        "hafrun" => {
            if !g.rig.pieces.is_empty() {
                g.servers.hafrun_disable = true;
                return Ok(());
            }
        }
        "anemone" => {
            let phase = g.servers.rez_resume.unwrap_or(Phase::ApproachIce);
            if crate::encounter::take(
                g,
                2,
                false,
                Side::Corp,
                crate::encounter::Resume::IceRez(phase),
            )? {
                return Ok(());
            }
        }
        _ => return Err("Unexpected HQ-trash ice"),
    }
    finish_ice_prompt(g)
}

pub(crate) fn extra_abilities(g: &Game, s: &crate::servers::Server, out: &mut Vec<Action>) {
    if g.run.as_ref().is_none_or(|r| r.server != s.id) {
        return;
    }
    for (i, p) in s.ice.iter().enumerate() {
        if p.rezzed
            && matches!(card(p.id).id.as_str(), "event_horizon" | "m_i_c")
            && !crate::rig::hosts::attached(g, (s.id, true, i), "hush")
        {
            out.push(Action {
                kind: "ability",
                site: Some((s.id, true, i)),
                id: Some(p.id),
                ..Action::default()
            });
        }
    }
}

pub(crate) fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let site = a.site.ok_or("No ice source")?;
    let p = g.servers.get(site).ok_or("Invalid ice source")?;
    if !site.1
        || !p.rezzed
        || !matches!(card(p.id).id.as_str(), "event_horizon" | "m_i_c")
        || crate::rig::hosts::attached(g, site, "hush")
        || a.id != Some(p.id)
        || g.run.as_ref().is_none_or(|r| r.server != site.0)
    {
        return Err("Inactive ice ability");
    }
    let offer_click = card(p.id).id == "m_i_c";
    if offer_click && g.clicks[1] > 0 {
        // Reserve the trash receipt before an Ob install can append
        // other cards to Archives or remove an earlier copy.
        g.reactions.paid_to_archives(g.discard[0].len());
    }
    g.passed = false;
    sacrifice::trash(g, site, AfterTrash::EndRun { offer_click })
}

/// After initiation, an unprotected server still has a movement window.
pub fn start(g: &mut Game) {
    g.side = Side::Runner;
    g.passed = false;
    g.run.as_mut().unwrap().baklan_rows = None;
    // Initiation keeps the original position through both players' windows.
    // If a sacrifice removed that position, movement starts inside the ice.
    let approached = location(g)
        .and_then(|site| g.servers.get(site))
        .map(|p| p.instance);
    g.run.as_mut().unwrap().approached_ice = approached;
    g.run.as_mut().unwrap().archived_ice = None;
    if approached.is_none() {
        g.run.as_mut().unwrap().position = 0;
        g.phase = Phase::Movement;
    } else if let Err(reason) = mitra::start(g) {
        g.run.as_mut().unwrap().interrupt = Some(reason);
    }
}

/// The run's position counts the just-passed ice through the jack-out choice.
pub fn inward(g: &mut Game) -> Result<(), &'static str> {
    let run = g.run.as_mut().unwrap();
    run.encounter = None;
    run.baklan_rows = None;
    run.approached_ice = None;
    run.archived_ice = None;
    run.vacated = false;
    run.position = run.position.saturating_sub(1);
    g.side = Side::Runner;
    g.passed = false;
    g.phase = if run.position == 0 {
        Phase::ApproachServer
    } else {
        Phase::Inward
    };
    Ok(())
}

fn location(g: &Game) -> Option<Site> {
    let run = g.run.as_ref()?;
    Some((run.server, true, run.position.checked_sub(1)?))
}

pub(crate) fn vacant(g: &Game) -> bool {
    g.run.as_ref().is_some_and(|r| r.vacated)
        || location(g).is_some_and(|site| g.servers.get(site).is_none())
}

fn approach_price(g: &Game, site: Site) -> Option<i16> {
    let extra = g.resolving.is_some_and(|id| card(id).id == "tread_lightly");
    let discount = crate::servers::roots::vovo_discount(g, site.0, true);
    crate::servers::installed_ice_fee(g, site, (if extra { 3 } else { 0 }) - discount)
}

pub(crate) fn quote(g: &Game, site: Site, p: &Installed) -> Option<Action> {
    if g.side != Side::Corp || p.rezzed || g.run.as_ref()?.server != site.0 {
        return None;
    }
    let approached = g.phase == Phase::ApproachIce
        && !g.run.as_ref()?.redirected
        && !vacant(g)
        && location(g) == Some(site);
    let special = card(p.id).id == "rime"
        && !crate::rig::hosts::suppressed(g, site)
        && matches!(
            g.phase,
            Phase::Initiation | Phase::ApproachIce | Phase::Inward | Phase::ApproachServer
        );
    if !approached && !special {
        return None;
    }
    let fee = approach_price(g, site)?;
    Some(Action {
        kind: "rez",
        id: Some(p.id),
        site: Some(site),
        credit_cost: Some(fee),
        ..Action::default()
    })
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side == Side::Runner {
        crate::rig::priority(g, out);
    } else {
        crate::corp::options(g, out);
    }
    out.push(Action {
        kind: "continue",
        ..Action::default()
    });
}

fn liability(g: &Game, site: Site) -> bool {
    matches!(
        card(g.servers.get(site).unwrap().id).id.as_str(),
        "valentao" | "piranhas"
    ) && !crate::rig::hosts::attached(g, site, "hush")
}

pub(crate) fn biawak_choices(g: &Game, site: Site, price: i16, out: &mut Vec<Action>) {
    crate::corp::forfeit_choices(g, out);
    if g.credits[0] + crate::servers::roots::grid_funds(g, site.0) >= price {
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            purpose: Some("forfeit"),
            ..Default::default()
        });
    }
}

pub(crate) fn pay_biawak(
    g: &mut Game,
    site: Site,
    cost: i16,
    a: Action,
    next: RezCost,
) -> Result<(), &'static str> {
    if let Some(i) = a.corp_score {
        return crate::corp::forfeit_for_rez(
            g,
            i,
            crate::corp::AfterForfeit::Biawak(site, (cost - 10).max(0), next),
        );
    }
    fund_rez(g, site, cost, next)
}

// An exchange that changes the quote (Biawak) is already paid by this
// point. An additional cost is chosen but paid only after funding, while
// the ice is still unrezzed. Liability defaults to taking bad publicity.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RezCost {
    Normal,
    RemoveTag,
    Derez(Site),
    Split(crate::servers::SplitRez),
}

pub(crate) fn fund_rez(
    g: &mut Game,
    site: Site,
    fee: i16,
    extra: RezCost,
) -> Result<(), &'static str> {
    if fee > 0 && crate::servers::roots::grid_funds(g, site.0) > 0 {
        return crate::servers::roots::mahkota(g, site, fee, extra);
    }
    if g.credits[0] < fee {
        return Err("Cannot afford ice rez");
    }
    g.credits[0] -= fee;
    finish_rez(g, site, extra)
}

pub(crate) fn finish_rez(g: &mut Game, site: Site, extra: RezCost) -> Result<(), &'static str> {
    if let RezCost::Split(parent) = extra {
        return parent.finish(g, site, Some(0));
    }
    if let RezCost::Derez(target) = extra {
        return harmonic::pay_bloop(g, site, target, |g, site| {
            paid_rez(
                g,
                site,
                true,
                crate::servers::roots::rez::AfterRez::Priority,
            )
        });
    }
    paid_rez(
        g,
        site,
        !matches!(extra, RezCost::RemoveTag),
        crate::servers::roots::rez::AfterRez::Priority,
    )
}

pub(crate) fn paid_rez(
    g: &mut Game,
    site: Site,
    publicity: bool,
    after: crate::servers::roots::rez::AfterRez,
) -> Result<(), &'static str> {
    if liability(g, site) {
        if publicity {
            if crate::identity::editorial::gain(
                g,
                crate::identity::editorial::Resume::Liability(site),
            ) {
                return Ok(());
            }
        } else {
            use crate::identity::synapse;
            g.tags -= 1;
            // The Corp paid a rez cost. Runner tag-removal listeners do not fire.
            let instance = g.servers.get(site).unwrap().instance;
            if synapse::removed(g, synapse::Resume::Liability(instance))? {
                return Ok(());
            }
        }
    }
    g.servers.get_mut(site).unwrap().rezzed = true;
    crate::servers::roots::rez::single(g, site, after)
}

pub fn apply(g: &mut Game, action: Action) -> Result<(), &'static str> {
    if action.kind == "rez" {
        let site = action.site.ok_or("Missing ice target")?;
        if !site.1 || g.servers.get(site).and_then(|p| quote(g, site, p)) != Some(action) {
            return Err("Invalid ice rez quote");
        }
        crate::servers::check_ice_rez(g, action.id.unwrap())?;
        g.passed = false;
        let discount = card(action.id.unwrap()).id == "biawak"
            && crate::corp::can_forfeit(g)
            && !crate::rig::hosts::attached(g, site, "hush");
        let extra = liability(g, site) && g.tags > 0
            || card(action.id.unwrap()).id == "bloop" && !crate::rig::hosts::suppressed(g, site);
        if discount || extra {
            g.phase = Phase::IceRez;
            g.servers.rez_offer = Some(site);
            return Ok(());
        }
        return fund_rez(g, site, action.credit_cost.unwrap(), RezCost::Normal);
    }
    if !matches!(g.phase, Phase::ApproachIce | Phase::Inward) || g.run.is_none() {
        return Err("Expected a run approach window");
    }
    if action.kind != "continue" {
        return Err("Invalid approach action");
    }
    if !g.passed {
        g.passed = true;
        g.side = g.side.other();
        return Ok(());
    }
    if crate::run::finish_if_vanished(g) || crate::corp::score_ice::restart(g) {
        return Ok(());
    }
    if g.phase == Phase::ApproachIce {
        let site = location(g).ok_or("Missing ice position")?;
        // Ice trashed during approach leaves its position vacant, even if
        // Ob installed a new copy there. Close without passing that ice.
        if vacant(g) {
            g.side = Side::Runner;
            g.passed = false;
            g.phase = Phase::Movement;
            return Ok(());
        }
        if g.servers.get(site).unwrap().rezzed {
            return crate::encounter::start(g, site);
        }
        g.side = Side::Runner;
        g.passed = false;
        g.phase = Phase::Movement;
        crate::encounter::pass::begin(g, site)?;
    } else {
        start(g);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::servers::Installed;

    fn installed(name: &str) -> Installed {
        Installed {
            instance: 1,
            faceup_agenda: false,
            id: id(name).unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        }
    }

    fn menu(g: &Game) -> Vec<Action> {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        rows
    }

    fn pass(g: &mut Game) {
        g.apply(menu(g).into_iter().find(|a| a.kind == "continue").unwrap())
            .unwrap();
    }

    fn approach(event: bool) -> Game {
        let mut g = crate::menu::test_game(
            Side::Runner,
            &[if event { "tread_lightly" } else { "mayfly" }],
            4,
            20,
        );
        g.credits[0] = 6;
        g.servers.sites[0]
            .root
            .push(installed("manegarm_skunkworks"));
        g.servers.sites[1].ice = vec![installed("whitespace"), installed("palisade")];
        g.servers.sites[2].ice.push(installed("tithe"));
        g.servers.sites[2]
            .root
            .push(installed("manegarm_skunkworks"));
        g.apply(menu(&g).into_iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        if !event {
            pass(&mut g);
            pass(&mut g);
        }
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.server.or(a.mode) == Some("rd"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        pass(&mut g);
        pass(&mut g);
        g
    }

    #[test]
    fn sipa_rebases_passed_ice_strength_but_preserves_its_boost_and_settled_rows() {
        let mut g = crate::menu::test_game(Side::Runner, &["sipa", "gauss"], 4, 20);
        let mut ice = installed("palisade");
        ice.rezzed = true;
        let mut other = installed("whitespace");
        other.instance = 2;
        g.servers.sites[0].ice.push(other);
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![ice],
            root: vec![],
        });
        let take = |g: &mut Game, f: fn(&Action) -> bool| {
            g.apply(menu(g).into_iter().find(f).unwrap()).unwrap();
        };
        for _ in 0..2 {
            take(&mut g, |a| a.kind == "play" && a.hand == Some(0));
            if g.phase == Phase::Program {
                take(&mut g, |a| a.mode == Some("decline"));
            }
            pass(&mut g);
            pass(&mut g);
        }
        take(&mut g, |a| a.kind == "run" && a.server == Some("remote1"));
        g.run.as_mut().unwrap().boosted_ice.push(1);
        for _ in 0..4 {
            pass(&mut g);
        }
        let live = |g: &Game| {
            let e = g.run.as_ref().unwrap().encounter.as_ref().unwrap();
            (e.site, crate::encounter::strength(e), e.broken)
        };
        assert_eq!(live(&g), (("remote1", true, 0), 5, 0));
        take(&mut g, |a| a.dynamic == Some("auto-pump-and-break"));
        pass(&mut g);
        pass(&mut g);
        take(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(live(&g), (("hq", true, 0), 3, 1));
        assert_eq!(g.run.as_ref().unwrap().server, "remote1");
    }

    #[test]
    fn mitra_swaps_a_new_unrezzed_copy_before_the_approach_window() {
        let mut g = approach(false);
        g.servers.installed_count = 6;
        let mut source = installed("mitra_aman");
        source.instance = 5;
        g.servers.sites[1].root.push(source.clone());
        source.instance = 6;
        source.rezzed = true;
        g.servers.sites[1].root.push(source);
        g.deal.corp.hand = vec![id("tithe").unwrap()];
        start(&mut g);
        assert_eq!(g.phase, Phase::IceRez);
        assert_eq!(
            rez_focus_source(&g),
            Some(crate::tensor::focus::Source::Site(("rd", false, 1)))
        );
        let mut declined = g.clone();
        declined.apply(menu(&declined)[1]).unwrap();
        assert!(mitra::current(&declined).is_none());
        assert_eq!(
            (declined.credits[0], declined.phase),
            (6, Phase::ApproachIce)
        );
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.credits[0], 9);
        assert_eq!(g.servers.sites[1].root[0].instance, 5);
        assert!(rez_focus(&g).is_null());
        assert!(rez_focus_source(&g).is_none());
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.phase, Phase::ApproachIce);
        assert_eq!(g.side, Side::Runner);
        assert_eq!(g.run.as_ref().unwrap().position, 2);
        assert_eq!(g.deal.corp.hand, [id("palisade").unwrap()]);
        let fresh = g.servers.get(("rd", true, 1)).unwrap();
        assert_eq!(
            (fresh.id, fresh.rezzed, fresh.instance),
            (id("tithe").unwrap(), false, 7)
        );
    }

    #[test]
    fn unique_konjin_retires_the_older_copy_only() {
        let mut g = approach(false);
        let mut old = installed("konjin");
        old.rezzed = true;
        g.servers.sites[0].ice.push(old);
        g.servers.sites[1].ice[1] = installed("konjin");
        g.credits[0] = 20;
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(("rd", true, 1)))
            .unwrap();
        g.apply(rez).unwrap();
        assert!(g.servers.sites[0].ice.is_empty());
        assert!(g.servers.sites[1].ice[1].rezzed);
        assert_eq!(g.discard[0], [id("konjin").unwrap()]);
    }

    #[test]
    fn biawak_uses_the_original_price_and_forfeits_before_spending() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        *g.servers.get_mut(site).unwrap() = installed("biawak");
        let mail = id("greenmail").unwrap();
        let audit = id("vulnerability_audit").unwrap();
        g.scored[0] = vec![mail, audit];
        g.points[0] = 4;
        g.credits[0] = 4;
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        assert_eq!(rez.credit_cost, Some(14));
        let mut rich = g.clone();
        rich.credits[0] = 14;
        rich.apply(rez).unwrap();
        let decline = menu(&rich)
            .into_iter()
            .find(|a| a.mode == Some("decline"))
            .unwrap();
        rich.apply(decline).unwrap();
        assert_eq!((rich.credits[0], rich.points[0]), (0, 4));
        g.apply(rez).unwrap();
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].corp_score, Some(0));
        assert!(!g.servers.get(site).unwrap().rezzed);
        g.apply(choices[0]).unwrap();
        assert_eq!((g.credits[0], g.points[0]), (4, 3));
        assert_eq!(g.scored[0], [audit]);
        assert_eq!(g.servers.removed, [mail]);
        assert!(g.servers.get(site).unwrap().rezzed);
    }

    #[test]
    fn barry_installs_before_corp_rez_reactions_or_declines_without_spending_a_click() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        *g.servers.get_mut(site).unwrap() = installed("envelopment");
        g.identities[1] = crate::catalog::id("barry_baz_wong_tri_maf_veteran").unwrap();
        let hardware = crate::catalog::id("hermes").unwrap();
        g.deal.runner.hand = vec![crate::catalog::id("mayfly").unwrap(), hardware];
        g.credits[0] = 20;
        let before = (g.clicks[1], g.credits[1]);
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        assert_eq!(g.servers.get(site).unwrap().power, 0);
        assert_eq!(g.side, Side::Runner);
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].hand, Some(1));
        for a in choices {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.side, Side::Corp);
            assert_eq!(branch.phase, Phase::ApproachIce);
            assert_eq!(branch.clicks[1], before.0);
            assert_eq!(branch.credits[1], before.1 - a.credit_cost.unwrap_or(0));
            assert_eq!(branch.servers.get(site).unwrap().power, 4);
            assert_eq!(
                branch.deal.runner.hand.contains(&hardware),
                a.mode == Some("decline")
            );
        }
    }

    #[test]
    fn barry_install_meat_damage_skips_net_prevention_and_returns_rez_priority() {
        for name in [
            "wake_implant_v2a_jrj",
            "pan_weave",
            "hippocampic_mechanocytes",
        ] {
            let mut g = approach(false);
            let site = ("rd", true, 1);
            *g.servers.get_mut(site).unwrap() = installed("sandstone");
            g.identities[1] = id(crate::rig::offers::BARRY).unwrap();
            let airblade = id("airbladex_jsrf_ed").unwrap();
            crate::rig::place(&mut g, airblade, 0, None).unwrap();
            let hardware = id(name).unwrap();
            let hit = id("sure_gamble").unwrap();
            g.deal.runner.hand = vec![hardware, hit];
            pass(&mut g);
            let rez = menu(&g)
                .into_iter()
                .find(|a| a.kind == "rez" && a.site == Some(site))
                .unwrap();
            g.apply(rez).unwrap();
            let install = menu(&g)
                .into_iter()
                .find(|a| a.id == Some(hardware))
                .unwrap();
            g.samples = Some(Vec::new());
            g.apply(install).unwrap();
            assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Corp));
            assert_eq!(g.samples.unwrap(), [1]);
            assert_eq!(g.discard[1], [hit]);
            assert_eq!(g.core, 0);
            assert!(g.damage.is_none());
        }
    }

    #[test]
    fn hosted_saci_can_fund_barry_only_if_the_runner_resolves_it_first() {
        let mut g = crate::menu::test_game(Side::Runner, &["saci", "daily_casts"], 4, 10);
        g.identities[1] = id(crate::rig::offers::BARRY).unwrap();
        let site = ("hq", true, 0);
        g.servers.sites[0].ice.push(installed("palisade"));
        let choose = |g: &mut Game, test: fn(&Action) -> bool| {
            g.apply(menu(g).into_iter().find(test).unwrap()).unwrap();
        };
        choose(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        choose(&mut g, |a| a.site == Some(("hq", true, 0)));
        pass(&mut g);
        pass(&mut g);
        choose(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g);
        pass(&mut g);
        pass(&mut g);
        g.credits[1] = 0;
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, Some(g.identities[1]));
        assert_eq!(order[1].rig, Some(0));
        assert!(order.iter().all(|a| a.trigger == Some("rez")));

        let mut too_early = g.clone();
        too_early.apply(order[0]).unwrap();
        assert_eq!(too_early.credits[1], 3);
        assert_eq!(too_early.phase, Phase::ApproachIce);
        assert_eq!(too_early.rig.pieces.len(), 1);

        g.apply(order[1]).unwrap();
        assert_eq!(g.credits[1], 3);
        assert_eq!(g.phase, Phase::RigChoice);
        choose(&mut g, |a| {
            a.kind == "select" && a.id == id("daily_casts").ok()
        });
        assert_eq!(g.rig.pieces.len(), 2);
        assert_eq!(g.credits[1], 0);
        assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Corp));
    }

    fn with_mahkota(ice: &str) -> Game {
        let mut g = approach(false);
        let mut grid = installed("mahkota_langit_grid");
        grid.rezzed = true;
        grid.credit = 2;
        g.servers.sites[1].root.push(grid);
        g.servers.sites[1].ice[1] = installed(ice);
        pass(&mut g);
        g
    }

    #[test]
    fn mahkota_collects_liability_once_after_the_credit_split() {
        let site = ("rd", true, 1);
        for ice in ["valentao", "piranhas"] {
            let mut g = with_mahkota(ice);
            g.tags = 1;
            g.credits[0] = 8;
            let rez = menu(&g)
                .into_iter()
                .find(|a| a.kind == "rez" && a.site == Some(site))
                .unwrap();
            g.apply(rez).unwrap();
            assert_eq!(g.phase, Phase::IceRez);
            let options = menu(&g);
            assert_eq!(options.len(), 2);
            for option in options {
                let mut pending = g.clone();
                pending.apply(option).unwrap();
                assert_eq!(
                    (pending.credits[0], pending.bad_pub, pending.tags),
                    (8, 0, 1)
                );
                assert!(!pending.servers.get(site).unwrap().rezzed);
                let splits = menu(&pending);
                assert_eq!(splits.len(), 3);
                for split in splits {
                    let mut paid = pending.clone();
                    let n = split.contribution.unwrap();
                    paid.apply(split).unwrap();
                    let publicity = u8::from(option.first_option.unwrap());
                    assert_eq!((paid.bad_pub, paid.tags), (publicity, publicity));
                    assert_eq!(paid.credits[0], 8 - rez.credit_cost.unwrap() + n);
                    assert_eq!(paid.servers.sites[1].root[0].credit, 2 - n as u8);
                    assert!(paid.servers.get(site).unwrap().rezzed);
                    assert_eq!((paid.phase, paid.side), (Phase::ApproachIce, Side::Corp));
                }
            }
        }
    }

    #[test]
    fn mahkota_keeps_bloops_harmonic_active_until_the_split_is_locked_in() {
        let mut g = with_mahkota("bloop");
        let mut echo = installed("echo");
        echo.rezzed = true;
        echo.power = 1;
        g.servers.sites[2].ice[0] = echo;
        let site = ("rd", true, 1);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        assert!(!g.servers.get(site).unwrap().rezzed);
        assert!(g.servers.sites[2].ice[0].rezzed);
        let split = menu(&g)
            .into_iter()
            .find(|a| a.contribution == Some(1))
            .unwrap();
        g.apply(split).unwrap();
        assert!(g.servers.get(site).unwrap().rezzed);
        assert!(!g.servers.sites[2].ice[0].rezzed);
        assert_eq!(g.servers.sites[2].ice[0].power, 1);
        assert_eq!(g.credits[0], 7 - rez.credit_cost.unwrap());
    }

    #[test]
    fn mahkota_funds_bloop_once_and_only_reveals_it_after_the_derez_payouts() {
        let mut g = with_mahkota("bloop");
        let site = ("rd", true, 1);
        let host = ("archives", true, 0);
        let mut echo = installed("echo");
        echo.instance = 2;
        *g.servers.get_mut(host).unwrap() = echo;
        // The third Saci observes the incoming rez, never the payment.
        for target in [host, host, site] {
            crate::rig::place(&mut g, id("saci").unwrap(), 0, Some(target)).unwrap();
        }
        g.servers.get_mut(host).unwrap().rezzed = true;
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        let before = g.credits;
        g.apply(rez).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        let split = menu(&g)
            .into_iter()
            .find(|a| a.contribution == Some(1))
            .unwrap();
        g.apply(split).unwrap();
        let paid = before[0] + 1 - rez.credit_cost.unwrap();
        assert_eq!(g.credits, [paid, before[1]]);
        assert_eq!(g.servers.sites[1].root[0].credit, 1);
        assert!(!g.servers.get(host).unwrap().rezzed);
        assert!(!g.servers.get(site).unwrap().rezzed);
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for (slot, choice) in order.into_iter().enumerate() {
            assert_eq!(
                (choice.rig, choice.trigger),
                (Some(slot + 1), Some("derez"))
            );
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert_eq!(branch.credits, [paid, before[1] + 9]);
            assert_eq!(branch.servers.sites[1].root[0].credit, 1);
            assert!(branch.servers.get(site).unwrap().rezzed);
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::ApproachIce, Side::Corp)
            );
        }
    }

    #[test]
    fn mahkota_funds_full_biawak_or_discounts_after_forfeiture() {
        let mut g = with_mahkota("biawak");
        let site = ("rd", true, 1);
        g.credits[0] = 12;
        g.scored[0] = vec![id("greenmail").unwrap()];
        g.points[0] = 1;
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        let mut full = g.clone();
        full.apply(choices[1]).unwrap();
        assert_eq!((full.credits[0], full.points[0]), (0, 1));
        assert_eq!(full.servers.sites[1].root[0].credit, 0);
        assert!(full.servers.get(site).unwrap().rezzed);
        g.apply(choices[0]).unwrap();
        assert_eq!((g.credits[0], g.points[0]), (16, 0));
        assert!(!g.servers.get(site).unwrap().rezzed);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.credits[0], 14);
        assert!(g.servers.get(site).unwrap().rezzed);
    }

    #[test]
    fn mahkota_defers_rez_only_when_the_corp_can_choose_the_allocation() {
        let mut g = with_mahkota("ballista");
        let site = ("rd", true, 1);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        let mut tight = g.clone();
        tight.credits[0] = 3;
        tight.apply(rez).unwrap();
        assert_eq!(tight.credits[0], 0);
        assert_eq!(tight.servers.sites[1].root[0].credit, 0);
        assert!(tight.servers.get(site).unwrap().rezzed);
        g.apply(rez).unwrap();
        assert!(!g.servers.get(site).unwrap().rezzed);
        let choices = menu(&g);
        assert_eq!(
            choices
                .iter()
                .filter_map(|a| a.contribution)
                .collect::<Vec<_>>(),
            [2, 1, 0]
        );
        g.apply(choices[1]).unwrap();
        assert_eq!(g.credits[0], 2);
        assert_eq!(g.servers.sites[1].root[0].credit, 1);
        assert!(g.servers.get(site).unwrap().rezzed);
        assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Corp));
    }

    #[test]
    fn low_threat_barrier_orders_before_testing_the_threat_requirement() {
        let mut g = approach(false);
        g.credits[0] = 20;
        let site = ("rd", true, 1);
        let mut prototype = installed("working_prototype");
        prototype.instance = 3;
        prototype.rezzed = true;
        g.servers.sites[1].root.push(prototype);
        let mut ice = installed("ablative_barrier");
        ice.instance = 2;
        *g.servers.get_mut(site).unwrap() = ice;
        pass(&mut g);
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.kind == "rez" && a.site == Some(site))
                .unwrap(),
        )
        .unwrap();
        let triggers = menu(&g);
        assert_eq!(triggers.len(), 2);
        assert!(triggers.iter().all(|a| a.trigger == Some("rez")));
        assert_eq!(triggers[0].site, Some(site));
        assert_eq!(triggers[1].site, Some(("rd", false, 0)));
        for action in triggers {
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            assert_eq!(branch.phase, Phase::ApproachIce);
            assert_eq!(branch.servers.sites[1].root[0].power, 1);
        }
    }

    #[test]
    fn ablative_barrier_waives_the_click_but_quotes_other_servers_ice_costs() {
        let mut g = approach(false);
        g.points[1] = 3;
        g.deal.corp.hand = vec![
            crate::catalog::id("offworld_office").unwrap(),
            crate::catalog::id("ping").unwrap(),
        ];
        let site = ("rd", true, 1);
        *g.servers.get_mut(site).unwrap() = installed("ablative_barrier");
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        let before = g.credits[0];
        assert_eq!(menu(&g).len(), 2);
        assert_eq!(menu(&g)[0].hand, Some(1));
        g.apply(menu(&g)[0]).unwrap();
        assert!(!menu(&g).iter().any(|a| a.server == Some("rd")));
        let choice = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("archives"))
            .unwrap();
        assert_eq!(choice.credit_cost, Some(1));
        g.apply(choice).unwrap();
        assert_eq!(g.phase, Phase::Replace);
        assert_eq!(g.credits[0], before);
        let keep = menu(&g)
            .into_iter()
            .find(|a| a.mode == Some("decline"))
            .unwrap();
        g.apply(keep).unwrap();
        assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Corp));
        assert_eq!(g.credits[0], before - 1);
        assert_eq!(g.servers.sites[2].ice.len(), 2);
    }

    #[test]
    fn thunderbolt_orders_with_bumi_even_without_a_trojan_target() {
        let mut g = approach(false);
        g.identities[0] = id("thunderbolt_armaments_peace_through_power").unwrap();
        let site = ("rd", true, 1);
        let mut ice = installed("bumi_1_0");
        ice.instance = 85;
        *g.servers.get_mut(site).unwrap() = ice;
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].site, Some(site));
        assert_eq!(order[1].id, Some(g.identities[0]));
        for choice in order {
            let mut b = g.clone();
            b.apply(choice).unwrap();
            assert_eq!(b.phase, Phase::ApproachIce);
            assert_eq!(b.run.as_ref().unwrap().extra_rows(85), 1);
            assert!(b.servers.rez_offer.is_none());
        }
    }

    #[test]
    fn thunderbolt_rez_order_changes_when_the_new_subroutine_is_visible() {
        let mut g = approach(false);
        g.identities[0] = id("thunderbolt_armaments_peace_through_power").unwrap();
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        let site = ("rd", true, 1);
        let mut ice = installed("anemone");
        ice.instance = 84;
        *g.servers.get_mut(site).unwrap() = ice;
        pass(&mut g);
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.kind == "rez" && a.site == Some(site))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(menu(&g).len(), 2);
        for order in menu(&g) {
            let mut b = g.clone();
            b.apply(order).unwrap();
            assert_eq!(
                rez_focus(&b)["subs"].as_array().unwrap().len(),
                if order.site.is_some() { 1 } else { 2 }
            );
            b.apply(
                menu(&b)
                    .into_iter()
                    .find(|a| a.mode == Some("decline"))
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(b.run.as_ref().unwrap().extra_rows(84), 1);
            assert_eq!(b.phase, Phase::ApproachIce);
        }
    }

    #[test]
    fn thunderbolt_appends_a_breakable_row_to_one_copy_and_allows_a_runner_trash() {
        let mut g = approach(false);
        g.identities[0] = id("thunderbolt_armaments_peace_through_power").unwrap();
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 2];
        let site = ("rd", true, 1);
        let mut target = installed("tithe");
        target.instance = 77;
        *g.servers.get_mut(site).unwrap() = target;
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        let servers = g.servers.projection(&g, None);
        assert_eq!(servers[1]["ice"][1]["strength"], 2);
        assert_eq!(servers[1]["ice"][1]["subs"].as_array().unwrap().len(), 3);
        assert_eq!(servers[2]["ice"][0]["subs"].as_array().unwrap().len(), 2);
        pass(&mut g);
        pass(&mut g);
        let mut broken = g.clone();
        let full = menu(&broken)
            .into_iter()
            .find(|a| a.dynamic == Some("auto-pump-and-break"))
            .unwrap();
        assert_eq!(full.credit_cost, Some(4));
        broken.apply(full).unwrap();
        assert_eq!(broken.run.unwrap().encounter.unwrap().broken, 7);

        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::EncounterChoice));
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        assert_eq!(
            (choices[0].rig, choices[1].mode),
            (Some(0), Some("decline"))
        );
        let mut decline = g.clone();
        decline.apply(choices[1]).unwrap();
        assert!(decline.run.is_none());
        assert_eq!(decline.rig.pieces.len(), 1);
        g.apply(choices[0]).unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.discard[1].last().copied(), id("mayfly").ok());
    }

    #[test]
    fn two_echoes_order_on_non_harmonic_rez_without_gaining_power() {
        let mut g = approach(false);
        let sites = [("rd", true, 0), ("archives", true, 0)];
        for (i, site) in sites.into_iter().enumerate() {
            let mut echo = installed("echo");
            echo.rezzed = true;
            echo.power = i as u8 + 1;
            *g.servers.get_mut(site).unwrap() = echo;
        }
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.id == id("palisade").ok())
            .unwrap();
        g.apply(rez).unwrap();
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        assert!(choices.iter().all(|a| a.trigger == Some("rez")));
        for action in choices {
            let mut ordered = g.clone();
            ordered.apply(action).unwrap();
            assert_eq!(
                (ordered.side, ordered.phase),
                (Side::Corp, Phase::ApproachIce)
            );
            assert_eq!(
                sites.map(|site| ordered.servers.get(site).unwrap().power),
                [1, 2]
            );
        }
    }

    #[test]
    fn suppressed_bloop_needs_no_harmonic_or_extra_payment() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        *g.servers.get_mut(site).unwrap() = installed("bloop");
        pass(&mut g);
        assert!(
            !menu(&g)
                .iter()
                .any(|a| a.site == Some(site) && a.kind == "rez")
        );
        crate::rig::place(&mut g, id("hush").unwrap(), 0, Some(site)).unwrap();
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(site) && a.kind == "rez")
            .unwrap();
        g.apply(rez).unwrap();
        assert!(g.servers.get(site).unwrap().rezzed);
        assert_eq!(g.credits[0], 6 - rez.credit_cost.unwrap());
        assert_eq!(g.phase, Phase::ApproachIce);
        assert!(g.servers.rez_offer.is_none());
    }

    #[test]
    fn bloop_pays_before_rez_so_the_derezzed_echo_gains_no_counter() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        *g.servers.get_mut(site).unwrap() = installed("bloop");
        let mut echo = installed("echo");
        echo.rezzed = true;
        echo.power = 1;
        g.servers.sites[2].ice[0] = echo;
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        assert_eq!(g.credits[0], 6);
        assert_eq!(menu(&g).len(), 1);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.credits[0], 6 - rez.credit_cost.unwrap());
        assert!(g.servers.get(site).unwrap().rezzed);
        assert!(!g.servers.sites[2].ice[0].rezzed);
        assert_eq!(g.servers.sites[2].ice[0].power, 1);
    }

    #[test]
    fn lycian_types_apply_to_matching_rows_until_the_end_of_the_turn() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        *g.servers.get_mut(site).unwrap() = installed("lycian_multi_munition");
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        let choices = menu(&g);
        assert_eq!(choices.len(), 7);
        // Barrier + code gate, leaving the sentry arrow inert.
        g.apply(choices[4]).unwrap();
        let clicks = g.clicks[1];
        let credits = g.credits;
        for _ in 0..4 {
            pass(&mut g);
        }
        assert!(g.run.is_none());
        assert_eq!(g.clicks[1], clicks - 1);
        assert_eq!(g.credits, [credits[0] + 1, credits[1] - 1]);
        assert_eq!(g.rig.pieces.len(), 1);
        assert!(g.servers.get(site).unwrap().rezzed);
        g.phase = Phase::End;
        g.turn_end_reactions().unwrap();
        let p = g.servers.get(site).unwrap();
        assert!(!p.rezzed && p.seen);
        assert_eq!(p.extra.lycian_types, 0);
    }

    #[test]
    fn liability_waits_to_charge_the_rez_cost_until_the_tag_choice() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        *g.servers.get_mut(site).unwrap() = installed("valentao");
        g.tags = 1;
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        let cost = rez.credit_cost.unwrap();
        g.apply(rez).unwrap();
        assert_eq!((g.phase, g.credits[0]), (Phase::IceRez, 6));
        assert!(!g.servers.get(site).unwrap().rezzed);
        assert_eq!(menu(&g).len(), 2);
        for (index, choice) in menu(&g).into_iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert_eq!(branch.credits[0], 6 - cost);
            assert_eq!(
                (branch.bad_pub, branch.tags),
                if index == 0 { (1, 1) } else { (0, 0) }
            );
            assert!(branch.servers.get(site).unwrap().rezzed);
        }
    }

    #[test]
    fn trieste_blocks_runner_cards_on_the_marked_copy_but_leaves_click_breaks() {
        let mut g = approach(false);
        let mut target = installed("bran_1_0");
        target.rezzed = true;
        target.instance = 4;
        g.servers.sites[1].ice[1] = target;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![],
            root: vec![installed("trieste_model_bioroids")],
        });
        pass(&mut g);
        crate::servers::roots::rez(&mut g, ("remote1", false, 0), 0).unwrap();
        assert_eq!(menu(&g).len(), 1);
        g.apply(menu(&g)[0]).unwrap();
        g.passed = false;
        pass(&mut g);
        pass(&mut g);
        assert!(!crate::breakers::may_break(&g, 0));
        assert!(menu(&g).iter().any(|a| a.kind == "runner-ability"));
        g.servers.sites[3].root[0].rezzed = false;
        assert!(crate::breakers::may_break(&g, 0));
    }

    #[test]
    fn flagship_exempts_itself_and_restricts_hq_without_a_success_event() {
        let mut g = approach(false);
        let mut grid = installed("flagship");
        grid.rezzed = true;
        grid.instance = 2;
        g.servers.sites[0].root.push(grid);
        let run = g.run.as_mut().unwrap();
        run.server = "hq";
        run.position = 0;
        g.deal.corp.hand = vec![id("hedge_fund").unwrap(), id("measured_response").unwrap()];
        g.phase = Phase::ApproachServer;
        let mut tagged = g.clone();
        let mut amusements = installed("amaze_amusements");
        amusements.rezzed = true;
        amusements.instance = 3;
        tagged.servers.sites[0].root.push(amusements);
        tagged.deal.corp.hand = vec![id("offworld_office").unwrap()];
        crate::run::breach(&mut tagged).unwrap();
        tagged.apply(menu(&tagged)[3]).unwrap();
        let steal = menu(&tagged)
            .into_iter()
            .find(|a| a.access == Some("steal"))
            .unwrap();
        tagged.apply(steal).unwrap();
        tagged.apply(menu(&tagged)[0]).unwrap();
        assert_eq!(tagged.tags, 2);
        crate::run::breach(&mut g).unwrap();
        assert!(!g.success && !g.run.as_ref().unwrap().successful);
        assert_eq!(g.run.as_ref().unwrap().total, 0);
        assert_eq!(menu(&g).len(), 3);
        assert!(g.visible_hand(Side::Corp).all(|p| p.is_none()));
        let mut first = g.clone();
        first.apply(menu(&first)[1]).unwrap();
        let trash = menu(&first)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        first.apply(trash).unwrap();
        assert_eq!(menu(&first).len(), 2);
        first.apply(menu(&first)[1]).unwrap();
        first.apply(menu(&first)[0]).unwrap();
        assert!(first.run.is_none());
        g.apply(menu(&g)[2]).unwrap();
        assert_eq!(g.visible_hand(Side::Corp).flatten().count(), 1);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.run.as_ref().unwrap().focused(&g), id("flagship").ok());
        g.apply(menu(&g)[0]).unwrap();
        assert!(g.run.is_none());
    }

    #[test]
    fn pichacao_returns_only_after_an_earlier_run_click_this_turn() {
        for prior in [None, Some(0), Some(1)] {
            let mut g = approach(false);
            g.serial = 1;
            g.rig.run_click = prior;
            g.rig.pieces[0].id = id("pichacao").unwrap();
            g.rig.pieces[0].host = Some(("rd", true, 1));
            let clicks = g.clicks[1];
            pass(&mut g);
            pass(&mut g);
            assert_eq!(rez_focus(&g)["id"], "pichacao");
            let mut decline = g.clone();
            decline.apply(menu(&decline)[1]).unwrap();
            assert_eq!(decline.rig.run_click, prior);
            assert_eq!(
                (decline.phase, decline.clicks[1]),
                (Phase::Movement, clicks)
            );
            g.apply(menu(&g)[0]).unwrap();
            assert_eq!((g.phase, g.clicks[1]), (Phase::Movement, clicks + 1));
            assert_eq!(g.rig.pieces.is_empty(), prior == Some(1));
            assert_eq!(
                g.deal.runner.hand.contains(&id("pichacao").unwrap()),
                prior == Some(1)
            );
            assert!(g.discard[1].is_empty());
        }
    }

    #[test]
    fn zato_can_fire_a_selected_anvil_row_after_ob_or_keep_the_ice() {
        let mut g = approach(false);
        let mut grid = installed("zato_city_grid");
        grid.rezzed = true;
        grid.instance = 3;
        let mut anvil = installed("anvil");
        anvil.rezzed = true;
        anvil.instance = 2;
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![anvil],
            root: vec![grid],
        });
        g.run.as_mut().unwrap().server = "remote1";
        g.run.as_mut().unwrap().position = 1;
        pass(&mut g);
        pass(&mut g);
        let initial = g.credits;
        assert_eq!(menu(&g)[0].id, id("anvil").ok());
        assert_eq!(menu(&g)[1].id, id("zato_city_grid").ok());
        let mut ice_first = g.clone();
        ice_first.apply(menu(&ice_first)[0]).unwrap();
        let decline = menu(&ice_first)
            .into_iter()
            .find(|a| a.mode == Some("decline"))
            .unwrap();
        ice_first.apply(decline).unwrap();
        assert_eq!(menu(&ice_first)[0].purpose, Some("fireSub"));
        ice_first.apply(menu(&ice_first)[0]).unwrap();
        ice_first.apply(menu(&ice_first)[1]).unwrap();
        assert_eq!(ice_first.phase, Phase::EncounterIce);
        assert_eq!(ice_first.credits, initial);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(menu(&g)[0].purpose, Some("fireSub"));
        g.apply(menu(&g)[0]).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        assert!(g.identity.ob.is_some());
        assert!(g.servers.sites[3].ice.is_empty());
        assert_eq!(g.credits, initial);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(g.credits, [initial[0] + 1, initial[1] - 1]);
        assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
    }

    #[test]
    fn hush_blocks_biawak_forfeit_on_the_quote_and_at_payment() {
        let mut g = approach(false);
        let host = ("rd", true, 1);
        *g.servers.get_mut(host).unwrap() = installed("biawak");
        g.scored[0] = vec![id("vulnerability_audit").unwrap()];
        g.points[0] = 3;
        g.rig.pieces[0].id = id("hush").unwrap();
        g.rig.pieces[0].host = Some(host);
        g.credits[0] = 12;
        pass(&mut g);
        assert!(quote(&g, host, g.servers.get(host).unwrap()).is_none());
        g.credits[0] = 14;
        let action = quote(&g, host, g.servers.get(host).unwrap()).unwrap();
        g.apply(action).unwrap();
        assert!(g.servers.get(host).unwrap().rezzed);
        assert_eq!((g.credits[0], g.points[0]), (0, 3));
        assert_eq!(g.phase, Phase::ApproachIce);
    }

    #[test]
    fn hush_removes_only_its_hosts_reverb_discount() {
        let mut g = approach(false);
        g.credits[0] = 15;
        let host = ("rd", true, 1);
        let other = ("archives", true, 0);
        *g.servers.get_mut(host).unwrap() = installed("reverb");
        *g.servers.get_mut(other).unwrap() = installed("reverb");
        let printed = card(id("reverb").unwrap()).cost.unwrap();
        g.rig.pieces[0].id = id("hush").unwrap();
        g.rig.pieces[0].host = Some(host);
        assert_eq!(approach_price(&g, host), Some(printed));
        assert_eq!(approach_price(&g, other), Some(printed - 2));
        g.rig.pieces[0].host = Some(other);
        assert_eq!(approach_price(&g, host), Some(printed - 2));
        assert_eq!(approach_price(&g, other), Some(printed));
    }

    #[test]
    fn hush_removes_liability_and_stops_the_pass_bonus_until_returned() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        *g.servers.get_mut(site).unwrap() = installed("piranhas");
        g.rig.pieces[0].id = id("hush").unwrap();
        g.rig.pieces[0].host = Some(site);
        g.tags = 1;
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.kind == "rez" && a.site == Some(site))
            .unwrap();
        g.apply(rez).unwrap();
        assert!(g.servers.get(site).unwrap().rezzed);
        assert_eq!((g.bad_pub, g.tags, g.phase), (0, 1, Phase::ApproachIce));

        for returned in [false, true] {
            let mut g = approach(false);
            let mut ice = installed("congratulations");
            ice.rezzed = true;
            *g.servers.get_mut(site).unwrap() = ice;
            g.rig.pieces[0].id = id("hush").unwrap();
            g.rig.pieces[0].host = Some(site);
            if returned {
                crate::rig::hosts::return_to_grip(&mut g, 0).unwrap();
                assert!(g.discard[1].is_empty());
                assert_eq!(g.deal.runner.hand, [id("hush").unwrap()]);
            }
            let before = g.credits[0];
            for _ in 0..4 {
                pass(&mut g);
            }
            assert_eq!(g.phase, Phase::Movement);
            assert_eq!(g.credits[0] - before, 2 + i16::from(returned));
        }
    }

    #[test]
    fn run_end_rez_no_longer_meets_the_attacked_server_condition() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        g.servers.sites[1].ice[1] = installed("flyswatter");
        g.rig.pieces[0].virus = Some(2);
        for (ended, expected) in [(true, 2), (false, 0)] {
            let mut branch = g.clone();
            branch.run.as_mut().unwrap().ended = ended;
            on_rez(&mut branch, site).unwrap();
            assert_eq!(branch.rig.pieces[0].virus, Some(expected));
        }
    }

    #[test]
    fn hush_suppresses_rez_and_encounter_text_but_keeps_printed_arrows() {
        for name in [
            "flyswatter",
            "hafrun",
            "syailendra",
            "mestnichestvo",
            "stavka",
            "logjam",
            "valentao",
            "reverb",
        ] {
            let mut g = approach(false);
            let site = ("rd", true, 1);
            g.servers.sites[1].ice[1] = installed(name);
            g.servers.sites[1].ice[1].advancement = 3;
            g.rig.pieces[0].id = id("hush").unwrap();
            g.rig.pieces[0].host = Some(site);
            g.rig.pieces[0].virus = Some(2);
            g.credits[0] = 15;
            g.deal.corp.hand.push(id("hedge_fund").unwrap());
            pass(&mut g);
            let rez = menu(&g)
                .into_iter()
                .find(|a| a.kind == "rez" && a.site == Some(site))
                .unwrap();
            g.apply(rez).unwrap();
            assert_eq!(g.phase, Phase::ApproachIce);
            assert_eq!(g.bad_pub, 0);
            assert_eq!(g.servers.get(site).unwrap().advancement, 3);
            assert_eq!(g.rig.pieces[0].virus, Some(2));
            pass(&mut g);
            pass(&mut g);
            assert_eq!(g.phase, Phase::EncounterIce);
            assert_eq!(
                g.run.as_ref().unwrap().encounter.as_ref().unwrap().count,
                card(id(name).unwrap()).printed.rows
            );
        }
    }

    #[test]
    fn scored_message_orders_echoes_without_a_run_and_clears_the_rez_prompt() {
        for (name, gain) in [("scatter_field", 0), ("reverb", 1)] {
            let mut g = crate::menu::test_game(Side::Corp, &["send_a_message"], 3, 10);
            let install = menu(&g)
                .into_iter()
                .find(|a| a.server == Some("new"))
                .unwrap();
            g.apply(install).unwrap();
            g.servers.sites[3].root[0].advancement = 5;
            for i in 0..2 {
                let mut echo = installed("echo");
                echo.instance = 10 + i as u32;
                echo.rezzed = true;
                echo.power = 1;
                g.servers.sites[i].ice.push(echo);
            }
            let mut target = installed(name);
            target.instance = 12;
            g.servers.sites[2].ice.push(target);
            g.apply(menu(&g).into_iter().find(|a| a.kind == "score").unwrap())
                .unwrap();
            g.apply(menu(&g)[0]).unwrap();
            assert!(g.run.is_none());
            crate::servers::roots::rez::assert_message_prompt(&g);
            assert!(rez_focus(&g).is_null());
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            for a in order {
                assert_eq!(a.trigger, Some("rez"));
                let mut branch = g.clone();
                branch.apply(a).unwrap();
                assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
                assert!(branch.servers.rez_offer.is_none());
                assert!(!crate::reactions::resolving(&branch, "rez"));
                for i in 0..2 {
                    assert_eq!(branch.servers.sites[i].ice[0].power, 1 + gain);
                }
            }
        }
    }

    #[test]
    fn stolen_message_lets_bumi_trash_a_trojan_elsewhere_before_run_end() {
        let mut g = crate::menu::test_game(Side::Runner, &["saci"], 4, 10);
        let message = id("send_a_message").unwrap();
        g.servers.sites[0].ice.push(installed("palisade"));
        g.servers.sites[2].ice.push(installed("bumi_1_0"));
        g.archive(message, false);
        let choose = |g: &mut Game, f: fn(&Action) -> bool| {
            g.apply(menu(g).into_iter().find(f).unwrap()).unwrap();
        };
        choose(&mut g, |a| a.kind == "play");
        choose(&mut g, |a| a.site == Some(("hq", true, 0)));
        pass(&mut g);
        pass(&mut g);
        choose(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        for _ in 0..16 {
            if g.phase == Phase::Access {
                break;
            }
            pass(&mut g);
        }
        choose(&mut g, |a| a.access == Some("steal"));
        let mut ordered = g.clone();
        ordered.identities[0] = id("thunderbolt_armaments_peace_through_power").unwrap();
        choose(&mut ordered, |a| a.site == Some(("archives", true, 0)));
        let order = menu(&ordered);
        assert_eq!(order.len(), 2);
        for first in order {
            let mut b = ordered.clone();
            b.apply(first).unwrap();
            crate::servers::roots::rez::assert_message_prompt(&b);
            let instance = b.servers.sites[2].ice[0].instance;
            assert_eq!(
                b.run.as_ref().unwrap().thunderbolt_rows(instance),
                u8::from(first.site.is_none())
            );
            choose(&mut b, |a| a.purpose == Some("trash") && a.rig.is_some());
            assert!(b.run.is_none() && b.rig.pieces.is_empty());
            assert_eq!((b.phase, b.side), (Phase::Response, Side::Runner));
        }
        choose(&mut g, |a| a.site == Some(("archives", true, 0)));
        crate::servers::roots::rez::assert_message_prompt(&g);
        assert_eq!(g.servers.agenda_id(), Some(message));
        let answers = menu(&g);
        assert_eq!(answers.len(), 2);
        for a in answers {
            let mut branch = g.clone();
            assert_eq!(a.purpose, Some("trash"));
            branch.apply(a).unwrap();
            let trashed = a.rig.is_some();
            assert_eq!(branch.rig.pieces.is_empty(), trashed);
            assert_eq!(branch.discard[1].contains(&id("saci").unwrap()), trashed);
            assert!(branch.run.is_none() && branch.servers.rez_offer.is_none());
            assert_eq!(branch.scored[1], [message]);
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
        }
    }

    #[test]
    fn stolen_message_waits_for_tsarevna_before_resuming_archives_access() {
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 5);
        let site = ("archives", true, 0);
        let message = id("send_a_message").unwrap();
        let office = id("offworld_office").unwrap();
        g.servers.sites[2].ice.push(installed("unsmiling_tsarevna"));
        g.archive(message, false);
        g.archive(office, false);
        let choose = |g: &mut Game, f: fn(&Action) -> bool| {
            g.apply(menu(g).into_iter().find(f).unwrap()).unwrap();
        };
        choose(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        for _ in 0..16 {
            if g.phase == Phase::SelectAccess {
                break;
            }
            pass(&mut g);
        }
        choose(&mut g, |a| a.archives == Some(0));
        choose(&mut g, |a| a.access == Some("steal"));
        let before = g.credits;
        let rez = menu(&g).into_iter().find(|a| a.site == Some(site)).unwrap();
        g.apply(rez).unwrap();
        crate::servers::roots::rez::assert_message_prompt(&g);
        assert_eq!(g.servers.agenda_id(), Some(message));
        assert_eq!(g.servers.rez_offer, Some(site));
        let answers = menu(&g);
        assert_eq!(answers.len(), 2);
        for a in answers {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            let accepted = a.answer.unwrap();
            let run = branch.run.as_ref().unwrap();
            let instance = branch.servers.get(site).unwrap().instance;
            assert_eq!(run.restricted_ice.contains(&instance), accepted);
            assert_eq!(
                branch.credits,
                [before[0], before[1] + 2 * i16::from(accepted)]
            );
            assert_eq!((branch.phase, branch.side), (Phase::Access, Side::Runner));
            assert_eq!(run.focused(&branch), Some(office));
            assert!(branch.servers.rez_offer.is_none());
            choose(&mut branch, |a| a.access == Some("steal"));
            assert!(branch.run.is_none());
            assert_eq!(branch.scored[1], [message, office]);
        }
    }

    #[test]
    fn unframed_ping_outside_approach_stops_if_a_decision_needs_a_parent() {
        let mut g = approach(false);
        let site = ("rd", true, 1);
        g.servers.sites[1].ice[1] = installed("ping");
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.phase = Phase::Agenda;
        let mut fresh = g.clone();
        assert_eq!(
            on_rez(&mut fresh, site),
            Err("Unsupported nested tag bonus on rez")
        );
        g.identity.corp_used = Some(g.serial);
        on_rez(&mut g, site).unwrap();
        assert_eq!((g.tags, g.phase), (1, Phase::Agenda));
    }

    #[test]
    fn hush_removes_palisade_bonus_before_rez_and_during_encounter() {
        let mut g = approach(false);
        let site = ("remote1", true, 0);
        g.servers.sites.push(crate::servers::Server {
            id: site.0,
            ice: vec![installed("palisade")],
            root: vec![],
        });
        assert_eq!(g.servers.projection(&g, None)[3]["ice"][0]["strength"], 4);
        g.rig.pieces[0].id = id("hush").unwrap();
        g.rig.pieces[0].host = Some(site);
        for viewer in [None, Some(Side::Corp)] {
            assert_eq!(g.servers.projection(&g, viewer)[3]["ice"][0]["strength"], 2);
        }
        assert!(
            g.servers.projection(&g, Some(Side::Runner))[3]["ice"][0]
                .get("strength")
                .is_none()
        );
        g.run.as_mut().unwrap().server = site.0;
        g.run.as_mut().unwrap().position = 1;
        g.servers.get_mut(site).unwrap().rezzed = true;
        crate::encounter::start(&mut g, site).unwrap();
        assert_eq!(
            crate::encounter::strength(g.run.as_ref().unwrap().encounter.as_ref().unwrap()),
            2
        );
    }

    #[test]
    fn anvil_sacrifices_inner_ice_and_protects_its_own_rows() {
        let mut g = approach(false);
        g.servers.sites[1].ice[1] = installed("anvil");
        g.servers.sites[1].ice[1].rezzed = true;
        crate::encounter::start(&mut g, ("rd", true, 1)).unwrap();
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("rd", true, 0)))
            .unwrap();
        g.apply(trash).unwrap();
        let run = g.run.as_ref().unwrap();
        let e = run.encounter.as_ref().unwrap();
        assert_eq!((run.position, e.site.2, e.printed_limit), (1, 0, Some(0)));
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::EncounterIce));
    }

    #[test]
    fn anvil_removed_by_nested_stavka_finishes_the_encounter() {
        let mut g = approach(false);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.installed_count = 10;
        let mut anvil = installed("anvil");
        anvil.instance = 2;
        anvil.rezzed = true;
        g.servers.sites[1].ice[1] = anvil;
        let mut asset = installed("hostile_architecture");
        asset.instance = 3;
        asset.rezzed = true;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![],
            root: vec![asset],
        });
        g.deal.corp.deck = vec![id("stavka").unwrap()];
        crate::encounter::start(&mut g, ("rd", true, 1)).unwrap();
        let pick = |g: &mut Game, test: fn(&Action) -> bool| {
            g.apply(menu(g).into_iter().find(test).unwrap()).unwrap();
        };
        pick(&mut g, |a| a.site == Some(("remote1", false, 0)));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.id == id("stavka").ok());
        pick(&mut g, |a| a.server == Some("archives"));
        pick(&mut g, |a| a.mode == Some("decline"));
        pick(&mut g, |a| a.site == Some(("rd", true, 1)));
        let r = g.run.as_ref().unwrap();
        assert!(r.encounter.is_none());
        assert_eq!(
            (g.side, g.phase, r.position),
            (Side::Runner, Phase::Movement, 2)
        );
        assert_eq!(g.servers.sites[1].ice.len(), 1);
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::Jack);
        pass(&mut g);
        assert_eq!(g.run.as_ref().unwrap().position, 1);
    }

    #[test]
    fn envelopment_orders_ob_and_installed_yakov_before_movement() {
        let mut g = approach(false);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.installed_count = 10;
        let mut ice = installed("envelopment");
        ice.rezzed = true;
        g.servers.sites[1].ice[1] = ice;
        let mut yakov = installed("yakov_erikovich_avdakov");
        yakov.rezzed = true;
        let listener = yakov.id;
        g.servers.sites[1].root.push(yakov);
        g.deal.corp.deck = vec![id("stavka").unwrap()];
        let before = g.credits[0];
        for _ in 0..4 {
            pass(&mut g);
        }
        assert_eq!(g.credits[0], before);
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "encounter-ice"
        );
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!(order[1].id, Some(listener));
        assert_eq!(order[1].site, Some(("rd", false, 0)));
        assert_eq!(order[1].archives, None);
        for (first, action) in order.into_iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            let interim = before + if first == 1 { 2 } else { 0 };
            assert_eq!(branch.credits[0], interim);
            let mut decline = branch.clone();
            let no = menu(&decline)
                .into_iter()
                .find(|a| a.answer == Some(false))
                .unwrap();
            decline.apply(no).unwrap();
            for _ in 0..2 {
                let first = menu(&branch)[0];
                branch.apply(first).unwrap();
            }
            let install = menu(&branch)
                .into_iter()
                .find(|a| a.server == Some("hq"))
                .unwrap();
            branch.apply(install).unwrap();
            assert_eq!((branch.phase, branch.credits[0]), (Phase::IceRez, interim));
            let skip = menu(&branch)
                .into_iter()
                .find(|a| a.mode == Some("decline"))
                .unwrap();
            branch.apply(skip).unwrap();
            for finished in [decline, branch] {
                assert_eq!(finished.credits[0], before + 2);
                assert_eq!(
                    (finished.side, finished.phase),
                    (Side::Runner, Phase::Movement)
                );
            }
        }
    }

    #[test]
    fn ob_rezzing_stavka_elsewhere_still_offers_a_trash_before_movement() {
        let mut g = approach(false);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.installed_count = 10;
        g.servers.sites[1].ice[1] = installed("envelopment");
        g.servers.sites[1].ice[1].rezzed = true;
        g.deal.corp.deck = vec![id("stavka").unwrap()];
        // Envelopment has no counters left. Its last subroutine trashes it.
        for _ in 0..4 {
            pass(&mut g);
        }
        assert!(g.identity.ob.is_some());
        for _ in 0..2 {
            let first = menu(&g)[0];
            g.apply(first).unwrap();
        }
        let install = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("hq"))
            .unwrap();
        // A Runner rez listener is part of the same interrupted encounter
        // even after Envelopment left play. Declining hands control back
        // to the Corp listener without advancing to movement.
        let mut barry = g.clone();
        barry.identities[1] = id(crate::rig::offers::BARRY).unwrap();
        barry.deal.runner.hand = vec![id("daily_casts").unwrap()];
        barry.apply(install).unwrap();
        assert_eq!((barry.phase, barry.side), (Phase::RigChoice, Side::Runner));
        assert_eq!(
            crate::tensor::run_phase(&barry, barry.run.as_ref().unwrap()),
            "encounter-ice"
        );
        let decline = menu(&barry)
            .into_iter()
            .find(|a| a.mode == Some("decline"))
            .unwrap();
        barry.apply(decline).unwrap();
        assert_eq!(barry.phase, Phase::IceRez);
        g.apply(install).unwrap();
        assert_eq!(g.phase, Phase::IceRez);
        assert_eq!(g.servers.rez_offer, Some(("hq", true, 0)));
        let mut declined = g.clone();
        let no = menu(&declined)
            .into_iter()
            .find(|a| a.mode == Some("decline"))
            .unwrap();
        declined.apply(no).unwrap();
        let yes = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("archives", true, 0)))
            .unwrap();
        g.apply(yes).unwrap();
        assert_eq!(g.run.as_ref().unwrap().strength_bonus(11), 5);
        assert_eq!(declined.run.as_ref().unwrap().strength_bonus(11), 0);
        for finished in [g, declined] {
            assert_eq!(
                (finished.side, finished.phase),
                (Side::Runner, Phase::Movement)
            );
            assert!(finished.run.is_some() && !crate::reactions::resolving(&finished, "rez"));
        }
    }

    #[test]
    fn ob_install_over_the_approached_ice_skips_the_new_copy() {
        let mut g = approach(false);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.installed_count = 10;
        g.servers.sites[1].ice[0].instance = 2;
        g.servers.sites[1].ice[1].id = id("stavka").unwrap();
        g.servers.sites[2].ice[0].id = id("palisade").unwrap();
        g.servers.sites[2].ice[0].instance = 3;
        g.servers.sites[2].ice[0].rezzed = true;
        g.deal.corp.deck = vec![id("whitespace").unwrap()];
        let pick = |g: &mut Game, test: fn(&Action) -> bool| {
            g.apply(menu(g).into_iter().find(test).unwrap()).unwrap();
        };
        pass(&mut g);
        pick(&mut g, |a| a.kind == "rez" && a.id == id("stavka").ok());
        pick(&mut g, |a| a.site == Some(("archives", true, 0)));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.id == id("whitespace").ok());
        pick(&mut g, |a| a.server == Some("rd"));
        pick(&mut g, |a| a.site == Some(("rd", true, 1)));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.servers.sites[1].ice[1].rezzed);
        assert_eq!(g.phase, Phase::ApproachIce);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "movement"
        );
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.as_ref().unwrap().position, 2);
    }

    #[test]
    fn stavka_waits_for_ob_before_granting_the_instance_boost() {
        let mut g = approach(false);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.sites[1].ice[1] = installed("stavka");
        g.servers.sites[1].ice[1].instance = 42;
        g.servers.sites[2].ice[0].rezzed = true;
        g.credits[0] = 20;
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.id == id("stavka").ok())
            .unwrap();
        g.apply(rez).unwrap();
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("archives", true, 0)))
            .unwrap();
        g.apply(trash).unwrap();
        assert!(g.identity.ob.is_some());
        assert_eq!(g.run.as_ref().unwrap().strength_bonus(42), 0);
        let decline = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(false))
            .unwrap();
        g.apply(decline).unwrap();
        assert_eq!(g.run.as_ref().unwrap().strength_bonus(42), 5);
        assert_eq!(g.run.as_ref().unwrap().strength_bonus(1), 0);
    }

    #[test]
    fn brasilia_and_echo_order_even_for_an_inert_listener() {
        for harmonic in [false, true] {
            let mut g = approach(false);
            g.credits[0] = 20;
            let mut grid = installed("brasilia_government_grid");
            grid.instance = 3;
            grid.rezzed = true;
            g.servers.sites[1].root.push(grid);
            let mut echo = installed("echo");
            echo.rezzed = true;
            g.servers.sites[1].ice[0] = echo;
            // Bloop's optional derez payment precedes these reactions.
            let mut source = installed(if harmonic { "bloop" } else { "palisade" });
            source.instance = 2;
            source.rezzed = true;
            g.servers.sites[1].ice[1] = source;
            let site = ("rd", true, 1);
            crate::servers::after_ice_rez(&mut g, site).unwrap();
            let triggers = menu(&g);
            assert_eq!(triggers.len(), 2);
            assert_eq!(triggers[0].site, Some(("rd", true, 0)));
            assert_eq!(triggers[1].site, Some(("rd", false, 0)));
            assert!(triggers.iter().all(|a| a.trigger == Some("rez")));
            for (i, action) in triggers.into_iter().enumerate() {
                let mut branch = g.clone();
                branch.apply(action).unwrap();
                let derez = menu(&branch)
                    .into_iter()
                    .find(|a| a.site == Some(("rd", true, 0)))
                    .unwrap();
                branch.apply(derez).unwrap();
                assert_eq!(branch.phase, Phase::ApproachIce);
                let echo = &branch.servers.sites[1].ice[0];
                assert!(!echo.rezzed);
                assert_eq!(echo.power, u8::from(harmonic && i == 0));
                assert_eq!(branch.run.as_ref().unwrap().strength_bonus(2), 3);
            }
        }
    }

    #[test]
    fn brasilia_orders_with_bumi_then_boosts_only_the_rezzed_copy() {
        for first in [0, 1] {
            let mut g = approach(false);
            g.credits[0] = 20;
            let source = ("rd", true, 1);
            let mut grid = installed("brasilia_government_grid");
            grid.rezzed = true;
            g.servers.sites[1].root.push(grid);
            g.servers.sites[1].ice[0].rezzed = true;
            let mut target = installed("bumi_1_0");
            target.instance = 2;
            *g.servers.get_mut(source).unwrap() = target;
            pass(&mut g);
            let rez = menu(&g)
                .into_iter()
                .find(|a| a.kind == "rez" && a.site == Some(source))
                .unwrap();
            g.apply(rez).unwrap();
            assert_eq!(menu(&g).len(), 2);
            assert!(menu(&g).iter().all(|a| a.trigger == Some("rez")));
            g.apply(menu(&g)[first]).unwrap();
            assert_eq!(rez_focus(&g)["id"], "brasilia_government_grid");
            let mut decline = g.clone();
            decline.apply(menu(&decline)[1]).unwrap();
            assert_eq!(decline.servers.sites[1].root[0].extra.brasilia, None);
            g.apply(menu(&g)[0]).unwrap();
            assert_eq!(g.phase, Phase::ApproachIce);
            assert_eq!(g.servers.sites[1].root[0].extra.brasilia, Some(g.serial));
            assert!(!g.servers.sites[1].ice[0].rezzed);
            assert_eq!(g.run.as_ref().unwrap().strength_bonus(2), 3);
            assert_eq!(g.run.as_ref().unwrap().strength_bonus(1), 0);
        }
    }

    #[test]
    fn mic_during_initiation_keeps_position_until_both_players_pass() {
        let mut g = approach(false);
        g.phase = Phase::Initiation;
        let mut mic = installed("m_i_c");
        mic.rezzed = true;
        g.servers.sites[1].ice[1] = mic;
        pass(&mut g);
        let spend = menu(&g)
            .into_iter()
            .find(|a| a.id == id("m_i_c").ok())
            .unwrap();
        g.apply(spend).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.run.as_ref().unwrap().position, 2);
        pass(&mut g);
        pass(&mut g);
        assert_eq!((g.phase, g.run.unwrap().position), (Phase::Movement, 0));
    }

    #[test]
    fn mic_click_preserves_priority_until_the_vacant_approach_closes() {
        let mut g = approach(false);
        let mut mic = installed("m_i_c");
        mic.rezzed = true;
        g.servers.sites[1].ice[1] = mic;
        let mut outer = installed("palisade");
        outer.rezzed = true;
        g.servers.sites[1].ice.push(outer);
        pass(&mut g);
        let ability = menu(&g)
            .into_iter()
            .find(|a| a.id == id("m_i_c").ok())
            .unwrap();
        let mut last = g.clone();
        last.clicks[1] = 0;
        last.apply(ability).unwrap();
        assert!(last.run.is_none());
        let clicks = g.clicks[1];
        g.apply(ability).unwrap();
        assert_eq!(rez_focus(&g)["id"], "m_i_c");
        let mut displaced = g.clone();
        let original = displaced.discard[0].len() - 1;
        displaced.archive(id("m_i_c").unwrap(), true);
        assert!(matches!(
            rez_focus_source(&displaced),
            Some(crate::tensor::focus::Source::Archive(i)) if i == original
        ));
        assert_eq!(menu(&g)[0].click_cost, Some(1));
        assert_eq!(menu(&g)[1].mode, Some("resolve"));
        g.apply(menu(&g)[0]).unwrap();
        assert!(g.reactions.paid_source().is_none());
        assert_eq!(
            (g.phase, g.side, g.clicks[1]),
            (Phase::ApproachIce, Side::Corp, clicks - 1)
        );
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "movement"
        );
        let mut branch = g.clone();
        branch.identities[0] = id("leo_construction_labor_solutions").unwrap();
        let mut bran = installed("bran_1_0");
        bran.rezzed = true;
        branch.servers.sites[1].ice[0] = bran;
        branch
            .apply(
                menu(&branch)
                    .into_iter()
                    .find(|a| a.id == Some(branch.identities[0]))
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(
            crate::tensor::run_phase(&branch, branch.run.as_ref().unwrap()),
            "movement"
        );
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.unwrap().passed_ice, 0);
    }

    #[test]
    fn paid_cost_and_its_trash_offer_follow_the_public_approach_timing() {
        for departed in [false, true] {
            let mut g = approach(false);
            let mut mic = installed("m_i_c");
            mic.rezzed = true;
            g.servers.sites[1].ice[1] = mic;
            crate::rig::place(&mut g, id("audrey_v2").unwrap(), 0, None).unwrap();
            g.deal.runner.hand = vec![id("strike_fund").unwrap()];
            let take = |g: &mut Game, test: fn(&Action) -> bool| {
                g.apply(menu(g).into_iter().find(test).unwrap()).unwrap();
            };
            if departed {
                pass(&mut g);
                take(&mut g, |a| a.id == id("m_i_c").ok());
                take(&mut g, |a| a.mode == Some("spend"));
                pass(&mut g);
            }
            let timing = |g: &Game| crate::run::run_phase(g, g.run.as_ref().unwrap());
            let visible = if departed { "movement" } else { "approach-ice" };
            assert_eq!(timing(&g), visible);
            take(&mut g, |a| a.id == id("audrey_v2").ok());
            assert_eq!((g.phase, timing(&g)), (Phase::RigChoice, visible));
            take(&mut g, |a| a.hand == Some(0));
            assert_eq!((g.phase, timing(&g)), (Phase::Damage, visible));
            take(&mut g, |a| a.answer == Some(true));
            assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Runner));
            assert_eq!(timing(&g), visible);
        }
    }

    #[test]
    fn ob_snapshots_approach_before_mic_then_movement_on_the_next_trash() {
        let mut g = approach(false);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        for (slot, name) in ["event_horizon", "m_i_c"].into_iter().enumerate() {
            let mut ice = installed(name);
            ice.rezzed = true;
            ice.instance = 10 + slot as u32;
            g.servers.sites[1].ice[slot] = ice;
        }
        pass(&mut g);
        for (name, expected) in [("m_i_c", "approach-ice"), ("event_horizon", "movement")] {
            let ability = menu(&g)
                .into_iter()
                .find(|a| a.id == id(name).ok())
                .unwrap();
            g.apply(ability).unwrap();
            assert_eq!(g.identity.ob.unwrap().timing.resume, Phase::ApproachIce);
            assert_eq!(
                crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                expected
            );
            let decline = menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(false))
                .unwrap();
            g.apply(decline).unwrap();
            if name == "m_i_c" {
                assert_eq!(
                    crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                    expected
                );
                let pay = menu(&g)
                    .into_iter()
                    .find(|a| a.click_cost == Some(1))
                    .unwrap();
                g.apply(pay).unwrap();
            }
        }
        assert!(g.run.is_none());
    }

    #[test]
    fn mic_removing_the_only_card_in_a_remote_waits_for_priority_if_paid() {
        let mut g = approach(false);
        let mut mic = installed("m_i_c");
        mic.rezzed = true;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![mic],
            root: vec![],
        });
        g.run.as_mut().unwrap().server = "remote1";
        g.run.as_mut().unwrap().position = 1;
        pass(&mut g);
        let ability = menu(&g)
            .into_iter()
            .find(|a| a.id == id("m_i_c").ok())
            .unwrap();
        g.apply(ability).unwrap();
        assert!(g.servers.iter().all(|s| s.id != "remote1"));
        let mut declined = g.clone();
        declined.apply(menu(&declined)[1]).unwrap();
        assert!(declined.run.is_none());
        g.apply(menu(&g)[0]).unwrap();
        pass(&mut g);
        assert!(g.run.is_some());
        pass(&mut g);
        assert!(g.run.is_none());
    }

    #[test]
    fn hush_blocks_ice_paid_abilities_only_while_on_that_copy() {
        for name in ["m_i_c", "event_horizon"] {
            let mut g = approach(false);
            let site = ("rd", true, 0);
            let mut source = installed(name);
            source.rezzed = true;
            *g.servers.get_mut(site).unwrap() = source;
            pass(&mut g);
            let ability = menu(&g)
                .into_iter()
                .find(|a| a.kind == "ability" && a.site == Some(site))
                .unwrap();
            g.rig.pieces[0].id = id("hush").unwrap();
            g.rig.pieces[0].host = Some(site);
            assert!(!menu(&g).contains(&ability));
            assert_eq!(activate(&mut g, ability), Err("Inactive ice ability"));
            g.rig.pieces[0].host = Some(("rd", true, 1));
            assert!(menu(&g).contains(&ability));
        }
    }

    #[test]
    fn event_horizon_removes_only_inner_distance_before_ob_offer() {
        for (slot, remaining) in [(0, 1), (1, 2)] {
            let mut g = approach(false);
            g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
            let mut ice = installed("event_horizon");
            ice.rezzed = true;
            g.servers.sites[1].ice[slot] = ice;
            pass(&mut g);
            let trash = menu(&g).into_iter().find(|a| a.kind == "ability").unwrap();
            g.apply(trash).unwrap();
            assert!(g.identity.ob.is_some());
            assert_eq!(g.run.as_ref().unwrap().position, remaining);
            let decline = menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(false))
                .unwrap();
            g.apply(decline).unwrap();
            assert!(g.run.is_none());
        }
    }

    fn ob_install_after_horizon(g: Game, timing: Phase) -> Game {
        ob_after_payment(g, timing, "anthill_excavation_contract", "new")
    }

    fn ob_after_payment(mut g: Game, timing: Phase, name: &str, server: &str) -> Game {
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let target = id(name).unwrap();
        g.deal.corp.deck = vec![target, id("hedge_fund").unwrap()];
        let mut ice = installed("event_horizon");
        ice.rezzed = true;
        g.servers.sites[1].ice[1] = ice;
        // The approach fixture predates physical targets. Its manually
        // installed cards must not share the next installation's instance.
        let mut count = 0;
        for server in &mut g.servers.sites {
            for p in server.root.iter_mut().chain(&mut server.ice) {
                count += 1;
                p.instance = count;
            }
        }
        g.servers.installed_count = count;
        pass(&mut g);
        if timing == Phase::EncounterIce {
            pass(&mut g);
            pass(&mut g);
            assert!(g.run.as_ref().unwrap().encounter.is_some());
        }
        assert_eq!(g.phase, timing);
        let mut choose = |select: &dyn Fn(&Action) -> bool| {
            g.apply(menu(&g).into_iter().find(select).unwrap()).unwrap();
        };
        choose(&|a| a.kind == "ability" && a.id == id("event_horizon").ok());
        choose(&|a| a.answer == Some(true));
        choose(&|a| a.kind == "select" && a.id == Some(target));
        choose(&|a| a.server == Some(server));
        g
    }

    #[test]
    fn shred_does_not_approach_the_ice_ob_installed_at_the_same_address() {
        let mut g = approach(false);
        g.resolving = Some(id("shred").unwrap());
        let mut g = ob_after_payment(g, Phase::ApproachIce, "maskirovka", "rd");
        let decline = menu(&g)
            .into_iter()
            .find(|a| a.mode == Some("decline"))
            .unwrap();
        g.apply(decline).unwrap();
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Corp));
        let replacement = g.servers.get(("rd", true, 1)).unwrap();
        assert_eq!(replacement.id, id("maskirovka").unwrap());
        assert!(replacement.rezzed);
        g.apply(menu(&g)[1]).unwrap();
        assert!(vacant(&g));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert!(g.run.as_ref().unwrap().encounter.is_none());
    }

    #[test]
    fn shred_after_ob_resumes_the_original_offer_once() {
        for timing in [Phase::ApproachIce, Phase::EncounterIce] {
            let mut g = approach(false);
            g.resolving = Some(id("shred").unwrap());
            let mut g = ob_install_after_horizon(g, timing);
            assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Corp));
            assert_eq!(
                crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                timing.name()
            );
            assert_eq!(g.servers.get(("remote1", false, 0)).unwrap().credit, 8);
            let mut paid = g.clone();
            paid.apply(menu(&paid)[0]).unwrap();
            assert!(paid.run.is_none());
            g.apply(menu(&g)[1]).unwrap();
            assert_eq!((g.phase, g.side), (timing, Side::Corp));
            let run = g.run.as_ref().unwrap();
            assert!(run.shred_used && !g.passed);
            assert_eq!(crate::tensor::run_phase(&g, run), "movement");
            assert!(!crate::reactions::resolving(&g, "wouldEndRun"));
            pass(&mut g);
            assert_eq!(g.side, Side::Runner);
        }
    }

    #[test]
    fn shred_sees_zero_roots_when_the_trash_empties_the_server() {
        let mut g = approach(false);
        g.resolving = Some(id("shred").unwrap());
        let mut ice = installed("event_horizon");
        ice.rezzed = true;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![ice],
            root: vec![],
        });
        let run = g.run.as_mut().unwrap();
        run.server = "remote1";
        run.position = 1;
        pass(&mut g);
        let ability = menu(&g).into_iter().find(|a| a.kind == "ability").unwrap();
        g.apply(ability).unwrap();
        assert!(g.servers.iter().all(|s| s.id != "remote1"));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Corp));
        let mut paid = g.clone();
        paid.apply(menu(&paid)[0]).unwrap();
        assert!(paid.run.is_none());
        g.apply(menu(&g)[1]).unwrap();
        pass(&mut g);
        assert!(g.run.is_some());
        pass(&mut g);
        assert!(g.run.is_none());
    }

    #[test]
    fn ob_rez_order_keeps_the_paid_window_until_both_listeners_finish() {
        for timing in [Phase::EncounterIce, Phase::ApproachIce] {
            let mut g = approach(false);
            let mut prototype = installed("working_prototype");
            prototype.rezzed = true;
            g.servers.sites.push(crate::servers::Server {
                id: "remote8",
                ice: vec![],
                root: vec![prototype],
            });
            let g = ob_install_after_horizon(g, timing);
            let run = g.run.as_ref().unwrap();
            assert!(run.encounter.is_none());
            assert_eq!(crate::run::run_phase(&g, run), timing.name());
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            for first in order {
                assert_eq!(first.trigger, Some("rez"));
                let mut branch = g.clone();
                branch.apply(first).unwrap();
                assert_eq!(branch.servers.get(("remote8", false, 0)).unwrap().power, 1);
                assert_eq!(branch.servers.get(("remote1", false, 0)).unwrap().credit, 8);
                assert!(branch.run.is_none() && !crate::reactions::resolving(&branch, "rez"));
            }
        }
    }

    fn ob_install_with_shelter(class_act: bool, timing: Phase) -> Game {
        let mut g = approach(false);
        crate::rig::place(&mut g, id("lago_paranoa_shelter").unwrap(), 0, None).unwrap();
        if class_act {
            crate::rig::place(&mut g, id("the_class_act").unwrap(), 0, None).unwrap();
        }
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(); 2];
        let g = ob_install_after_horizon(g, timing);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        assert_eq!(crate::rig::choice_phase(&g), timing.name());
        assert!(g.run.is_some() && crate::reactions::current(&g, "install"));
        let run = g.run.as_ref().unwrap();
        assert!(run.encounter.is_none());
        assert_eq!(crate::tensor::run_phase(&g, run), timing.name());
        assert!(!g.servers.get(("remote1", false, 0)).unwrap().rezzed);
        g
    }

    #[test]
    fn ob_install_waits_for_shelters_class_act_selection_before_the_free_rez() {
        check_ob_install_draw(Phase::ApproachIce);
    }

    #[test]
    fn install_keeps_encounter_timing_through_shelter_and_its_nested_draw() {
        check_ob_install_draw(Phase::EncounterIce);
    }

    fn check_ob_install_draw(timing: Phase) {
        let mut g = ob_install_with_shelter(true, timing);
        let mut decline = g.clone();
        decline
            .apply(
                menu(&decline)
                    .into_iter()
                    .find(|a| a.answer == Some(false))
                    .unwrap(),
            )
            .unwrap();
        assert!(decline.run.is_none() && crate::reactions::install_parent(&decline).is_none());
        let site = ("remote1", false, 0);
        let mill = id("sure_gamble").unwrap();
        let draw = id("mayfly").unwrap();
        let bottom = id("cleaver").unwrap();
        g.deal.runner.deck = vec![mill, draw, bottom];
        let hand = g.deal.runner.hand.len();
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(true))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.discard[1].last(), Some(&mill));
        assert_eq!(g.deal.runner.hand.len(), hand);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        assert_eq!(crate::rig::choice_phase(&g), timing.name());
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            timing.name()
        );
        assert!(crate::reactions::resolving(&g, "install"));
        assert!(crate::reactions::current(&g, "beforeDraw"));
        assert!(!g.servers.get(site).unwrap().rezzed);
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.deck_position == Some(2))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.deal.runner.deck, [bottom]);
        assert_eq!(g.deal.runner.hand.len(), hand + 1);
        assert_eq!(g.deal.runner.hand.last(), Some(&draw));
        let installed = g.servers.get(site).unwrap();
        assert!(installed.rezzed && installed.credit == 8);
        assert!(g.run.is_none() && !crate::reactions::resolving(&g, "install"));
    }

    #[test]
    fn ob_waits_for_runner_install_reactions_before_rez_and_ending_the_run() {
        let g = ob_install_with_shelter(false, Phase::ApproachIce);
        let site = ("remote1", false, 0);
        let target = id("anthill_excavation_contract").unwrap();
        let options = menu(&g);
        assert_eq!(options.len(), 2);
        for a in options {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert!(branch.run.is_none());
            let installed = branch.servers.get(site).unwrap();
            assert_eq!(
                (installed.id, installed.rezzed, installed.credit),
                (target, true, 8)
            );
            assert!(crate::reactions::install_parent(&branch).is_none());
            assert_eq!(
                branch.deal.runner.deck.len(),
                if a.answer == Some(true) { 0 } else { 2 }
            );
        }
    }

    #[test]
    fn leo_can_trash_only_a_rezzed_bioroid_at_the_attacked_server_to_end_the_run() {
        let mut g = approach(false);
        g.identities[0] = id("leo_construction_labor_solutions").unwrap();
        g.servers.sites[1].ice[1] = installed("bumi_1_0");
        let mut other = installed("bumi_1_0");
        other.rezzed = true;
        g.servers.sites[0].ice.push(other);
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.id == id("bumi_1_0").ok())
            .unwrap();
        g.apply(rez).unwrap();
        let credits = g.credits[0];
        let offer = menu(&g)
            .into_iter()
            .find(|a| a.id == Some(g.identities[0]))
            .unwrap();
        g.apply(offer).unwrap();
        let picks = menu(&g);
        assert_eq!(picks.len(), 1);
        assert_eq!(picks[0].site, Some(("rd", true, 1)));
        g.apply(picks[0]).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.credits[0], credits);
        assert_eq!(g.discard[0].last().copied(), id("bumi_1_0").ok());
        assert_eq!(g.identity.corp_used, Some(g.serial));
    }

    #[test]
    fn approach_and_inward_let_the_runner_pump_but_only_approach_quotes_current_ice() {
        let mut g = approach(false);
        for (n, cost) in [(2, 3), (1, 2)] {
            assert_eq!(
                (g.side, g.phase.window()),
                (Side::Runner, Some("approach-ice"))
            );
            assert_eq!(g.run.as_ref().unwrap().position, n);
            let pump = menu(&g)[0];
            assert_eq!(pump.dynamic, Some("pump"));
            let balance = g.credits[1];
            g.apply(pump).unwrap();
            assert_eq!((g.side, g.credits[1]), (Side::Runner, balance - 1));
            pass(&mut g);
            let options = menu(&g);
            assert_eq!(
                options.iter().map(|a| a.site).collect::<Vec<_>>(),
                [
                    Some(("hq", false, 0)),
                    Some(("rd", true, n - 1)),
                    Some(("archives", false, 0)),
                    None
                ]
            );
            assert_eq!(options[1].credit_cost, Some(cost));
            pass(&mut g);
            assert_eq!(g.phase, Phase::Movement);
            pass(&mut g);
            assert_eq!(menu(&g).len(), 1);
            pass(&mut g);
            assert_eq!(g.phase, Phase::Jack);
            assert_eq!(g.run.as_ref().unwrap().position, n);
            pass(&mut g);
            if n > 1 {
                assert_eq!(
                    (g.phase.name(), g.phase.window()),
                    ("movement", Some("inward"))
                );
                assert_eq!(menu(&g)[0].dynamic, Some("pump"));
                pass(&mut g);
                assert_eq!(menu(&g).len(), 3);
                assert!(menu(&g).iter().all(|a| a.site.is_none_or(|s| !s.1)));
                pass(&mut g);
            }
        }
        assert_eq!(g.phase, Phase::ApproachServer);
        assert_eq!(g.run.as_ref().unwrap().position, 0);
    }

    #[test]
    fn rime_quotes_during_other_ice_on_the_attacked_server_only() {
        let mut g = approach(true);
        g.servers.sites[1].ice[0] = installed("rime");
        g.servers.sites[2].ice[0] = installed("rime");
        pass(&mut g);
        let offers: Vec<_> = menu(&g)
            .into_iter()
            .filter(|a| a.id == Some(id("rime").unwrap()))
            .collect();
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].site, Some(("rd", true, 0)));
        assert_eq!(offers[0].credit_cost, Some(3));
        let mut suppressed = g.clone();
        crate::rig::place(&mut suppressed, id("hush").unwrap(), 0, offers[0].site).unwrap();
        assert!(!menu(&suppressed).contains(&offers[0]));
        g.apply(offers[0]).unwrap();
        assert_eq!(g.credits[0], 3);
        assert!(g.servers.sites[1].ice[0].rezzed);
        assert_eq!(g.servers.projection(&g, None)[1]["ice"][1]["strength"], 3);
    }

    #[test]
    fn ping_keeps_approach_through_a_nested_runner_and_corp_install() {
        let mut g = approach(false);
        g.identities = [
            id("synapse_global_faster_than_thought").unwrap(),
            id("sebastiao_souza_pessoa_activist_organizer").unwrap(),
        ];
        g.points[0] = 3;
        g.servers.sites[1].ice[1] = installed("ping");
        g.deal.runner.hand = vec![id("valentina_ferreira_carvalho").unwrap()];
        g.deal.corp.hand = vec![id("moon_pool").unwrap()];
        let timing = |g: &Game| crate::run::run_phase(g, g.run.as_ref().unwrap());
        let pick = |g: &mut Game, select: fn(&Action) -> bool| {
            g.apply(menu(g).into_iter().find(select).unwrap()).unwrap();
        };
        pass(&mut g);
        pick(&mut g, |a| a.site == Some(("rd", true, 1)));
        assert_eq!((timing(&g), g.tags), ("approach-ice", 1));
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(timing(&g), "approach-ice");
        pick(&mut g, |a| a.first_option == Some(false));
        assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 0));
        assert_eq!(timing(&g), "approach-ice");
        for install in [false, true] {
            let mut branch = g.clone();
            if install {
                pick(&mut branch, |a| a.hand == Some(0));
                assert_eq!(timing(&branch), "approach-ice");
                pick(&mut branch, |a| a.server == Some("new"));
            } else {
                pick(&mut branch, |a| a.mode == Some("decline"));
            }
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::ApproachIce, Side::Corp)
            );
            assert!(crate::rig::install_phase(&branch).is_none());
            for event in ["rez", "tag", "install", "removeTag"] {
                assert!(!crate::reactions::resolving(&branch, event));
            }
            pass(&mut branch);
            assert_eq!(
                (timing(&branch), branch.side),
                ("approach-ice", Side::Runner)
            );
        }
    }

    #[test]
    fn ping_resumes_the_corp_rez_window_after_reality_plus() {
        let mut g = approach(false);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.servers.sites[1].ice[1] = installed("ping");
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("rd", true, 1)))
            .unwrap();
        g.apply(rez).unwrap();
        assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 1));
        let credits = g.credits[0];
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(
            (g.phase, g.side, g.credits[0]),
            (Phase::ApproachIce, Side::Corp, credits + 2)
        );
        pass(&mut g);
        assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Runner));
        pass(&mut g);
        assert_eq!(g.phase, Phase::EncounterIce);
    }

    #[test]
    fn au_co_orders_an_inert_hq_trash_before_the_ice_continues() {
        for ice in ["hafrun", "anemone"] {
            let mut g = approach(false);
            let asset = id("vaporframe_fabricator").unwrap();
            let clones = id("au_co_the_gold_standard_in_clones").unwrap();
            g.identities[0] = clones;
            g.servers.sites[1].ice[1] = installed(ice);
            g.archive(asset, false);
            g.deal.corp.hand = vec![asset, id("hedge_fund").unwrap()];
            g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 2];
            pass(&mut g);
            let rez = menu(&g)
                .into_iter()
                .find(|a| a.site == Some(("rd", true, 1)))
                .unwrap();
            g.apply(rez).unwrap();
            let mut ordinary = g.clone();
            ordinary.apply(menu(&ordinary)[1]).unwrap();
            assert!(!menu(&ordinary).iter().any(|a| a.trigger == Some("trash")));

            g.apply(menu(&g)[0]).unwrap();
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            assert!(
                order
                    .iter()
                    .all(|a| a.purpose == Some("order") && a.trigger == Some("trash"))
            );
            assert_eq!((order[0].archives, order[0].id), (Some(1), Some(asset)));
            assert_eq!((order[1].archives, order[1].id), (None, Some(clones)));
            assert_eq!(rez_focus(&g), Value::Null);
            assert_eq!(g.servers.clone_power, 0);
            assert_eq!(g.archives_public, [false, false]);
            assert_eq!(g.deal.runner.hand.len(), 2);
            for choice in order {
                let mut branch = g.clone();
                branch.apply(choice).unwrap();
                assert_eq!(branch.deal.corp.hand.len(), 1);
                assert_eq!(branch.discard[0], [asset, asset]);
                if ice == "hafrun" {
                    assert_eq!(rez_focus(&branch)["id"], "hafrun");
                    assert_eq!(branch.servers.clone_power, 1);
                    let target = menu(&branch)[0];
                    assert_eq!(target.rig, Some(0));
                    branch.apply(target).unwrap();
                    assert_eq!(branch.run.as_ref().unwrap().no_break, [0]);
                } else {
                    assert!(branch.deal.runner.hand.is_empty());
                    assert_eq!(branch.servers.clone_power, 2);
                }
                assert_eq!(
                    (branch.phase, branch.side),
                    (Phase::ApproachIce, Side::Corp)
                );
                assert!(!branch.servers.hafrun_disable && branch.servers.rez_offer.is_none());
            }
        }
    }

    #[test]
    fn anemone_hq_cost_is_hidden_and_only_paid_when_accepted() {
        let mut g = approach(false);
        g.servers.sites[1].ice[1] = installed("anemone");
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 2];
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("rd", true, 1)))
            .unwrap();
        g.apply(rez).unwrap();
        assert_eq!(g.phase, Phase::IceRez);
        let mut declined = g.clone();
        declined.apply(menu(&declined)[1]).unwrap();
        assert_eq!(declined.deal.runner.hand.len(), 2);
        assert_eq!(declined.deal.corp.hand.len(), 1);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Corp));
        assert_eq!(g.archives_public.last(), Some(&false));
        assert!(g.deal.runner.hand.is_empty() && g.deal.corp.hand.is_empty());
        assert!(g.winner.is_none());
    }

    #[test]
    fn prototype_orders_with_grubber_and_targetless_bumi_on_a_central() {
        for name in ["grubber", "bumi_1_0"] {
            let mut g = approach(false);
            g.servers.sites[1].ice[1] = installed(name);
            let mut prototype = installed("working_prototype");
            prototype.rezzed = true;
            g.servers.sites.push(crate::servers::Server {
                id: "remote1",
                ice: vec![],
                root: vec![prototype],
            });
            pass(&mut g);
            let rez = menu(&g)
                .into_iter()
                .find(|a| a.site == Some(("rd", true, 1)))
                .unwrap();
            g.apply(rez).unwrap();
            let order = menu(&g);
            assert_eq!(
                (order.len(), order[0].trigger, order[0].id),
                (2, Some("rez"), rez.id)
            );
            for trigger in order {
                let mut branch = g.clone();
                branch.apply(trigger).unwrap();
                assert_eq!(branch.servers.sites[3].root[0].power, 1);
                assert_eq!(branch.phase, Phase::ApproachIce);
            }
        }
    }

    #[test]
    fn prototype_waits_for_the_tag_reward_when_ping_resolves_first() {
        let mut g = approach(false);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.servers.sites[1].ice[1] = installed("ping");
        let mut prototype = installed("working_prototype");
        prototype.rezzed = true;
        prototype.power = 1;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![],
            root: vec![prototype],
        });
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("rd", true, 1)))
            .unwrap();
        g.apply(rez).unwrap();
        let order = menu(&g);
        assert_eq!((g.tags, order.len(), order[0].trigger), (0, 2, Some("rez")));
        assert_eq!(order[0].id, rez.id);
        for (first, &trigger) in order.iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(trigger).unwrap();
            assert_eq!((branch.phase, branch.tags), (Phase::Identity, 1));
            assert_eq!(branch.servers.sites[3].root[0].power, 1 + first as u8);
            branch.apply(menu(&branch)[0]).unwrap();
            assert_eq!(branch.servers.sites[3].root[0].power, 2);
            assert_eq!(branch.phase, Phase::ApproachIce);
        }
    }

    #[test]
    fn tread_lightly_only_taxes_ice_and_rez_reopens_priority() {
        let mut g = approach(true);
        pass(&mut g);
        let options = menu(&g);
        assert_eq!(
            options.iter().map(|a| a.credit_cost).collect::<Vec<_>>(),
            [Some(2), Some(6), Some(2), None]
        );
        let quote = options[1];
        g.credits[0] = 5;
        assert!(!menu(&g).contains(&quote));
        assert!(g.apply(quote).is_err());
        g.credits[0] = 6;
        g.apply(quote).unwrap();
        assert_eq!((g.side, g.passed, g.credits[0]), (Side::Corp, false, 0));
        assert!(g.servers.sites[1].ice[1].rezzed);
        pass(&mut g);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::ApproachIce));
        pass(&mut g);
        assert_eq!(g.phase, Phase::EncounterIce);
        pass(&mut g);
        pass(&mut g);
        assert!(g.run.is_none());
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.discard[1], [id("tread_lightly").unwrap()]);
    }
}
