//! Operation continuations share the normal install/replacement path.
//! A suspended install still owns its exact copy in HQ or Archives.
use super::*;
use crate::servers;
pub(crate) mod contest;
mod installs;
mod selection;
pub(super) use installs::{begin_recovery, install_focus};
#[cfg(test)]
mod tests;

const INCOME: &str = "gain-4-credits-draw-2-return-1-to-r-d";
const DAMAGE: &str = "deal-net-damage-per-tag-up-to-3";
const DRAW: &str = "draw-and-shuffle";
const ICE: &str = "install-ice-for-free";
const ADVANCE: &str = "place-1-advancement-counter";
const GAIN: &str = "gain-2-credits";

pub(super) fn after_commandment(g: &mut Game, first: bool) {
    if first && threat(g) && g.credits[0] >= 3 {
        g.effect.mode = Some("bonus");
        g.phase = Phase::Effect;
    } else {
        finish(g);
    }
}

pub(super) fn supported(name: &str) -> bool {
    installs::supported(name)
        || selection::supported(name)
        || matches!(
            name,
            "nonequivalent_exchange"
                | "bring_them_home"
                | "greasing_the_palm"
                | "caveat_emptor"
                | "mindscaping"
                | "corporate_hospitality"
                | "top_down_solutions"
                | "business_as_usual"
                | "hyoubu_precog_manifold"
                | "distributed_tracing"
                | "vulture_fund"
                | "hypoxia"
                | "reanimation_protocol"
                | "oppo_research"
                | "pivot"
                | "argus_crackdown"
                | "cultivate"
                | "key_performance_indicators"
                | "armed_asset_protection"
                | "backroom_machinations"
                | "myoshu"
                | "end_of_the_line"
                | "measured_response"
                | "shipment_from_vladisibirsk"
                | "flood_the_market"
                | "digital_rights_management"
                | "active_policing"
                | "napd_cordon"
                | "next_activation_command"
                | "sync_rerouting"
                | "bigger_picture"
                | "scapenet"
                | "sudden_commandment"
        )
}

fn threat(g: &Game) -> bool {
    g.points[0].max(g.points[1]) >= 3
}

pub(crate) fn damage(g: &mut Game, n: usize, core: bool) -> Result<(), &'static str> {
    if g.run.is_some() {
        return Err("Unsupported damaging operation during a run");
    }
    if crate::encounter::take(g, n, core, Side::Corp, crate::encounter::Resume::Operation)? {
        return Ok(());
    }
    after_operation_damage(g)
}

pub(crate) fn after_operation_damage(g: &mut Game) -> Result<(), &'static str> {
    let id = g.resolving.ok_or("Missing suspended operation")?;
    if card(id).id == "hypoxia" {
        g.delayed.next_clicks -= 1;
    }
    finish(g);
    Ok(())
}

// The first two tags resolve together. Reality Plus can make the bonus
// affordable during that reaction, before the terminal operation ends.
pub(crate) fn after_operation_tag(g: &mut Game) {
    if g.resolving.is_some_and(|id| card(id).id == "oppo_research")
        && g.effect.mode.is_none()
        && threat(g)
        && g.credits[0] >= 5
    {
        g.effect.mode = Some("bonus");
        g.phase = Phase::Effect;
    } else {
        finish(g);
    }
}

fn oppo_tags(g: &mut Game) -> Result<(), &'static str> {
    let interrupted = crate::identity::take_tag(g)?;
    g.tags += 1;
    if !interrupted {
        after_operation_tag(g);
    }
    Ok(())
}

