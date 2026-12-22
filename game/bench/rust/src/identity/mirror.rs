//! Mirrormorph counts completed click actions. The reward cannot interrupt
//! an optional install, a paid window or a suspended operation.
use crate::catalog::{Kind, Side, card};
use crate::game::{Action, Game, Phase};

pub(super) const ID: &str = "mirrormorph_endless_iteration";

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Basic(
        #[cfg_attr(
            feature = "checkpoint",
            serde(deserialize_with = "crate::checkpoint::name")
        )]
        crate::StaticName,
    ),
    Printed(
        Option<u32>,
        Option<(Side, usize)>,
        #[cfg_attr(
            feature = "checkpoint",
            serde(deserialize_with = "crate::checkpoint::optional_name")
        )]
        Option<crate::StaticName>,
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

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "checkpoint", serde(default))]
pub(crate) struct Tracker {
    first: [Option<Class>; 3],
    // Wage Workers counts repeats even when rezzed between two actions.
    repeated: Vec<Class>,
    pay_repeat: bool,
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

pub(crate) fn finish(g: &mut Game) {
    if g.side != Side::Corp || g.winner.is_some() {
        return;
    }
    // Check which copies survived the entire action, including replacement.
    if matches!(g.phase, Phase::Response | Phase::Discard | Phase::End)
        && std::mem::take(&mut g.identity.mirror.pay_repeat)
    {
        g.clicks[0] += crate::servers::roots::sources(g)
            .filter(|(_, p)| card(p.id).id == "wage_workers")
            .count() as u8;
    }
    if g.phase == Phase::Response && std::mem::take(&mut g.identity.mirror.pending) {
        g.phase = Phase::Identity;
    }
}

pub(crate) fn restrict(g: &Game, menu: &mut Vec<Action>) {
    let tracker = &g.identity.mirror;
    if tracker.distinct {
        menu.retain(|&a| !tracker.first.contains(&Some(class(g, a))));
    }
}

pub(super) fn choose(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if a.mode == Some("action") && !g.delayed.terminal {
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
    } else if a.mode == Some("decline") {
        g.phase = Phase::Response;
        return Ok(());
    } else if a.mode != Some("gain") {
        return Err("Invalid Mirrormorph bonus");
    }
    g.credits[0] += 1;
    g.phase = Phase::Response;
    Ok(())
}
