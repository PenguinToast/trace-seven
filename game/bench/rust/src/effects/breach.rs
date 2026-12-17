//! An empty Cupellation is still a source in a manual HQ breach order.
//! Only after choosing the source is its eligibility to pay checked.
use super::*;
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Mercury,
    Rotary(usize),
    Extra(usize),
    Cupellation(usize),
    Power { slot: usize, limit: u16 },
}

impl Source {
    fn slot(self) -> Option<usize> {
        match self {
            Self::Mercury => None,
            Self::Extra(i)
            | Self::Rotary(i)
            | Self::Cupellation(i)
            | Self::Power { slot: i, .. } => Some(i),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Queue {
    pending: Vec<Source>,
    asking: Option<Source>,
}

impl Queue {
    pub(super) fn active(&self) -> bool {
        !self.pending.is_empty() || self.asking.is_some()
    }
}

pub(crate) fn begin(g: &mut Game) -> Result<(), &'static str> {
    // Docklands Pass checks the first actual breach, even if Transport
    // Monopoly prevented success or an earlier success replaced the breach.
    if g.run.as_ref().unwrap().access_server() == "hq"
        && g.rig.first_hq_breach.replace(g.serial) != Some(g.serial)
        && g.rig
            .pieces
            .iter()
            .any(|p| card(p.id).id == "docklands_pass")
    {
        g.run.as_mut().unwrap().central += 1;
    }
    let mercury = crate::identity::before_breach(g);
    let run = g.run.as_ref().unwrap();
    let server = run.access_server();
    if matches!(server, "hq" | "rd") {
        for (slot, p) in g.rig.pieces.iter().enumerate() {
            if crate::rig::muted(g, slot) {
                continue;
            }
            // Replacements never enter this queue. Multiple copies may be
            // ordered independently, and each spends only its own power.
            let source = match (card(p.id).id.as_str(), server) {
                ("manuel_lattes_de_moura", _) if g.tags > 0 => Source::Extra(slot),
                ("beatriz_friere_gonzalez", "rd")
                    if run.server == "hq" && g.rig.run_source == Some(slot) =>
                {
                    Source::Extra(slot)
                }
                ("eru_ayase_pessoa", "rd")
                    if run.server == "archives" && g.points.iter().any(|&n| n >= 3) =>
                {
                    Source::Extra(slot)
                }
                ("cupellation", "hq") => Source::Cupellation(slot),
                ("rotary", _) => Source::Rotary(slot),
                ("devadatta_drone", "rd") if p.power.unwrap_or(0) > 0 => {
                    Source::Power { slot, limit: 1 }
                }
                ("wake_implant_v2a_jrj", "rd") if p.power.unwrap_or(0) > 0 => {
                    Source::Power { slot, limit: 3 }
                }
                ("the_twinning", _) => Source::Power { slot, limit: 2 },
                _ => continue,
            };
            g.effect.breach.pending.push(source);
        }
    }
    if !g.effect.breach.active() {
        return if mercury {
            Ok(())
        } else {
            crate::run::begin_access(g)
        };
    }
    if mercury {
        g.effect.breach.pending.insert(0, Source::Mercury);
    }
    next(g, None)
}

fn next(g: &mut Game, mut selected: Option<Source>) -> Result<(), &'static str> {
    g.phase = Phase::Effect;
    let extra = crate::rig::credits::installed(g, crate::rig::credits::Purpose::Ability);
    let q = &mut g.effect.breach;
    loop {
        let source = if let Some(s) = selected.take() {
            s
        } else {
            match q.pending.len() {
                0 => return crate::run::begin_access(g),
                1 => q.pending.pop().unwrap(),
                _ => return Ok(()),
            }
        };
        if let Source::Extra(_) = source {
            g.run.as_mut().unwrap().central += 1;
            continue;
        }
        if let Source::Power { slot, .. } = source
            && g.rig.pieces[slot].power.unwrap_or(0) == 0
        {
            continue;
        }
        if let Source::Cupellation(i) = source {
            if g.rig.pieces[i].cupellation.is_none() {
                continue;
            }
            if g.credits[1] + g.run.as_ref().unwrap().credits + extra == 0 {
                continue;
            }
        }
        q.asking = Some(source);
        return Ok(());
    }
}

pub(super) fn focus(g: &Game) -> Value {
    match g.effect.breach.asking {
        None => Value::Null,
        Some(Source::Mercury) => json!({"id":card(g.identities[1]).id}),
        Some(
            Source::Extra(i)
            | Source::Rotary(i)
            | Source::Cupellation(i)
            | Source::Power { slot: i, .. },
        ) => g.rig.projection()[i].clone(),
    }
}

pub(super) fn options(g: &Game, out: &mut Vec<Action>) {
    let q = &g.effect.breach;
    if let Some(Source::Power { slot, limit }) = q.asking {
        let n = g.rig.pieces[slot].power.unwrap_or(0).min(limit);
        out.extend((0..=n).map(|amount| Action {
            kind: "choice",
            contribution: Some(amount as i16),
            ..Default::default()
        }));
        return;
    }
    if q.asking.is_some() {
        let purpose = matches!(q.asking, Some(Source::Rotary(_))).then(|| {
            let r = g.run.as_ref().unwrap();
            let count = if r.access_server() == "hq" {
                g.deal.corp.hand.len()
            } else {
                g.deal.corp.deck.len()
            };
            if count <= r.central + g.rig.next_main
                || r.flagship.is_some()
                || r.adrian == Some(true)
            {
                "accessLimit"
            } else {
                "optional"
            }
        });
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            purpose,
            ..Default::default()
        }));
        return;
    }
    for &s in &q.pending {
        let rig = s.slot();
        let id = rig.map_or(g.identities[1], |i| g.rig.pieces[i].id);
        out.push(Action {
            kind: "choice",
            id: Some(id),
            rig,
            purpose: Some("order"),
            trigger: Some("breach"),
            ..Default::default()
        });
    }
}

