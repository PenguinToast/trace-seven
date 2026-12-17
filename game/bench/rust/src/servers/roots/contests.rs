//! Psi games interrupting the approach-server or success step of a run.
use super::*;
use crate::encounter::psi::Bid;
const SEIS: &str = "adrian_seis";
const NISEI: &str = "letheia_nisei";

#[derive(Clone, Copy, Debug)]
pub(super) enum State {
    Order,
    Bid(Bid),
    Trash,
    Jack,
}

impl Prompt {
    pub(crate) fn success_psi(self) -> bool {
        matches!(self.step, Step::Contest(_)) && card(self.id).id == SEIS
    }
}

pub(crate) fn approach_psi(g: &mut Game) -> Result<bool, &'static str> {
    if std::mem::replace(&mut g.run.as_mut().unwrap().approached, true) {
        return Ok(false);
    }
    open(g, NISEI)
}

pub(crate) fn success_psi(g: &mut Game) -> Result<bool, &'static str> {
    if g.run.as_ref().unwrap().adrian.is_some() {
        return Ok(false);
    }
    open(g, SEIS)
}

fn open(g: &mut Game, name: &str) -> Result<bool, &'static str> {
    let server = g.run.as_ref().unwrap().server;
    let mut sources = sources(g).filter(|(site, p)| site.0 == server && card(p.id).id == name);
    let Some((site, p)) = sources.next() else {
        return Ok(false);
    };
    if sources.next().is_some()
        || name == NISEI
            && (active(g, Some(server), "anoetic_void")
                || active(g, Some(server), "manegarm_skunkworks")
                || active(g, Some(server), "nanisivik_grid")
                || active(g, Some(server), "cayambe_grid"))
        || name == SEIS
            && (card(g.identities[0]).id.starts_with("pravdivost_") || g.delayed.lockdown.is_some())
    {
        return Err("Unsupported simultaneous root psi triggers");
    }
    let id = p.id;
    drop(sources);
    Prompt {
        id,
        site: Some(site),
        resume: Phase::ApproachServer,
        first: None,
        // The private campus selection is checked only after choosing the
        // public order. The second reaction resumes through after_sacrifice.
        step: Step::Contest(
            if name == SEIS && crate::identity::campus_trigger(g, server) {
                State::Order
            } else {
                State::Bid(Bid::Corp)
            },
        ),
    }
    .open(g);
    Ok(true)
}

// Keep the position calculated before the trash. A nested Ob search can
// change the ICE count before Letheia resumes and offers the Runner a choice.
pub(crate) fn after_letheia(
    g: &mut Game,
    id: CardId,
    site: Site,
    position: usize,
) -> Result<(), &'static str> {
    let run = g.run.as_mut().ok_or("Missing Letheia run")?;
    if run.server != site.0 {
        return Err("Unsupported redirect during Letheia");
    }
    run.position = position;
    Prompt {
        id,
        site: Some(site),
        resume: Phase::ApproachServer,
        first: None,
        step: Step::Contest(State::Jack),
    }
    .open(g);
    g.side = Side::Runner;
    Ok(())
}

impl State {
    pub(super) fn focus(self, g: &Game, p: Prompt) -> Value {
        match self {
            Self::Bid(bid) => bid.focus(g),
            Self::Trash => g
                .servers
                .get(p.site.unwrap())
                .unwrap()
                .projection(false, None),
            Self::Jack | Self::Order => Value::Null,
        }
    }

    pub(super) fn choices(self, g: &Game, p: Prompt, out: &mut Vec<Action>) {
        if let Self::Order = self {
            for (id, site) in [(g.identities[0], None), (p.id, p.site)] {
                out.push(Action {
                    kind: "choice",
                    id: Some(id),
                    site,
                    purpose: Some("order"),
                    trigger: Some("success"),
                    ..Default::default()
                });
            }
            return;
        }
        if let Self::Bid(bid) = self {
            return bid.options(g, out);
        }
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            purpose: matches!(self, Self::Jack).then_some("jackOut"),
            ..Default::default()
        }));
    }

    pub(super) fn answer(self, g: &mut Game, mut p: Prompt, a: Action) -> Result<(), &'static str> {
        let site = p.site.unwrap();
        match self {
            Self::Order => {
                if a.site.is_some() {
                    p.step = Step::Contest(Self::Bid(Bid::Corp));
                    p.open(g);
                } else {
                    p.restore(g);
                    g.side = Side::Runner;
                    if !crate::identity::on_success(g) {
                        return crate::run::after_sacrifice(g);
                    }
                }
                return Ok(());
            }
            Self::Bid(mut bid) => {
                let Some(different) = bid.commit(g, a)? else {
                    p.step = Step::Contest(Self::Bid(bid));
                    p.open(g);
                    g.side = Side::Runner;
                    return Ok(());
                };
                if p.success_psi() {
                    p.restore(g);
                    g.side = Side::Runner;
                    let run = g.run.as_mut().unwrap();
                    run.adrian = Some(different);
                    run.roots.retain(|&i| (i == site.2) == different);
                    return crate::run::after_sacrifice(g);
                }
                if different {
                    p.step = Step::Contest(Self::Trash);
                    p.open(g);
                    return Ok(());
                }
            }
            Self::Trash if a.answer == Some(true) => {
                let position = g.servers.iter().find(|s| s.id == site.0).unwrap().ice.len();
                p.restore(g);
                let old = trash_installed(g, site);
                if crate::identity::ob::pause_letheia(g, old.id, site, position) {
                    return Ok(());
                }
                return after_letheia(g, old.id, site, position);
            }
            Self::Jack => {
                p.restore(g);
                g.side = Side::Runner;
                if a.answer == Some(true) {
                    g.run.as_mut().unwrap().withdrawal = true;
                    crate::run::finish(g);
                } else if !crate::run::finish_if_vanished(g) {
                    // With no ice left this is still the same approach-server
                    // window. Do not insert a movement window or fire it twice.
                    if g.run.as_ref().unwrap().position == 0 {
                        return crate::run::breach(g);
                    }
                    crate::approach::start(g);
                }
                return Ok(());
            }
            Self::Trash => (),
        }
        p.restore(g);
        g.side = Side::Runner;
        crate::run::breach(g)
    }
}