pub(super) fn shuffle(g: &mut Game) {
    if let Some(s) = &mut g.samples {
        s.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
}

fn return_grip(g: &mut Game, count: usize) {
    let mut returned = Vec::new();
    for _ in 0..count.min(g.deal.runner.hand.len()) {
        let n = g.deal.runner.hand.len();
        if let Some(tape) = &mut g.samples {
            tape.push(n);
        }
        let i = g.deal.chance.random(n);
        returned.push(g.deal.runner.hand.remove(i));
    }
    if returned.len() == 2 {
        if let Some(tape) = &mut g.samples {
            tape.push(2);
        }
        if g.deal.chance.random(2) != 0 {
            returned.reverse();
        }
    }
    for id in returned {
        g.deal.runner.deck.insert(0, id);
    }
}

pub(super) fn play(g: &mut Game, name: &str) -> Result<(), &'static str> {
    if selection::supported(name) {
        return selection::play(g, name);
    }
    match name {
        "bring_them_home" => {
            return_grip(g, 2);
            if !g.deal.runner.hand.is_empty() && threat(g) && g.credits[0] >= 2 {
                g.effect.mode = Some("bonus");
                return Ok(());
            }
        }
        "greasing_the_palm" => {
            crate::corp::income(g, 5);
            g.modes_left = 1;
            if g.phase == Phase::Agenda || can_install(g) {
                return Ok(());
            }
        }
        "caveat_emptor" => return Ok(()),
        "argus_crackdown" | "napd_cordon" | "next_activation_command" | "sync_rerouting" => {}
        "armed_asset_protection" => {
            let mut types = 0u16;
            for (&id, &public) in g.discard[0].iter().zip(&g.archives_public) {
                if public {
                    types |= 1 << (card(id).kind as u8);
                }
            }
            let bonus = if types & (1 << (Kind::Agenda as u8)) != 0 {
                2
            } else {
                0
            };
            crate::corp::income(g, 3 + types.count_ones() as i16 + bonus);
            if g.phase == Phase::Agenda {
                return Ok(());
            }
        }
        "backroom_machinations" => return remove_tags(g, 1, TagEffect::Score(1)),
        "myoshu" => return TagEffect::Score(2).resume(g),
        "measured_response" if g.credits[1] >= 8 => {
            g.side = Side::Runner;
            return Ok(());
        }
        "end_of_the_line" | "measured_response" => {
            if name == "end_of_the_line" {
                g.tags = g.tags.checked_sub(1).ok_or("Insufficient tags")?;
                use crate::identity::synapse;
                if synapse::removed(g, synapse::Resume::EndLine)? {
                    return Ok(());
                }
            }
            return damage(g, 4, false);
        }
        "bigger_picture" => return Ok(()),
        "scapenet" => return contest::trace(g),
        "sudden_commandment" => {
            let first = g.delayed.mandate_turn != Some(g.serial);
            g.delayed.mandate_turn = Some(g.serial);
            if draw_corp(g, 2) {
                g.effect.first_mode = first.then_some("first");
                let mut choices = vec![];
                operation_options(g, &mut choices, false);
                if choices.is_empty() {
                    after_commandment(g, first);
                }
            }
            return Ok(());
        }
        "shipment_from_vladisibirsk" | "flood_the_market" => {
            g.modes_left = if name == "flood_the_market" { 1 } else { 4 };
            if g.servers
                .iter()
                .any(|s| s.ice.iter().chain(&s.root).any(servers::advanceable))
            {
                return Ok(());
            }
        }
        "digital_rights_management" => {
            g.servers.score_lock_turn = Some(g.serial);
            if g.deal
                .corp
                .deck
                .iter()
                .any(|&id| card(id).kind == Kind::Agenda)
            {
                return Ok(());
            }
            return after_search(g);
        }
        "active_policing" => {
            if g.servers.witch_turn == Some(g.serial)
                || card(g.identities[0]).id == "nuvem_sa_law_of_the_land"
            {
                return Err("Unsupported simultaneous terminal operation triggers");
            }
            if !can_install(g) {
                policing(g);
            }
            return Ok(());
        }
        "cultivate" => {
            g.modes_left = g.deal.corp.deck.len().min(5);
            if g.modes_left > 0 {
                g.effect.mode = Some("trash");
                return Ok(());
            }
        }
        "key_performance_indicators" => {
            g.modes_left = 2;
            return Ok(());
        }
        "nonequivalent_exchange" => {
            crate::corp::income(g, 5);
            return Ok(());
        }
        "mindscaping" | "business_as_usual" => return Ok(()),
        "corporate_hospitality" => {
            g.credits[0] += 6;
            if !draw_corp(g, 2) || !g.discard[0].is_empty() {
                return Ok(());
            }
        }
        "top_down_solutions" => {
            if !draw_corp(g, 2) {
                return Ok(());
            }
            g.modes_left = 2;
            if can_install(g) {
                return Ok(());
            }
        }
        _ if installs::supported(name) => return installs::play(g, name),
        "hyoubu_precog_manifold" => return Ok(()),
        "distributed_tracing" => {
            if crate::identity::take_tag(g)? {
                return Ok(());
            }
        }
        "vulture_fund" => {
            if matches!(
                card(g.identities[0]).id.as_str(),
                "the_zwicky_group_invisible_hands" | "editorial_division_ad_nihilum"
            ) {
                return Err("Unsupported Vulture Fund gain reaction");
            }
            g.credits[0] += 14;
            g.bad_pub += 1;
        }
        "hypoxia" => return damage(g, 1, true),
        "reanimation_protocol" => {
            if g.discard[0].iter().any(|&id| card(id).kind == Kind::Ice) {
                return Ok(());
            }
        }
        "oppo_research" => {
            if g.servers.witch_turn == Some(g.serial)
                || card(g.identities[0]).id == "nuvem_sa_law_of_the_land"
            {
                return Err("Unsupported simultaneous terminal operation triggers");
            }
            return oppo_tags(g);
        }
        "pivot" => {
            if g.deal
                .corp
                .deck
                .iter()
                .any(|&id| matches!(card(id).kind, Kind::Operation | Kind::Agenda))
            {
                return Ok(());
            }
            shuffle(g);
            if threat(g) {
                return installs::offer(g, name);
            }
        }
        _ => return Err("Unsupported operation"),
    }
    finish(g);
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum TagEffect {
    Transfer(i16),
    Score(i16),
    Advance(u32),
    Unleash,
    Recover(i16),
}

impl TagEffect {
    pub(crate) fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        match self {
            Self::Transfer(limit) => {
                let transfer = g.credits[1].min(limit);
                g.credits[1] -= transfer;
                crate::corp::income(g, transfer);
                if g.phase == Phase::Agenda {
                    return Ok(());
                }
            }
            Self::Score(points) => {
                // Added directly to score, without triggering score reactions.
                let id = g.resolving.take().ok_or("Missing scoring operation")?;
                g.scored[0].push(id);
                g.points[0] += points;
                if g.points[0] >= i16::from(g.goals[0]) {
                    g.phase = Phase::Finished;
                    g.winner = Some(Side::Corp);
                    g.reason = Some("points");
                } else {
                    finish(g);
                    crate::identity::operation(g);
                }
                return Ok(());
            }
            Self::Unleash => {
                g.phase = Phase::Effect;
                return selection::after_cost(g, "unleash");
            }
            Self::Recover(x) => {
                g.phase = Phase::Effect;
                if card(g.identities[0]).id == "nebula_talent_management_making_stars" {
                    crate::identity::operation(g);
                }
                g.effect.credits = x;
                return installs::offer(g, "ip_enforcement");
            }
            Self::Advance(instance) => {
                // A Synapse install can shift ice indices before the counter lands.
                let target = g
                    .servers
                    .sites
                    .iter_mut()
                    .flat_map(|s| s.ice.iter_mut().chain(&mut s.root))
                    .find(|p| p.instance == instance)
                    .ok_or("Unsupported removal of Greasing the Palm target")?;
                target.advancement = target
                    .advancement
                    .checked_add(1)
                    .ok_or("Too many advancements")?;
            }
        }
        finish(g);
        Ok(())
    }
}

