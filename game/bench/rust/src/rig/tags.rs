//! Tagged Runner effects. An install interrupts the source of the tag,
//! including the middle of a success trigger or an ICE firing sequence.
use super::{Action, Game, Phase, Side, card, offers, programs};
const SEBASTIAO: &str = "sebastiao_souza_pessoa_activist_organizer";

#[derive(Debug, Clone, Copy)]
pub(super) enum Pending {
    Order,
    Privileged,
    LastConnection,
    Resume,
    BeforeReality,
    AfterReality,
    Trash(usize, usize),
    Mary(usize),
    Badge(usize),
    Valentina(usize),
}

/// An encounter caches the strength bonus at entry. The first tag can
/// change that bonus during a cost, before tag reactions or the paid effect.
pub(crate) fn refresh_capacitor(g: &mut Game, was_tagged: bool) {
    let tagged = g.tags > 0;
    if tagged != was_tagged
        && let Some(e) = g.run.as_ref().and_then(|r| r.encounter.as_ref())
        && card(e.ice).id == "capacitor"
        && !super::hosts::attached(g, e.site, "hush")
    {
        let e = g.run.as_mut().unwrap().encounter.as_mut().unwrap();
        e.bonus += if tagged { 2 } else { -2 };
    }
}

pub(crate) fn removed(g: &mut Game) {
    g.credits[1] += g
        .rig
        .pieces
        .iter()
        .enumerate()
        .filter(|(i, p)| card(p.id).id == "valentina_ferreira_carvalho" && !super::muted(g, *i))
        .count() as i16;
}

/// All first-trash listeners are collected before any of their effects fire.
/// Loup and Audrey wait for the separate accessTrash event.
pub(crate) fn on_trash(g: &mut Game) -> Vec<usize> {
    if g.rig.first_trash.replace(g.serial) == Some(g.serial) {
        return vec![];
    }
    let mut waiting = Vec::new();
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let eligible = match card(p.id).id.as_str() {
            "demolisher" | "solidarity_badge" => true,
            "cacophony" => g.rig.stolen_at != Some(g.serial),
            _ => false,
        };
        if eligible && !super::muted(g, i) {
            waiting.push(i);
        }
    }
    if waiting.len() == 1 {
        resolve_trash(g, waiting.pop().unwrap());
    }
    waiting
}

pub(crate) fn resolve_trash(g: &mut Game, i: usize) {
    let p = &mut g.rig.pieces[i];
    match card(p.id).id.as_str() {
        "demolisher" => g.credits[1] += 1,
        "solidarity_badge" | "cacophony" => *p.power.get_or_insert(0) += 1,
        _ => unreachable!("Expected a first-trash trigger"),
    }
}

pub(crate) fn eligible(g: &Game) -> bool {
    g.tags == 0
        && card(g.identities[1]).id == SEBASTIAO
        && g.deal
            .runner
            .hand
            .iter()
            .any(|&id| programs::matches(id, "connection") && super::can_install_discount(g, id, 2))
}

pub(crate) fn interrupt(g: &mut Game, reality: bool) -> Result<bool, &'static str> {
    if g.rig.tag.is_some() || g.rig.offer.is_some() {
        return Err("Unsupported nested tag install");
    }
    if reality && g.active == Side::Corp {
        g.rig.tag = Some(Pending::AfterReality);
        return Ok(false);
    }
    end_install(g, reality);
    Ok(true)
}

pub(crate) fn end_install(g: &mut Game, reality: bool) {
    g.rig.tag = Some(if reality {
        Pending::BeforeReality
    } else {
        Pending::Resume
    });
    offers::connection(g);
}

pub(crate) fn after_reality(g: &mut Game) -> bool {
    if !matches!(g.rig.tag, Some(Pending::AfterReality)) {
        return false;
    }
    g.rig.tag = Some(Pending::Resume);
    offers::connection(g);
    true
}

pub(super) fn success(g: &mut Game, tag: crate::effects::SuccessTag) -> Result<(), &'static str> {
    if crate::identity::take_tag(g)? {
        g.effect.success_tag = Some(tag);
    } else {
        match tag {
            crate::effects::SuccessTag::Transfer(gain) => g.credits[1] += gain,
            crate::effects::SuccessTag::Eye => g.run.as_mut().unwrap().central += 1,
            _ => return Err("Unexpected success trigger"),
        }
    }
    Ok(())
}

