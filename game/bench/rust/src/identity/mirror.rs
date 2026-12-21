//! Mirrormorph counts completed click actions. The reward cannot interrupt
//! an optional install, a paid window or a suspended operation.
use crate::catalog::{Kind, Side, card};
use crate::game::{Action, Game, Phase};
use crate::reactions::{self, ActionListener, Source, Window, triggers};

pub(crate) const ID: &str = "mirrormorph_endless_iteration";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Basic(&'static str),
    Printed(
        Option<u32>,
        Option<(Side, usize)>,
        Option<&'static str>,
        Option<u8>,
    ),
}

fn class(g: &Game, a: Action) -> Class {
    match a.kind {
        // Petty Cash in Archives is a printed ability of that copy.
        // It is available only as the first action and removes itself.
        "play" if a.dynamic == Some("discard-action") => Class::Basic("discard-action"),
        "play" if a.id.is_some_and(|id| card(id).kind == Kind::Operation) => {
            Class::Basic("operation")
        }
        "play" => Class::Basic("install"),
        "ability" => Class::Printed(
            a.site
                .and_then(|site| g.servers.get(site))
                .map(|p| p.instance),
            a.runner_score
                .map(|i| (Side::Runner, i))
                .or_else(|| a.corp_score.map(|i| (Side::Corp, i))),
            a.ability_mode,
            a.ability_index,
        ),
        other => Class::Basic(other),
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Tracker {
    first: [Option<Class>; 3],
    // Wage Workers counts repeats even when rezzed between two actions.
    repeated: Vec<Class>,
    pay_repeat: bool,
    expend: bool,
    pending: bool,
    distinct: bool,
}

pub(crate) fn begin(g: &mut Game, a: Action) {
    if g.side != Side::Corp {
        return;
    }
    let key = class(g, a);
    let third = g
        .identity
        .mirror
        .repeated
        .iter()
        .filter(|&&x| x == key)
        .count()
        == 2;
    g.identity.mirror.repeated.push(key);
    g.identity.mirror.pay_repeat = third;
    g.identity.mirror.expend = a.kind == "expend";
    if super::corp(g) != ID {
        return;
    }
    let tracker = &mut g.identity.mirror;
    tracker.distinct = false;
    let Some(slot) = tracker.first.iter_mut().find(|s| s.is_none()) else {
        return;
    };
    *slot = Some(key);
    if let [Some(a), Some(b), Some(c)] = tracker.first {
        tracker.pending = a != b && a != c && b != c;
    }
}

pub(crate) fn finish(g: &mut Game) -> Result<(), &'static str> {
    if g.side != Side::Corp
        || g.winner.is_some()
        || !matches!(g.phase, Phase::Response | Phase::Discard | Phase::End)
    {
        return Ok(());
    }
    let tracker = &mut g.identity.mirror;
    let third = std::mem::take(&mut tracker.pay_repeat);
    let expend = std::mem::take(&mut tracker.expend);
    let distinct = std::mem::take(&mut tracker.pending);
    if !(third || expend || distinct) {
        return Ok(());
    }
    // Match only after the whole action (including any play listener).
    // Identity precedes rezzed roots. Different expend cards count as
    // repeats, so the third can offer Nuvem and Wage Workers together.
    let mut w = Window::nested(g, "action", Phase::Trigger, |_| Ok(()));
    if let Some(source) = Source::active_identity(g, Side::Corp) {
        match triggers(g.identities[0]).on_action {
            Some(ActionListener::Nuvem) if expend => w.push(source, "action", super::nuvem),
            Some(ActionListener::Mirror)
                if distinct && g.phase == Phase::Response && !modes(g).is_empty() =>
            {
                w.push(source, "action", |g, _| {
                    g.phase = Phase::Identity;
                    Ok(())
                });
            }
            Some(ActionListener::Mirror) if distinct => w.push(source, "action", |g, _| {
                g.credits[0] += 1;
                reactions::resume(g)
            }),
            _ => {}
        }
    }
    if third {
        for (site, p) in crate::servers::roots::sources(g) {
            if triggers(p.id).on_action == Some(ActionListener::Workers) {
                w.push(Source::installed(g, site)?, "action", |g, _| {
                    g.clicks[0] += 1;
                    reactions::resume(g)
                });
            }
        }
    }
    if w.is_empty() {
        return Ok(());
    }
    w.start(g)
}

pub(crate) fn restrict(g: &Game, menu: &mut Vec<Action>) {
    let tracker = &g.identity.mirror;
    if tracker.distinct {
        menu.retain(|&a| !tracker.first.contains(&Some(class(g, a))));
    }
}

// Match the order in cards/ashes/identity.ts. Legacy Terminals paid
// automatically. In the current pool even that income can be declined.
pub(super) fn modes(g: &Game) -> &'static [&'static str] {
    match (g.menu_pool.is_some(), g.delayed.terminal) {
        (false, true) => &[],
        (false, false) => &["gain", "action"],
        (true, true) => &["gain", "decline"],
        (true, false) => &["gain", "action", "decline"],
    }
}

pub(super) fn choose(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let Some(mode) = a.mode.filter(|mode| modes(g).contains(mode)) else {
        return Err("Invalid Mirrormorph bonus");
    };
    // The third distinct action cannot also be a third repeat.
    reactions::resume(g)?;
    if mode == "decline" {
        return Ok(());
    }
    if mode == "action" {
        g.identity.mirror.distinct = true;
        g.clicks[0] += 1;
        g.phase = Phase::Action;
        let mut offered = Vec::new();
        g.actions(&mut offered);
        if !offered.is_empty() {
            return Ok(());
        }
        // The Corp was allowed to ask for the action even if none was left.
        g.clicks[0] -= 1;
        g.identity.mirror.distinct = false;
    }
    g.credits[0] += 1;
    g.phase = Phase::Response;
    Ok(())
}
