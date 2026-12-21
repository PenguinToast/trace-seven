//! First-draw interruption and discard-phase-end draws. Only the Runner
//! receives these choices. The remaining stack order stays in the deal.
use super::{Action, Game, Phase, Side};
use crate::reactions::{self, BeforeDraw, Source, Window, triggers};

type Finish = fn(&mut Game) -> Result<(), &'static str>;

#[derive(Clone, Copy, Debug)]
pub(super) enum Resume {
    Window(Phase),
    Then { phase: Phase, finish: Finish },
    Together(Phase, Finish),
    Untag,
    Gourmand(crate::deal::CardId),
    Raindrops,
    Event,
    Jailbreak,
    Hoshiko,
    Success { credits: i16 },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Selection {
    pub(crate) slot: usize,
    count: usize,
    resume: Resume,
}

impl Selection {
    pub(crate) fn options(self, g: &Game, out: &mut Vec<Action>) {
        for (i, &id) in g.deal.runner.deck.iter().take(self.count + 1).enumerate() {
            out.push(Action {
                kind: "select",
                purpose: Some("discard"),
                id: Some(id),
                deck_position: Some(i + 1),
                ..Action::default()
            });
        }
        out.sort_by_key(crate::menu::search_key);
    }

    pub(crate) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let pos = a
            .deck_position
            .and_then(|n| n.checked_sub(1))
            .ok_or("Missing Class Act selection")?;
        if !reactions::current(g, "beforeDraw")
            || reactions::running_rig(g) != Some(self.slot)
            || pos > self.count
            || g.side != Side::Runner
            || a.kind != "select"
            || a.purpose != Some("discard")
            || g.deal.runner.deck.get(pos).copied() != a.id
            || a.id.is_none()
        {
            return Err("Invalid Class Act selection");
        }
        let id = g.deal.runner.deck.remove(pos);
        g.deal.runner.deck.push(id);
        g.rig.drawing = None;
        reactions::resume(g)?;
        self.resume.complete(g, self.count)
    }
}

impl Resume {
    fn complete(self, g: &mut Game, count: usize) -> Result<(), &'static str> {
        g.side = Side::Runner;
        // Shared draws wait for the first-draw interrupt before either
        // hand changes. Corp exhaustion ends the game before either draw.
        let both = matches!(self, Resume::Together(..));
        let corp_first = g.active == Side::Corp || g.deal.corp.deck.is_empty();
        if both && corp_first && !crate::effects::draw_corp(g, 1) {
            return Ok(());
        }
        g.deal.draw(false, count)?;
        if both && !corp_first && !crate::effects::draw_corp(g, 1) {
            return Ok(());
        }
        match self {
            Resume::Window(window) => g.phase = window,
            Resume::Then { phase, finish } | Resume::Together(phase, finish) => {
                g.phase = phase;
                return finish(g);
            }
            Resume::Gourmand(id) => return crate::run::after_trash(g, id),
            Resume::Raindrops => {
                g.credits[1] += 3;
                crate::run::finish(g);
            }
            Resume::Untag => {
                return g
                    .rig
                    .untag
                    .take()
                    .ok_or("Missing tag removal draw")?
                    .after_draw(g);
            }
            Resume::Event => crate::effects::finish(g),
            Resume::Hoshiko => {
                g.credits[1] = (g.credits[1] - 1).max(0);
                return super::resume_triggers(g);
            }
            Resume::Jailbreak => {
                g.run.as_mut().ok_or("Missing Jailbreak run")?.central += 1;
                return super::resume_triggers(g);
            }
            Resume::Success { credits } => {
                g.credits[1] += credits;
                g.phase = Phase::Trigger;
                return super::resume_triggers(g);
            }
        }
        Ok(())
    }
}

pub(crate) fn damage_draw(g: &mut Game, count: usize) -> Result<Option<Selection>, &'static str> {
    plan(g, count, Resume::Window(Phase::Damage))
}

/// Klevetnik can disable a copy through the next Corp turn. Recompute
/// before turn-start draws, using the current rig slots after any removals.
pub(crate) fn refresh(g: &mut Game) {
    g.deal.class_act = g
        .rig
        .active(g.serial)
        .any(|(_, p)| triggers(p.id).on_before_draw.is_some());
}

