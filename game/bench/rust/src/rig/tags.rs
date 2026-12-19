//! Tagged Runner effects. An install interrupts the source of the tag,
//! including the middle of a success trigger or an ICE firing sequence.
use super::{Action, Game, Phase, Side, card, offers, programs};
use crate::reactions::{self, Source, Tag, Trash, Window, triggers};

#[derive(Debug, Clone, Copy)]
pub(super) enum Pending {
    Connection,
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

pub(crate) fn first_trash(g: &mut Game, w: &mut Window) -> Result<(), &'static str> {
    if g.rig.first_trash.replace(g.serial) != Some(g.serial) {
        for (i, p) in g.rig.active(g.serial) {
            let eligible = match triggers(p.id).on_trash {
                Some(Trash::Demolisher | Trash::Badge) => true,
                Some(Trash::Cacophony) => g.rig.stolen_at != Some(g.serial),
                _ => false,
            };
            if eligible {
                w.push(Source::rig(g, i)?, "trash", rig_reward);
            }
        }
    }
    Ok(())
}

fn rig_reward(g: &mut Game, _: Action) -> Result<(), &'static str> {
    let i = reactions::running_rig(g).ok_or("Missing first-trash source")?;
    let p = &mut g.rig.pieces[i];
    match triggers(p.id).on_trash {
        Some(Trash::Demolisher) => g.credits[1] += 1,
        Some(Trash::Badge | Trash::Cacophony) => *p.power.get_or_insert(0) += 1,
        _ => return Err("Invalid first-trash reward"),
    }
    reactions::resume(g)
}

fn can_install(g: &Game) -> bool {
    g.deal
        .runner
        .hand
        .iter()
        .any(|&id| programs::matches(id, "connection") && super::can_install_discount(g, id, 2))
}

/// Match the packet once, before private target availability is considered.
/// Only a tag paid by Privileged Access itself fires the event, even if
/// another packet is received while that event is resolving.
pub(crate) fn take(g: &mut Game, count: u8, privileged: bool) -> Result<bool, &'static str> {
    if count == 0 {
        return Ok(false);
    }
    let before = g.tags;
    g.tags = before.checked_add(count).ok_or("Too many tags")?;
    refresh_capacitor(g, before != 0);
    let identity = before == 0
        && triggers(g.identities[1]).on_tag == Some(Tag::Sebastiao)
        && Source::active_identity(g, Side::Runner).is_some();
    let reality =
        triggers(g.identities[0]).on_tag == Some(Tag::Reality) && crate::identity::first_tag(g);
    if !(identity || reality || privileged) {
        return Ok(false);
    }
    // Callers carry on synchronously if there is no decision. A lone
    // Sebastião still matches and fires even with an empty grip.
    let suspended = reality || privileged || can_install(g);
    // Save the immediate owner before a tag listener can install another
    // card. An install resumes its own remaining queue, even in a run.
    let mut window = if !suspended || reactions::interrupt_parent(g, "rez").is_some() {
        Window::nested(g, "tag", Phase::RigChoice, |_| Ok(()))
    } else if reactions::current(g, "install") && !g.rig.installs.is_empty() {
        Window::new("tag", Phase::RigChoice, super::install::resume)
    } else if reactions::current(g, "trash") && reactions::running_archive(g).is_some() {
        // A printed trash ability can tag during access, run-end or a
        // standalone batch. Restore the immediate owner, not an access.
        Window::nested(g, "tag", Phase::RigChoice, reactions::resume)
    } else {
        Window::new("tag", Phase::RigChoice, crate::identity::after_tag)
    };
    if identity {
        window.push(Source::identity(g, Side::Runner), "tag", fire);
    }
    if privileged {
        let event = Source::event(g)?;
        if g.resolving.and_then(|id| triggers(id).on_tag) != Some(Tag::Privileged) {
            return Err("Missing tag event");
        }
        g.effect.success_tag = Some(crate::effects::SuccessTag::Privileged);
        window.push(event, "tag", fire);
    }
    if reality {
        window.push(Source::identity(g, Side::Corp), "tag", fire);
    }
    window.start(g)?;
    Ok(suspended)
}

fn fire(g: &mut Game, a: Action) -> Result<(), &'static str> {
    match triggers(a.id.ok_or("Missing tag source")?)
        .on_tag
        .ok_or("Unknown tag listener")?
    {
        Tag::Reality => crate::identity::ask_reality(g),
        Tag::Sebastiao => {
            if !can_install(g) {
                return reactions::resume(g);
            }
            if g.rig.tag.is_some() || g.rig.offer.is_some() {
                return Err("Unsupported nested tag install");
            }
            g.rig.tag = Some(Pending::Connection);
            offers::connection(g);
        }
        Tag::Privileged => return crate::effects::begin_privileged(g),
    }
    Ok(())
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
    take(g, 1, true)
}

