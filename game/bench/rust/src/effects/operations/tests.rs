use super::*;
use crate::{catalog::id, menu::test_game};

fn menu(g: &Game) -> Vec<Action> {
    let mut out = vec![];
    g.actions(&mut out);
    out
}

fn choose(g: &mut Game, f: impl Fn(&Action) -> bool) {
    let actions = menu(g);
    let a = actions
        .iter()
        .find(|a| f(a))
        .unwrap_or_else(|| panic!("{:?}: {actions:?}", g.phase));
    g.apply(*a).unwrap();
}

fn first(g: &mut Game) {
    choose(g, |a| a.kind == "play" && a.hand == Some(0));
}

#[test]
fn business_as_usual_can_clear_sandstone_without_purging_the_rig() {
    let mut g = test_game(Side::Corp, &["sandstone", "business_as_usual"], 3, 10);
    choose(&mut g, |a| a.hand == Some(0) && a.server == Some("rd"));
    let site = ("rd", true, 0);
    let ice = g.servers.get_mut(site).unwrap();
    ice.rezzed = true;
    ice.extra.virus = Some(6);
    choose(&mut g, |a| a.kind == "continue");
    choose(&mut g, |a| a.kind == "continue");
    g.points[1] = 3;
    first(&mut g);
    let mut only = g.clone();
    choose(&mut only, |a| a.mode == Some("remove-virus"));
    assert_eq!(menu(&only).len(), 1);
    choose(&mut only, |a| a.site == Some(site));
    assert_eq!(only.servers.get(site).unwrap().extra.virus, None);
    choose(&mut only, |a| a.answer == Some(false));
    assert_eq!(only.phase, Phase::Response);

    let mut runner = test_game(Side::Runner, &["conduit"], 4, 10);
    first(&mut runner);
    g.rig = runner.rig;
    g.rig.pieces[0].virus = Some(2);
    choose(&mut g, |a| a.mode == Some("remove-virus"));
    let actions = menu(&g);
    assert_eq!(actions.len(), 2);
    assert_eq!((actions[0].site, actions[1].rig), (Some(site), Some(0)));
    for (i, action) in actions.into_iter().enumerate() {
        assert_eq!(action.purpose, Some("purge"));
        let mut branch = g.clone();
        branch.apply(action).unwrap();
        let ice = branch.servers.get(site).unwrap();
        assert_eq!(ice.extra.virus, (i == 1).then_some(6));
        assert_eq!(branch.rig.pieces[0].virus, (i == 0).then_some(2));
    }
}

#[test]
fn simulation_reset_awards_one_clone_counter_for_the_whole_trash_batch() {
    let mut g = test_game(
        Side::Corp,
        &["simulation_reset", "spin_doctor", "spin_doctor"],
        3,
        10,
    );
    g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
    g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
    first(&mut g);
    let mut decline = g.clone();
    choose(&mut decline, |a| a.mode == Some("decline"));
    assert_eq!(decline.servers.clone_power, 0);
    choose(&mut g, |a| a.hand == Some(1));
    assert_eq!(g.servers.clone_power, 0);
    choose(&mut g, |a| a.hand == Some(0));
    assert_eq!(g.servers.clone_power, 1);
    for i in 0..2 {
        choose(&mut g, |a| a.archives == Some(i));
    }
    assert_eq!(g.servers.clone_power, 1);
    assert_eq!(g.deal.corp.hand.len(), 2);
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn simulation_reset_shuffles_even_if_hq_is_empty_or_the_corp_declines() {
    for decline in [false, true] {
        let mut g = test_game(Side::Corp, &["simulation_reset"], 3, 10);
        if decline {
            g.deal.corp.hand.push(id("hedge_fund").unwrap());
        }
        g.deal.corp.deck = ["ping", "spin_doctor", "palisade", "tithe"]
            .map(|s| id(s).unwrap())
            .to_vec();
        let mut expected = g.deal.corp.deck.clone();
        g.deal.chance.clone().shuffle(&mut expected);
        g.samples = Some(vec![]);
        first(&mut g);
        if decline {
            choose(&mut g, |a| a.mode == Some("decline"));
        }
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.corp.deck, expected);
        assert_eq!(g.samples.unwrap(), [4, 3, 2]);
    }
}

#[test]
fn peer_review_keeps_one_hidden_and_only_nonempty_reveals_consume_hyoubu() {
    for held in 0..=3 {
        let mut hand = vec!["peer_review"];
        hand.extend(std::iter::repeat_n("hedge_fund", held));
        let mut g = test_game(Side::Corp, &hand, 3, 4);
        g.identities[0] = id(crate::identity::HYOUBU).unwrap();
        first(&mut g);
        if held > 0 {
            assert_eq!(g.credits[0], 0);
            choose(&mut g, |a| a.hand == Some(0));
        }
        assert_eq!(g.credits[0], if held > 1 { 8 } else { 7 });
        crate::identity::reveal(&mut g);
        assert_eq!(g.credits[0], 8);
    }
}

#[test]
fn current_focus_group_and_touch_ups_reveal_even_when_naming_identity() {
    for name in ["focus_group", "touch_ups"] {
        let mut g = test_game(Side::Corp, &["offworld_office", name], 3, 10);
        g.identities[0] = id(crate::identity::HYOUBU).unwrap();
        g.deal.runner.hand = vec![id("mayfly").unwrap()];
        g.success = true;
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        choose(&mut g, |a| a.kind == "continue");
        choose(&mut g, |a| a.kind == "continue");
        first(&mut g);
        let site = ("remote1", false, 0);
        if name == "touch_ups" {
            choose(&mut g, |a| a.site == Some(site));
            assert_eq!(g.servers.get(site).unwrap().advancement, 2);
        }
        assert_eq!(menu(&g).len(), 4);
        g.menu_pool = Some(crate::menu_pool::Pool::Open);
        assert_eq!(menu(&g).len(), 10);
        let credits = g.credits[0];
        let mut miss = g.clone();
        choose(&mut miss, |a| a.runner_type == Some(9));
        assert_eq!(miss.phase, Phase::Response);
        assert_eq!(miss.credits[0], credits + 1);
        assert_eq!(miss.deal.runner.hand, g.deal.runner.hand);
        choose(&mut g, |a| a.runner_type == Some(2));
        if name == "touch_ups" {
            choose(&mut g, |a| a.stack_slot == Some(0));
            assert!(g.deal.runner.hand.is_empty());
        } else {
            choose(&mut g, |a| a.contribution == Some(1));
            choose(&mut g, |a| a.site == Some(site));
            assert_eq!(g.servers.get(site).unwrap().advancement, 1);
            assert_eq!(g.credits[0], credits);
        }
        assert_eq!(g.phase, Phase::Response);
    }
}