pub(crate) fn privileged(g: &mut Game) -> Result<bool, &'static str> {
    // Trigger order is chosen before either optional install inspects a
    // private zone. Even an empty grip must not make the identity disappear.
    if g.tags != 0 || card(g.identities[1]).id != SEBASTIAO {
        return Ok(false);
    }
    g.tags += 1;
    g.rig.tag = Some(Pending::Order);
    g.side = Side::Runner;
    g.phase = Phase::RigChoice;
    Ok(true)
}

pub(crate) fn last_connection(g: &mut Game) -> bool {
    if std::mem::take(&mut g.effect.connection_due)
        && g.deal
            .runner
            .hand
            .iter()
            .any(|&id| programs::matches(id, "connection") && super::can_install_discount(g, id, 2))
    {
        g.rig.tag = Some(Pending::LastConnection);
        offers::connection(g);
        return true;
    }
    false
}

pub(super) fn complete(g: &mut Game) -> Result<(), &'static str> {
    match g.rig.tag.take() {
        Some(Pending::Privileged) => {
            crate::effects::begin_privileged(g);
            Ok(())
        }
        Some(Pending::LastConnection) => {
            crate::effects::finish_privileged(g);
            Ok(())
        }
        Some(Pending::Resume) => crate::identity::after_tag(g),
        Some(Pending::BeforeReality) => {
            crate::identity::ask_reality(g);
            Ok(())
        }
        _ => Err("Invalid tag recovery"),
    }
}

pub(super) fn after_valentina(g: &mut Game) -> Result<(), &'static str> {
    if let Some((offer, pending)) = g.rig.valentina_offer.take() {
        if let Some(tag) = pending {
            g.rig.tag = Some(tag);
            g.phase = Phase::RigChoice;
            return offer.complete(g);
        }
        g.rig.offer = Some(offer);
        g.phase = Phase::Trigger;
        return super::resume_triggers(g);
    }
    // The Price remains in play through Valentina's choice and any
    // tag-removal reactions. Discard it only once that whole window closes.
    if g.resolving.is_some_and(|id| card(id).id == "the_price") {
        if g.rig.install_triggers.is_some() {
            g.phase = Phase::Trigger;
            return super::resume_triggers(g);
        }
        crate::effects::finish(g);
        return Ok(());
    }
    if g.resolving
        .is_some_and(|id| card(id).id == "privileged_access")
    {
        crate::effects::next_privileged(g);
        return Ok(());
    }
    g.phase = Phase::Response;
    Ok(())
}

pub(crate) fn trash_cost(g: &Game, slot: usize) -> usize {
    let id = g.rig.pieces[slot].id;
    usize::from(card(g.identities[1]).id == SEBASTIAO && programs::matches(id, "connection"))
        + usize::from(
            card(id).id == "manuel_lattes_de_moura"
                && !super::muted(g, slot)
                && g.points.iter().any(|&n| n >= 3),
        )
}

pub(crate) fn pay_trash(g: &mut Game, i: usize) -> Result<(), &'static str> {
    let n = trash_cost(g, i);
    if n > g.deal.corp.hand.len() {
        return Err("Not enough cards in HQ");
    }
    g.credits[0] -= 2;
    g.clicks[0] -= 1;
    if n == 0 {
        crate::servers::roots::corp_trash(g, i)?;
    } else {
        g.rig.tag = Some(Pending::Trash(i, n));
        g.phase = Phase::RigChoice;
    }
    Ok(())
}

pub(crate) fn access(g: &mut Game) -> bool {
    let r = g.run.as_mut().unwrap();
    if r.access_server() == "rd"
        && r.central > 1
        && let Some(i) = g
            .rig
            .pieces
            .iter()
            .position(|p| card(p.id).id == "pretty_mary_da_silva")
        && !super::muted(g, i)
    {
        g.rig.tag = Some(Pending::Mary(i));
        g.side = Side::Runner;
        g.phase = Phase::RigChoice;
        return true;
    }
    false
}