fn remove_tags(g: &mut Game, n: u8, effect: TagEffect) -> Result<(), &'static str> {
    use crate::identity::synapse;
    g.tags = g.tags.checked_sub(n).ok_or("Insufficient tags")?;
    // Synapse triggers once for a positive removal, regardless of count.
    // The Corp pays these costs, so Valentina never rewards the Runner.
    if n > 0 && synapse::removed(g, synapse::Resume::Operation(effect))? {
        return Ok(());
    }
    effect.resume(g)
}

fn policing(g: &mut Game) {
    g.delayed.next_clicks -= 1;
    if threat(g) && g.credits[0] >= 2 {
        g.effect.mode = Some("bonus");
        g.phase = Phase::Effect;
    } else {
        finish(g);
    }
}

fn remote(g: &Game, id: CardId) -> bool {
    if !matches!(card(id).kind, Kind::Agenda | Kind::Asset | Kind::Upgrade) {
        return false;
    }
    let mut quotes = vec![];
    servers::quotes(
        g,
        Action {
            id: Some(id),
            ..Default::default()
        },
        &mut quotes,
    );
    quotes.iter().any(|a| remote_site(a.server))
}

fn remote_site(server: Option<&str>) -> bool {
    server.is_some_and(|s| s == "new" || s.starts_with("remote"))
}

fn after_search(g: &mut Game) -> Result<(), &'static str> {
    shuffle(g);
    if g.deal.corp.hand.iter().any(|&id| remote(g, id)) {
        g.effect.mode = Some("install");
        g.modes_left = 1;
    } else {
        finish(g);
    }
    Ok(())
}

pub(super) fn after_income(g: &mut Game, name: &str) -> Result<(), &'static str> {
    match name {
        "greasing_the_palm" => {
            if !can_install(g) {
                finish(g);
            }
        }
        "key_performance_indicators" => kpi_next(g),
        "peer_review" => return installs::offer(g, name),
        "caveat_emptor" => {
            g.delayed.next_clicks += if g.effect.mode == Some("fewer") {
                -1
            } else {
                1
            };
            finish(g);
        }
        _ => return Err("Unsupported operation continuation after Zwicky draw"),
    }
    Ok(())
}

fn can_install(g: &Game) -> bool {
    g.deal
        .corp
        .hand
        .iter()
        .any(|&id| servers::can_install(g, id))
}

