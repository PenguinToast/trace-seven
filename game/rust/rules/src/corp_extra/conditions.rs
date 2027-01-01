//! Faceup operation conditions attach to one physical host. They stay active
//! across derezzes but leave play when the host moves out of play.
use super::*;
use trace7_cards::{Modifier, condition::Host};

impl Game {
    pub(crate) fn operations_on(&self, uid: Uid) -> impl Iterator<Item = &Piece> + Clone {
        self.hosted.iter().filter(move |p| {
            p.host == Some(uid) && p.is_condition() && p.id.card().kind == Kind::Operation
        })
    }

    pub(crate) fn trigger_conditions(&mut self, host: Uid, event: Event) -> Result<()> {
        let sources: Vec<_> = self
            .operations_on(host)
            .filter(|p| self.matches_trigger(p, event))
            .map(|p| p.uid)
            .collect();
        if sources.is_empty() {
            return Ok(());
        }
        self.order_triggers(event, Some(host), sources)
    }

    /// CR 9.8.3a. A later first subroutine precedes earlier ones, whether
    /// granted from a hosted condition or from a rezzed root.
    pub(crate) fn register_prefix(&mut self, source: Uid, print: crate::PrintId) {
        if definition(print).is_some_and(|d| {
            d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::PrefixOnIce(_) | Modifier::PrefixOnHost))
        }) {
            self.prefix_order.push(source);
        }
    }
}

pub(crate) fn targets(g: &Game, host: Host) -> impl Iterator<Item = Uid> + '_ {
    g.installed()
        .filter(move |p| match host {
            Host::FacedownAgenda => p.id.card().kind == Kind::Agenda && !p.faceup,
            Host::Connection => {
                p.faceup
                    && p.id.card().kind == Kind::Resource
                    && p.id.card().has_subtype("connection")
            }
            Host::Ice => p.id.card().kind == Kind::Ice,
            Host::RezzedIce { .. } => p.rezzed && p.id.card().kind == Kind::Ice,
            Host::RezzedBioroid => {
                p.rezzed && p.id.card().kind == Kind::Ice && g.ice_has_type(p, "bioroid")
            }
            Host::RezFree { bioroid } => {
                p.id.card().kind == Kind::Ice
                    && !p.rezzed
                    && !p.faceup
                    && (!bioroid || p.id.card().has_subtype("bioroid"))
                    && g.ice_rez_available(0)
                    && !g.rez_locked(p.uid)
                    && g.rez_restriction(p.id).is_none()
            }
        })
        .map(|p| p.uid)
}

pub(super) fn attach(g: &mut Game, source: Uid, uid: Uid) -> Result<()> {
    if !g.corp.resolving.iter().any(|p| p.uid == source) {
        return Ok(());
    }
    let card = g.take(source)?;
    g.register_prefix(source, card.id);
    g.attach_condition(card, uid)
}