/// The Class Act is unique. The same interrupt precedes an ordinary draw
/// and a draw within damage resolution, whose prompt keeps its own phase.
/// Match even with an empty stack: the first draw is spent without a pick.
fn plan(g: &mut Game, count: usize, resume: Resume) -> Result<Option<Selection>, &'static str> {
    if count == 0 || g.deal.runner_drawn || !g.deal.class_act {
        return Ok(None);
    }
    let phase = if matches!(resume, Resume::Window(Phase::Damage)) {
        Phase::Damage
    } else {
        Phase::RigChoice
    };
    let mut w = Window::nested(g, "beforeDraw", phase, |g| {
        g.deal.runner_drawn = true;
        Ok(())
    });
    let mut found = false;
    for (i, p) in g.rig.active(g.serial) {
        let Some(rule) = triggers(p.id).on_before_draw else {
            continue;
        };
        if found {
            return Err("Multiple first-draw listeners");
        }
        found = true;
        match rule {
            BeforeDraw::ClassAct => w.push(Source::rig(g, i)?, "beforeDraw", |g, _| {
                if g.deal.runner.deck.is_empty() {
                    return reactions::resume(g);
                }
                Ok(())
            }),
        }
    }
    if !found {
        return Err("Missing Class Act source");
    }
    w.start(g)?;
    if !reactions::current(g, "beforeDraw") {
        return Ok(None);
    }
    let slot = reactions::running_rig(g).ok_or("Missing first-draw selection")?;
    Ok(Some(Selection {
        slot,
        count,
        resume,
    }))
}

pub(super) fn interrupt(g: &mut Game, count: usize, resume: Resume) -> Result<bool, &'static str> {
    if let Some(selection) = plan(g, count, resume)? {
        g.rig.drawing = Some(selection);
        return Ok(true);
    }
    Ok(false)
}

/// Resolve the same continuation on the immediate and interrupted paths.
/// A selection owns the return until the Runner puts one card back.
pub(crate) fn then(
    g: &mut Game,
    count: usize,
    phase: Phase,
    finish: Finish,
) -> Result<(), &'static str> {
    start(g, count, Resume::Then { phase, finish })
}

pub(crate) fn together(g: &mut Game, phase: Phase, finish: Finish) -> Result<(), &'static str> {
    start(g, 1, Resume::Together(phase, finish))
}

fn start(g: &mut Game, count: usize, resume: Resume) -> Result<(), &'static str> {
    if interrupt(g, count, resume)? {
        return Ok(());
    }
    resume.complete(g, count)
}

/// Return to the saved initiation window only after the first draw
/// completes. Its interrupt frame then runs any remaining listeners.
pub(super) fn run_start(g: &mut Game) -> Result<(), &'static str> {
    start(g, 1, Resume::Window(Phase::Initiation))
}

pub(crate) fn gourmand(g: &mut Game, id: crate::deal::CardId) -> Result<bool, &'static str> {
    interrupt(g, 1, Resume::Gourmand(id))
}

pub(super) fn run_phase(g: &Game, selection: Selection) -> &'static str {
    match selection.resume {
        Resume::Then {
            phase: Phase::Effect,
            ..
        } => crate::effects::run_phase(g),
        Resume::Then {
            phase: Phase::SelectAccess | Phase::AccessChoice,
            ..
        } => "breach",
        Resume::Window(phase) | Resume::Then { phase, .. } | Resume::Together(phase, _) => {
            phase.name()
        }
        Resume::Gourmand(_) => "breach",
        _ => "success",
    }
}

fn finish_vic(g: &mut Game) -> Result<(), &'static str> {
    if g.tags > 0 {
        g.tags -= 1;
        return super::untag::resolve(g, super::untag::Resume::Window(Phase::Response));
    }
    g.phase = Phase::Response;
    Ok(())
}

pub(crate) fn vic(g: &mut Game) -> Result<(), &'static str> {
    then(g, 1, Phase::Response, finish_vic)
}

pub(crate) fn bahia_draw(g: &mut Game) -> Result<(), &'static str> {
    then(g, 2, Phase::Effect, crate::effects::after_run_mode)
}

pub(super) fn success(g: &mut Game, count: usize, credits: i16) -> Result<(), &'static str> {
    if !interrupt(g, count, Resume::Success { credits })? {
        g.deal.draw(false, count)?;
        g.credits[1] += credits;
    }
    Ok(())
}

pub(crate) fn hoshiko(g: &mut Game) -> Result<(), &'static str> {
    if !interrupt(g, 1, Resume::Hoshiko)? {
        g.deal.draw(false, 1)?;
        g.credits[1] = (g.credits[1] - 1).max(0);
    }
    Ok(())
}

