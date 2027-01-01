use super::{AccessKind, PickPurpose};
use crate::{
    Action,
    Side::{Corp, Runner},
    id,
    test_support::{install, restore, table},
};

#[test]
fn printed_amounts_trades_batches_and_threats_keep_their_policy_purpose() {
    use trace7_cards::{CorpEffect, Effect, orders::Batch};

    let check = |purpose: PickPurpose| {
        let key = purpose.key();
        assert_eq!(PickPurpose::from_key(key), Some(purpose));
        assert_eq!(serde_json::to_value(purpose).unwrap(), key);
        purpose
    };
    for print in trace7_catalog::prints() {
        let Some(card) = crate::definition(print) else {
            continue;
        };
        if let Some(amount) = card.amount {
            // An unnamed amount still has a purpose on the policy wire.
            check(amount.purpose);
        }
        if let Some(key) = card.trade.and_then(|trade| trade.intent()) {
            check(key);
        }
        for &step in card.play {
            let Effect::Corp(effect) = step else { continue };
            let key = match effect {
                CorpEffect::Batch(batch) => batch.terms(Some(print)).purpose,
                _ => effect.threat_offer().and_then(|offer| offer.purpose()),
            };
            if let Some(key) = key {
                check(key);
            }
        }
    }
    // Delayed instructions can open one of these batches without appearing
    // in the source's initial play sequence.
    for (batch, expected) in [
        (Batch::OrderIce { first: 1 }, PickPurpose::Order),
        (Batch::RevealTrashHq(1), PickPurpose::Trash),
        (Batch::RecycleArchives(1), PickPurpose::Recycle),
        (
            Batch::Advance {
                max: 1,
                each: 1,
                single_prompt: false,
                focus: true,
            },
            PickPurpose::Advance,
        ),
    ] {
        assert_eq!(batch.terms(None).purpose.map(check), Some(expected));
    }
}

#[test]
fn policy_v1_reads_the_signed_event_adjustment_from_both_seat_views() {
    // Independent v1 reader. A missing number must fail even for a seat
    // with no adjustment. Newer policy inputs can be added alongside it.
    #[derive(serde::Deserialize)]
    struct Prices {
        event_adjustment: i16,
    }
    #[derive(serde::Deserialize)]
    struct View {
        corp: Prices,
        runner: Prices,
    }
    for (card, expected) in [
        (None, 0),
        (Some("ghosttongue"), -1),
        (Some("donut_taganes"), 1),
    ] {
        let mut g = table();
        if let Some(name) = card {
            install(&mut g, name);
        }
        for seat in [Corp, Runner] {
            g.side = seat;
            let view = g.observe(seat, &g.actions()).unwrap();
            let bytes = serde_json::to_vec(&view).unwrap();
            let prices: View = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(prices.corp.event_adjustment, 0);
            assert_eq!(prices.runner.event_adjustment, expected);
        }
    }
}

