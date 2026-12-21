//! Installed self-trash and events entering the heap outside damage or
//! grip costs. The latter already have a shared receipt window.
use super::{Action, Game, Kind, Phase, RUNNER, Side, card, draw};
use crate::game::TriggerSubject;
use crate::reactions::{self, Source, Trash, Window, resume, triggers};

// The low-level removal primitives also run inside non-yielding callers.
// Capture the physical console until the enclosing removal batch completes.
#[derive(Debug, Clone)]
pub(super) enum Deferred {
    Draw(Source),
    Failed(&'static str),
}

fn hiram(g: &Game, w: &mut Window, slot: usize) {
    if triggers(g.identities[RUNNER]).on_trash == Some(Trash::Hiram)
        && let Some(source) = Source::active_identity(g, Side::Runner)
    {
        // The look itself is private and does not move the top card.
        w.push_for(source, "trash", Some(TriggerSubject::Heap(slot)), |g, _| {
            resume(g)
        });
    }
}

pub(super) fn hardware(g: &mut Game, slot: usize) {
    // A single self-trash cost settles the private look before paying the
    // next instruction. Its hosted descendants were trashed by the game.
    let mut w = Window::nested(g, "trash", Phase::Trigger, |_| Ok(()));
    hiram(g, &mut w, slot);
    if !w.is_empty()
        && let Err(reason) = w.start(g)
    {
        g.rig.pending_trash = Some(Deferred::Failed(reason));
    }
}

// Bling itself, unlike uninstalling a host, directs the Runner to trash
// the held cards. Keep the other turn-end listeners suspended as one batch.
pub(super) fn bling(g: &mut Game) -> Result<(), &'static str> {
    let mut w = Window::nested(g, "trash", Phase::Trigger, resume);
    for id in std::mem::take(&mut g.rig.bling) {
        let slot = g.discard[RUNNER].len();
        g.discard[RUNNER].push(id);
        match card(id).kind {
            Kind::Hardware => hiram(g, &mut w, slot),
            Kind::Event => {
                // This console and Aniccam cannot coexist in play.
                g.rig.first_event_trash = Some(g.serial);
            }
            _ => {}
        }
    }
    w.start(g)
}

pub(crate) fn event_trashed(g: &mut Game) {
    if g.rig.first_event_trash.replace(g.serial) != Some(g.serial) {
        let console = g
            .rig
            .active(g.serial)
            .find(|(_, p)| triggers(p.id).on_trash == Some(Trash::Aniccam))
            .map(|(i, _)| Source::rig(g, i));
        if let Some(source) = console
            && g.rig.pending_trash.is_none()
        {
            g.rig.pending_trash = Some(match source {
                Ok(source) => Deferred::Draw(source),
                Err(reason) => Deferred::Failed(reason),
            });
        }
    }
}

fn take_draw(g: &mut Game) -> Result<Option<Source>, &'static str> {
    match g.rig.pending_trash.take() {
        Some(Deferred::Failed(reason)) => Err(reason),
        Some(Deferred::Draw(source)) if g.winner.is_none() => Ok(Some(source)),
        _ => Ok(None),
    }
}

// Removing a host can send an event to the heap, even when the host itself
// returns to hand. Match before checking MU and finish the trash window
// before any remaining cost, parent instruction or install listeners.
pub(super) fn after_removals(
    g: &mut Game,
    then: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if g.rig.pending_trash.is_none() {
        return super::effect_memory(g, then);
    }
    resolve_removals(g, Window::nested(g, "trash", Phase::Trigger, then))
}

// A held event leaves play in its host's trash batch. Its listener and
// the direct target's listeners share one active-player-first window.
pub(crate) fn resolve_removals(g: &mut Game, mut w: Window) -> Result<(), &'static str> {
    if let Some(source) = take_draw(g)? {
        w.push(source, "trash", aniccam);
    }
    if g.rig.memory() > g.rig.max_memory() {
        w.wait_for_removals(g)?;
        super::effect_memory(g, reactions::trash_removals_done)
    } else {
        w.start(g)
    }
}

