//! Operations that select a physical copy, grant an access or observe a
//! later installation. The starter deal matches operationTriggers.test.ts.
use super::{
    Board,
    identity::{
        amount, boolean, choose, copy, decline, discard, exact, hand, start, through, turn,
    },
    roots::{has, install, installed, live, piece, site, table},
};
use crate::{
    Action,
    Side::{self, Corp, Runner},
    Uid, view,
};

mod conditions;

fn play(b: &mut Board, print: &str) -> Uid {
    let uid = hand(b, print);
    b.game.corp.credits = 30;
    start(b, Corp);
    play_copy(b, uid);
    uid
}

#[track_caller]
fn play_copy(b: &mut Board, uid: Uid) {
    let handle = b.game.uid(uid);
    b.choose(|a| a["kind"] == "play" && a["card"] == handle);
}

fn score(b: &mut Board, side: Side, print: &str) -> Uid {
    let mut card = copy(b, print);
    let uid = card.uid;
    card.faceup = true;
    b.game.enter_score_area(card, side, false).unwrap();
    uid
}

#[test]
fn product_recall_pays_the_selected_printed_trash_cost_and_leaves_its_neighbor_rezzed() {
    for asset in [true, false] {
        let mut b = table();
        let a = live(&mut b, "regolith_mining_license", "new");
        let remote = site(&b, a);
        let u = live(&mut b, "ash_2x3zb9cy", &remote);
        let (target, survivor) = if asset { (a, u) } else { (u, a) };
        let value = piece(&b, target).id.card().trash.unwrap();
        play(&mut b, "product_recall");
        choose(&mut b, target);
        assert_eq!(b.game.corp.credits, 30 + value);
        assert!(has(&b.game.corp.discard, target));
        assert!(installed(&b, survivor) && piece(&b, survivor).rezzed);
    }
}

#[test]
fn operations_resolve_the_chosen_remote_copy_or_the_optional_decline() {
    for (print, skip, bank) in [
        ("extract", true, 33),
        ("extract", false, 36),
        ("back_channels", false, 39),
        ("hangeki", false, 30),
    ] {
        let mut b = table();
        let target = install(&mut b, "offworld_office", "new");
        let other = install(&mut b, "offworld_office", "new");
        b.game.piece_mut(target).unwrap().advancement = 3;
        b.game.this_turn.trashed_corp = true;
        let op = play(&mut b, print);
        if skip {
            decline(&mut b);
        } else {
            choose(&mut b, target);
        }
        if print == "hangeki" {
            boolean(&mut b, false);
            assert!(has(&b.game.runner.scored, op));
            assert!(installed(&b, target));
        } else {
            assert_eq!(b.game.corp.credits, bank, "{print}");
            assert_eq!(installed(&b, target), skip);
            assert_eq!(has(&b.game.corp.discard, target), !skip);
        }
        assert!(installed(&b, other));
    }
}

#[test]
fn accepting_hangeki_access_steals_the_target_and_removes_the_operation() {
    let mut b = table();
    b.game.this_turn.trashed_corp = true;
    let target = install(&mut b, "offworld_office", "new");
    install(&mut b, "ice_wall", "hq");
    let op = play(&mut b, "hangeki");
    choose(&mut b, target);
    boolean(&mut b, true);
    let frame = view::view(&b.game, Runner, &b.game.actions());
    assert_eq!(frame["accessing"]["id"], "offworld_office");
    assert_eq!(b.game.accessed_card(), Some(target));
    b.choose(|a| a["access"] == "steal");
    assert!(has(&b.game.runner.scored, target));
    assert!(has(&b.game.corp.removed, op));
}

#[test]
fn selected_forfeits_retain_the_office_and_only_news_cycle_repeats_its_income() {
    for (print, count) in [
        ("sacrifice", 1),
        ("24_7_news_cycle", 1),
        ("reboot_24_7_news_cycle", 3),
    ] {
        let mut b = table();
        b.game.bad_pub = 2;
        let office = score(&mut b, Corp, "offworld_office");
        let keep = score(&mut b, Corp, "hostile_takeover");
        let forfeit = if count == 1 {
            "hostile_takeover"
        } else {
            "domestic_sleepers"
        };
        let cards = (0..count)
            .map(|_| score(&mut b, Corp, forfeit))
            .collect::<Vec<_>>();
        play(&mut b, print);
        for &uid in &cards {
            choose(&mut b, uid);
        }
        let sacrifice = print == "sacrifice";
        if !sacrifice {
            choose(&mut b, office);
        }
        assert_eq!(
            b.game.corp.credits,
            if sacrifice { 31 } else { 37 },
            "{print}"
        );
        assert_eq!(b.game.bad_pub, if sacrifice { 1 } else { 2 });
        assert_eq!(b.game.corp.scored.len(), 2);
        assert!(has(&b.game.corp.scored, office));
        assert!(has(&b.game.corp.scored, keep));
        for uid in cards {
            assert!(!has(&b.game.corp.scored, uid));
        }
    }
}

#[test]
fn media_blitz_copies_the_selected_hand_size_modifier() {
    let mut b = table();
    let hub = score(&mut b, Runner, "superconducting_hub");
    score(&mut b, Runner, "offworld_office");
    play(&mut b, "media_blitz");
    choose(&mut b, hub);
    assert_eq!(b.game.hand_limit(Corp), 7);
}

