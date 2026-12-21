//! Runner installs share one matched reaction window, regardless of the
//! card or action paying for the install. Match before forced removals.
//! Each entering copy owns its counters and exact continuation.
use super::*;
use crate::reactions::{self, Install, InstallZone, Source, Window, on_install, triggers};

type Result<T = ()> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Debug)]
enum Parent {
    Action,
    Event(CardId),
    Offer(offers::Offer, Option<tags::Pending>),
    Paid(Phase),
    Success,
    Muse(RigTarget),
    #[cfg(test)]
    Fixture(Phase, Side),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    target: RigTarget,
    muse: bool,
    intrinsic: bool,
    virus: Option<u16>,
    power: Option<u16>,
    credit: i16,
    parent: Parent,
    pub(super) phase: &'static str,
}

// A hosted Hush is visible before it starts suppressing its host.
pub(super) fn pending(g: &Game, slot: usize) -> bool {
    let Some(piece) = g.rig.pieces.get(slot) else {
        return false;
    };
    g.rig
        .installs
        .iter()
        .any(|frame| frame.intrinsic && frame.target == piece.target())
}

fn frame(g: &Game) -> Result<Frame> {
    g.rig
        .installs
        .last()
        .copied()
        .ok_or("Missing Runner install continuation")
}

pub(super) fn target(g: &Game) -> Result<Option<usize>> {
    Ok(frame(g)?.target.slot(g))
}

fn parent(g: &mut Game, request: InstallRequest) -> Result<Parent> {
    match request {
        InstallRequest::Click(_) => return Ok(Parent::Action),
        InstallRequest::Event(id) => return Ok(Parent::Event(id)),
        InstallRequest::Success => {
            if !reactions::current(g, "success") {
                return Err("Missing successful run install window");
            }
            return Ok(Parent::Success);
        }
        InstallRequest::Ability => {}
    }
    if let Some(offer) = g.rig.offer.take() {
        let tag = if offer.connection() {
            Some(g.rig.tag.take().ok_or("Missing connection install")?)
        } else {
            None
        };
        return Ok(Parent::Offer(offer, tag));
    }
    if let Some(outer) = g.rig.installs.last() {
        // A Trojan found by Muse may trash Muse for memory. The selected
        // ability still completes even when its original copy has left play.
        if !outer.muse {
            return Err("Unsupported nested install source");
        }
        return Ok(Parent::Muse(outer.target));
    }
    if let Some(phase) = g.rig.nested.resume() {
        return Ok(Parent::Paid(phase));
    }
    Err("Missing Runner install ability")
}

pub(super) fn paid(g: &mut Game, id: CardId, paid: i16, request: InstallRequest) -> Result {
    let topan = offers::via_topan(g);
    // Keep the public timing of the install prompt. Its caller may have
    // removed the ice during a rez or a tag before handing off priority.
    let mut phase = match &g.run {
        Some(run) if matches!(g.phase, Phase::RigChoice | Phase::Program) => {
            crate::run::run_phase(g, run)
        }
        _ => choice_phase(g),
    };
    let parent = parent(g, request)?;
    if matches!(parent, Parent::Event(_) | Parent::Success) && g.run.is_some() {
        phase = "success";
    }
    collect(g, id, paid, topan, phase, parent)
}

#[cfg(test)]
pub(super) fn fixture(g: &mut Game, id: CardId, paid: i16) -> Result {
    collect(
        g,
        id,
        paid,
        false,
        choice_phase(g),
        Parent::Fixture(g.phase, g.side),
    )
}