pub(crate) fn after_corp_install(g: &mut Game) -> Result<(), &'static str> {
    if super::expend::eminent(g) && g.effect.site.is_some() {
        return super::expend::after_eminent(g);
    }
    let Some(id) = g.resolving else { return Ok(()) };
    let name = card(id).id.as_str();
    if g.phase == Phase::Replace || g.phase == Phase::Identity && g.identity.bangun.is_some() {
        return Ok(());
    }
    if matches!(name, "kakurenbo" | "mitosis") && g.phase == Phase::Teia {
        // The bonus card always goes to the other remote. Keep the actual
        // target while its installation listeners settle, including Shelter.
        g.effect.site = Some(installs::latest(g)?);
        return Ok(());
    }
    let single = installs::supported(name)
        || matches!(name, "pivot" | "red_level_clearance" | "secure_and_protect");
    if !single
        && !matches!(
            name,
            "top_down_solutions"
                | "greasing_the_palm"
                | "key_performance_indicators"
                | "digital_rights_management"
                | "active_policing"
        )
    {
        return Ok(());
    }
    if !matches!(g.phase, Phase::Effect | Phase::Response) {
        return Err("Unsupported simultaneous operation install trigger");
    }
    if std::mem::take(&mut g.effect.stoke) {
        let site = installs::latest(g)?;
        g.identity.top = Some(crate::identity::top::Stage::Reveal(site));
        g.phase = Phase::Identity;
        return Ok(());
    }
    if crate::rig::resources::waits(g) {
        g.phase = Phase::Effect;
        return Ok(());
    }
    if single {
        if name == "red_level_clearance" {
            selection::clearance(g);
            return Ok(());
        }
        if name == "secure_and_protect" {
            let site = installs::latest(g)?;
            g.servers.get_mut(site).unwrap().seen = true;
            finish(g);
            return Ok(());
        }
        return installs::installed(g, name);
    }
    if name == "greasing_the_palm" && g.tags > 0 {
        g.effect.site = Some(installs::latest(g)?);
        g.effect.hand = None;
        g.effect.mode = Some("bonus");
        g.phase = Phase::Effect;
        return Ok(());
    }
    g.effect.hand = None;
    if g.resolving
        .is_some_and(|id| card(id).id == "active_policing")
    {
        policing(g);
        return Ok(());
    }
    if g.effect.mode == Some(ICE) {
        kpi_next(g);
        return Ok(());
    }
    g.modes_left -= 1;
    if g.modes_left > 0 && can_install(g) {
        g.phase = Phase::Effect;
    } else {
        finish(g)
    }
    Ok(())
}

fn business_targets(g: &Game, mode: &'static str, out: &mut Vec<Action>) {
    let advance = mode == "advance";
    // Both effects visit Corp installs in server order, ice before root.
    // Only the virus choice then includes the Runner's installed cards.
    for s in g.servers.iter() {
        for (ice, row) in [(true, &s.ice), (false, &s.root)] {
            for (i, p) in row.iter().enumerate() {
                let site = Some((s.id, ice, i));
                let eligible = if advance {
                    site != g.effect.site && servers::advanceable(p)
                } else {
                    p.extra.virus.unwrap_or(0) > 0
                };
                if eligible {
                    out.push(Action {
                        kind: "select",
                        site,
                        id: Some(p.id),
                        purpose: Some(if advance { "advance" } else { "purge" }),
                        ..Default::default()
                    });
                }
            }
        }
    }
    if advance {
        if !out.is_empty() {
            out.push(choice("decline", Some("advance")))
        }
    } else {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if p.virus.unwrap_or(0) > 0 {
                out.push(Action {
                    kind: "select",
                    rig: Some(i),
                    id: Some(p.id),
                    purpose: Some("purge"),
                    ..Default::default()
                })
            }
        }
    }
}

fn business_next(g: &mut Game, mode: &'static str) {
    let mut targets = vec![];
    business_targets(g, mode, &mut targets);
    if targets.is_empty() {
        business_done(g, mode)
    } else {
        g.effect.mode = Some(mode)
    }
}

fn business_done(g: &mut Game, mode: &str) {
    if threat(g) && g.modes_left == 2 {
        g.modes_left = 1;
        g.effect.mode = Some(if mode == "advance" {
            "offer-clear"
        } else {
            "offer-advance"
        });
    } else {
        finish(g)
    }
}