#[test]
fn current_game_over_can_name_identity_without_a_rig_target() {
    let mut g = test_game(Side::Corp, &["game_over"], 3, 15);
    g.rig.stole = true;
    first(&mut g);
    assert_eq!(menu(&g).len(), 4);
    g.menu_pool = Some(crate::menu_pool::Pool::Open);
    assert_eq!(menu(&g).len(), 5);
    assert_eq!(menu(&g)[4].mode, Some("identity"));
    choose(&mut g, |a| a.mode == Some("identity"));
    assert_eq!((g.bad_pub, g.phase), (1, Phase::Response));
}

#[test]
fn focus_group_reveals_before_quoting_the_payment_even_if_the_named_type_is_absent() {
    let mut g = test_game(Side::Corp, &["focus_group"], 3, 3);
    g.identities[0] = id(crate::identity::HYOUBU).unwrap();
    g.deal.runner.hand = vec![id("sure_gamble").unwrap()];
    g.success = true;
    first(&mut g);
    assert_eq!(g.credits[0], 0);
    let mut miss = g.clone();
    choose(&mut miss, |a| a.runner_type == Some(1));
    assert_eq!(miss.credits[0], 1);
    assert_eq!(miss.phase, Phase::Response);
    choose(&mut g, |a| a.runner_type == Some(0));
    assert_eq!(g.credits[0], 1);
    assert!(menu(&g).iter().any(|a| a.contribution == Some(1)));
}

#[test]
fn secure_and_protect_shuffles_once_after_an_empty_declined_or_successful_search() {
    let ice = id("palisade").unwrap();
    for (has_ice, take) in [(false, false), (true, false), (true, true)] {
        let mut g = test_game(Side::Corp, &["secure_and_protect"], 3, 10);
        g.identities[0] = id(crate::identity::HYOUBU).unwrap();
        g.deal.corp.deck = ["hedge_fund", "spin_doctor", "offworld_office"]
            .map(|s| id(s).unwrap())
            .to_vec();
        if has_ice {
            g.deal.corp.deck.insert(1, ice);
        }
        let mut expected = g.deal.corp.deck.clone();
        if take {
            expected.remove(1);
        }
        g.deal.chance.clone().shuffle(&mut expected);
        g.samples = Some(vec![]);
        first(&mut g);
        if has_ice {
            assert!(g.samples.as_ref().unwrap().is_empty());
            if take {
                choose(&mut g, |a| a.stack_slot == Some(1));
                assert_eq!(g.deal.corp.deck, expected);
                assert_eq!(g.credits[0], 10);
                choose(&mut g, |a| a.server == Some("hq"));
                assert_eq!(g.servers.get(("hq", true, 0)).unwrap().id, ice);
            } else {
                choose(&mut g, |a| a.mode == Some("decline"));
            }
        }
        assert_eq!(g.credits[0], if take { 10 } else { 9 });
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.corp.deck, expected);
        let samples: Vec<_> = (2..=expected.len()).rev().collect();
        assert_eq!(g.samples.unwrap(), samples);
    }
}

#[test]
fn enforcement_resumes_after_synapse_without_repeating_the_payment() {
    let mut g = test_game(Side::Corp, &["ip_enforcement", "palisade"], 3, 10);
    g.identities[0] = id("synapse_global_faster_than_thought").unwrap();
    g.tags = 3;
    let agenda = id("offworld_office").unwrap();
    g.scored[1].push(agenda);
    g.points[1] = 2;
    first(&mut g);
    choose(&mut g, |a| a.contribution == Some(2));
    assert_eq!((g.phase, g.tags, g.credits[0]), (Phase::Identity, 1, 8));
    assert_eq!(g.deal.corp.hand, [id("palisade").unwrap()]);
    choose(&mut g, |a| a.hand == Some(0));
    choose(&mut g, |a| a.server == Some("hq"));
    assert_eq!((g.phase, g.points[1]), (Phase::Effect, 2));
    choose(&mut g, |a| a.runner_score == Some(0));
    choose(&mut g, |a| a.server == Some("new"));
    assert_eq!((g.tags, g.credits[0], g.points[1]), (1, 8, 0));
    assert_eq!(g.discard[0], [id("ip_enforcement").unwrap()]);
    let installed = g.servers.get(("remote1", false, 0)).unwrap();
    assert_eq!((installed.id, installed.advancement), (agenda, 1));
}

#[test]
fn enforcement_holds_the_recovered_agenda_exactly_once_until_installation() {
    let mut g = test_game(Side::Corp, &["ip_enforcement"], 3, 10);
    let op = id("ip_enforcement").unwrap();
    let one = id("post_truth_dividend").unwrap();
    let two = id("offworld_office").unwrap();
    g.tags = 2;
    g.scored[1] = vec![one, two];
    g.points[1] = 3;
    first(&mut g);
    assert_eq!(g.clicks[0], 2);
    assert_eq!(g.deal.corp.hand, [op]);
    assert_eq!(crate::run::other_cards(&g, Side::Corp).count(), 0);
    assert_eq!(
        menu(&g)
            .iter()
            .map(|a| a.contribution.unwrap())
            .collect::<Vec<_>>(),
        [0, 1, 2]
    );
    let mut zero = g.clone();
    choose(&mut zero, |a| a.contribution == Some(0));
    assert_eq!(zero.discard[0], [op]);
    assert_eq!((zero.tags, zero.points[1]), (2, 3));
    choose(&mut g, |a| a.contribution == Some(1));
    assert_eq!(menu(&g).len(), 1);
    choose(&mut g, |a| a.runner_score == Some(0));
    assert_eq!((g.tags, g.points[1], g.credits[0]), (1, 2, 9));
    assert_eq!(g.scored[1], [two]);
    assert_eq!(
        crate::run::other_cards(&g, Side::Corp).collect::<Vec<_>>(),
        [op, one]
    );
    let mut bangun = g.clone();
    bangun.identities[0] = id(crate::identity::BANGUN).unwrap();
    choose(&mut bangun, |a| a.server == Some("new"));
    assert_eq!(bangun.phase, Phase::Identity);
    assert_eq!(bangun.resolving, Some(op));
    assert_eq!(
        bangun
            .servers
            .get(("remote1", false, 0))
            .unwrap()
            .advancement,
        0
    );
    for answer in [false, true] {
        let mut b = bangun.clone();
        choose(&mut b, |a| a.answer == Some(answer));
        let installed = b.servers.get(("remote1", false, 0)).unwrap();
        assert_eq!(
            (installed.id, installed.faceup_agenda, installed.advancement),
            (one, answer, 1)
        );
        assert_eq!(b.discard[0], [op]);
        assert_eq!(b.phase, Phase::Response);
    }
    choose(&mut g, |a| a.server == Some("new"));
    let p = g.servers.get(("remote1", false, 0)).unwrap();
    assert_eq!((p.id, p.advancement), (one, 1));
    assert_eq!(crate::run::other_cards(&g, Side::Corp).count(), 0);
    assert_eq!(g.discard[0], [op]);
}