pub(crate) fn draw_success(g: &mut Game, count: usize) -> Result<(), &'static str> {
    success(g, count, 0)?;
    if g.rig.drawing.is_some() {
        return Ok(());
    }
    super::resume_triggers(g)
}

pub(crate) fn draw(g: &mut Game, count: usize, end: bool) -> Result<(), &'static str> {
    if end {
        return then(g, count, Phase::Trigger, crate::reactions::resume);
    }
    then(g, count, Phase::Response, |_| Ok(()))
}

/// Class Act also joins the opposing player's turn-end window if it was
/// installed during that turn. All other Runner listeners require our turn.
pub(crate) fn turn_end(g: &mut Game, w: &mut crate::reactions::Window) -> Result<(), &'static str> {
    use crate::reactions::{Source, TurnEnd::*, triggers};
    let own = g.active == Side::Runner;
    if own
        && !crate::identity::text(g, Side::Runner).is_empty()
        && let Some(rule) = triggers(g.identities[1]).on_turn_end
    {
        match rule {
            Lat | Hoshiko => w.push(Source::identity(g, Side::Runner), "turnEnd", resolve_end),
            _ => return Err("Unknown Runner turn-end identity"),
        }
    }
    for (i, p) in g.rig.active(g.serial) {
        let Some(rule) = triggers(p.id).on_turn_end else {
            continue;
        };
        let eligible = match rule {
            ClassAct => p.installed == g.serial,
            Bling | Supercorridor => own,
            Amanuensis => own && g.tags > 0,
            Jeitinho => own && g.rig.all_centrals(),
            Fencer | Maemi | Poemu | Taka => own && p.credit >= 3,
            _ => return Err("Unknown Runner end-of-turn condition"),
        };
        if eligible {
            w.push(Source::rig(g, i)?, "turnEnd", resolve_end);
        }
    }
    Ok(())
}

// Match at the boundary, then consult live balances and hand sizes only
// when resolving. A prior Class Act or Companion can change either one.
fn resolve_end(g: &mut Game, a: Action) -> Result<(), &'static str> {
    use crate::reactions::{TurnEnd::*, triggers};
    let rule = triggers(a.id.ok_or("Missing Runner turn-end source")?)
        .on_turn_end
        .ok_or("Missing Runner turn-end listener")?;
    let slot = || a.rig.ok_or("Missing installed turn-end source");
    match rule {
        Lat => {
            if g.deal.runner.hand.len() == g.deal.corp.hand.len() {
                g.phase = Phase::Identity;
            }
        }
        Hoshiko => crate::identity::hoshiko(g),
        ClassAct => return draw(g, 4, true),
        Bling => return super::trash::bling(g),
        Amanuensis => *g.rig.pieces[slot()?].power.get_or_insert(0) += 1,
        Supercorridor => {
            if g.credits[0] == g.credits[1] {
                g.rig.resource_choice = Some(slot()?);
                g.phase = Phase::RigChoice;
            }
        }
        Jeitinho => super::upkeep::trigger(g, slot()?)?,
        Fencer | Maemi | Poemu | Taka => super::companions::trigger(g, slot()?),
        _ => return Err("Unknown Runner turn-end effect"),
    }
    if g.phase == Phase::Trigger {
        crate::reactions::resume(g)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    #[test]
    fn class_act_consumes_first_draw_even_with_an_empty_stack() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        crate::rig::place(&mut g, id("the_class_act").unwrap(), 0, None).unwrap();
        g.deal.runner.deck.clear();
        #[cfg(feature = "listener-audit")]
        {
            g.listener_tape = Some(Vec::new());
        }
        draw(&mut g, 0, false).unwrap();
        assert!(!g.deal.runner_drawn);
        draw(&mut g, 1, false).unwrap();
        assert!(g.deal.runner_drawn);
        assert!(!reactions::resolving(&g, "beforeDraw"));
        assert!(g.rig.drawing.is_none());
        let card = id("sure_gamble").unwrap();
        g.deal.runner.deck.push(card);
        draw(&mut g, 1, false).unwrap();
        assert_eq!(g.deal.runner.hand, [card]);
        #[cfg(feature = "listener-audit")]
        assert_eq!(
            g.listener_tape.unwrap(),
            [
                "match",
                "beforeDraw:the_class_act",
                "fire:beforeDraw:the_class_act"
            ]
        );
    }
}
