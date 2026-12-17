//! An empty Cupellation is still a source in a manual HQ breach order.
//! Only after choosing the source is its eligibility to pay checked.
use super::*;
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Mercury,
    Cupellation(usize),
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
    let mercury = crate::identity::before_breach(g);
    if g.run.as_ref().unwrap().server == "hq" {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if card(p.id).id == "cupellation" {
                g.effect.breach.pending.push(Source::Cupellation(i));
            }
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
        if let Source::Cupellation(i) = source {
            if g.rig.pieces[i].cupellation.is_none() {
                continue;
            }
            if g.run.as_ref().unwrap().credits > 0 {
                return Err("Unsupported Cupellation breach run credit payment");
            }
            if g.credits[1] == 0 {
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
        Some(Source::Cupellation(i)) => g.rig.projection()[i].clone(),
    }
}

pub(super) fn options(g: &Game, out: &mut Vec<Action>) {
    let q = &g.effect.breach;
    if q.asking.is_some() {
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        }));
        return;
    }
    for &s in &q.pending {
        let (id, rig) = match s {
            Source::Mercury => (g.identities[1], None),
            Source::Cupellation(i) => (g.rig.pieces[i].id, Some(i)),
        };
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
        if a.answer.ok_or("Missing breach decision")? {
            match s {
                Source::Mercury => crate::identity::mercury_bonus(g)?,
                Source::Cupellation(i) => {
                    for p in &mut q.pending {
                        if let Source::Cupellation(k) = p
                            && *k > i
                        {
                            *k -= 1;
                        }
                    }
                    g.credits[1] -= 1;
                    crate::rig::trash_source(g, i);
                    g.run.as_mut().unwrap().central += 2;
                }
            }
        }
        next(g, None)
    } else {
        let s = a.rig.map_or(Source::Mercury, Source::Cupellation);
        let i = q
            .pending
            .iter()
            .position(|&p| p == s)
            .ok_or("Missing breach source")?;
        q.pending.remove(i);
        next(g, Some(s))
    }
}