#[test]
fn zwicky_resumes_planogram_in_order_and_can_supply_greasing_install_targets() {
    let identity = id("the_zwicky_group_invisible_hands").unwrap();
    for (mode, before, after) in [("gain", 0, 0), ("gain-draw", 0, 3), ("draw-gain", 3, 3)] {
        let mut g = test_game(Side::Corp, &["predictive_planogram"], 3, 5);
        g.identities[0] = identity;
        g.tags = 1;
        first(&mut g);
        choose(&mut g, |a| a.mode == Some(mode));
        assert_eq!(g.credits[0], 8);
        assert_eq!(g.deal.corp.hand.len(), before);
        assert_eq!(g.servers.agenda_id(), Some(identity));
        choose(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.deal.corp.hand.len(), after);
        assert_eq!(g.phase, Phase::Response);
    }
    let mut g = test_game(Side::Corp, &["greasing_the_palm"], 3, 3);
    g.identities[0] = identity;
    let ice = id("ping").unwrap();
    g.deal.corp.deck[0] = ice;
    first(&mut g);
    assert!(g.deal.corp.hand.is_empty());
    choose(&mut g, |a| a.answer == Some(true));
    choose(&mut g, |a| a.id == Some(ice));
    choose(&mut g, |a| a.server == Some("hq"));
    assert_eq!(g.servers.get(("hq", true, 0)).unwrap().id, ice);
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn zwicky_suspends_the_first_operation_before_discard_and_before_hansei_trash() {
    let fund = id("hedge_fund").unwrap();
    let identity = id("the_zwicky_group_invisible_hands").unwrap();
    for draw in [true, false] {
        let mut g = test_game(Side::Corp, &["hedge_fund", "hedge_fund"], 3, 5);
        g.identities[0] = identity;
        first(&mut g);
        assert_eq!((g.credits[0], g.clicks[0], g.resolving), (9, 2, Some(fund)));
        assert_eq!(g.servers.agenda_id(), Some(identity));
        assert!(g.discard[0].is_empty());
        choose(&mut g, |a| a.answer == Some(draw));
        assert_eq!(g.deal.corp.hand.len(), 1 + usize::from(draw));
        choose(&mut g, |a| a.kind == "continue");
        choose(&mut g, |a| a.kind == "continue");
        first(&mut g);
        assert_eq!((g.phase, g.credits[0]), (Phase::Response, 13));
        assert_eq!(g.discard[0], [fund, fund]);
    }
    let mut g = test_game(Side::Corp, &["hansei_review"], 3, 5);
    g.identities[0] = identity;
    let top = g.deal.corp.deck[0];
    first(&mut g);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(menu(&g)[0].id, Some(top));
    choose(&mut g, |a| a.hand == Some(0));
    assert_eq!(g.discard[0], [top, id("hansei_review").unwrap()]);
    assert_eq!(g.archives_public, [false, true]);
}

#[test]
fn kakurenbo_preserves_hq_slots_then_hides_archives_and_advances_the_copy() {
    let mut g = test_game(
        Side::Corp,
        &["kakurenbo", "offworld_office", "hedge_fund", "palisade"],
        3,
        10,
    );
    let office = id("offworld_office").unwrap();
    let hedge = id("hedge_fund").unwrap();
    let ping = id("ping").unwrap();
    g.archive(ping, true);
    first(&mut g);
    choose(&mut g, |a| a.hand == Some(1));
    assert_eq!(g.deal.corp.hand.len(), 3);
    assert!(!menu(&g).iter().any(|a| a.hand == Some(1)));
    choose(&mut g, |a| a.hand == Some(0));
    choose(&mut g, |a| a.mode == Some("decline"));
    assert_eq!(g.discard[0], [ping, hedge, office]);
    assert_eq!(g.archives_public, [false; 3]);
    choose(&mut g, |a| a.archives == Some(2));
    choose(&mut g, |a| a.server == Some("new"));
    let p = g.servers.get(("remote1", false, 0)).unwrap();
    assert_eq!((p.id, p.advancement, p.seen), (office, 2, false));
    assert_eq!(g.discard[0], [ping, hedge]);
    assert_eq!(g.servers.removed, [id("kakurenbo").unwrap()]);
}

#[test]
fn kakurenbo_orders_duplicate_receipts_before_hiding_archives_and_offering_install() {
    let plaza = "public_access_plaza";
    let mut g = test_game(Side::Corp, &["kakurenbo", plaza, plaza], 3, 10);
    g.archive(id("ping").unwrap(), true);
    first(&mut g);
    choose(&mut g, |a| a.hand == Some(1));
    choose(&mut g, |a| a.hand == Some(0));
    assert!(g.deal.corp.hand.is_empty());
    assert_eq!(g.archives_public, [true, false, false]);
    let order = menu(&g);
    assert_eq!(order.len(), 2);
    for (index, a) in order.into_iter().enumerate() {
        assert_eq!((a.purpose, a.trigger), (Some("order"), Some("trash")));
        assert_eq!(a.archives, Some(index + 1));
        let mut branch = g.clone();
        branch.apply(a).unwrap();
        assert_eq!(branch.archives_public, [false; 3]);
        let install = menu(&branch);
        assert_eq!(install.len(), 3);
        assert_eq!(install[0].archives, Some(1));
        assert_eq!(install[1].archives, Some(2));
        assert!(install.iter().all(|a| a.purpose == Some("install")));
        branch.apply(install[index]).unwrap();
        choose(&mut branch, |a| a.server == Some("new"));
        let p = branch.servers.get(("remote1", false, 0)).unwrap();
        assert_eq!((p.id, p.advancement), (id(plaza).unwrap(), 2));
    }
}

#[test]
fn kakurenbo_charges_clones_once_per_batch_and_never_for_an_empty_selection() {
    let mut g = test_game(Side::Corp, &["kakurenbo", "ping", "hedge_fund"], 3, 10);
    g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
    first(&mut g);
    let mut skip = g.clone();
    choose(&mut skip, |a| a.mode == Some("decline"));
    assert_eq!(skip.servers.clone_power, 0);
    choose(&mut g, |a| a.hand == Some(1));
    choose(&mut g, |a| a.hand == Some(0));
    assert_eq!(g.servers.clone_power, 1);
    assert_eq!(
        g.discard[0],
        [id("hedge_fund").unwrap(), id("ping").unwrap()]
    );
}

#[test]
fn kakurenbo_waits_for_teia_and_shelter_then_advances_only_the_original_root() {
    let mut g = test_game(Side::Runner, &["lago_paranoa_shelter"], 4, 10);
    first(&mut g);
    g.deal.runner.deck = vec![id("sure_gamble").unwrap(); 2];
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.phase = Phase::Action;
    g.clicks[0] = 3;
    g.credits[0] = 10;
    g.deal.corp.hand = ["palisade", "kakurenbo", "diviner"]
        .map(|key| id(key).unwrap())
        .to_vec();
    let ice = menu(&g)
        .into_iter()
        .find(|a| a.hand == Some(0) && a.server == Some("new"))
        .unwrap();
    servers::install(&mut g, ice).unwrap();
    g.serial += 1;
    g.clicks[0] = 3;
    g.acted = false;
    g.identities[0] = id("a_teia_ip_recovery").unwrap();
    g.archive(id("regolith_mining_license").unwrap(), true);
    first(&mut g);
    choose(&mut g, |a| a.mode == Some("decline"));
    choose(&mut g, |a| a.archives == Some(0));
    choose(&mut g, |a| a.server == Some("new"));
    assert_eq!(g.phase, Phase::Teia);
    let site = ("remote2", false, 0);
    for accept in [false, true] {
        let mut branch = g.clone();
        if accept {
            choose(&mut branch, |a| a.fixed_server == Some("remote1"));
            assert_eq!((branch.phase, branch.side), (Phase::Replace, Side::Corp));
            choose(&mut branch, |a| a.mode == Some("decline"));
        } else {
            choose(&mut branch, |a| a.mode == Some("decline"));
        }
        assert_eq!(
            (branch.phase, branch.side),
            (Phase::RigChoice, Side::Runner)
        );
        assert_eq!(branch.resolving, id("kakurenbo").ok());
        assert_eq!(branch.servers.get(site).unwrap().advancement, 0);
        choose(&mut branch, |a| a.answer == Some(accept));
        assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
        assert_eq!(branch.servers.get(site).unwrap().advancement, 2);
        assert_eq!(branch.servers.removed, [id("kakurenbo").unwrap()]);
        assert_eq!(branch.deal.runner.hand.len(), usize::from(accept));
        if accept {
            let bonus = branch.servers.get(("remote1", true, 1)).unwrap();
            assert_eq!((bonus.id, bonus.advancement), (id("diviner").unwrap(), 0));
        }
    }
}

#[test]
fn big_deal_completes_after_the_optional_send_a_message_rez() {
    let mut g = test_game(Side::Corp, &["pharos", "send_a_message", "big_deal"], 3, 20);
    for server in ["rd", "new"] {
        let a = menu(&g)
            .into_iter()
            .find(|a| a.hand == Some(0) && a.server == Some(server))
            .unwrap();
        servers::install(&mut g, a).unwrap();
    }
    let site = ("remote1", false, 0);
    g.servers.get_mut(site).unwrap().advancement = 1;
    first(&mut g);
    choose(&mut g, |a| a.site == Some(site));
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.phase, Phase::Agenda);
    assert_eq!(g.resolving, id("big_deal").ok());
    assert_eq!(g.points[0], 3);
    for rez in [false, true] {
        let mut branch = g.clone();
        choose(&mut branch, |a| {
            if rez {
                a.id == id("pharos").ok()
            } else {
                a.mode == Some("decline")
            }
        });
        assert_eq!((branch.phase, branch.clicks[0]), (Phase::End, 0));
        assert!(branch.resolving.is_none());
        assert_eq!(branch.servers.removed, [id("big_deal").unwrap()]);
        assert_eq!(branch.servers.get(("rd", true, 0)).unwrap().rezzed, rez);
        assert_eq!(branch.credits[0], g.credits[0]);
    }
}