fn business(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let Some(mode) = g.effect.mode else {
        g.modes_left = 2;
        business_next(g, a.mode.ok_or("Missing Business as Usual mode")?);
        return Ok(());
    };
    match mode {
        "offer-advance" | "offer-clear" => {
            if a.answer == Some(true) {
                business_next(
                    g,
                    if mode == "offer-advance" {
                        "advance"
                    } else {
                        "remove-virus"
                    },
                )
            } else {
                finish(g)
            }
            return Ok(());
        }
        "advance" => {
            if let Some(site) = a.site
                && g.effect.site.is_none()
            {
                g.effect.site = Some(site);
                let mut next = vec![];
                business_targets(g, mode, &mut next);
                if !next.is_empty() {
                    return Ok(());
                }
            }
            // Both counters land only after all choices, in selection order.
            for site in [g.effect.site, a.site.filter(|s| Some(*s) != g.effect.site)]
                .into_iter()
                .flatten()
            {
                let p = g
                    .servers
                    .get_mut(site)
                    .ok_or("Missing advancement target")?;
                p.advancement = p.advancement.checked_add(1).ok_or("Advancement overflow")?;
            }
        }
        "remove-virus" => {
            // Business as Usual clears the marker entirely, unlike paying
            // the last counter from a card that retains a zero balance.
            if let Some(site) = a.site {
                let p = g.servers.get_mut(site).ok_or("Missing virus target")?;
                p.extra.virus = None;
            } else {
                g.rig.pieces[a.rig.ok_or("Missing virus target")?].virus = None;
            }
        }
        _ => return Err("Invalid Business as Usual choice"),
    }
    business_done(g, mode);
    Ok(())
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    if selection::supported(name) {
        return selection::options(g, name, out);
    }
    let pick = Action {
        kind: "select",
        ..Default::default()
    };
    match name {
        _ if installs::supported(name) || name == "pivot" && g.effect.mode.is_some() => {
            installs::options(g, name, out)
        }
        "hyoubu_precog_manifold" => {
            out.extend(g.servers.iter().map(|s| choice(s.id, Some("targetServer"))))
        }
        "measured_response" | "active_policing" | "sudden_commandment" | "oppo_research"
        | "bring_them_home" | "greasing_the_palm"
            if name == "measured_response" || g.effect.mode == Some("bonus") =>
        {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                purpose: (name == "oppo_research").then_some("optional"),
                ..Default::default()
            }));
        }
        "caveat_emptor" => out.extend(text_pair()),
        "scapenet" => contest::options(g, out),
        "sudden_commandment" => operation_options(g, out, false),
        "bigger_picture" if g.effect.mode.is_none() => {
            out.extend(["tag", "take"].map(|m| choice(m, Some("mode"))));
        }
        "bigger_picture" => {
            out.extend((0..=g.tags).map(|n| Action {
                kind: "choice",
                contribution: Some(i16::from(n)),
                purpose: Some("removeTags"),
                ..Default::default()
            }));
        }
        "shipment_from_vladisibirsk" | "flood_the_market" => {
            business_targets(g, "advance", out);
            if out.last().is_some_and(|a| a.mode == Some("decline")) {
                out.pop();
            }
        }
        "cultivate" => {
            for (i, &id) in g.deal.corp.deck.iter().take(g.modes_left).enumerate() {
                if !g.effect.selected.contains(&i) {
                    out.push(Action {
                        purpose: g.effect.mode,
                        id: Some(id),
                        stack_slot: Some(i),
                        deck_position: Some(i + 1),
                        ..pick
                    });
                }
            }
            out.sort_by_key(|a| a.id);
        }
        "key_performance_indicators" => match g.effect.mode {
            None => {
                for mode in [DRAW, ICE, ADVANCE, GAIN] {
                    if Some(mode) != g.effect.first_mode {
                        out.push(choice(mode, Some("mode")))
                    }
                }
            }
            Some(DRAW) => {
                for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                    out.push(Action {
                        hand: Some(i),
                        id: Some(id),
                        purpose: Some("recycle"),
                        ..pick
                    });
                }
            }
            Some(ADVANCE) => {
                business_targets(g, "advance", out);
                if out.last().is_some_and(|a| a.mode == Some("decline")) {
                    out.pop();
                }
            }
            Some(ICE) => {
                if let Some(slot) = g.effect.hand {
                    servers::quotes(
                        g,
                        Action {
                            kind: "choice",
                            id: Some(g.deal.corp.hand[slot]),
                            purpose: Some("install"),
                            ..Default::default()
                        },
                        out,
                    );
                    for q in out {
                        q.id = None;
                        q.credit_cost = Some(0)
                    }
                } else {
                    for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                        if card(id).kind == Kind::Ice && servers::can_install(g, id) {
                            out.push(Action {
                                hand: Some(i),
                                id: Some(id),
                                purpose: Some("install"),
                                credit_cost: Some(0),
                                ..pick
                            })
                        }
                    }
                }
            }
            _ => {}
        },
        "nonequivalent_exchange" => optional(out),
        "mindscaping" if g.effect.mode.is_none() => {
            out.extend([INCOME, DAMAGE].map(|m| choice(m, Some("mode"))))
        }
        "mindscaping" => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                out.push(Action {
                    hand: Some(i),
                    id: Some(id),
                    purpose: Some("returnToDeck"),
                    ..pick
                })
            }
        }
        "business_as_usual" => match g.effect.mode {
            None => out.extend(["advance", "remove-virus"].map(|m| choice(m, Some("mode")))),
            Some("offer-advance" | "offer-clear") => {
                out.extend([true, false].map(|answer| Action {
                    kind: "choice",
                    answer: Some(answer),
                    ..Default::default()
                }))
            }
            Some(mode) => business_targets(g, mode, out),
        },
        "top_down_solutions" | "active_policing" | "greasing_the_palm" => {
            if let Some(slot) = g.effect.hand {
                servers::quotes(
                    g,
                    Action {
                        kind: "choice",
                        id: Some(g.deal.corp.hand[slot]),
                        purpose: Some("install"),
                        ..Default::default()
                    },
                    out,
                );
                for q in out {
                    q.id = None
                }
            } else {
                for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                    if servers::can_install(g, id) {
                        out.push(Action {
                            hand: Some(i),
                            id: Some(id),
                            purpose: Some("install"),
                            credit_cost: (card(id).kind != Kind::Ice).then_some(0),
                            ..pick
                        });
                    }
                }
                out.push(choice("decline", Some("install")));
            }
        }
        "reanimation_protocol" if g.effect.server.is_some() => {
            let fee = g
                .servers
                .iter()
                .find(|s| Some(s.id) == g.effect.server)
                .unwrap()
                .ice
                .len() as i16;
            let default = fee.min(10);
            out.extend(
                std::iter::once(default)
                    .chain((0..=10).filter(|&n| n != default && fee - n <= g.credits[0]))
                    .map(|n| Action {
                        kind: "choice",
                        contribution: Some(n),
                        ..Default::default()
                    }),
            )
        }
        "reanimation_protocol" if g.effect.archive.is_some() => {
            let id = g.discard[0][g.effect.archive.unwrap()];
            servers::quotes(
                g,
                Action {
                    kind: "choice",
                    id: Some(id),
                    purpose: Some("install"),
                    ..Default::default()
                },
                out,
            );
            for q in out {
                q.id = None;
                q.credit_cost = None
            }
        }
        "corporate_hospitality" | "reanimation_protocol" => {
            let recover = name == "corporate_hospitality";
            for (i, &id) in g.discard[0].iter().enumerate() {
                if recover || card(id).kind == Kind::Ice {
                    out.push(Action {
                        archives: Some(i),
                        id: Some(id),
                        purpose: Some(if recover { "recover" } else { "install" }),
                        ..pick
                    })
                }
            }
        }
        "digital_rights_management" if g.effect.mode.is_some() => {
            options(g, "top_down_solutions", out);
            if g.effect.hand.is_some() {
                out.retain(|a| remote_site(a.server));
            } else {
                out.retain(|a| a.id.is_none_or(|id| remote(g, id)));
            }
        }
        "pivot" | "digital_rights_management" => {
            for (i, &id) in g.deal.corp.deck.iter().enumerate() {
                if card(id).kind == Kind::Agenda
                    || name == "pivot" && card(id).kind == Kind::Operation
                {
                    out.push(Action {
                        stack_slot: Some(i),
                        id: Some(id),
                        purpose: Some("recover"),
                        ..pick
                    });
                }
            }
            out.sort_by_key(|a| a.id);
            out.push(choice("decline", Some("recover")));
        }
        _ => {}
    }
}