pub(crate) fn settle_trash(g: &mut Game) -> Result<(), &'static str> {
    let Some(source) = take_draw(g)? else {
        return Ok(());
    };
    let mut w = Window::nested(g, "trash", g.phase, |_| Ok(()));
    if g.phase == Phase::Response && g.side == Side::Runner {
        w.push(source, "trash", aniccam);
    } else {
        // Non-response callers still reject a Class Act interruption rather
        // than displacing an unrelated pending instruction.
        w.push(source, "trash", |g, _| {
            g.deal.draw(false, 1)?;
            resume(g)
        });
    }
    w.start(g)
}

fn aniccam(g: &mut Game, _: Action) -> Result<(), &'static str> {
    draw::then(g, 1, g.phase, resume)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game, reactions, rig};

    #[test]
    fn resolved_event_lets_aniccam_draw_through_class_act_once() {
        let mut g = test_game(Side::Runner, &["sure_gamble"], 4, 5);
        for name in ["aniccam", "the_class_act"] {
            rig::place(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        g.deal.runner.deck = vec![id("gachapon").unwrap(), id("overclock").unwrap()];
        let mut menu = Vec::new();
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        assert!(reactions::resolving(&g, "trash"));
        assert!(reactions::resolving(&g, "beforeDraw"));
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.deck_position == Some(1)).unwrap())
            .unwrap();
        assert!(!reactions::resolving(&g, "trash"));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.runner.hand, [id("overclock").unwrap()]);
        assert_eq!(g.deal.runner.deck, [id("gachapon").unwrap()]);
        assert_eq!(g.discard[RUNNER], [id("sure_gamble").unwrap()]);
    }

    #[test]
    fn bling_trashes_its_held_hardware_together_before_finishing_turn_end() {
        let mut g = test_game(Side::Runner, &[], 0, 5);
        rig::place(&mut g, id("bling").unwrap(), 0, None).unwrap();
        g.identities[RUNNER] = id("hiram_0mission_svensson_shadow_of_the_past").unwrap();
        g.rig.bling = ["flip_switch", "sure_gamble", "gachapon"]
            .map(|n| id(n).unwrap())
            .to_vec();
        let held = g.rig.bling.clone();
        g.phase = Phase::End;
        rig::test_turn_end(&mut g).unwrap();
        assert_eq!(g.discard[RUNNER], held);
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        for (a, index) in menu.into_iter().zip([0, 2]) {
            assert_eq!(a.trigger, Some("trash"));
            assert_eq!(a.trigger_subject, Some(TriggerSubject::Heap(index)));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.active, Side::Corp);
            assert!(!reactions::resolving(&branch, "turnEnd"));
        }
    }

    #[cfg(feature = "listener-audit")]
    #[test]
    fn hiram_only_sees_hardware_trashed_by_runner_with_active_text() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        rig::place(&mut g, id("flip_switch").unwrap(), 0, None).unwrap();
        g.identities[RUNNER] = id("hiram_0mission_svensson_shadow_of_the_past").unwrap();
        g.listener_tape = Some(Vec::new());
        for removal in [rig::forced_trash, rig::lose_to_corp] {
            let mut branch = g.clone();
            removal(&mut branch, 0);
            assert!(branch.listener_tape.unwrap().is_empty());
        }
        let mut blank = g.clone();
        blank.resolving = Some(id("direct_access").unwrap());
        rig::trash_source(&mut blank, 0);
        assert!(blank.listener_tape.unwrap().is_empty());
        let deck = g.deal.corp.deck.clone();
        rig::trash_source(&mut g, 0);
        assert_eq!(g.deal.corp.deck, deck);
        assert_eq!((g.phase, g.side), (Phase::Action, Side::Runner));
        assert_eq!(
            g.listener_tape.unwrap(),
            [
                "match",
                "trash:hiram_0mission_svensson_shadow_of_the_past",
                "fire:trash:hiram_0mission_svensson_shadow_of_the_past",
            ]
        );
    }
}