#[test]
fn trust_operation_installs_ice_without_paying_any_additional_cost() {
    for name in ["piranhas", "valentao", "bloop", "biawak"] {
        for tags in [1, 2] {
            let mut g = test_game(Side::Corp, &["trust_operation"], 3, 0);
            g.tags = tags;
            let score = id("offworld_office").unwrap();
            g.scored[0].push(score);
            g.archive(id(name).unwrap(), false);
            first(&mut g);
            choose(&mut g, |a| a.archives == Some(0));
            choose(&mut g, |a| a.server == Some("new"));
            let p = g.servers.get(("remote1", true, 0)).unwrap();
            assert_eq!(p.id, id(name).unwrap());
            assert!(p.rezzed);
            assert_eq!(
                (g.phase, g.tags, g.bad_pub, g.credits[0]),
                (Phase::Response, tags, 0, 0)
            );
            assert_eq!(g.scored[0], [score]);
        }
    }
}

#[test]
fn trust_operation_waives_the_rez_cost_and_reveals_an_agenda_instead() {
    for name in ["regolith_mining_license", "offworld_office"] {
        let mut g = test_game(Side::Corp, &["trust_operation"], 3, 0);
        g.tags = 1;
        g.archive(id(name).unwrap(), false);
        first(&mut g);
        choose(&mut g, |a| a.archives == Some(0));
        choose(&mut g, |a| a.server == Some("new"));
        let p = g.servers.get(("remote1", false, 0)).unwrap();
        assert_eq!(p.id, id(name).unwrap());
        assert!(p.seen);
        assert_eq!(
            (p.rezzed, p.credit),
            if name == "offworld_office" {
                (false, 0)
            } else {
                (true, 15)
            }
        );
        assert_eq!((g.credits[0], g.clicks[0]), (0, 2));
    }
}

#[test]
fn trust_waits_for_bangun_and_grid_in_either_order_before_revealing_the_agenda() {
    let mut g = test_game(
        Side::Corp,
        &["tranquility_home_grid", "trust_operation"],
        3,
        10,
    );
    let op = id("trust_operation").unwrap();
    let agenda = id("offworld_office").unwrap();
    let target = ("remote1", false, 1);
    g.identities[0] = id(crate::identity::BANGUN).unwrap();
    choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
    choose(&mut g, |a| a.kind == "rez");
    // The Grid was installed and rezzed on a previous turn.
    g.serial += 2;
    g.phase = Phase::Action;
    g.tags = 1;
    g.archive(agenda, false);
    first(&mut g);
    choose(&mut g, |a| a.archives == Some(0));
    choose(&mut g, |a| a.server == Some("remote1"));
    choose(&mut g, |a| a.mode == Some("decline"));
    let order = menu(&g);
    assert_eq!(order.len(), 2);
    assert_eq!(order[0].id, Some(g.identities[0]));
    assert_eq!(order[1].site, Some(("remote1", false, 0)));
    assert!(order.iter().all(|a| a.trigger == Some("install")));
    let credits = g.credits[0];
    for first in order {
        let mut b = g.clone();
        b.apply(first).unwrap();
        for grid in [first.site.is_some(), first.site.is_none()] {
            assert_eq!(b.resolving, Some(op));
            assert!(!b.servers.get(target).unwrap().seen);
            if grid {
                choose(&mut b, |a| a.first_option == Some(true));
            } else {
                choose(&mut b, |a| a.answer == Some(false));
            }
        }
        let p = b.servers.get(target).unwrap();
        assert_eq!(p.id, agenda);
        assert!(p.seen && !p.faceup_agenda);
        assert_eq!(
            (b.phase, b.side, b.credits[0]),
            (Phase::Response, Side::Corp, credits + 2)
        );
        assert_eq!(b.discard[0], [op]);
        assert!(b.resolving.is_none());
    }
}