#[test]
fn exchanging_agendas_moves_only_the_two_selected_copies() {
    let mut b = table();
    let office = score(&mut b, Corp, "offworld_office");
    let keep = score(&mut b, Corp, "hostile_takeover");
    let hostile = score(&mut b, Runner, "hostile_takeover");
    let other = score(&mut b, Runner, "hostile_takeover");
    b.game.runner.tags = 1;
    play(&mut b, "exchange_of_information");
    choose(&mut b, office);
    choose(&mut b, hostile);
    assert!(has(&b.game.corp.scored, hostile));
    assert!(has(&b.game.runner.scored, office));
    assert!(has(&b.game.corp.scored, keep));
    assert!(has(&b.game.runner.scored, other));
}

fn central(b: &mut Board, server: &str) {
    b.choose(|a| a["server"] == server || a["mode"] == server);
}

#[test]
fn each_central_offer_scores_only_if_the_runner_declines() {
    for server in ["rd", "hq", "archives"] {
        for accept in [true, false] {
            let mut b = table();
            let guard = install(&mut b, "ice_wall", server);
            let offer = play(&mut b, "an_offer_you_cant_refuse");
            exact(
                &mut b,
                Action::Runner(crate::runner::Choice::Assign(Some(server.into()))),
            );
            boolean(&mut b, accept);
            assert_eq!(has(&b.game.corp.scored, offer), !accept);
            if accept {
                assert_eq!(b.game.run.as_ref().unwrap().server, site(&b, guard));
            }
        }
    }
}

#[test]
fn reclaiming_subliminal_messaging_is_optional_at_turn_start() {
    for yes in [true, false] {
        let mut b = table();
        let op = discard(&mut b, "subliminal_messaging");
        through(&mut b, |b| {
            b.game.prompt.is_some_and(|p| p.source == op)
                || b.game.start_question().is_some_and(|q| q.source == op)
        });
        boolean(&mut b, yes);
        assert_eq!(has(&b.game.corp.hand, op), yes);
        assert_eq!(has(&b.game.corp.discard, op), !yes);
    }
}

#[test]
fn hyoubu_preserves_success_but_prevents_the_selected_central_breach() {
    for server in ["hq", "rd", "archives"] {
        let mut b = table();
        let lockdown = play(&mut b, "hyoubu_precog_manifold");
        central(&mut b, server);
        assert!(
            b.game
                .chosen_servers
                .iter()
                .any(|(uid, s)| *uid == lockdown && s == server)
        );
        turn(&mut b, Runner);
        b.run(server);
        through(&mut b, |b| {
            b.offers().iter().any(|a| a["pickPurpose"] == "psiBid")
        });
        amount(&mut b, 1);
        amount(&mut b, 0);
        assert_eq!(b.game.this_turn.successful.servers(), [server]);
        assert!(!b.game.this_turn.breached.iter().any(|s| s == server));
        assert!(b.accesses.is_empty());
    }
}

#[test]
fn sync_rerouting_charges_only_for_prevented_tags() {
    for pay in [false, true] {
        let mut b = table();
        play(&mut b, "sync_rerouting");
        turn(&mut b, Runner);
        let before = b.game.runner.credits;
        b.run("archives");
        boolean(&mut b, pay);
        assert_eq!(b.game.runner.tags, u16::from(!pay));
        assert_eq!(b.game.runner.credits, before - if pay { 4 } else { 0 });
    }
}

#[test]
fn observing_current_reacts_to_each_confirmed_runner_install() {
    for (print, profit) in [
        ("housekeeping", 0),
        ("targeted_marketing", 10),
        ("death_and_taxes", 1),
    ] {
        let mut b = table();
        let program = hand(&mut b, "cleaver");
        let extra = hand(&mut b, "sure_gamble");
        let chip = hand(&mut b, "akamatsu_mem_chip");
        b.game.runner.credits = 10;
        play(&mut b, print);
        if print == "targeted_marketing" {
            b.card("cleaver");
        }
        turn(&mut b, Runner);
        let before = b.game.corp.credits;
        play_copy(&mut b, program);
        if print == "housekeeping" {
            choose(&mut b, extra);
        }
        if print == "death_and_taxes" {
            boolean(&mut b, true);
            play_copy(&mut b, chip);
            boolean(&mut b, false);
        }
        assert!(installed(&b, program), "{print}");
        assert_eq!(has(&b.game.runner.discard, extra), print == "housekeeping");
        assert_eq!(has(&b.game.runner.hand, extra), print != "housekeeping");
        assert_eq!(b.game.corp.credits - before, profit, "{print}");
    }
}

#[test]
fn singularity_can_decline_both_death_and_taxes_rewards_together() {
    let mut b = table();
    let asset = install(&mut b, "pad_campaign", "new");
    let remote = site(&b, asset);
    let upgrade = install(&mut b, "bernice_mai", &remote);
    let event = hand(&mut b, "singularity");
    b.game.runner.credits = 10;
    play(&mut b, "death_and_taxes");
    turn(&mut b, Runner);
    let credits = b.game.corp.credits;
    play_copy(&mut b, event);
    through(&mut b, |b| {
        b.offers().iter().any(|a| a["mode"] == "skip-trashes")
    });
    b.choose(|a| a["mode"] == "skip-trashes");
    assert!(has(&b.game.corp.discard, asset));
    assert!(has(&b.game.corp.discard, upgrade));
    assert_eq!(b.game.corp.credits, credits);
}