pub(super) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let q = &mut g.effect.breach;
    if let Some(s) = q.asking.take() {
        if let Source::Power { slot, limit } = s {
            let n = a
                .contribution
                .and_then(|x| u16::try_from(x).ok())
                .filter(|&x| x <= limit)
                .ok_or("Invalid breach power amount")?;
            let p = &mut g.rig.pieces[slot];
            let power = p.power.as_mut().ok_or("Missing breach power")?;
            *power = power.checked_sub(n).ok_or("Insufficient breach power")?;
            g.run.as_mut().unwrap().central += usize::from(n);
        } else if g.rig.funding.is_some() || a.answer.ok_or("Missing breach decision")? {
            match s {
                Source::Power { .. } | Source::Extra(_) => unreachable!(),
                Source::Mercury => crate::identity::mercury_bonus(g)?,
                Source::Rotary(_) => {
                    if !q.pending.is_empty() && crate::rig::tags::eligible(g) {
                        return Err("Unsupported Rotary install with pending breach reactions");
                    }
                    if crate::identity::take_tag(g)? {
                        g.effect.rotary = true;
                        return Ok(());
                    }
                    g.run.as_mut().unwrap().central += 1;
                }
                Source::Cupellation(i) => {
                    let n = g.rig.pieces.len();
                    let paid = crate::rig::credits::pay(
                        g,
                        crate::rig::credits::Purpose::Ability,
                        1,
                        a.contribution,
                    )?;
                    if g.rig.shackleton.is_some()
                        || !g.rig.spend_order.is_empty()
                        || n != g.rig.pieces.len()
                    {
                        return Err("Unsupported nested or depleting Cupellation payment");
                    }
                    let q = &mut g.effect.breach;
                    if !paid {
                        q.asking = Some(s);
                        return Ok(());
                    }
                    for p in &mut q.pending {
                        match p {
                            Source::Extra(k)
                            | Source::Rotary(k)
                            | Source::Cupellation(k)
                            | Source::Power { slot: k, .. }
                                if *k > i =>
                            {
                                *k -= 1
                            }
                            _ => {}
                        }
                    }
                    crate::rig::trash_source(g, i);
                    g.run.as_mut().unwrap().central += 2;
                }
            }
        }
        next(g, None)
    } else {
        let i = q
            .pending
            .iter()
            .position(|p| p.slot() == a.rig)
            .ok_or("Missing breach source")?;
        let s = q.pending.remove(i);
        next(g, Some(s))
    }
}

/// The tag is paid before the additional access is granted. Reality Plus
/// may alter both central piles while that payment is resolving.
pub(crate) fn after_rotary(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Runner;
    g.run.as_mut().ok_or("Missing Rotary breach")?.central += 1;
    next(g, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game, rig::credits};

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        actions
    }

    fn take(g: &mut Game, f: impl Fn(&Action) -> bool) {
        let a = menu(g).into_iter().find(f).unwrap();
        g.apply(a).unwrap();
    }

    fn installed(names: &[&str]) -> Game {
        let mut g = test_game(Side::Runner, names, 4, 20);
        for _ in names {
            take(&mut g, |a| a.kind == "play" && a.hand == Some(0));
            if g.phase == Phase::Program {
                take(&mut g, |a| a.mode == Some("decline"));
            }
            for _ in 0..2 {
                take(&mut g, |a| a.kind == "continue");
            }
        }
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 6];
        g
    }

    fn rd(g: &mut Game) {
        take(g, |a| a.kind == "run" && a.server == Some("rd"));
        for _ in 0..7 {
            take(g, |a| a.kind == "continue");
        }
    }

    #[test]
    fn rd_power_is_ordered_and_spent_per_copy() {
        let mut g = installed(&["devadatta_drone", "devadatta_drone"]);
        rd(&mut g);
        assert_eq!(menu(&g).len(), 2);
        take(&mut g, |a| a.trigger == Some("breach") && a.rig == Some(1));
        assert_eq!(
            menu(&g).iter().map(|a| a.contribution).collect::<Vec<_>>(),
            [Some(0), Some(1)]
        );
        take(&mut g, |a| a.contribution == Some(1));
        take(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.rig.pieces[0].power, Some(2));
        assert_eq!(g.rig.pieces[1].power, Some(1));
        assert_eq!(g.run.as_ref().unwrap().total, 2);
    }

    #[test]
    fn twinning_counts_first_positive_installed_payment_each_turn_and_caps_spending() {
        let mut g = installed(&["azimat", "the_twinning"]);
        credits::spend(&mut g, 0, 0);
        assert_eq!(g.rig.pieces[1].power, None);
        for turn in 0..3 {
            g.serial += 2;
            credits::refill(&mut g);
            credits::spend(&mut g, 0, 1);
            credits::spend(&mut g, 0, 1);
            assert_eq!(g.rig.pieces[1].power, Some(turn + 1));
        }
        rd(&mut g);
        assert_eq!(menu(&g).len(), 3);
        take(&mut g, |a| a.contribution == Some(2));
        assert_eq!(g.rig.pieces[1].power, Some(1));
        assert_eq!(g.run.as_ref().unwrap().total, 3);
    }
}