#[test]
fn mitosis_advances_only_its_own_installs_after_teia_accepts_or_declines() {
    let mut g = test_game(
        Side::Corp,
        &[
            "mitosis",
            "fujii_asset_retrieval",
            "afshar",
            "regolith_mining_license",
        ],
        3,
        7,
    );
    g.identities[0] = id("a_teia_ip_recovery").unwrap();
    first(&mut g);
    choose(&mut g, |a| a.hand == Some(0));
    let first = ("remote1", false, 0);
    assert_eq!(g.phase, Phase::Teia);
    assert_eq!(g.servers.get(first).unwrap().advancement, 0);

    let mut bonus = g.clone();
    choose(&mut bonus, |a| a.hand == Some(0));
    assert_eq!(bonus.phase, Phase::Response);
    assert!(bonus.resolving.is_none());
    assert_eq!(bonus.servers.get(first).unwrap().advancement, 2);
    let ice = bonus.servers.get(("remote2", true, 0)).unwrap();
    assert_eq!((ice.advancement, ice.extra.mitosis), (0, false));

    choose(&mut g, |a| a.mode == Some("decline"));
    assert_eq!(g.phase, Phase::Effect);
    assert_eq!(g.servers.get(first).unwrap().advancement, 0);
    choose(&mut g, |a| a.hand == Some(1));
    assert_eq!(g.phase, Phase::Response);
    for site in [first, ("remote2", false, 0)] {
        let p = g.servers.get(site).unwrap();
        assert_eq!((p.advancement, p.extra.mitosis), (2, true));
    }
}

#[test]
fn mitosis_defers_both_advances_and_locks_rez_and_score_for_only_this_turn() {
    let mut g = test_game(
        Side::Corp,
        &["mitosis", "post_truth_dividend", "regolith_mining_license"],
        3,
        7,
    );
    first(&mut g);
    choose(&mut g, |a| {
        a.hand == Some(0) && a.fixed_server == Some("new")
    });
    let first_site = ("remote1", false, 0);
    assert_eq!(g.servers.get(first_site).unwrap().advancement, 0);
    let mut single = g.clone();
    choose(&mut single, |a| a.mode == Some("decline"));
    assert_eq!(single.servers.get(first_site).unwrap().advancement, 2);
    assert_eq!(single.deal.corp.hand.len(), 1);
    choose(&mut g, |a| a.hand == Some(0));
    for site in [first_site, ("remote2", false, 0)] {
        assert_eq!(g.servers.get(site).unwrap().advancement, 2);
    }
    assert_eq!((g.clicks[0], g.credits[0]), (1, 4));
    assert!(!menu(&g).iter().any(|a| matches!(a.kind, "rez" | "score")));
    g.serial += 2;
    for kind in ["rez", "score"] {
        assert!(menu(&g).iter().any(|a| a.kind == kind));
    }
}

#[test]
fn nested_commandments_keep_both_parents_visible_but_only_first_can_gain_a_click() {
    let mut g = test_game(
        Side::Corp,
        &[
            "sudden_commandment",
            "sudden_commandment",
            "predictive_planogram",
        ],
        3,
        6,
    );
    g.points[0] = 3;
    let mandate = id("sudden_commandment").unwrap();
    let plan = id("predictive_planogram").unwrap();
    g.deal.corp.deck = vec![id("ping").unwrap(); 4];
    first(&mut g);
    choose(&mut g, |a| a.id == Some(mandate));
    assert_eq!(g.clicks[0], 2);
    assert!(g.deal.corp.deck.is_empty());
    choose(&mut g, |a| a.id == Some(plan));
    let other = |g: &Game| crate::run::other_cards(g, Side::Corp).collect::<Vec<_>>();
    assert_eq!(other(&g), [mandate, mandate, plan]);
    assert!(g.discard[0].is_empty());
    choose(&mut g, |a| a.mode == Some("gain"));
    assert_eq!(g.discard[0], [plan, mandate]);
    assert_eq!(other(&g), [mandate]);
    assert_eq!(g.credits[0], 7);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.discard[0], [plan, mandate, mandate]);
    assert!(other(&g).is_empty());
    assert_eq!(
        (g.phase, g.clicks[0], g.credits[0]),
        (Phase::Response, 3, 4)
    );
}

#[test]
fn nuvem_child_income_can_pay_for_commandment_but_parent_income_is_too_late() {
    let mut g = test_game(Side::Corp, &["sudden_commandment", "napd_cordon"], 3, 2);
    g.identities[0] = id("nuvem_sa_law_of_the_land").unwrap();
    g.points[0] = 3;
    let parent = id("sudden_commandment").unwrap();
    let lockdown = id("napd_cordon").unwrap();
    let top = id("palisade").unwrap();
    g.deal.corp.deck = vec![top; 4];
    first(&mut g);
    choose(&mut g, |a| a.id == Some(lockdown));
    assert_eq!((g.phase, g.credits[0]), (Phase::Identity, 1));
    let in_play = |g: &Game| crate::run::other_cards(g, Side::Corp).collect::<Vec<_>>();
    assert_eq!(in_play(&g), [parent, lockdown]);
    let mut late = g.clone();
    choose(&mut late, |a| a.answer == Some(false));
    assert_eq!(late.discard[0], [parent]);
    choose(&mut late, |a| a.answer == Some(true));
    assert_eq!(
        (late.phase, late.clicks[0], late.credits[0]),
        (Phase::Response, 2, 3)
    );

    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!((g.phase, g.credits[0]), (Phase::Effect, 3));
    assert_eq!(in_play(&g), [parent, lockdown]);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!((g.phase, g.clicks[0]), (Phase::Identity, 3));
    assert_eq!(in_play(&g), [lockdown]);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!((g.phase, g.credits[0]), (Phase::Response, 0));
    assert_eq!(g.discard[0], [top, parent, top]);
}

#[test]
fn pivot_terminal_loses_clicks_between_child_and_parent_play_windows() {
    let mut g = test_game(Side::Corp, &["pivot"], 3, 5);
    g.identities[0] = id("nuvem_sa_law_of_the_land").unwrap();
    g.points[1] = 3;
    g.rig.stole = true;
    let oppo = id("oppo_research").unwrap();
    let pivot = id("pivot").unwrap();
    let top = id("tithe").unwrap();
    g.deal.corp.deck = vec![oppo, top];
    first(&mut g);
    choose(&mut g, |a| a.stack_slot == Some(0));
    choose(&mut g, |a| a.id == Some(oppo));
    assert_eq!((g.phase, g.clicks[0], g.tags), (Phase::Identity, 1, 2));
    assert_eq!(g.discard[0], [oppo]);
    // If the child takes the last card the parent has no decision to offer.
    let mut empty = g.clone();
    choose(&mut empty, |a| a.answer == Some(true));
    assert_eq!((empty.phase, empty.clicks[0]), (Phase::End, 0));
    assert_eq!(empty.discard[0], [oppo, top, pivot]);

    choose(&mut g, |a| a.answer == Some(false));
    assert_eq!((g.phase, g.clicks[0]), (Phase::Identity, 0));
    assert_eq!(g.discard[0], [oppo, pivot]);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.phase, Phase::End);
    assert_eq!(g.discard[0], [oppo, pivot, top]);
}