fn at_rd_steal(mut g: crate::Game) -> crate::Game {
    use crate::run::Choice;
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..32 {
        if g.actions().contains(&Action::Encounter(Choice::Steal)) {
            return restore(&g);
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("Expected a steal decision");
}

#[test]
fn access_scope_access_lock_does_not_follow_another_copy() {
    use crate::run::{AccessScope, Choice};
    let mut g = table();
    let print = id("bellona").unwrap();
    for card in &mut g.corp.deck[..2] {
        card.id = print;
    }
    let mut g = at_rd_steal(g);
    let first = g.accessed_card().unwrap();
    g.prevent_access_steal(first).unwrap();
    let g = restore(&g);
    let limits = g.observe(Runner, &g.actions()).unwrap().runner.steal_limits;
    assert!(!g.actions().contains(&Action::Encounter(Choice::Steal)));
    assert!(!limits.at(AccessScope::Access).may_steal(false));
    assert!(limits.at(AccessScope::Run).may_steal(false));
    assert!(g.steal_quote(&g.corp.deck[1]).block.is_none());
}

#[test]
fn access_scope_borrowed_breach_preserves_revealed_titles_without_exposing_the_next_card() {
    use crate::run::{AccessScope::*, additional_breach};
    let mut g = table();
    let gate = install(&mut g, "perfect_recall");
    let source = crate::Source::from(g.piece(gate).unwrap());
    let print = id("napd_contract").unwrap();
    let other = id("project_atlas").unwrap();
    g.corp.deck[0].id = print;
    g.apply(Action::Run("hq".into())).unwrap();
    g.run
        .as_mut()
        .unwrap()
        .run_effects_mut()
        .protected_prints
        .push((print, source));
    for seat in [Corp, Runner] {
        g.side = seat;
        let v = g.observe(seat, &g.actions()).unwrap();
        assert!(v.accessing.is_none());
        let limits = v.runner.steal_limits;
        assert!(limits.at(Run).protects_copies(print));
        assert!(!limits.at(Run).protects_copies(other));
        assert!(!limits.at(NextRun(None)).protects_copies(print));
    }
    additional_breach(&mut g, "rd").unwrap();
    let g = restore(&g);
    assert!(matches!(
        g.steal_quote(&g.corp.deck[0]).block,
        Some(crate::run::StealBlock::Prohibited(crate::run::Restriction::Copies(by)))
            if by == source.print
    ));
}

#[test]
fn access_scope_damage_payment_uses_the_current_event_or_the_projected_event() {
    use crate::run::AccessScope::*;
    let mut g = table();
    let noble = id("the_noble_path").unwrap();
    let mut event = g.runner.deck.pop().unwrap();
    event.id = noble;
    let source = event.uid;
    g.runner.resolving.push(event);
    g.corp.deck[0].id = id("obokata_protocol").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    for (turn, via) in [(false, Some(source)), (false, None), (true, None)] {
        g.runner_state.prevent_damage = turn;
        g.run.as_mut().unwrap().source = via;
        assert_eq!(
            g.steal_quote(&g.corp.deck[0]).block.is_some(),
            turn || via.is_some()
        );
        for seat in [Corp, Runner] {
            g.side = seat;
            let limits = g.observe(seat, &g.actions()).unwrap().runner.steal_limits;
            let blocked = |scope| limits.at(scope).net_cost_blocked(std::iter::empty());
            assert_eq!(blocked(Run), turn || via.is_some());
            assert_eq!(blocked(NextRun(None)), turn);
            assert!(blocked(NextRun(Some(noble))));
            assert!(!blocked(NextRunnerTurn));
        }
    }
}

#[test]
fn a_run_instruction_can_identify_its_source_and_shares_its_visibility() {
    let mut g = table();
    g.runner.hand[0].id = id("the_noble_path").unwrap();
    let source = g.runner.hand[0].uid;
    let spec = *crate::definition(g.runner.hand[0].id)
        .unwrap()
        .play_runs()
        .next()
        .unwrap()
        .run;
    g.apply(Action::Run("hq".into())).unwrap();
    // A reference to a physical copy does not confer visibility if that
    // copy is in the Runner's grip at this decision.
    let run = g.run.as_mut().unwrap();
    run.source = Some(source);
    run.spec = spec;
    for side in [Corp, Runner] {
        g.side = side;
        let observed = g.observe(side, &g.actions()).unwrap();
        assert_eq!(
            observed.run.as_ref().unwrap().source.is_some(),
            side == Runner
        );
        assert_eq!(
            observed
                .runner
                .steal_limits
                .at(crate::run::AccessScope::Run)
                .net_cost_blocked(std::iter::empty()),
            side == Runner
        );
        assert_eq!(
            observed.run.unwrap().instruction,
            (side == Runner).then_some(spec)
        );
    }
}

#[test]
fn a_paid_steal_exposes_its_grip_cost_only_at_the_runners_access() {
    let mut g = table();
    let print = id("obokata_protocol").unwrap();
    let identity = id("jinteki_personal_evolution").unwrap();
    g.corp.identity.id = identity;
    g.corp.deck[0].id = print;
    g.runner.hand.truncate(4);
    let g = at_rd_steal(g);
    let menu = g.actions();
    assert!(g.observe(Corp, &menu).is_err());
    let actor = g.observe(Runner, &menu).unwrap();
    assert_eq!(actor.focus.as_ref().unwrap().uid, "access");
    assert_eq!(actor.corp.active_identity, Some(identity));
    let steal = actor
        .offers
        .iter()
        .find(|o| o.access == Some(AccessKind::Steal))
        .unwrap();
    assert_eq!(steal.id, Some(print));
    let quote = steal.steal.unwrap();
    assert_eq!(quote.cards, 4);
    assert_eq!(quote.points, 3);
    assert!(
        actor
            .offers
            .iter()
            .any(|o| o.access == Some(AccessKind::Leave) && o.steal.is_none())
    );
}

#[test]
fn a_reopened_steal_quotes_the_taxed_entry_once_without_changing_the_card() {
    let mut g = table();
    install(&mut g, "the_board");
    g.refresh_runner_points().unwrap();
    g.corp.deck[0].id = id("project_vacheron").unwrap();
    let mut g = at_rd_steal(g);
    let menu = g.actions();
    let view = g.observe(Runner, &menu).unwrap();
    let quote = view.offers.iter().find_map(|offer| offer.steal).unwrap();
    assert_eq!(quote.points, -1);
    assert_eq!(g.corp.deck[0].agenda, 0);
    assert_eq!(g.steal_points(&g.corp.deck[0], true), Some(2));
    g.apply(Action::Encounter(crate::run::Choice::Steal))
        .unwrap();
    assert_eq!(g.runner.points, -1);
    assert_eq!(g.runner.scored[0].agenda, 4);
}

#[test]
fn only_the_revealed_agenda_gets_its_current_requirement_during_access() {
    let mut g = table();
    install(&mut g, "the_source");
    let uid = install(&mut g, "offworld_office");
    let installed = g.piece_mut(uid).unwrap();
    installed.rezzed = false;
    installed.runner_seen = true;
    let office = installed.id;
    g.corp.deck[0].id = office;
    let g = at_rd_steal(g);
    let v = g.observe(Runner, &g.actions()).unwrap();
    let focus = v.focus.unwrap();
    assert_eq!(focus.uid, "access");
    assert_eq!(focus.id, Some(office));
    assert_eq!(focus.advancement, Some(5)); // Four printed, plus The Source.
    let hidden = &v.servers.iter().find(|s| s.id == "hq").unwrap().root[0];
    assert_eq!(hidden.seen_id, Some(office));
    assert!(hidden.id.is_none() && hidden.advancement.is_none());
}

#[test]
fn open_grip_discloses_the_same_copies_without_the_runners_private_order() {
    for scored in [false, true] {
        let mut g = table();
        g.side = Corp;
        g.active = Corp;
        g.corp.clicks = 3;
        g.runner.hand[1].id = id("cleaver").unwrap();
        g.runner.hand[2].id = id("cleaver").unwrap();
        if scored {
            let mut agenda = g.corp.deck.pop().unwrap();
            agenda.id = id("reboot_oddly_specific_horoscope").unwrap();
            agenda.faceup = true;
            g.corp.scored.push(agenda);
        } else {
            g.corp.identity.id = id("harishchandra_ent_where_youre_the_star").unwrap();
            assert!(
                g.observe(Corp, &g.actions())
                    .unwrap()
                    .runner
                    .visible_hand
                    .is_empty()
            );
            g.runner.tags = 1;
        }
        let menu = g.actions();
        let owner = crate::view::view(&g, Runner, &menu);
        let corp = crate::view::view(&g, Corp, &menu);
        let observed = g.observe(Corp, &menu).unwrap();
        let mut expected: Vec<_> = g
            .runner
            .hand
            .iter()
            .map(|p| (p.id.name(), g.handle(p)))
            .collect();
        expected.sort_unstable();
        let copies: Vec<_> = observed
            .runner
            .visible_hand
            .iter()
            .map(|p| (p.id.unwrap().name(), p.uid.clone()))
            .collect();
        assert_eq!(copies, expected);
        for (i, (id, uid)) in expected.iter().enumerate() {
            assert_eq!(corp["runner"]["hand"][i]["id"], *id);
            assert_eq!(corp["runner"]["hand"][i]["uid"], *uid);
        }
        g.runner.hand.reverse();
        let g = restore(&g);
        assert_eq!(g.actions(), menu);
        assert!(observed == g.observe(Corp, &menu).unwrap());
        assert_eq!(corp, crate::view::view(&g, Corp, &menu));
        let reversed = crate::view::view(&g, Runner, &menu);
        let own = owner["runner"]["hand"].as_array().unwrap();
        assert_eq!(
            reversed["runner"]["hand"],
            serde_json::json!(own.iter().rev().collect::<Vec<_>>())
        );
    }
}

#[test]
fn only_accesses_of_a_visible_slot_share_its_handle_with_the_board() {
    use crate::run::Choice;
    for rooted in [false, true] {
        let mut g = table();
        let root = rooted.then(|| install(&mut g, "regolith_mining_license"));
        if let Some(root) = root {
            g.piece_mut(root).unwrap().rezzed = false;
        }
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            let menu = g.actions();
            if menu.contains(&Action::Encounter(Choice::Leave)) {
                break;
            }
            if let Some(uid) = root
                && menu.contains(&Action::Encounter(Choice::Root(uid)))
            {
                g.apply(Action::Encounter(Choice::Root(uid))).unwrap();
            } else {
                g.apply(Action::Continue).unwrap();
            }
        }
        let menu = g.actions();
        let observation = g.observe(Runner, &menu).unwrap();
        let board = crate::view::view(&g, Runner, &menu);
        let focus = observation.focus.unwrap();
        if rooted {
            assert_eq!(board["focus"]["uid"], focus.uid);
            let slot = &observation
                .servers
                .iter()
                .find(|s| s.id == "hq")
                .unwrap()
                .root[0];
            assert_eq!(slot.uid, focus.uid);
            assert!(slot.id.is_none());
        } else {
            assert_eq!(focus.uid, "seen-0");
            assert_eq!(observation.accessing.unwrap().uid, focus.uid);
            assert_ne!(focus.uid, g.uid(g.accessed_card().unwrap()));
            assert!(
                observation
                    .corp
                    .visible_hand
                    .iter()
                    .any(|p| p.uid == focus.uid)
            );
        }
        assert!(g.observe(Corp, &menu).is_err());
    }
}

#[test]
fn optional_mark_quotes_only_the_announced_server_after_restore() {
    let mut g = table();
    let print = id("carpe_diem").unwrap();
    g.runner.hand[0].id = print;
    let uid = g.runner.hand[0].uid;
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play {uid:p,..} if *p == uid))
        .unwrap();
    g.apply(play).unwrap();
    let g = restore(&g);
    let mark = g.runner_state.this_turn.mark.as_deref().unwrap();
    let board = g.observe(Runner, &g.actions()).unwrap();
    assert_eq!(board.focus.as_ref().unwrap().id, Some(print));
    assert_eq!(board.offers.len(), 2);
    let run = board
        .offers
        .iter()
        .find(|o| o.answer == Some(true))
        .unwrap();
    assert_eq!(run.pick_purpose, Some(PickPurpose::Run));
    assert_eq!(run.run_targets, [mark]);
    assert!(
        board
            .offers
            .iter()
            .any(|o| o.answer == Some(false) && o.run_targets.is_empty())
    );
}

