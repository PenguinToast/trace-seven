//! Bypass closes the current encounter order. Active installations and
//! eligible heap copies enter a new window before movement.
use super::*;
use crate::reactions::{self as windows, Finish, Handler, Source, Window, triggers};
use crate::rig;

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(super) enum Prompt {
    Capybara(usize),
    Jeitinho(usize),
}

pub(super) fn begin(g: &mut Game) -> Result<(), &'static str> {
    let mut w = Window::new("bypass", Phase::EncounterChoice, Finish::Bypass);
    let e = current(g);
    if triggers(e.ice).on_bypass && !rig::hosts::attached(g, e.site, "hush") {
        w.push(Source::installed(g, e.site)?, "bypass", Handler::BypassTag);
    }
    for (i, p) in g.rig.active(g.serial) {
        if triggers(p.id).on_bypass && card(p.id).id == "capybara" {
            w.push(Source::rig(g, i)?, "bypass", Handler::BypassOffer);
        }
    }
    if g.points.iter().any(|&n| n >= 3) {
        for (i, &id) in g.discard[1].iter().enumerate() {
            if triggers(id).on_bypass && card(id).id == "jeitinho" {
                w.push(Source::heap(g, i)?, "bypass", Handler::BypassOffer);
            }
        }
    }
    w.start(g)
}

pub(crate) fn on_bypass(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Runner;
    pass_effects(g)
}

pub(crate) fn on_bypass_tag(g: &mut Game, _: Action) -> Result<(), &'static str> {
    if !crate::identity::take_tag(g)? {
        windows::resume(g)?;
    }
    Ok(())
}

pub(crate) fn offer(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let prompt = match (a.rig, a.heap) {
        (Some(i), _) if g.servers.get(current(g).site).is_some_and(|p| p.rezzed) => {
            Prompt::Capybara(i)
        }
        (_, Some(i)) if g.clicks[1] > 0 && rig::can_install(g, g.discard[1][i]) => {
            Prompt::Jeitinho(i)
        }
        _ => return windows::resume(g),
    };
    current_mut(g).pending = Pending::Bypass(prompt);
    Ok(())
}

impl Prompt {
    pub(super) fn focus(self, g: &Game) -> Value {
        match self {
            Self::Capybara(i) => rig::credits::installed_focus(g, i),
            Self::Jeitinho(i) => json!({"id":card(g.discard[1][i]).id}),
        }
    }

    pub(super) fn options(self, _g: &Game, out: &mut Vec<Action>) {
        out.extend([true, false].map(|yes| Action {
            kind: "choice",
            answer: Some(yes),
            ..Default::default()
        }));
    }
}

pub(super) fn choose(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let answer = a.answer.ok_or("Missing bypass decision")?;
    let Pending::Bypass(prompt) = current(g).pending else {
        return Err("Missing bypass prompt");
    };
    current_mut(g).pending = Pending::None;
    if answer {
        match prompt {
            Prompt::Capybara(i) => {
                let id = rig::remove_source(g, i);
                g.servers.removed.push(id);
                let site = current(g).site;
                let old = g.servers.get_mut(site).ok_or("Missing bypassed ice")?;
                old.derez();
                old.seen = true;
                rig::hosts::saci(g, site);
            }
            Prompt::Jeitinho(i) => return rig::offers::jeitinho(g, i),
        }
    }
    windows::resume(g)
}