#[test]
fn pivot_plays_a_fetched_operation_with_no_extra_base_click() {
    let mut g = test_game(Side::Corp, &["pivot"], 3, 6);
    g.points[1] = 3;
    let hedge = id("hedge_fund").unwrap();
    g.deal.corp.deck = vec![hedge];
    first(&mut g);
    choose(&mut g, |a| a.stack_slot == Some(0));
    choose(&mut g, |a| a.hand == Some(0));
    assert_eq!((g.credits[0], g.clicks[0]), (9, 1));
    assert_eq!(g.discard[0], [hedge, id("pivot").unwrap()]);
    assert!(g.delayed.operation_parents.is_empty());
}

#[test]
fn operation_waits_for_a_runner_damage_reaction_before_archiving() {
    let mut g = test_game(Side::Corp, &["measured_response"], 3, 10);
    let op = id("measured_response").unwrap();
    g.success = true;
    g.points[1] = 4;
    g.credits[1] = 0;
    g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
    g.deal.runner.hand.push(id("strike_fund").unwrap());
    first(&mut g);
    assert_eq!((g.phase, g.resolving), (Phase::Damage, Some(op)));
    assert!(g.discard[0].is_empty());
    assert_eq!(g.discard[1].len(), 4);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!((g.credits[1], g.resolving), (2, None));
    assert_eq!(g.discard[0], [op]);
}

#[test]
fn caveat_emptor_rewards_stack_and_offset_before_the_next_turn() {
    let mut g = test_game(Side::Corp, &["caveat_emptor"], 3, 10);
    g.delayed.next_clicks = -1;
    first(&mut g);
    let paid = g.credits[0];
    for (i, (reward, change)) in [(6, -2), (10, 0)].into_iter().enumerate() {
        let mut t = g.clone();
        t.apply(menu(&t)[i]).unwrap();
        assert_eq!(
            (t.credits[0], t.delayed.next_clicks),
            (paid + reward, change)
        );
    }
}

#[test]
fn oppo_research_checks_threat_and_affordability_after_reality_plus() {
    let mut g = test_game(Side::Corp, &["oppo_research"], 3, 5);
    g.rig.stole = true;
    g.identities[0] = id("nbn_reality_plus").unwrap();
    g.points[1] = 3;
    first(&mut g);
    assert_eq!((g.phase, g.tags, g.credits[0]), (Phase::Identity, 2, 3));
    let mut draw = g.clone();
    choose(&mut draw, |a| a.mode == Some("draw"));
    assert_eq!((draw.phase, draw.tags, draw.credits[0]), (Phase::End, 2, 3));
    choose(&mut g, |a| a.mode == Some("gain"));
    assert_eq!((g.phase, g.clicks[0]), (Phase::Effect, 2));
    assert_eq!(menu(&g)[0].purpose, Some("optional"));
    let mut decline = g.clone();
    choose(&mut decline, |a| a.answer == Some(false));
    assert_eq!((decline.tags, decline.credits[0]), (2, 5));
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!((g.phase, g.tags, g.credits[0]), (Phase::End, 4, 0));
    assert_eq!(g.clicks[0], 0);
    assert_eq!(g.discard[0], [id("oppo_research").unwrap()]);

    let mut rich = test_game(Side::Corp, &["oppo_research"], 3, 12);
    rich.rig.stole = true;
    rich.points[0] = 2;
    let mut early = rich.clone();
    first(&mut early);
    assert_eq!((early.phase, early.tags), (Phase::End, 2));
    rich.points[0] = 3;
    first(&mut rich);
    choose(&mut rich, |a| a.answer == Some(true));
    assert_eq!((rich.phase, rich.tags, rich.credits[0]), (Phase::End, 4, 5));
}

#[test]
fn reanimation_confirms_additional_cost_even_with_no_legal_bloop_target() {
    for name in ["bloop", "valentao", "piranhas"] {
        let mut g = test_game(Side::Corp, &["reanimation_protocol"], 3, 2);
        g.archive(id(name).unwrap(), true);
        first(&mut g);
        choose(&mut g, |a| a.archives == Some(0));
        choose(&mut g, |a| a.server == Some("hq"));
        choose(&mut g, |a| a.contribution == Some(0));
        let site = ("hq", true, 0);
        assert_eq!(
            menu(&g).iter().map(|a| a.answer).collect::<Vec<_>>(),
            [Some(true), Some(false)]
        );
        assert!(!g.servers.get(site).unwrap().rezzed);
        for accept in [false, true] {
            let mut b = g.clone();
            choose(&mut b, |a| a.answer == Some(accept));
            let p = b.servers.get(site).unwrap();
            let paid = accept && name != "bloop";
            assert!(p.seen);
            assert_eq!(p.rezzed, paid);
            assert_eq!(b.credits[0], 0);
            assert_eq!(b.bad_pub, u8::from(paid));
            assert_eq!(b.phase, Phase::Response);
            assert!(b.resolving.is_none());
        }
    }
}

#[test]
fn reanimation_resumes_after_saci_order_then_takes_publicity_for_bloop() {
    let mut g = test_game(Side::Corp, &["echo", "reanimation_protocol"], 3, 5);
    choose(&mut g, |a| a.hand == Some(0) && a.server == Some("rd"));
    let host = ("rd", true, 0);
    for _ in 0..2 {
        crate::rig::place(&mut g, id("saci").unwrap(), 0, Some(host)).unwrap();
    }
    g.servers.get_mut(host).unwrap().rezzed = true;
    g.archive(id("bloop").unwrap(), true);
    choose(&mut g, |a| a.kind == "continue");
    choose(&mut g, |a| a.kind == "continue");
    first(&mut g);
    choose(&mut g, |a| a.archives == Some(0));
    choose(&mut g, |a| a.server == Some("hq"));
    choose(&mut g, |a| a.contribution == Some(0));
    choose(&mut g, |a| a.answer == Some(true));
    let before = g.credits;
    choose(&mut g, |a| a.site == Some(host));
    let site = ("hq", true, 0);
    assert!(!g.servers.get(host).unwrap().rezzed);
    assert!(!g.servers.get(site).unwrap().rezzed);
    assert_eq!(g.bad_pub, 0);
    let order = menu(&g);
    assert_eq!(order.len(), 2);
    for action in order {
        assert_eq!(action.trigger, Some("derez"));
        let mut b = g.clone();
        b.apply(action).unwrap();
        assert_eq!(b.credits, [before[0], before[1] + 6]);
        assert!(b.servers.get(site).unwrap().rezzed);
        assert_eq!((b.bad_pub, b.phase), (1, Phase::Response));
        assert!(b.resolving.is_none());
    }
}