#[test]
fn an_acting_observation_preserves_facedown_knowledge_without_guessing_hidden_ice() {
    let mut g = table();
    let ice = install(&mut g, "palisade");
    let known = install(&mut g, "offworld_office");
    g.piece_mut(ice).unwrap().rezzed = false;
    let office = g.piece_mut(known).unwrap();
    office.rezzed = false;
    office.runner_seen = true;
    let held = install(&mut g, "cleaver");
    let cards = g.actions();
    assert!(g.observe(Corp, &cards).is_err());
    let before = g.observe(Runner, &cards).unwrap();
    let hq = before.servers.iter().find(|s| s.id == "hq").unwrap();
    assert_eq!(before.corp.hand_size, g.corp.hand.len());
    assert_eq!(before.hand.len(), g.runner.hand.len());
    assert_eq!(before.rig[0].uid, g.uid(held));
    assert!(
        before
            .hand
            .iter()
            .all(|c| c.id.unwrap().card().side == Runner)
    );
    assert!(hq.ice[0].id.is_none() && hq.ice[0].seen_id.is_none());
    assert!(hq.ice[0].strength.is_none() && hq.ice[0].subs.is_empty());
    assert!(hq.root[0].id.is_none());
    assert_eq!(hq.root[0].seen_id, Some(id("offworld_office").unwrap()));
    // Change only hidden information, including card type.
    g.piece_mut(ice).unwrap().id = id("enigma").unwrap();
    g.corp.hand[0].id = id("offworld_office").unwrap();
    let g = restore(&g);
    let after = g.observe(Runner, &g.actions()).unwrap();
    let hq = after.servers.iter().find(|s| s.id == "hq").unwrap();
    assert!(hq.ice[0].id.is_none() && hq.ice[0].subs.is_empty());
    assert_eq!(before.offers.len(), after.offers.len());
    for (a, b) in before.offers.iter().zip(&after.offers) {
        assert_eq!((a.kind, a.id, a.credit_cost), (b.kind, b.id, b.credit_cost));
    }
    let projected = serde_json::to_value(&before).unwrap();
    assert_eq!(projected["offers"].as_array().unwrap().len(), cards.len());
    assert_eq!(projected, serde_json::to_value(&after).unwrap());
}