pub(super) fn resolve(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    if selection::supported(name) {
        return selection::resolve(g, name, a);
    }
    match name {
        _ if installs::supported(name) || name == "pivot" && g.effect.mode.is_some() => {
            return installs::resolve(g, name, a);
        }
        "hyoubu_precog_manifold" => {
            g.delayed.manifold = Some(a.mode.ok_or("Missing lockdown server")?);
        }
        "caveat_emptor" => {
            let fewer = a.first_option.ok_or("Missing Caveat Emptor reward")?;
            crate::corp::income(g, if fewer { 6 } else { 10 });
            if g.phase == Phase::Agenda {
                g.effect.mode = fewer.then_some("fewer");
                return Ok(());
            }
            g.delayed.next_clicks += if fewer { -1 } else { 1 };
        }
        "scapenet" => return contest::resolve(g, a),
        "oppo_research" => {
            if a.answer == Some(true) {
                g.credits[0] -= 5;
                return oppo_tags(g);
            }
        }
        "sudden_commandment" | "active_policing" if g.effect.mode == Some("bonus") => {
            if a.answer == Some(true) {
                if name == "active_policing" {
                    g.credits[0] -= 2;
                    g.delayed.next_clicks -= 1;
                } else {
                    g.credits[0] -= 3;
                    g.clicks[0] += 1;
                }
            }
        }
        "sudden_commandment" => return contest::commandment(g, a),
        "bigger_picture" => match a.mode {
            Some("tag") => {
                if crate::identity::take_tag(g)? {
                    return Ok(());
                }
            }
            Some("take") => {
                g.effect.mode = a.mode;
                return Ok(());
            }
            _ => {
                let n = a.contribution.ok_or("Missing tag count")?;
                let amount = u8::try_from(n).map_err(|_| "Invalid tag count")?;
                return remove_tags(g, amount, TagEffect::Transfer(5 * n));
            }
        },
        "shipment_from_vladisibirsk" | "flood_the_market" => {
            let n = if name == "flood_the_market" {
                g.servers
                    .iter()
                    .filter(|s| {
                        s.id.starts_with("remote") && !s.root.is_empty() && !s.ice.is_empty()
                    })
                    .count() as u8
            } else {
                1
            };
            let site = a.site.ok_or("Missing advancement target")?;
            let p = g
                .servers
                .get_mut(site)
                .ok_or("Invalid advancement target")?;
            p.advancement = p.advancement.checked_add(n).ok_or("Advancement overflow")?;
            if p.advancement == 0 {
                p.extra.spent_advancement = true;
            }
            g.modes_left -= 1;
            if g.modes_left > 0 {
                return Ok(());
            }
        }
        "measured_response" => {
            if a.answer == Some(true) {
                g.credits[1] -= 8;
            } else {
                return damage(g, 4, false);
            }
        }
        "key_performance_indicators" => return kpi(g, a),
        "cultivate" => {
            let i = a.stack_slot.ok_or("Missing Cultivate R&D slot")?;
            match g.effect.mode {
                Some("trash") => {
                    crate::identity::corp_trash_rd(g, i);
                    g.modes_left -= 1;
                    g.effect.mode = Some("recover");
                }
                Some("recover") => {
                    g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
                    g.modes_left -= 1;
                    g.effect.mode = Some("order");
                }
                Some("order") => {
                    g.effect.selected.push(i);
                    if g.effect.selected.len() == g.modes_left {
                        let deck = &mut g.deal.corp.deck;
                        let order: Vec<_> = g.effect.selected.iter().map(|&i| deck[i]).collect();
                        deck[..g.modes_left].copy_from_slice(&order);
                    }
                }
                _ => return Err("Invalid Cultivate choice"),
            }
            if g.effect.selected.len() < g.modes_left {
                return Ok(());
            }
        }
        "nonequivalent_exchange" => {
            if a.answer == Some(true) {
                g.credits[0] += 2;
                g.credits[1] += 2
            }
        }
        "corporate_hospitality" => {
            let i = a.archives.ok_or("Missing Archives recovery")?;
            g.deal.corp.hand.push(g.discard[0].remove(i));
            g.archives_public.remove(i);
        }
        "mindscaping" if g.effect.mode.is_some() => {
            let id = g.deal.corp.hand.remove(a.hand.ok_or("Missing HQ card")?);
            g.deal.corp.deck.insert(0, id);
        }
        "mindscaping" if a.mode == Some(INCOME) => {
            g.credits[0] += 4;
            g.effect.mode = Some(INCOME);
            draw_corp(g, 2);
            return Ok(());
        }
        "mindscaping" => return damage(g, usize::from(g.tags.min(3)), false),
        "business_as_usual" => return business(g, a),
        "digital_rights_management" if g.effect.mode.is_none() => {
            if let Some(i) = a.stack_slot {
                g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
            }
            return after_search(g);
        }
        "bring_them_home" => {
            if a.answer == Some(true) {
                g.credits[0] -= 2;
                return_grip(g, 1);
                shuffle_stack(g);
            }
        }
        "greasing_the_palm" if g.effect.mode == Some("bonus") => {
            if a.answer == Some(true) {
                let site = g.effect.site.ok_or("Missing Greasing the Palm target")?;
                let instance = g
                    .servers
                    .get(site)
                    .ok_or("Missing installed target")?
                    .instance;
                return remove_tags(g, 1, TagEffect::Advance(instance));
            }
        }
        "top_down_solutions"
        | "digital_rights_management"
        | "active_policing"
        | "greasing_the_palm" => {
            if let Some(slot) = g.effect.hand {
                servers::install(
                    g,
                    Action {
                        hand: Some(slot),
                        id: Some(g.deal.corp.hand[slot]),
                        ..a
                    },
                )?;
                return after_corp_install(g);
            }
            if let Some(i) = a.hand {
                g.effect.hand = Some(i);
                return Ok(());
            }
            if name == "active_policing" {
                policing(g);
                return Ok(());
            }
        }
        "reanimation_protocol" => {
            if let Some(i) = a.archives {
                g.effect.archive = Some(i);
                return Ok(());
            }
            if let Some(s) = a.server {
                let i = g.effect.archive.ok_or("Missing reanimation target")?;
                servers::install(
                    g,
                    Action {
                        archives: Some(i),
                        id: Some(g.discard[0][i]),
                        ..a
                    },
                )?;
                g.effect.server = Some(if s == "new" {
                    g.servers.sites.last().unwrap().id
                } else {
                    s
                });
                return Ok(());
            }
            reanimate(g, a.contribution.ok_or("Missing install discount")?)?;
            if g.phase == Phase::Identity {
                return Ok(());
            }
        }
        "pivot" => {
            if let Some(i) = a.stack_slot {
                g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
            }
            shuffle(g);
            if threat(g) {
                return installs::offer(g, name);
            }
        }
        _ => return Err("Unsupported operation choice"),
    }
    finish(g);
    Ok(())
}