#[test]
fn reanimation_returns_to_publicity_after_biawak_forfeits_or_declines() {
    let mut g = test_game(Side::Corp, &["reanimation_protocol"], 3, 6);
    g.archive(id("biawak").unwrap(), true);
    g.scored[0].push(id("offworld_office").unwrap());
    g.points[0] = 2;
    first(&mut g);
    choose(&mut g, |a| a.archives == Some(0));
    choose(&mut g, |a| a.server == Some("hq"));
    choose(&mut g, |a| a.contribution == Some(0));
    for decline in [false, true] {
        let mut b = g.clone();
        choose(&mut b, |a| {
            if decline {
                a.mode == Some("decline")
            } else {
                a.corp_score == Some(0)
            }
        });
        assert_eq!((b.bad_pub, b.phase), (1, Phase::Response));
        assert_eq!(b.credits[0], if decline { 0 } else { 4 });
        assert_eq!(b.points[0], if decline { 2 } else { 0 });
        assert!(b.servers.get(("hq", true, 0)).unwrap().rezzed);
    }
}

#[test]
fn reanimation_offers_replacements_first_and_reveals_only_the_unaffordable_new_copy() {
    let mut g = test_game(Side::Corp, &["pharos", "reanimation_protocol"], 3, 3);
    let ice = id("pharos").unwrap();
    g.archive(ice, true);
    choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
    g.servers.sites[3].ice[0].advancement = 1;
    choose(&mut g, |a| a.kind == "continue");
    choose(&mut g, |a| a.kind == "continue");
    first(&mut g);
    choose(&mut g, |a| a.archives == Some(0));
    choose(&mut g, |a| a.server == Some("remote1"));
    assert_eq!(g.phase, Phase::Replace);
    let mut replace = g.clone();
    choose(&mut replace, |a| a.site == Some(("remote1", true, 0)));
    assert!(replace.servers.sites[3].ice.is_empty());
    assert_eq!(menu(&replace)[0].contribution, Some(0));
    choose(&mut replace, |a| a.contribution == Some(0));
    assert_eq!(replace.servers.sites[3].ice.len(), 1);
    assert!(replace.servers.sites[3].ice[0].rezzed);
    assert_eq!((replace.bad_pub, replace.credits[0]), (1, 1));

    choose(&mut g, |a| a.mode == Some("decline"));
    assert_eq!(menu(&g)[0].contribution, Some(1));
    assert_eq!(menu(&g)[1].contribution, Some(0));
    choose(&mut g, |a| a.contribution == Some(5));
    let ice = &g.servers.sites[3].ice;
    assert_eq!(
        (ice.len(), ice[0].advancement, ice[1].advancement),
        (2, 1, 0)
    );
    assert!(!ice[0].seen && ice[1].seen && !ice[1].rezzed);
    assert_eq!((g.bad_pub, g.credits[0], g.phase), (0, 1, Phase::Response));
}

#[test]
fn nuvem_pays_on_cultivate_trash_before_recovery_and_only_once() {
    let mut g = test_game(Side::Corp, &["cultivate"], 3, 5);
    g.identities[0] = id("nuvem_sa_law_of_the_land").unwrap();
    g.deal.corp.deck = ["palisade", "winchester", "tithe"]
        .map(|name| id(name).unwrap())
        .to_vec();
    first(&mut g);
    assert_eq!(g.credits[0], 5);
    choose(&mut g, |a| a.id == id("winchester").ok());
    assert_eq!(menu(&g)[0].purpose, Some("recover"));
    assert_eq!(g.credits[0], 7);
    assert_eq!(g.archives_public, [false]);
    choose(&mut g, |a| a.id == id("palisade").ok());
    choose(&mut g, |a| a.purpose == Some("order"));
    assert_eq!(g.phase, Phase::Identity);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.phase, Phase::Response);
    assert_eq!(g.credits[0], 7);
    assert_eq!(g.archives_public, [false, true, false]);
}

#[test]
fn protection_counts_only_distinct_faceup_types_before_the_operation_is_archived() {
    let mut g = test_game(Side::Corp, &["armed_asset_protection"], 3, 2);
    g.archive(id("palisade").unwrap(), true);
    g.archive(id("tithe").unwrap(), true);
    g.archive(id("offworld_office").unwrap(), false);
    let mut public = g.clone();
    public.archives_public[2] = true;
    first(&mut g);
    first(&mut public);
    assert_eq!((g.credits[0], public.credits[0]), (4, 7));
    assert_eq!(g.discard[0].len(), 4);
}

#[test]
fn synapse_waits_for_the_selected_install_before_taking_credits() {
    let mut g = test_game(Side::Corp, &["bigger_picture", "offworld_office"], 3, 1);
    g.identities[0] = id("synapse_global_faster_than_thought").unwrap();
    g.tags = 2;
    g.credits[1] = 7;
    first(&mut g);
    choose(&mut g, |a| a.mode == Some("take"));
    let mut keep = g.clone();
    choose(&mut keep, |a| a.contribution == Some(0));
    assert_eq!(
        (keep.phase, keep.tags, keep.credits),
        (Phase::Response, 2, [1, 7])
    );
    assert_ne!(keep.identity.corp_used, Some(keep.serial));
    choose(&mut g, |a| a.contribution == Some(2));
    assert_eq!((g.phase, g.tags, g.credits), (Phase::Identity, 0, [1, 7]));
    let mut declined = g.clone();
    choose(&mut declined, |a| a.mode == Some("decline"));
    assert_eq!(declined.credits, [8, 0]);
    choose(&mut g, |a| a.hand == Some(0));
    assert_eq!(g.credits, [1, 7]);
    choose(&mut g, |a| a.server == Some("new"));
    assert_eq!((g.phase, g.credits), (Phase::Response, [8, 0]));
    assert_eq!(g.discard[0], [id("bigger_picture").unwrap()]);
    assert!(g.servers.sites[3].root[0].seen);
}

#[test]
fn bigger_picture_triggers_zwicky_only_for_a_positive_transfer() {
    for pool in [0, 3] {
        let mut g = test_game(Side::Corp, &["bigger_picture"], 3, 1);
        g.identities[0] = id("the_zwicky_group_invisible_hands").unwrap();
        g.tags = 1;
        g.credits[1] = pool;
        first(&mut g);
        choose(&mut g, |a| a.mode == Some("take"));
        choose(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits, [1 + pool, 0]);
        if pool > 0 {
            assert_eq!(g.servers.agenda_id(), Some(g.identities[0]));
            choose(&mut g, |a| a.answer == Some(false));
        }
        assert_eq!(g.phase, Phase::Response);
    }
}