pub(super) fn complete(g: &mut Game) -> Result<(), &'static str> {
    if !matches!(g.rig.tag.take(), Some(Pending::Connection)) {
        return Err("Invalid tag recovery");
    }
    reactions::resume(g)
}

pub(super) fn after_valentina(g: &mut Game) -> Result<(), &'static str> {
    super::install::resume(g)
}

pub(crate) fn trash_cost(g: &Game, slot: usize) -> usize {
    let id = g.rig.pieces[slot].id;
    usize::from(
        triggers(g.identities[1]).on_tag == Some(Tag::Sebastiao)
            && !crate::identity::text(g, Side::Runner).is_empty()
            && programs::matches(id, "connection"),
    ) + usize::from(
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

pub(crate) fn access(g: &mut Game) -> Result<(), &'static str> {
    use crate::reactions::AccessCount;
    let r = g.run.as_ref().unwrap();
    if r.access_server() != "rd" || r.central_count(g) + g.rig.next_main <= 1 {
        return crate::run::access_counted(g);
    }
    let mut w = Window::new(
        "accessCount",
        Phase::SelectAccess,
        crate::run::access_counted,
    );
    for (i, p) in g.rig.active(g.serial) {
        if triggers(p.id).on_access_count == Some(AccessCount::PrettyMary) {
            w.push(Source::rig(g, i)?, "accessCount", |g, _| {
                let slot = reactions::running_rig(g).ok_or("Missing access count source")?;
                g.rig.tag = Some(Pending::Mary(slot));
                g.phase = Phase::RigChoice;
                Ok(())
            });
        }
    }
    w.start(g)
}

impl Pending {
    pub(super) fn focus(self) -> Option<usize> {
        match self {
            Self::Trash(i, _) | Self::Mary(i) | Self::Badge(i) | Self::Valentina(i) => Some(i),
            _ => None,
        }
    }
    pub(super) fn phase(self, g: &Game) -> &'static str {
        if let Some(frame) = g.rig.installs.last() {
            return frame.phase;
        }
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
            _ if crate::reactions::resolving(g, "breach") || g.identity.access_reality => "breach",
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
                // Each HQ payment is its own trash instruction. Keep the
                // target and remaining cost until this receipt resolves.
                g.rig.tag = Some(Self::Trash(i, n));
                reactions::hq::trash(g, &[a.hand.unwrap()], false, |g| {
                    let Some(Self::Trash(i, n)) = g.rig.tag.take() else {
                        return Err("Missing resource trash cost");
                    };
                    if n > 1 {
                        g.rig.tag = Some(Self::Trash(i, n - 1));
                    } else {
                        crate::servers::roots::corp_trash(g, i)?;
                        g.phase = Phase::Response;
                    }
                    Ok(())
                })?;
            }
            Self::Mary(_) => {
                if a.answer == Some(true) {
                    g.run.as_mut().unwrap().central += 1;
                }
                return crate::reactions::resume(g);
            }
            _ => return Err("Missing tag install"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    #[test]
    fn blanked_first_packet_and_no_target_do_not_create_prompts_later() {
        let mut g = test_game(Side::Runner, &["friend_of_a_friend"], 4, 9);
        g.identities = [
            id("nbn_reality_plus").unwrap(),
            id("sebastiao_souza_pessoa_activist_organizer").unwrap(),
        ];
        g.resolving = id("direct_access").ok();
        assert!(!take(&mut g, 2, false).unwrap());
        assert_eq!(g.tags, 2);
        g.resolving = None;
        assert!(!take(&mut g, 1, false).unwrap());
        assert_eq!(g.phase, Phase::Action);
        // Without a connection the legitimate trigger still resolves,
        // returning to the caller's phase and leaving no pending child.
        g.deal.runner.hand.clear();
        g.tags = 0;
        assert!(!take(&mut g, 1, false).unwrap());
        assert_eq!((g.phase, g.side), (Phase::Action, Side::Runner));
        assert!(!reactions::current(&g, "tag"));
    }

    #[test]
    fn no_target_synapse_still_consumes_its_first_removal() {
        use super::super::untag::{self, Resume};
        let mut g = test_game(Side::Runner, &[], 4, 9);
        g.identities[0] = id("synapse_global_faster_than_thought").unwrap();
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        untag::resolve(&mut g, Resume::Window(Phase::Response)).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
        g.deal
            .corp
            .hand
            .push(id("regolith_mining_license").unwrap());
        untag::resolve(&mut g, Resume::Window(Phase::Action)).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Action, Side::Runner));
        assert!(!reactions::current(&g, "removeTag"));
    }
}