#[test]
fn seat_terms_keep_tactical_information_out_of_previews_and_signed_quotes() {
    use super::{Consequence, Offer, Row};
    use trace7_cards::selection::breach::{Outcome, Quote};

    let effect = Consequence {
        advance: true,
        damage: Some(2),
        net_damage: true,
        pay_instead: Some(3),
        requires_subtype: Some("barrier"),
        extra_condition: Some("tagged"),
        ..Default::default()
    };
    let breach = Quote {
        outcome: Outcome::RandomTrash {
            clicks: 1,
            count: 2,
        },
        preferred: true,
    };
    assert_eq!(
        serde_json::to_value(&effect).unwrap(),
        serde_json::json!({"damage": 2})
    );
    assert!(
        serde_json::to_value(breach)
            .unwrap()
            .get("preferred")
            .is_none()
    );
    let terms = serde_json::to_value(Offer {
        breach: Some(breach),
        row: Row {
            effect,
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    assert_eq!(terms["breach"]["preferred"], true);
    assert_eq!(
        terms["row"]["effect"],
        serde_json::json!({
            "advance": true, "damage": 2, "netDamage": true, "payInstead": 3,
            "requiresSubtype": "barrier", "extraCondition": "tagged"
        })
    );
}

#[test]
fn hq_return_is_a_visible_policy_term_only_on_the_original_instruction() {
    use trace7_cards::ice::{Row, RowLabel};
    let mut g = table();
    let uid = install(&mut g, "next_sapphire");
    let v = g.observe(Runner, &g.actions()).unwrap();
    let ice = &v.servers.iter().find(|s| s.id == "hq").unwrap().ice[0];
    let effects: Vec<_> = ice.subs.iter().map(|r| r.effect.return_hq_to_rd).collect();
    assert_eq!(effects, [false, false, true]);
    let policy = serde_json::to_value(&ice.subs[2]).unwrap();
    assert_eq!(policy["effect"]["returnHqToRd"], true);

    let print = ice.id.unwrap();
    let row = Row {
        label: RowLabel::Printed(2),
        instruction: crate::definition(print).unwrap().ice.unwrap().subs[2],
    };
    assert!(super::row::consequence(print, row).is_none());
    let replaced = super::Row::visible(print, row, Some(1));
    assert!(!replaced.effect.return_hq_to_rd);
    assert_eq!(replaced.effect.damage, Some(1));

    g.piece_mut(uid).unwrap().rezzed = false;
    let hidden = g.observe(Runner, &g.actions()).unwrap();
    assert!(
        hidden.servers.iter().find(|s| s.id == "hq").unwrap().ice[0]
            .subs
            .is_empty()
    );
}

#[test]
fn actor_learns_subroutine_consequences_only_when_the_ice_is_visible() {
    let mut g = table();
    let uid = install(&mut g, "palisade");
    let before = g.observe(Runner, &g.actions()).unwrap();
    let ice = &before.servers.iter().find(|s| s.id == "hq").unwrap().ice[0];
    assert_eq!(ice.uid, g.uid(uid));
    assert_eq!(ice.subs[0].effect.end, Some("run"));
    let card = g.piece_mut(uid).unwrap();
    card.rezzed = false;
    card.runner_seen = true;
    let after = g.observe(Runner, &g.actions()).unwrap();
    let ice = &after.servers.iter().find(|s| s.id == "hq").unwrap().ice[0];
    assert_eq!(ice.seen_id, Some(id("palisade").unwrap()));
    assert!(ice.id.is_none() && ice.strength.is_none() && ice.subs.is_empty());
}

#[test]
fn visible_conditional_stops_survive_the_current_threat_evaluation() {
    let mut g = table();
    install(&mut g, "n_pot");
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..12 {
        if g.phase_name() == "encounter-ice" {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.phase_name(), "encounter-ice");
    for (threat, active) in [(0, 1), (2, 2), (4, 3)] {
        g.corp.points = threat;
        let g = restore(&g);
        let menu = g.actions();
        let view = crate::view::view(&g, g.side, &menu);
        let observed = g.observe(g.side, &menu).unwrap();
        let ice = &observed.servers[0].ice[0];
        assert_eq!(ice.subs.len(), 3);
        assert_eq!(observed.run.unwrap().ice.unwrap().subs, ice.subs);
        for (i, sub) in ice.subs.iter().enumerate() {
            let visible = &view["servers"][0]["ice"][0]["subs"][i];
            assert!(sub.displayed_end && visible["subEffect"]["end"].is_string());
            assert_eq!(sub.effect.end, (i < active).then_some("run"));
            assert_eq!(sub.effect.safe_to_fire, i >= active);
        }
    }
}

#[test]
fn a_variable_breaker_shows_its_live_strength_including_zero_and_shared_counters() {
    for (print, base) in [("darwin", 0_i64), ("reboot_darwin", 1)] {
        let mut g = table();
        let program = install(&mut g, print);
        let shared = install(&mut g, "hivemind");
        for (own, shared_count) in [(0, 0), (1, 2)] {
            g.piece_mut(program).unwrap().virus = own;
            g.piece_mut(shared).unwrap().virus = shared_count;
            let g = restore(&g);
            let menu = g.actions();
            let expected = base + i64::from(own + shared_count);
            let observed = g.observe(Runner, &menu).unwrap();
            assert_eq!(observed.rig[0].strength, Some(expected));
            for seat in [Runner, Corp] {
                let board = crate::view::view(&g, seat, &menu);
                let card = &board["rig"][0];
                assert_eq!(card["strength"], expected);
                if expected == 0 {
                    assert!(card.get("strengthSources").is_none());
                } else {
                    assert_eq!(card["strengthSources"][0]["amount"], expected);
                }
            }
        }
    }
}

#[test]
fn a_hidden_defender_counts_for_surveyor_without_disclosing_either_hidden_strength() {
    let mut g = table();
    let surveyor = install(&mut g, "surveyor");
    let other = install(&mut g, "ice_wall");
    g.piece_mut(other).unwrap().rezzed = false;
    for hidden in ["ice_wall", "surveyor"] {
        g.piece_mut(other).unwrap().id = id(hidden).unwrap();
        let g = restore(&g);
        let menu = g.actions();
        let observed = g.observe(Runner, &menu).unwrap();
        let ice = &observed.servers[0].ice;
        assert_eq!(ice[0].strength, Some(4));
        assert!(ice[1].id.is_none() && ice[1].strength.is_none());
        let board = crate::view::view(&g, Runner, &menu);
        let faces = &board["servers"][0]["ice"];
        assert_eq!(faces[0]["strength"], 4);
        assert_eq!(faces[0]["strengthSources"][0]["amount"], 4);
        assert!(faces[1].get("strength").is_none() && faces[1].get("strengthSources").is_none());
    }
    let seen = g.piece_mut(surveyor).unwrap();
    seen.rezzed = false;
    seen.runner_seen = true;
    let g = restore(&g);
    let menu = g.actions();
    let observed = g.observe(Runner, &menu).unwrap();
    let ice = &observed.servers[0].ice[0];
    assert_eq!(ice.seen_id, Some(id("surveyor").unwrap()));
    assert!(ice.strength.is_none() && ice.subs.is_empty());
    let board = crate::view::view(&g, Runner, &menu);
    let known = &board["servers"][0]["ice"][0];
    assert_eq!(known["seenId"], "surveyor");
    assert!(known.get("strength").is_none() && known.get("strengthSources").is_none());
    assert_eq!(
        crate::view::view(&g, Corp, &menu)["servers"][0]["ice"][0]["strength"],
        4
    );
}