fn kpi_next(g: &mut Game) {
    g.effect.mode = None;
    g.modes_left -= 1;
    if g.modes_left == 0 {
        finish(g)
    } else {
        g.phase = Phase::Effect
    }
}

fn kpi(g: &mut Game, a: Action) -> Result<(), &'static str> {
    match g.effect.mode {
        None => {
            let mode = a.mode.ok_or("Missing KPI mode")?;
            g.effect.first_mode = Some(mode);
            g.effect.mode = Some(mode);
            if mode == GAIN {
                crate::corp::income(g, 2);
                if g.phase == Phase::Agenda {
                    return Ok(());
                }
            } else {
                if mode == DRAW && !draw_corp(g, 1) {
                    return Ok(());
                }
                let mut targets = vec![];
                options(g, "key_performance_indicators", &mut targets);
                if !targets.is_empty() {
                    return Ok(());
                }
            }
        }
        Some(DRAW) => {
            let id = g
                .deal
                .corp
                .hand
                .remove(a.hand.ok_or("Missing KPI hand slot")?);
            g.deal.corp.deck.insert(0, id);
            shuffle(g);
        }
        Some(ADVANCE) => {
            let p = g
                .servers
                .get_mut(a.site.ok_or("Missing KPI advancement site")?)
                .ok_or("Missing KPI card")?;
            p.advancement = p.advancement.checked_add(1).ok_or("Advancement overflow")?;
        }
        Some(ICE) => {
            if let Some(slot) = g.effect.hand {
                servers::install(
                    g,
                    Action {
                        hand: Some(slot),
                        id: Some(g.deal.corp.hand[slot]),
                        ..a
                    },
                )?;
                return after_corp_install(g);
            }
            g.effect.hand = Some(a.hand.ok_or("Missing KPI ice")?);
            return Ok(());
        }
        _ => return Err("Unsupported KPI choice"),
    }
    kpi_next(g);
    Ok(())
}