impl Pending {
    pub(super) fn focus(self) -> Option<usize> {
        match self {
            Self::Trash(i, _) | Self::Mary(i) | Self::Badge(i) | Self::Valentina(i) => Some(i),
            _ => None,
        }
    }
    pub(super) fn phase(self, g: &Game) -> &'static str {
        if g.effect.sync_tag {
            return "initiation";
        }
        match self {
            Self::Valentina(_)
                if g.resolving
                    .is_some_and(|id| card(id).id == "privileged_access") =>
            {
                "success"
            }
            Self::Privileged | Self::LastConnection | Self::Order => "success",
            _ if g.effect.rotary || g.identity.access_reality => "breach",
            _ if g.effect.success_tag.is_some() => "success",
            Self::Mary(_) => "breach",
            _ if g.run.as_ref().is_some_and(|r| r.ending_tags) => "run-end",
            _ if g.servers.rez_offer.is_some() => "approach-ice",
            _ if g.run.as_ref().is_some_and(|r| r.stolen_focus.is_some()) => "breach",
            _ if g.run.as_ref().is_some_and(|r| r.encounter.is_some()) => {
                if crate::encounter::resolving_pass(g) {
                    "movement"
                } else {
                    "encounter-ice"
                }
            }
            _ => "run-end",
        }
    }
    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        match self {
            Self::Badge(_) => {
                for mode in ["decline", "draw", "untag"] {
                    if mode != "untag" || g.tags > 0 {
                        out.push(Action {
                            kind: "choice",
                            purpose: Some("mode"),
                            mode: Some(mode),
                            ..Default::default()
                        })
                    }
                }
            }
            Self::Valentina(_) => {
                for first_option in [Some(true), Some(false), None] {
                    if first_option != Some(false) || g.tags > 0 {
                        out.push(Action {
                            kind: "choice",
                            first_option,
                            ..Default::default()
                        })
                    }
                }
            }
            Self::Trash(_, _) => {
                for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                    out.push(Action {
                        kind: "select",
                        hand: Some(i),
                        id: Some(id),
                        purpose: Some("trash"),
                        ..Default::default()
                    });
                }
            }
            Self::Mary(_) => {
                for answer in [true, false] {
                    out.push(Action {
                        kind: "choice",
                        answer: Some(answer),
                        ..Default::default()
                    });
                }
            }
            Self::Order => {
                for event in [false, true] {
                    out.push(Action {
                        kind: "choice",
                        id: if event {
                            g.resolving
                        } else {
                            Some(g.identities[1])
                        },
                        purpose: Some("order"),
                        trigger: Some("tag"),
                        other: event.then(|| crate::run::event_slot(g)),
                        ..Default::default()
                    });
                }
            }
            _ => {}
        }
    }
    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut legal = vec![];
        self.options(g, &mut legal);
        if !legal.contains(&a) {
            return Err("Invalid tag or access response");
        }
        g.rig.tag = None;
        match self {
            Self::Badge(i) => {
                if a.mode != Some("decline") {
                    *g.rig.pieces[i].power.as_mut().unwrap() -= 1;
                    if a.mode == Some("draw") {
                        // The spent counter stays spent while The Class Act
                        // pauses the turn-start queue for its private choice.
                        super::draw::success(g, 1, 0)?;
                        if g.rig.drawing.is_some() {
                            return Ok(());
                        }
                    } else {
                        g.tags -= 1;
                        return super::untag::resolve(g, super::untag::Resume::Trigger);
                    }
                }
                g.phase = Phase::Start;
                return super::resume_triggers(g);
            }
            Self::Valentina(_) => {
                match a.first_option {
                    Some(true) => g.credits[1] += 2,
                    Some(false) => {
                        g.tags -= 1;
                        return super::untag::resolve(
                            g,
                            super::untag::Resume::Valentina(self.phase(g)),
                        );
                    }
                    None => {}
                }
                return after_valentina(g);
            }
            Self::Trash(i, n) => {
                let id = g.deal.corp.hand.remove(a.hand.unwrap());
                g.archive(id, false);
                // The basic action pays each extra HQ trash cost separately.
                if crate::identity::corp(g) == "au_co_the_gold_standard_in_clones" {
                    g.servers.clone_power = g.servers.clone_power.saturating_add(1);
                }
                if n > 1 {
                    g.rig.tag = Some(Self::Trash(i, n - 1));
                } else {
                    crate::servers::roots::corp_trash(g, i)?;
                    g.phase = Phase::Response;
                }
            }
            Self::Mary(_) => {
                if a.answer == Some(true) {
                    g.run.as_mut().unwrap().central += 1;
                }
                return crate::run::access_counted(g);
            }
            Self::Order => {
                if a.other.is_some() {
                    g.effect.connection_due = true;
                    crate::effects::begin_privileged(g);
                } else if g.deal.runner.hand.iter().any(|&id| {
                    programs::matches(id, "connection") && super::can_install_discount(g, id, 2)
                }) {
                    g.rig.tag = Some(Self::Privileged);
                    offers::connection(g);
                } else {
                    crate::effects::begin_privileged(g);
                }
            }
            _ => return Err("Missing tag install"),
        }
        Ok(())
    }
}