pub(super) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: CorpEffect,
) -> Result<()> {
    match effect {
        Attach(host) => {
            let Some(Action::Select(uid)) = answer else {
                if targets(g, host).next().is_some() {
                    return g.ask(Corp, Corp, source, Effect::Corp(effect));
                }
                return Ok(());
            };
            if matches!(host, Host::RezFree { .. }) {
                // Reactions to the free rez finish before the condition
                // attaches. A trashed or derezzed target leaves no host.
                g.effects(Corp, source, &[Effect::Corp(AttachAfterRez(uid))])?;
                g.rez_free(uid)
            } else {
                if matches!(host, Host::FacedownAgenda) {
                    let target = g.piece_mut(uid).ok_or("Missing agenda")?;
                    target.remember_installation();
                    target.faceup = true;
                    let print = target.id;
                    g.reveal_by_corp(print);
                }
                attach(g, source, uid)
            }
        }
        AttachAfterRez(uid) if g.rezzed_ice().any(|p| p.uid == uid) => attach(g, source, uid),
        AttachAfterRez(_) => Ok(()),
        TrashHost(side) => {
            if let Some(host) = g.piece(source).and_then(|p| p.host) {
                g.trash_by(side, host)?;
            }
            Ok(())
        }
        _ => Err("Invalid condition effect"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Side, id,
        run::{self, Choice, Window},
        test_support::{install, restore, table},
    };
    use trace7_cards::ice::Subroutine;

    fn play(g: &mut Game, name: &str, uid: Uid) -> Uid {
        let mut card = g.corp.hand.pop().unwrap();
        card.id = id(name).unwrap();
        let source = card.uid;
        g.play_card(card).unwrap();
        g.settle().unwrap();
        g.apply(Action::Select(uid)).unwrap();
        assert!(g.operations_on(uid).any(|p| p.uid == source));
        source
    }

    fn pass_to(g: &mut Game, window: Window) {
        for _ in 0..16 {
            if g.run.as_ref().is_some_and(|r| r.phase == window) {
                return;
            }
            g.apply(Action::Continue).unwrap();
        }
        panic!("Missing run window {window:?}");
    }

    #[test]
    fn condition_moves_and_granted_rows_belong_to_the_selected_ice() {
        let mut g = table();
        let wall = install(&mut g, "ice_wall");
        let ice = install(&mut g, "viktor_1_0");
        let strength = run::strength(&g, ice).unwrap();
        for operation in ["patch", "sub_boost"] {
            g.begin_recording();
            let uid = play(&mut g, operation, ice);
            let receipts: Vec<_> = g
                .activity()
                .events
                .iter()
                .filter_map(|e| match e.fact {
                    crate::Occurrence::HostedFaceup { card, host } => Some((card.uid, host.uid)),
                    _ => None,
                })
                .collect();
            assert_eq!(receipts, [(uid, ice)]);
            g = restore(&g);
        }
        let host = g.piece(ice).unwrap();
        assert_eq!(run::strength(&g, ice), Some(strength + 2));
        assert_eq!(run::live_subroutines(&g, host).count(), 3);
        assert!(g.ice_has_type(host, "barrier"));
        assert_eq!(run::live_subroutines(&g, g.piece(wall).unwrap()).count(), 1);
    }

    #[test]
    fn the_free_rez_condition_attaches_to_the_chosen_hosted_bioroid() {
        for operation in ["bioroid_efficiency_research", "oversight_ai"] {
            let mut g = table();
            let center = install(&mut g, "awakening_center");
            let first = crate::test_support::hosted_ice(&mut g, center, "viktor_1_0", false);
            let second = crate::test_support::hosted_ice(&mut g, center, "viktor_1_0", false);
            g.corp.credits = 0;
            let condition = play(&mut g, operation, second);
            let g = restore(&g);
            assert!(!g.piece(first).unwrap().rezzed);
            let ice = g.piece(second).unwrap();
            assert!(ice.rezzed);
            assert_eq!(ice.host, Some(center));
            assert_eq!(g.corp.credits, 0);
            assert_eq!(
                g.operations_on(second).map(|p| p.uid).collect::<Vec<_>>(),
                [condition]
            );
            assert!(g.operations_on(first).next().is_none());
        }
    }

    #[test]
    fn patches_stack_only_on_the_chosen_copy_and_follow_it_to_archives() {
        let mut g = table();
        let ice = install(&mut g, "enigma");
        let other = install(&mut g, "enigma");
        play(&mut g, "patch", ice);
        play(&mut g, "reboot_patch", ice);
        play(&mut g, "sub_boost", ice);
        let mut g = restore(&g);
        assert_eq!(run::strength(&g, ice), Some(7));
        assert_eq!(run::strength(&g, other), Some(2));
        assert!(g.ice_has_type(g.piece(ice).unwrap(), "barrier"));
        assert!(!g.ice_has_type(g.piece(other).unwrap(), "barrier"));
        assert_eq!(run::live_subroutines(&g, g.piece(ice).unwrap()).count(), 3);
        g.trash(ice).unwrap();
        assert_eq!(g.corp.discard.len(), 4);
        assert!(g.hosted.is_empty());
    }

    #[test]
    fn each_pass_of_an_unrezzed_host_counts_before_it_rezzes_again() {
        ruling!(rover_algorithm);
        let mut g = table();
        let ice = install(&mut g, "ice_wall");
        let condition = play(&mut g, "rover_algorithm", ice);
        g.derez(ice).unwrap();
        g.apply(Action::Run("hq".into())).unwrap();
        pass_to(&mut g, Window::Movement);
        let mut g = restore(&g);
        assert_eq!(g.piece(condition).unwrap().power, 1);
        g.activate(ice, 0).unwrap();
        assert_eq!(run::strength(&g, ice), Some(2));
    }

    #[test]
    fn most_recent_granted_prefix_comes_first_across_rez_and_hosting() {
        let mut g = table();
        let ice = install(&mut g, "eli_1_0");
        let warden = install(&mut g, "warden_fatuma");
        play(&mut g, "wetwork_refit", ice);
        let mut g = restore(&g);
        let first = |g: &Game| {
            run::live_subroutines(g, g.piece(ice).unwrap())
                .next()
                .unwrap()
                .instruction
        };
        assert!(matches!(first(&g), Subroutine::Damage(_)));
        g.derez(warden).unwrap();
        g.activate(warden, 0).unwrap();
        assert!(matches!(first(&g), Subroutine::Resolve(_)));
    }

    #[test]
    fn full_break_orders_two_conditions_on_the_same_ice_by_physical_copy() {
        let mut g = table();
        let ice = install(&mut g, "eli_1_0");
        let copies = [(); 2].map(|()| {
            g.derez(ice).unwrap();
            play(&mut g, "reboot_oversight_ai", ice)
        });
        g.apply(Action::Run("hq".into())).unwrap();
        pass_to(&mut g, Window::EncounterIce);
        g.apply(Action::Encounter(Choice::ClickBreak(1))).unwrap();
        g.apply(Action::Encounter(Choice::Sub(0))).unwrap();
        g.apply(Action::Encounter(Choice::ClickBreak(1))).unwrap();
        let g = restore(&g);
        assert_eq!(g.trigger_order(), copies);
        let options = g.actions();
        assert_eq!(options.len(), 2);
        for (action, source) in options.into_iter().zip(copies) {
            assert_eq!(g.ordered_source(&action), Some(source));
            assert_eq!(g.order_subject(&action), Some(ice));
            let row = crate::view::action(&g, &action);
            assert_eq!(row["trigger"], "fullBreak");
            assert_eq!(row["card"], g.uid(source));
            let mut branch = restore(&g);
            branch.apply(action).unwrap();
            for uid in [ice, copies[0], copies[1]] {
                assert_eq!(
                    branch.corp.discard.iter().filter(|p| p.uid == uid).count(),
                    1
                );
            }
        }
    }

    #[test]
    fn full_break_ends_each_free_rez_according_to_the_hosted_instruction() {
        for operation in ["bioroid_efficiency_research", "oversight_ai"] {
            let mut g = table();
            let ice = install(&mut g, "eli_1_0");
            g.derez(ice).unwrap();
            g.corp.credits = 0;
            let condition = play(&mut g, operation, ice);
            assert!(g.piece(ice).unwrap().rezzed);
            g.apply(Action::Run("hq".into())).unwrap();
            pass_to(&mut g, Window::EncounterIce);
            g.apply(Action::Encounter(Choice::ClickBreak(1))).unwrap();
            let mut g = restore(&g);
            g.apply(Action::Encounter(Choice::Sub(0))).unwrap();
            // The last unbroken row is forced.
            g.apply(Action::Encounter(Choice::ClickBreak(1))).unwrap();
            assert!(g.corp.discard.iter().any(|p| p.uid == condition));
            assert!(!g.piece(ice).unwrap().rezzed);
            assert_eq!(
                g.installed().any(|p| p.uid == ice),
                operation == "bioroid_efficiency_research"
            );
        }
    }

    #[test]
    fn an_interrupted_full_break_derezzes_only_the_original_installation() {
        let mut g = table();
        let host = install(&mut g, "eli_1_0");
        g.derez(host).unwrap();
        let source = play(&mut g, "bioroid_efficiency_research", host);
        // Interrupt between the attachment leaving play and the queued derez.
        g.resolve_card(Corp, source, Event::FullBreak, None)
            .unwrap();
        assert!(g.corp.discard.iter().any(|p| p.uid == source));
        assert!(g.piece(host).unwrap().rezzed);
        for reinstalled in [false, true] {
            let mut next = restore(&g);
            if reinstalled {
                let mut same_copy = next.server_mut("hq").unwrap().ice.remove(0);
                next.rotate(&mut same_copy);
                next.server_mut("hq").unwrap().ice.push(same_copy);
            }
            next.begin_recording();
            next.settle().unwrap();
            assert_eq!(next.piece(host).unwrap().rezzed, reinstalled);
            let derezzes = next.activity().events.iter().filter(|event| {
                matches!(event.fact, crate::Occurrence::Derezzed { card, .. } if card.uid == host)
            }).count();
            assert_eq!(derezzes, usize::from(!reinstalled));
        }
    }

    #[test]
    fn a_condition_tag_cant_be_removed_but_the_runner_can_pay_to_trash_the_connection() {
        let mut g = table();
        let connection = install(&mut g, "kati_jones");
        let uid = play(&mut g, "mca_informant", connection);
        let mut g = restore(&g);
        assert_eq!(g.runner.tags, 0);
        assert_eq!(g.effective_tags(), 1);
        assert!(!g.actions().contains(&Action::RemoveTag));
        let action = Action::Ability { uid, index: 0 };
        let credits = g.runner.credits;
        g.runner.credits = 1;
        assert!(!g.actions().contains(&action));
        g.runner.credits = credits;
        let clicks = g.runner.clicks;
        g.apply(action).unwrap();
        assert_eq!(g.runner.credits, credits - 2);
        assert_eq!(g.runner.clicks, clicks - 1);
        assert_eq!(g.effective_tags(), 0);
        assert!(g.runner.discard.iter().any(|p| p.uid == connection));
        assert!(g.corp.discard.iter().any(|p| p.uid == uid));
    }

    #[test]
    fn advancing_a_host_orders_its_identity_and_condition_before_paying_either() {
        let mut g = table();
        g.corp.identity.id = id("weyland_consortium_built_to_last").unwrap();
        let identity = g.corp.identity.uid;
        let agenda = install(&mut g, "graft");
        g.piece_mut(agenda).unwrap().rezzed = false;
        let condition = play(&mut g, "transparency_initiative", agenda);
        let before = g.corp.credits;
        g.complete_advance(agenda).unwrap();
        g.settle().unwrap();
        assert_eq!(g.trigger_order(), [identity, condition]);
        assert_eq!(g.corp.credits, before);
        for first in [identity, condition] {
            let mut branch = restore(&g);
            let action = Action::Select(first);
            assert_eq!(branch.order_subject(&action), Some(agenda));
            branch.apply(action).unwrap();
            assert_eq!(branch.corp.credits, before + 3);
            branch.complete_advance(agenda).unwrap();
            branch.settle().unwrap();
            assert!(branch.trigger_order().is_empty());
            assert_eq!(branch.corp.credits, before + 4);
        }
    }

    #[test]
    fn an_advanced_faceup_agenda_pays_only_its_own_condition() {
        let mut g = table();
        let uid = install(&mut g, "offworld_office");
        g.piece_mut(uid).unwrap().rezzed = false;
        let ice = install(&mut g, "ice_wall");
        let source = play(&mut g, "transparency_initiative", uid);
        let mut g = restore(&g);
        let agenda = g.piece(uid).unwrap();
        assert!(agenda.faceup);
        assert!(agenda.runner_seen);
        assert!(g.corp_has_type(agenda, "public"));
        let balance = g.corp.credits;
        g.complete_advance(ice).unwrap();
        g.settle().unwrap();
        assert_eq!(g.corp.credits, balance);
        g.complete_advance(uid).unwrap();
        g.settle().unwrap();
        assert_eq!(g.corp.credits, balance + 1);
        g.steal(uid).unwrap();
        g.settle().unwrap();
        assert!(g.corp.discard.iter().any(|p| p.uid == source));
    }

    #[test]
    fn accessing_the_unplayed_condition_does_not_trigger_its_hosts_ability() {
        let print = id("casting_call").unwrap();
        for server in ["hq", "rd"] {
            let mut g = table();
            for card in g.corp.hand.iter_mut().chain(&mut g.corp.deck) {
                card.id = print;
            }
            g.apply(Action::Run(server.into())).unwrap();
            pass_to(&mut g, Window::Access);
            let mut g = restore(&g);
            assert_eq!(run::viewed_access(&g, Side::Runner).unwrap().id, print);
            assert_eq!(run::viewed_access(&g, Side::Corp).is_some(), server == "hq");
            assert_eq!(g.runner.tags, 0);
            g.apply(Action::Encounter(Choice::Leave)).unwrap();
            assert_eq!(g.runner.tags, 0);
        }
    }

    #[test]
    fn installing_faceup_is_not_just_revealing_and_access_tags_before_the_steal() {
        let mut g = table();
        g.corp.hand[0].id = id("offworld_office").unwrap();
        let uid = g.corp.hand[0].uid;
        let mut operation = g.corp.hand.pop().unwrap();
        operation.id = id("casting_call").unwrap();
        g.play_card(operation).unwrap();
        g.settle().unwrap();
        g.apply(Action::Select(uid)).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Install {
            uid,
            server: Some("new".into()),
            cost: 0,
        })
        .unwrap();
        assert!(g.piece(uid).unwrap().faceup);
        assert_eq!(g.operations_on(uid).count(), 1);
        let site = g
            .servers
            .iter()
            .find(|s| s.root.iter().any(|p| p.uid == uid))
            .unwrap()
            .id
            .clone();
        if g.phase == crate::Phase::Response {
            g.apply(Action::Continue).unwrap();
            g.apply(Action::Continue).unwrap();
        }
        g.apply(Action::Run(site)).unwrap();
        pass_to(&mut g, Window::Access);
        let mut g = restore(&g);
        assert_eq!(g.runner.tags, 2);
        g.apply(Action::Encounter(Choice::Steal)).unwrap();
        assert!(g.hosted.is_empty());
        assert!(g.runner.scored.iter().any(|p| p.uid == uid));
    }
}