fn collect(
    g: &mut Game,
    id: CardId,
    paid: i16,
    topan: bool,
    phase: &'static str,
    parent: Parent,
) -> Result {
    // Record the occurrence even if the listener isn't in play yet.
    let c = card(id);
    let program = c.kind == Kind::Program;
    let hardware = c.kind == Kind::Hardware;
    let virus = program && programs::matches(id, "virus");
    let first_program = program && g.rig.first_program.replace(g.serial) != Some(g.serial);
    let first_hardware = hardware && g.rig.first_hardware.replace(g.serial) != Some(g.serial);
    let first_virus = virus && g.rig.first_virus.replace(g.serial) != Some(g.serial);
    let first_companion =
        programs::matches(id, "companion") && g.rig.companion.replace(g.serial) != Some(g.serial);

    let slot = g.rig.pieces.len() - 1;
    let target = g.rig.pieces[slot].target();
    let intrinsic = triggers(id).install;
    let entering = &mut g.rig.pieces[slot];
    // Recurring credits are already on the card at placement. Other
    // counters only arrive when this specific printed ability resolves.
    let frame = Frame {
        target,
        muse: c.id == "muse",
        intrinsic,
        virus: entering.virus.take(),
        power: entering.power.take(),
        credit: if !intrinsic || credits::recurring(&c.id).is_some() {
            0
        } else {
            std::mem::take(&mut entering.credit)
        },
        parent,
        phase,
    };
    if !intrinsic && (frame.power.is_some() || frame.virus.is_some() || frame.credit != 0) {
        return Err("Missing printed counter trigger");
    }
    let mut w = Window::new("install", Phase::Trigger, finish);
    if intrinsic {
        w.push(Source::rig(g, slot)?, "install", printed);
    }
    let az = az_applies(g, id);
    let identity_name = crate::identity::text(g, Side::Runner);
    if identity_name.is_empty() && az {
        // First opportunity passes while blank, even though the discount did not apply.
        g.rig.az_discount = Some(g.serial);
    } else if !identity_name.is_empty()
        && let Some(listener) =
            on_install(g.identities[RUNNER], InstallZone::Identity, Side::Runner)
    {
        let matches = match listener {
            Install::Az => az,
            Install::Hiram => hardware,
            Install::Topan => topan,
            _ => return Err("Unsupported Runner install identity"),
        };
        if matches {
            w.push(Source::identity(g, Side::Runner), "install", identity);
        }
    }
    for (i, source) in g.rig.active(g.serial) {
        let Some(rule) = on_install(source.id, InstallZone::Rig, Side::Runner) else {
            continue;
        };
        let matches = match rule {
            Install::Keiko => first_companion,
            Install::Talut => programs::matches(id, "icebreaker") && !programs::matches(id, "ai"),
            Install::LilyPad => first_program,
            Install::Masterwork => first_hardware,
            Install::Bling => paid == 0 && !g.deal.runner.deck.is_empty(),
            Install::Testing => program || hardware,
            Install::Cookbook => virus,
            Install::Avgustina | Install::Nihilist => first_virus,
            _ => return Err("Unsupported Runner install listener"),
        };
        if matches {
            w.push(Source::rig(g, i)?, "install", listener);
        }
    }
    if let Some((event, heap)) = g.delayed.groove.filter(|_| c.cost.unwrap_or(0) > 0) {
        if on_install(event, InstallZone::DelayedHeap, Side::Runner) != Some(Install::Groove) {
            return Err("Unsupported delayed Runner install listener");
        }
        let slot = heap
            .filter(|&i| g.discard[RUNNER].get(i) == Some(&event))
            .ok_or("Unsupported In the Groove after heap removal")?;
        w.push(
            Source::delayed_heap(event, Some(slot)),
            "install",
            challenge::groove,
        );
    }
    g.rig.installs.push(frame);
    // CR 10.3.1a / 9.2.4e. Both consoles can match, but the replaced
    // instance must be gone before the first order menu. Use the same
    // suspended window for a subsequent memory check.
    let console = hardware && programs::matches(id, "console");
    let conflict = g.rig.pieces[..slot].iter().position(|old| {
        (c.unique && old.id == id) || (console && programs::matches(old.id, "console"))
    });
    if let Some(i) = conflict {
        w.wait_for_removals(g)?;
        forced_trash(g, i);
        return trash::after_removals(g, reactions::removals_done);
    }
    w.start(g)
}