#[test]
fn bigger_picture_does_not_pay_valentina_when_the_corp_removes_a_tag() {
    let mut g = test_game(Side::Runner, &["valentina_ferreira_carvalho"], 4, 10);
    first(&mut g);
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.phase = Phase::Action;
    g.deal.corp.hand = vec![id("bigger_picture").unwrap()];
    g.clicks[0] = 3;
    g.credits = [2, 4];
    g.tags = 1;
    first(&mut g);
    choose(&mut g, |a| a.mode == Some("take"));
    choose(&mut g, |a| a.contribution == Some(1));
    assert_eq!((g.tags, g.credits), (0, [6, 0]));
}

#[test]
fn backroom_pays_a_tag_and_wins_without_becoming_a_scored_agenda_trigger() {
    let mut g = test_game(Side::Corp, &["backroom_machinations"], 1, 2);
    g.tags = 1;
    g.points[0] = i16::from(g.goal(Side::Corp)) - 1;
    first(&mut g);
    assert_eq!(g.winner, Some(Side::Corp));
    assert_eq!((g.tags, g.scored_this_turn), (0, 0));
    assert_eq!(g.scored[0], [id("backroom_machinations").unwrap()]);
    assert!(g.discard[0].is_empty());
}

#[test]
fn prana_only_intercepts_net_damage_even_after_a_payment_or_tag_removal_choice() {
    let setup = |op| {
        let mut g = test_game(Side::Corp, &["prana_condenser", op, "palisade"], 3, 20);
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        choose(&mut g, |a| a.kind == "rez");
        for _ in 0..2 {
            choose(&mut g, |a| a.kind == "continue");
        }
        g.tags = 1;
        g.success = true;
        g.points[1] = 4;
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 5];
        g
    };
    for (op, credits, synapse) in [
        ("measured_response", 2, false),
        ("measured_response", 8, false),
        ("end_of_the_line", 2, false),
        ("end_of_the_line", 2, true),
    ] {
        let mut g = setup(op);
        g.credits[1] = credits;
        if synapse {
            g.identities[0] = id("synapse_global_faster_than_thought").unwrap();
        }
        first(&mut g);
        if credits == 8 {
            assert_eq!(g.side, Side::Runner);
            choose(&mut g, |a| a.answer == Some(false));
        } else if synapse {
            choose(&mut g, |a| a.mode == Some("decline"));
        }
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!(g.discard[1].len(), 4);
        assert_eq!(g.discard[0], [id(op).unwrap()]);
    }

    let mut net = setup("mindscaping");
    first(&mut net);
    choose(&mut net, |a| a.mode == Some(DAMAGE));
    assert_eq!((net.phase, net.side), (Phase::Damage, Side::Corp));
    choose(&mut net, |a| a.answer == Some(true));
    assert_eq!(net.deal.runner.hand.len(), 5);
    assert_eq!(net.servers.sites[3].root[0].power, 1);
}

#[test]
fn measured_response_allows_preventing_a_flatline_at_exactly_eight_credits() {
    let mut g = test_game(Side::Corp, &["measured_response"], 1, 5);
    g.success = true;
    g.points[1] = 4;
    g.deal.runner.hand.truncate(3);
    g.credits[1] = 8;
    first(&mut g);
    assert_eq!(g.side, Side::Runner);
    let mut pay = g.clone();
    choose(&mut pay, |a| a.answer == Some(true));
    assert_eq!(
        (pay.phase, pay.side, pay.credits[1]),
        (Phase::Response, Side::Corp, 0)
    );
    choose(&mut g, |a| a.answer == Some(false));
    assert_eq!((g.winner, g.reason), (Some(Side::Corp), Some("flatline")));
    assert_eq!(g.deal.runner.hand, pay.deal.runner.hand);
}

#[test]
fn stronger_policing_reduces_only_the_next_runner_allotment() {
    let mut g = test_game(Side::Corp, &["active_policing"], 3, 2);
    g.points[1] = 3;
    g.rig.stole = true;
    first(&mut g);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!((g.phase, g.clicks[0], g.credits[0]), (Phase::End, 0, 0));
    for _ in 0..2 {
        choose(&mut g, |a| a.kind == "continue");
    }
    assert_eq!((g.active, g.clicks[1]), (Side::Runner, 2));
    assert_eq!(g.delayed.next_clicks, 0);
}

#[test]
fn digital_rights_search_hides_rd_order_and_only_installs_in_a_remote() {
    let mut g = test_game(
        Side::Corp,
        &["digital_rights_management", "palisade", "spin_doctor"],
        3,
        2,
    );
    g.serial = 3;
    let agenda = id("offworld_office").unwrap();
    g.deal.corp.deck = vec![
        id("send_a_message").unwrap(),
        id("palisade").unwrap(),
        agenda,
    ];
    first(&mut g);
    let opts = menu(&g);
    assert_eq!(opts.len(), 3);
    assert_eq!(opts[0].id, Some(agenda));
    assert!(opts.iter().all(|a| a.deck_position.is_none()));
    choose(&mut g, |a| a.id == Some(agenda));
    assert!(
        menu(&g)
            .iter()
            .all(|a| a.id != Some(id("palisade").unwrap()))
    );
    let mut upgrade = g.clone();
    choose(&mut upgrade, |a| a.id == Some(id("spin_doctor").unwrap()));
    assert_eq!(
        menu(&upgrade).iter().map(|a| a.server).collect::<Vec<_>>(),
        [Some("new")]
    );
    choose(&mut g, |a| a.id == Some(agenda));
    choose(&mut g, |a| a.server == Some("new"));
    let root = g.servers.get_mut(("remote1", false, 0)).unwrap();
    assert_eq!(root.id, agenda);
    root.advancement = 4;
    assert!(!menu(&g).iter().any(|a| a.kind == "score"));
    g.serial += 2;
    assert!(menu(&g).iter().any(|a| a.kind == "score"));
}

#[test]
fn mandate_nested_play_keeps_click_and_offers_threat_bonus_after_income() {
    let mut g = test_game(
        Side::Corp,
        &[
            "sudden_commandment",
            "nonequivalent_exchange",
            "active_policing",
        ],
        1,
        3,
    );
    g.deal.corp.deck = vec![id("palisade").unwrap(), id("flood_the_market").unwrap()];
    g.rig.stole = true;
    g.points[0] = 3;
    first(&mut g);
    // The Terminal and the unaffordable Double are not eligible.
    assert_eq!(menu(&g).len(), 2);
    choose(&mut g, |a| a.hand == Some(0));
    assert_eq!(
        g.delayed.operation_parents.last().unwrap().0,
        id("sudden_commandment").unwrap()
    );
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.credits[0], 7);
    assert_eq!(g.resolving, Some(id("sudden_commandment").unwrap()));
    assert!(g.delayed.operation_parents.is_empty());
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(
        (g.phase, g.credits[0], g.clicks[0]),
        (Phase::Response, 4, 1)
    );
    assert_eq!(
        g.discard[0],
        [
            id("nonequivalent_exchange").unwrap(),
            id("sudden_commandment").unwrap()
        ]
    );
}
