//! Bypassing interrupts the encounter queue. Active Runner cards precede
//! heap copies in the new order menu, even when an optional cost cannot
//! be paid. Test affordability again as each chosen ability resolves.
use super::*;
use crate::rig;

#[derive(Clone, Copy, Debug)]
enum Source {
    Capybara(usize),
    Jeitinho(usize),
}

#[derive(Clone, Debug, Default)]
pub(super) struct Queue {
    waiting: Vec<Source>,
    prompt: Option<Source>,
}

pub(super) fn begin(g: &mut Game) -> Result<(), &'static str> {
    if card(current(g).ice).id == "lethe" {
        return Err("Unsupported Lethe reaction to ice bypass");
    }
    let mut q = Queue::default();
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if card(p.id).id == "capybara" {
            if !q.waiting.is_empty() || current(g).outer.is_some() {
                return Err("Unsupported nested Capybara triggers");
            }
            q.waiting.push(Source::Capybara(i));
        }
    }
    if g.points.iter().any(|&n| n >= 3) {
        for (i, &id) in g.discard[1].iter().enumerate() {
            if card(id).id == "jeitinho" {
                q.waiting.push(Source::Jeitinho(i));
            }
        }
    }
    q.advance(g)
}

fn take(g: &mut Game) -> Result<Queue, &'static str> {
    let Pending::Bypass(q) = std::mem::replace(&mut current_mut(g).pending, Pending::None) else {
        return Err("Missing bypass queue");
    };
    Ok(*q)
}

pub(crate) fn after_install(g: &mut Game) -> Result<(), &'static str> {
    let mut q = take(g)?;
    // Installing another Jeitinho may trash its old unique copy, shifting
    // the installed Capybara. That new heap card did not see this bypass.
    for src in &mut q.waiting {
        if let Source::Capybara(i) = src {
            *i = g
                .rig
                .pieces
                .iter()
                .position(|p| card(p.id).id == "capybara")
                .ok_or("Missing Capybara after bypass install")?;
        }
    }
    q.advance(g)
}

impl Source {
    fn order(self, g: &Game) -> Action {
        let mut a = Action {
            kind: "choice",
            trigger: Some("bypass"),
            purpose: Some("order"),
            ..Default::default()
        };
        match self {
            Self::Capybara(i) => {
                a.rig = Some(i);
                a.id = Some(g.rig.pieces[i].id);
            }
            Self::Jeitinho(i) => {
                a.heap = Some(i);
                a.id = Some(g.discard[1][i]);
            }
        }
        a
    }
}

impl Queue {
    pub(super) fn focus(&self, g: &Game) -> Value {
        match self.prompt {
            None => Value::Null,
            Some(Source::Capybara(i)) => rig::credits::installed_focus(g, i),
            Some(Source::Jeitinho(i)) => json!({"id":card(g.discard[1][i]).id}),
        }
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        if self.prompt.is_some() {
            out.extend([true, false].map(|yes| Action {
                kind: "choice",
                answer: Some(yes),
                ..Default::default()
            }));
        } else {
            out.extend(self.waiting.iter().map(|s| s.order(g)));
        }
    }

    fn advance(mut self, g: &mut Game) -> Result<(), &'static str> {
        if let [only] = self.waiting[..] {
            self.waiting.clear();
            return self.select(g, only);
        }
        if self.waiting.is_empty() {
            return pass_effects(g);
        }
        self.open(g);
        Ok(())
    }

    fn select(mut self, g: &mut Game, src: Source) -> Result<(), &'static str> {
        let available = match src {
            Source::Capybara(_) => g.servers.get(current(g).site).is_some_and(|p| p.rezzed),
            Source::Jeitinho(i) => g.clicks[1] > 0 && rig::can_install(g, g.discard[1][i]),
        };
        if !available {
            return self.advance(g);
        }
        self.prompt = Some(src);
        self.open(g);
        Ok(())
    }

    fn open(self, g: &mut Game) {
        current_mut(g).pending = Pending::Bypass(Box::new(self));
        g.phase = Phase::EncounterChoice;
        g.side = Side::Runner;
    }
}

pub(super) fn choose(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut q = take(g)?;
    let Some(src) = q.prompt.take() else {
        let i = q
            .waiting
            .iter()
            .position(|s| s.order(g) == a)
            .ok_or("Invalid bypass order")?;
        let src = q.waiting.remove(i);
        return q.select(g, src);
    };
    if a.answer.ok_or("Missing bypass decision")? {
        match src {
            Source::Capybara(i) => {
                let id = rig::remove_source(g, i);
                g.servers.removed.push(id);
                let site = current(g).site;
                let old = g.servers.get_mut(site).ok_or("Missing bypassed ice")?;
                old.rezzed = false;
                old.seen = true;
                rig::hosts::saci(g, site);
            }
            Source::Jeitinho(i) => {
                for source in &mut q.waiting {
                    if let Source::Jeitinho(slot) = source
                        && *slot > i
                    {
                        *slot -= 1;
                    }
                }
                q.open(g);
                return rig::offers::jeitinho(g, i);
            }
        }
    }
    q.advance(g)
}