fn identity(g: &mut Game, a: Action) -> Result {
    let id = a.id.ok_or("Missing installing identity")?;
    match on_install(id, InstallZone::Identity, Side::Runner) {
        Some(Install::Az) => g.rig.az_discount = Some(g.serial),
        Some(Install::Topan) => crate::encounter::reactions::install_damage(g, 1, false, "action")?,
        // A private look adds no public observation.
        Some(Install::Hiram) => {}
        _ => return Err("Unknown installing identity"),
    }
    if g.phase == Phase::Trigger {
        resume(g)
    } else {
        Ok(())
    }
}

fn printed(g: &mut Game, a: Action) -> Result {
    let i = a.rig.ok_or("Missing entering card")?;
    let saved = frame(g)?;
    if !saved.intrinsic || saved.target.slot(g) != Some(i) {
        return Err("Stale Runner install trigger");
    }
    g.rig.installs.last_mut().unwrap().intrinsic = false;
    // A listener may already have added counters to this card, e.g. Cookbook.
    if let Some(n) = saved.virus {
        hosts::add_virus(g, i, n);
    }
    let p = &mut g.rig.pieces[i];
    let id = p.id;
    if let Some(n) = saved.power {
        *p.power.get_or_insert(0) += n;
    }
    p.credit += saved.credit;
    if let Some((amount, core)) = equipment::install_damage(id) {
        crate::encounter::reactions::install_damage(g, amount, core, saved.phase)?;
    } else {
        match card(id).id.as_str() {
            "hush" => hosts::hush(g, i)?,
            "living_mural" => {
                if g.points.iter().any(|&n| n >= 4) {
                    p.used = Some(g.serial);
                }
            }
            "muse" => nested::muse(g, i),
            "read_write_share" => nested::share(g, i, false),
            "asmund_pudlat" => upkeep::search(g, i, None),
            "boomerang" => nested::mark_ice(g, i),
            "gamedragon_pro" => nested::dragon(g, i, false),
            "borrowed_goods" => {
                if g.tags == 0 && crate::identity::take_tag(g)? {
                    return Ok(());
                }
            }
            "valentina_ferreira_carvalho" => {
                if valentina_live(g) {
                    g.rig.tag = Some(tags::Pending::Valentina(i));
                    g.phase = Phase::RigChoice;
                }
            }
            "debbie_downtown_moreira" => {}
            _ if saved.virus.is_some() || saved.power.is_some() || saved.credit != 0 => {}
            _ => return Err("Unsupported printed Runner install trigger"),
        }
    }
    if g.phase == Phase::Trigger {
        resume(g)
    } else {
        Ok(())
    }
}

/// A Class Act choice interrupts this install, before any pending outer trigger.
pub(super) fn draw(g: &mut Game) -> Result<bool> {
    if draw::interrupt(g, 1, draw::Resume::Success { credits: 0 })? {
        return Ok(true);
    }
    g.deal.draw(false, 1)?;
    Ok(false)
}

fn listener(g: &mut Game, a: Action) -> Result {
    let i = a.rig.ok_or("Missing install listener")?;
    let p = &mut g.rig.pieces[i];
    match on_install(p.id, InstallZone::Rig, Side::Runner) {
        Some(Install::Keiko) => g.credits[RUNNER] += 1,
        Some(Install::Talut) => {
            if let Some(slot) = target(g)? {
                g.rig.pieces[slot].install_strength += 2;
            }
        }
        Some(Install::LilyPad) => nested::lilypad(g, i),
        Some(Install::Masterwork) => {
            draw(g)?;
        }
        Some(Install::Bling) => {
            if !g.deal.runner.deck.is_empty() {
                nested::bling(g, i);
            }
        }
        Some(Install::Testing) => add_power(g, i)?,
        Some(Install::Cookbook) => {
            if target(g)?.is_some() {
                challenge::cookbook(g, i);
            }
        }
        Some(Install::Avgustina) => return challenge::Sabotage::Avgustina.begin(g),
        Some(Install::Nihilist) => *p.virus.get_or_insert(0) += 2,
        _ => return Err("Unknown install listener"),
    }
    if g.phase == Phase::Trigger {
        resume(g)
    } else {
        Ok(())
    }
}

