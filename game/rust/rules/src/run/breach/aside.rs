//! Public cards set aside from R&D. Access costs and access abilities are
//! the same as in a breach. This never starts a run or spends run credits.
use super::*;
use trace7_cards::selection::Aside;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Access {
    cards: Vec<Uid>,
    pub second: bool,
    first: Option<Uid>,
    pub(super) current: Option<Uid>,
    pub(super) grip: Option<Payment>,
}

impl Game {
    pub fn accessed_card(&self) -> Option<Uid> {
        self.run
            .as_ref()
            .and_then(|r| r.access)
            .or_else(|| self.runner_state.aside.as_ref()?.current)
    }

    pub fn aside_pieces(&self) -> impl Iterator<Item = &Piece> {
        self.corp
            .resolving
            .iter()
            .filter(|p| self.is_set_aside(p.uid))
    }

    pub fn is_set_aside(&self, uid: Uid) -> bool {
        // An installable card selected from R&D is set aside until the
        // destination is committed. A played operation instead resolves.
        if self
            .corp
            .resolving
            .iter()
            .any(|p| p.uid == uid && p.id.card().kind != crate::Kind::Operation)
            || self.runner_state.held_install.contains(&uid)
            || self.runner_state.reserved.iter().any(|&(_, t)| t == uid)
        {
            return true;
        }
        self.is_set_aside_from_rd(uid)
    }

    pub(crate) fn is_set_aside_from_rd(&self, uid: Uid) -> bool {
        self.runner_state
            .aside
            .as_ref()
            .is_some_and(|s| s.cards.contains(&uid))
    }

    pub fn aside_second(&self) -> bool {
        self.runner_state
            .aside
            .as_ref()
            .is_some_and(|s| s.first.is_some())
    }
    pub fn aside_grip(&self) -> Option<(u8, &[Uid])> {
        let p = self.runner_state.aside.as_ref()?.grip.as_ref()?;
        Some((p.count, &p.selected))
    }
}

fn choices(g: &Game) -> impl Iterator<Item = Uid> {
    let first = g.runner_state.aside.as_ref().and_then(|s| s.first);
    g.aside_pieces()
        .map(|p| p.uid)
        .filter(move |uid| Some(*uid) != first)
}

pub(crate) fn options(g: &Game, step: Aside, out: &mut Vec<Action>) {
    match step {
        Aside::Pick => {
            out.extend(choices(g).map(Action::Select));
            if g.aside_second() {
                out.push(Action::Answer(false));
            }
        }
        Aside::Access => card_options(g, out),
        Aside::Grip => {
            if let Some(payment) = g.runner_state.aside.as_ref().and_then(|s| s.grip.as_ref()) {
                out.extend(payment.remaining(&g.runner.hand).map(Action::Select));
            }
        }
        _ => {}
    }
}

fn finish(g: &mut Game) -> Result<()> {
    let mut returned = false;
    let set = g
        .runner_state
        .aside
        .take()
        .ok_or("Missing set-aside cards")?;
    for uid in set.cards {
        if let Some(i) = g.corp.resolving.iter().position(|p| p.uid == uid) {
            let mut p = g.corp.resolving.remove(i);
            p.faceup = false;
            p.runner_seen = false;
            g.rotate(&mut p);
            g.corp.deck.push(p);
            returned = true;
        }
    }
    if returned {
        g.shuffle(Side::Corp);
    }
    Ok(())
}

pub(crate) fn set_aside(g: &mut Game, source: Uid, n: u8, second: bool) -> Result<()> {
    if g.runner_state.aside.is_some() {
        return Err("Already accessing cards");
    }
    let mut cards = Vec::new();
    for mut p in g.corp.deck.drain(..usize::from(n).min(g.corp.deck.len())) {
        p.faceup = true;
        cards.push(p.uid);
        g.corp.resolving.push(p);
    }
    if cards.is_empty() {
        return Ok(());
    }
    g.disclose();
    let first = g.corp.resolving.len() - cards.len();
    g.record_occurrence(crate::Occurrence::SetAside {
        side: Side::Corp,
        ids: g.corp.resolving[first..].iter().map(|p| p.id).collect(),
        batch: true,
    });
    g.runner_state.aside = Some(Access {
        cards,
        second,
        first: None,
        current: None,
        grip: None,
    });

    if g.run.as_ref().is_some_and(|r| !r.access_only.is_empty()) {
        return finish(g);
    }
    g.ask(
        Side::Runner,
        Side::Runner,
        source,
        Effect::Aside(Aside::Pick),
    )
}

pub(crate) fn advance(g: &mut Game, source: Uid, step: Aside) -> Result<()> {
    match step {
        Aside::FromTop(n) => set_aside(g, source, n, true),
        Aside::Resume => {
            if g.runner_state.aside.as_ref().is_some_and(|s| s.second)
                && g.runner.clicks > 0
                && choices(g).next().is_some()
            {
                g.ask(
                    Side::Runner,
                    Side::Runner,
                    source,
                    Effect::Aside(Aside::Pick),
                )
            } else {
                finish(g)
            }
        }
        Aside::Access => {
            let Some(uid) = g.accessed_card() else {
                return Ok(());
            };
            if g.aside_pieces().any(|p| p.uid == uid) {
                g.ask(
                    Side::Runner,
                    Side::Runner,
                    source,
                    Effect::Aside(Aside::Access),
                )
            } else {
                finish_access(g, uid)
            }
        }
        Aside::Finish => finish(g),
        Aside::Grip | Aside::Pick => Err("Missing grip decision"),
    }
}

pub(crate) fn respond(g: &mut Game, source: Uid, step: Aside, a: Action) -> Result<()> {
    match (step, a) {
        (Aside::Pick, Action::Select(uid)) if choices(g).any(|id| id == uid) => {
            let state = g
                .runner_state
                .aside
                .as_mut()
                .ok_or("Missing set-aside cards")?;
            state.current = Some(uid);
            let next = if state.first.is_some() {
                g.spend(Side::Runner, 1)?;
                Aside::Finish
            } else {
                state.first = Some(uid);
                Aside::Resume
            };
            // Resolve the accessed card before quoting the steal or trash.
            g.effects(
                Side::Runner,
                source,
                &[Effect::Aside(Aside::Access), Effect::Aside(next)],
            )?;
            start_access(g, uid)?;
            if g.accessed_card() != Some(uid) {
                return Ok(());
            }
            g.trigger(uid, Event::AccessedOutsideArchives)?;
            crate::runner::agenda_accessed(g, uid)
        }
        (Aside::Pick, Action::Answer(false)) if g.aside_second() => finish(g),
        (Aside::Access, Action::Encounter(choice)) => apply(g, choice),
        (Aside::Grip, Action::Select(uid)) => {
            select(g, uid)?;
            if g.aside_grip().is_some() {
                g.ask(
                    Side::Runner,
                    Side::Runner,
                    source,
                    Effect::Aside(Aside::Grip),
                )?;
            }
            Ok(())
        }
        _ => Err("Invalid set-aside choice"),
    }
}