fn reanimate(g: &mut Game, discount: i16) -> Result<(), &'static str> {
    let i = g.effect.archive.ok_or("Missing reanimation target")?;
    let id = g.discard[0][i];
    let server = g.effect.server.ok_or("Missing reanimation server")?;
    let s = g
        .servers
        .sites
        .iter()
        .position(|s| s.id == server)
        .ok_or("Unknown server")?;
    let depth = g.servers.sites[s].ice.len();
    let install = (depth as i16 - discount).max(0);
    if !(0..=10).contains(&discount) || install > g.credits[0] {
        return Err("Invalid reanimation discount");
    }
    if card(id).id == "piranhas" {
        return Err("Unsupported additional Piranhas reanimation cost");
    }
    servers::check_ice_rez(g, id)?;
    g.credits[0] -= install;
    g.discard[0].remove(i);
    g.archives_public.remove(i);
    g.servers.installed_count += 1;
    g.servers.sites[s].ice.push(servers::Installed {
        instance: g.servers.installed_count,
        faceup_agenda: false,
        id,
        rezzed: false,
        advancement: 0,
        credit: 0,
        power: 0,
        extra: Default::default(),
        serial: g.serial,
        seen: true,
    });
    // The install always stands. If the remaining discount cannot cover
    // the rez, the printed ability reveals only the new copy instead.
    let vovo = servers::roots::vovo_discount(g, g.servers.sites[s].id, true);
    let Some(cost) = servers::ice_fee(g, id, discount - 10 - vovo) else {
        if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
            return Err("Unsupported Hyoubu reveal on reanimation");
        }
        return Ok(());
    };
    g.credits[0] -= cost;
    g.servers.sites[s].ice[depth].rezzed = true;
    servers::after_ice_rez(g, (server, true, depth))?;
    if g.phase != Phase::Effect {
        return Err("Unsupported reanimation rez continuation");
    }
    if !card(id).subtypes.iter().any(|s| s == "liability") {
        use crate::identity::editorial::{Resume, gain};
        gain(g, Resume::Reanimation);
    }
    Ok(())
}