pub(super) fn resume(g: &mut Game) -> Result {
    if !reactions::current(g, "install") || g.rig.installs.is_empty() {
        return Err("Missing Runner install window");
    }
    g.phase = Phase::Trigger;
    g.side = Side::Runner;
    reactions::resume(g)
}

fn finish(g: &mut Game) -> Result {
    let finished = g.rig.installs.pop().ok_or("Missing Runner install frame")?;
    g.phase = Phase::Response;
    g.side = Side::Runner;
    match finished.parent {
        Parent::Action => {}
        #[cfg(test)]
        Parent::Fixture(phase, side) => {
            g.phase = phase;
            g.side = side;
        }
        Parent::Event(id) => {
            if g.resolving != Some(id) {
                return Err("Stale event after Runner install");
            }
            if event_install(g) {
                return crate::effects::after_run_mode(g);
            }
            // Only this frame's own event receives the installation, after
            // all of its nested installs and memory checks have finished.
            if matches!(card(id).id.as_str(), "rigging_up" | "beta_build") {
                g.effect.installed = Some(finished.target);
            }
            finish_event(g)?;
        }
        Parent::Offer(offer, tag) => {
            if g.rig.offer.is_some() || g.rig.tag.is_some() {
                return Err("Unresolved install child");
            }
            g.rig.tag = tag;
            return offer.complete(g, Some(finished.target));
        }
        Parent::Paid(phase) => {
            if g.rig.nested.resume() != Some(phase) || !nested::after_install(g)? {
                return Err("Missing paid install continuation");
            }
        }
        Parent::Success => return breach_tools::resume(g),
        Parent::Muse(source) => {
            if frame(g)?.target != source {
                return Err("Stale Muse install");
            }
            return resume(g);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn menu(g: &Game) -> Vec<Action> {
        let mut out = vec![];
        g.actions(&mut out);
        out
    }
    fn pick(g: &mut Game, f: impl Fn(&Action) -> bool) {
        let actions = menu(g);
        let a = actions
            .iter()
            .find(|a| f(a))
            .unwrap_or_else(|| panic!("{:?} {actions:?}", g.phase));
        g.apply(*a).unwrap();
    }
    fn play(g: &mut Game) {
        pick(g, |a| a.kind == "play" && a.hand == Some(0));
    }

    #[test]
    fn groove_can_be_interrupted_by_the_copy_just_installed() {
        let mut g = test_game(Side::Runner, &["in_the_groove", "the_class_act"], 4, 5);
        let top = id("sure_gamble").unwrap();
        let bottom = id("cleaver").unwrap();
        g.deal.runner.deck = vec![top, bottom];
        play(&mut g);
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        play(&mut g);
        assert_eq!(focus_id(&g), id("in_the_groove").ok());
        pick(&mut g, |a| a.mode == Some("draw-1-card"));
        assert_eq!(focus_id(&g), id("the_class_act").ok());
        assert!(g.deal.runner.hand.is_empty());
        assert!(reactions::resolving(&g, "install"));
        pick(&mut g, |a| a.deck_position == Some(2));
        assert_eq!(g.deal.runner.hand, [top]);
        assert_eq!(g.deal.runner.deck, [bottom]);
        assert_eq!(g.phase, Phase::Response);
        assert!(g.rig.installs.is_empty());
        assert!(!reactions::resolving(&g, "install"));
    }

    #[test]
    fn delayed_install_modes_return_to_the_event_after_both_listeners() {
        let mut g = test_game(
            Side::Runner,
            &["in_the_groove", "rigging_up", "propeller"],
            4,
            15,
        );
        let event = id("in_the_groove").unwrap();
        g.discard[RUNNER].push(event);
        play(&mut g);
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        // A later copy of the same event is not the active listener.
        g.discard[RUNNER].push(event);
        remove_heap(&mut g, 0);
        play(&mut g);
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(menu(&g).len(), 2);
        for printed_first in [true, false] {
            let mut b = g.clone();
            pick(&mut b, |a| a.rig.is_some() == printed_first);
            assert_eq!(b.phase, Phase::RigChoice);
            assert_eq!(focus_id(&b), id("in_the_groove").ok());
            assert_eq!(
                focus_source(&b),
                Some(crate::tensor::focus::Source::Heap(0))
            );
            let mut moved = b.clone();
            remove_heap(&mut moved, 0);
            assert_eq!(focus_source(&moved), None);
            assert_eq!(b.resolving, id("rigging_up").ok());
            assert_eq!(b.rig.pieces[0].power, printed_first.then_some(4));
            let pool = b.credits[RUNNER];
            let hand = b.deal.runner.hand.len();
            let modes = menu(&b);
            assert_eq!(
                modes.iter().map(|a| a.mode).collect::<Vec<_>>(),
                [Some("gain-1-credit"), Some("draw-1-card")]
            );
            b.apply(modes[usize::from(printed_first)]).unwrap();
            assert_eq!(b.credits[RUNNER], pool + i16::from(!printed_first));
            assert_eq!(b.deal.runner.hand.len(), hand + usize::from(printed_first));
            assert!(b.rig.installs.is_empty());
            assert_eq!(b.phase, Phase::Effect);
            assert_eq!(b.rig.pieces[0].power, Some(4));
            pick(&mut b, |a| a.answer == Some(true));
            assert_eq!((b.phase, b.resolving), (Phase::Response, None));
            assert_eq!(b.rig.pieces[0].power, Some(5));
        }
    }

    #[test]
    fn blanking_an_installation_invalidates_its_listener_but_preserves_it_as_a_target() {
        let mut g = test_game(Side::Runner, &[], 4, 15);
        let daily = id("daily_casts").unwrap();
        place(&mut g, daily, 8, None).unwrap();
        place(&mut g, daily, 8, None).unwrap();
        let source = Source::rig(&g, 1).unwrap();
        let target = g.rig.pieces[1].target();
        assert_eq!(source.resolve(&g).unwrap().rig, Some(1));
        mute(&mut g, 1).unwrap();
        trash_source(&mut g, 0);
        assert!(source.resolve(&g).is_none());
        assert_eq!(target.slot(&g), Some(0));
        trash_source(&mut g, 0);
        place(&mut g, daily, 8, None).unwrap();
        assert!(source.resolve(&g).is_none());
        assert!(target.slot(&g).is_none());
    }

    #[test]
    fn replacing_a_loaded_host_resolves_trash_before_install_and_server_choice() {
        let mut g = test_game(Side::Runner, &["window_of_opportunity", "aniccam"], 4, 8);
        for name in ["bling", "the_class_act", "environmental_testing"] {
            place(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        let held = id("sure_gamble").unwrap();
        g.rig.bling.push(held);
        let top = id("bravado").unwrap();
        let next = id("no_free_lunch").unwrap();
        g.deal.runner.deck = vec![top, next];
        play(&mut g);
        pick(&mut g, |a| a.id == id("aniccam").ok());

        assert!(reactions::resolving(&g, "install"));
        assert!(reactions::resolving(&g, "trash"));
        assert!(reactions::current(&g, "beforeDraw"));
        assert_eq!(focus_id(&g), id("the_class_act").ok());
        assert!(g.deal.runner.hand.is_empty());
        assert!(g.discard[RUNNER].contains(&held));
        assert_eq!(g.rig.pieces[1].power, None);
        assert_eq!(menu(&g).len(), 2);
        for (position, drawn, kept) in [(1, next, top), (2, top, next)] {
            let mut b = g.clone();
            pick(&mut b, |a| a.deck_position == Some(position));
            assert_eq!(b.deal.runner.hand, [drawn]);
            assert_eq!(b.deal.runner.deck, [kept]);
            assert_eq!(b.rig.pieces[1].power, Some(1));
            assert!(b.rig.installs.is_empty());
            assert!(!reactions::resolving(&b, "trash"));
            assert_eq!(b.resolving, id("window_of_opportunity").ok());
            pick(&mut b, |a| a.mode == Some("hq"));
            assert_eq!(b.phase, Phase::Initiation);
        }
    }

    #[test]
    fn matching_two_consoles_only_draws_from_the_surviving_installation() {
        let mut g = test_game(Side::Runner, &["masterwork_v37"], 4, 15);
        let console = id("masterwork_v37").unwrap();
        place(&mut g, console, 0, None).unwrap();
        let old = g.rig.pieces[0].instance;
        g.serial += 2;
        #[cfg(feature = "listener-audit")]
        {
            g.listener_tape = Some(Vec::new());
        }
        let n = g.deal.runner.deck.len();
        play(&mut g);
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_ne!(g.rig.pieces[0].instance, old);
        assert_eq!(g.deal.runner.deck.len(), n - 1);
        assert_eq!(g.discard[RUNNER], [console]);
        assert!(g.rig.trashed_own.is_none());
        #[cfg(feature = "listener-audit")]
        assert_eq!(
            g.listener_tape.unwrap(),
            [
                "match",
                "install:masterwork_v37",
                "install:masterwork_v37",
                "fire:install:masterwork_v37"
            ]
        );
    }

    #[test]
    fn replacing_a_console_during_discard_frees_memory_before_install_triggers() {
        let mut g = test_game(Side::Runner, &["madani"], 0, 8);
        g.identities[RUNNER] = id("magdalene_keino_chemutai_cryptarchitect").unwrap();
        g.deal.runner.hand.extend([id("sure_gamble").unwrap(); 6]);
        for name in [
            "supercorridor",
            "stargate",
            "leech",
            "stargate",
            "leech",
            "environmental_testing",
        ] {
            place(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (6, 6));
        pick(&mut g, |a| a.kind == "end-turn");
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.id == id("madani").ok());
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (6, 4));
        assert_eq!(g.discard[RUNNER], [id("supercorridor").unwrap()]);
        assert_eq!(g.rig.pieces[4].power, None);
        assert_eq!(menu(&g).len(), 4);
        assert!(menu(&g).iter().all(|a| a.purpose == Some("trash")));
        assert!(!reactions::ordering(&g));
        assert!(reactions::resume(&mut g).is_err());

        for two in [true, false] {
            let mut b = g.clone();
            if two {
                pick(&mut b, |a| a.rig == Some(1));
                assert_eq!(menu(&b).len(), 1);
                assert_eq!(b.discard[RUNNER].len(), 1);
                assert_eq!(b.rig.pieces[4].power, None);
                pick(&mut b, |a| a.rig == Some(3));
            } else {
                pick(&mut b, |a| a.rig == Some(0));
            }
            // The matched Testing moved to a different slot, and must
            // fire once before returning to the identity's end window.
            let testing = &b.rig.pieces[b.rig.pieces.len() - 2];
            assert_eq!(
                (testing.id, testing.power),
                (id("environmental_testing").unwrap(), Some(1))
            );
            assert_eq!(b.rig.pieces.last().unwrap().id, id("madani").unwrap());
            assert_eq!((b.rig.memory(), b.credits[RUNNER]), (4, 6));
            assert_eq!(b.rig.trashed_own, None);
            assert!(b.rig.installs.is_empty());
            assert_eq!((b.phase, b.side), (Phase::End, Side::Runner));
        }
    }

    #[test]
    fn rigging_up_does_not_charge_the_program_installed_by_muse() {
        let mut g = test_game(Side::Runner, &["rigging_up", "muse", "propeller"], 4, 15);
        play(&mut g);
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.rig.pieces[0].id, id("muse").unwrap());
        assert_eq!(g.rig.pieces[1].power, Some(4));
        assert_eq!(g.phase, Phase::Response);
        assert!(g.resolving.is_none() && g.rig.installs.is_empty());
        assert_eq!(g.discard[RUNNER], [id("rigging_up").unwrap()]);
    }

    #[test]
    fn illumination_uses_the_lilypad_draw_in_the_remaining_install_and_finishes_success_once() {
        let mut g = test_game(
            Side::Runner,
            &["illumination", "lilypad", "azimat", "self_modifying_code"],
            4,
            18,
        );
        place(&mut g, id("dreamnet").unwrap(), 0, None).unwrap();
        let next = id("coalescence").unwrap();
        let bonus = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![next, bonus];
        g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
        play(&mut g);
        for _ in 0..12 {
            if g.phase == Phase::Trigger {
                break;
            }
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.id == id("illumination").ok());
        pick(&mut g, |a| a.id == id("lilypad").ok());
        pick(&mut g, |a| a.id == id("azimat").ok());
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(focus_id(&g), id("lilypad").ok());
        assert_eq!(choice_phase(&g), "success");
        assert_eq!(g.rig.pieces[2].credit, 2);
        assert_eq!(g.deal.runner.deck, [next, bonus]);
        for yes in [true, false] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(yes));
            assert_eq!((branch.phase, branch.modes_left), (Phase::Effect, 1));
            let third = if yes {
                next
            } else {
                id("self_modifying_code").unwrap()
            };
            pick(&mut branch, |a| a.id == Some(third));
            pick(&mut branch, |a| a.mode == Some("decline"));
            assert_eq!(branch.phase, Phase::Access);
            assert_eq!(branch.rig.pieces[3].id, third);
            // DreamNet was pending before the entire Illumination sequence.
            assert_eq!(branch.deal.runner.deck.len(), usize::from(!yes));
            assert!(
                branch
                    .deal
                    .runner
                    .hand
                    .contains(&if yes { bonus } else { next })
            );
            assert!(branch.rig.installs.is_empty());
            assert!(!reactions::resolving(&branch, "install"));
        }
    }

    #[test]
    fn hippocampic_places_counters_only_when_its_damage_ability_is_chosen() {
        let mut g = test_game(
            Side::Runner,
            &["hippocampic_mechanocytes", "sure_gamble"],
            4,
            12,
        );
        g.identities[1] = id("hiram_0mission_svensson_shadow_of_the_past").unwrap();
        place(&mut g, id("environmental_testing").unwrap(), 0, None).unwrap();
        play(&mut g);
        assert_eq!(menu(&g).len(), 3);
        assert_eq!(g.rig.pieces[1].power, None);
        for printed_first in [true, false] {
            let mut b = g.clone();
            pick(&mut b, |a| {
                a.rig == if printed_first { Some(1) } else { None }
            });
            assert_eq!(b.rig.pieces[1].power, printed_first.then_some(2));
            assert_eq!(b.deal.runner.hand.is_empty(), printed_first);
            pick(&mut b, |a| a.rig == Some(0));
            assert_eq!(b.phase, Phase::Response);
            assert_eq!(b.rig.pieces[1].power, Some(2));
            assert_eq!(b.rig.pieces[0].power, Some(1));
            assert_eq!(b.discard[RUNNER], [id("sure_gamble").unwrap()]);
        }
    }

    #[test]
    fn late_hardware_does_not_retroactively_match_the_turns_first_program() {
        let mut g = test_game(Side::Runner, &["azimat", "lilypad", "cezve"], 4, 12);
        for _ in 0..2 {
            play(&mut g);
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
        }
        play(&mut g);
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.pieces[2].credit, 2);
    }
}
