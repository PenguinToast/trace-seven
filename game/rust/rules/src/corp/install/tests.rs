//! Additional install costs, replacement and split discounts. These use
//! the same menus and decision restore as ordinary paid installs.
use crate::{
    Action, Event, Game, Phase,
    Side::Corp,
    Uid, id,
    runner::Choice,
    test_support::{install, restore, table},
};
use trace7_cards::orders::InstallPrice;

mod hosted;

fn taxed(site: &str) -> Game {
    let mut g = table();
    let source = install(&mut g, "diwan");
    g.trigger(source, Event::Installed).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(Choice::Assign(Some(site.into()))))
        .unwrap();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
    g.corp.clicks = 3;
    g
}

fn incoming(g: &mut Game, print: &str) -> Uid {
    g.corp.hand[0].id = id(print).unwrap();
    g.corp.hand[0].uid
}

fn at(g: &Game, card: Uid, site: &str) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,server:Some(dest),..} if *uid==card && dest==site))
}

#[test]
fn a_triggered_install_cannot_rez_a_later_installation_of_the_same_card() {
    for record in [false, true] {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        let source = install(&mut g, "new_construction");
        let mut site = crate::Server::new("remote1".into());
        let mut agenda = g.server_mut("hq").unwrap().root.pop().unwrap();
        agenda.rezzed = false;
        agenda.faceup = true;
        agenda.advancement = 5;
        site.root.push(agenda);
        g.servers.push(site);
        g.next_remote = 2;
        let target = incoming(&mut g, "pad_campaign");
        if record {
            g.begin_recording();
        }
        g.trigger(source, Event::Advanced).unwrap();
        g.settle().unwrap();
        assert!(g.actions().contains(&Action::Select(target)));
        let pool = g.corp.credits;
        g.respond(Action::Select(target)).unwrap();
        assert!(
            g.server("remote2")
                .unwrap()
                .root
                .iter()
                .any(|p| p.uid == target)
        );
        assert_install_reward(&g, target, pool);
    }
}

#[test]
fn the_free_rez_is_for_the_installation_the_agenda_created() {
    use trace7_cards::{CorpEffect, Effect, Orders};
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("reboot_license_acquisition").unwrap();
    let grant = agenda.uid;
    g.corp.scored.push(agenda);
    let target = incoming(&mut g, "pad_campaign");
    g.effects(
        Corp,
        grant,
        &[Effect::Corp(CorpEffect::Orders(Orders::AfterInstall {
            target,
        }))],
    )
    .unwrap();
    g.install_corp(target, "new".into(), 0).unwrap();
    assert_install_reward(&g, target, g.corp.credits);
}

fn assert_install_reward(g: &Game, target: Uid, pool: i16) {
    // Inject a movement at the install checkpoint. The normal player
    // cannot take a click action in the middle of this trigger.
    for replace in [true, false] {
        let mut b = g.clone();
        if replace {
            let card = b.take(target).unwrap();
            b.corp.hand.push(card);
            b.install_corp(target, "new".into(), 0).unwrap();
        }
        for mut branch in [restore(&b), b] {
            branch.settle().unwrap();
            assert_eq!(branch.piece(target).unwrap().rezzed, !replace);
            assert_eq!(branch.corp.credits, pool);
        }
    }
}

#[test]
fn replacing_a_rezzed_asset_does_not_offer_or_spend_obs_search() {
    use crate::{Cause, Occurrence, Rule, Server};
    for (print, upgrade) in [("azef_protocol", false), ("svyatogor_excavator", true)] {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.corp.clicks = 3;
        g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let observer = install(&mut g, "gravedigger");
        let old = install(&mut g, "spin_doctor");
        let mut site = Server::new("remote1".into());
        site.root
            .push(g.server_mut("hq").unwrap().root.pop().unwrap());
        if upgrade {
            let kept = install(&mut g, "mavirus");
            g.piece_mut(kept).unwrap().rezzed = false;
            site.root
                .push(g.server_mut("hq").unwrap().root.pop().unwrap());
        }
        g.servers.push(site);
        g.next_remote = 2;
        let target = incoming(&mut g, print);
        g.begin_recording();
        g.apply(at(&g, target, "remote1").unwrap()).unwrap();
        if upgrade {
            assert_eq!(g.phase, Phase::Replace);
            g = restore(&g);
            g.begin_recording();
            g.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.corp.clicks, 2);
        assert!(
            g.server("remote1")
                .unwrap()
                .root
                .iter()
                .any(|p| p.uid == target)
        );
        assert_eq!(g.piece(observer).unwrap().virus, 1);
        assert!(g.activity().events.iter().any(|e| {
            e.origin.cause == Cause::Rule(Rule::Install)
                && matches!(e.fact, Occurrence::Trash { card, by: Some(Corp), .. } if card.uid == old)
        }));
        // The first unrelated, qualifying trash still asks in this turn.
        let mut g = restore(&g);
        let paid = install(&mut g, "ice_wall");
        g.trash_corp_cost(paid).unwrap();
        g.settle().unwrap();
        assert!(g.actions().contains(&Action::Answer(true)));
    }
}

#[test]
fn a_legacy_paid_install_waits_for_replacement_without_repeating_funding() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let old = install(&mut g, "marilyn_campaign");
    install(&mut g, "mavirus");
    let mut site = crate::Server::new("remote1".into());
    site.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
    g.servers.push(site);
    g.next_remote = 2;
    let target = incoming(&mut g, "sundew");
    g.apply(at(&g, target, "remote1").unwrap()).unwrap();
    let mut paid = g.replacement.take().unwrap();
    // Model the old funding checkpoint immediately after the debit.
    g.phase = Phase::Action;
    paid.minimum = 1;
    g.corp.credits -= 1;
    let balance = g.corp.credits;
    paid.complete(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.prompt.unwrap().source, old);
    assert!(g.corp.hand.iter().any(|p| p.uid == target));
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.credits, balance);
    assert!(g.corp.deck.iter().any(|p| p.uid == old));
    assert!(
        g.server("remote1")
            .unwrap()
            .root
            .iter()
            .any(|p| p.uid == target)
    );
}

#[test]
fn replacing_an_asset_finishes_its_trash_choice_before_the_new_card_leaves_hq() {
    use crate::{Occurrence, Server};
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let campaign = install(&mut g, "marilyn_campaign");
    let mut site = Server::new("remote1".into());
    site.root
        .push(g.server_mut("hq").unwrap().root.pop().unwrap());
    g.servers.push(site);
    g.next_remote = 2;
    let target = incoming(&mut g, "sundew");
    let initial = g.corp.hand.len();
    g.begin_recording();
    g.apply(at(&g, target, "remote1").unwrap()).unwrap();
    assert_eq!(g.corp.clicks, 2);
    assert_eq!(g.corp.hand.len(), initial);
    assert!(g.corp.hand.iter().any(|p| p.uid == target));
    assert_eq!(g.server("remote1").unwrap().root[0].uid, campaign);
    assert!(!g.corp.discard.iter().any(|p| p.uid == campaign));
    assert!(
        !g.activity().events.iter().any(|e| {
            matches!(e.fact, Occurrence::Installed { card, .. } if card.uid == target)
        })
    );

    for shuffle in [false, true] {
        let mut resumed = restore(&g);
        resumed.begin_recording();
        resumed.apply(Action::Answer(shuffle)).unwrap();
        assert_eq!(resumed.corp.clicks, 2);
        assert_eq!(resumed.corp.hand.len(), initial - 1);
        assert_eq!(resumed.corp.deck.iter().any(|p| p.uid == campaign), shuffle);
        assert_eq!(
            resumed.corp.discard.iter().any(|p| p.uid == campaign),
            !shuffle
        );
        let row = &resumed.server("remote1").unwrap().root;
        assert_eq!(row.len(), 1);
        assert_eq!(row[0].uid, target);
        assert!(!row[0].rezzed);
        assert_eq!(
            resumed
                .activity()
                .events
                .iter()
                .filter(|e| {
                    matches!(e.fact, Occurrence::Installed { card, .. } if card.uid == target)
                })
                .count(),
            1
        );
    }
}

#[test]
fn trashing_the_last_defender_clears_only_the_outer_layer_charge() {
    let mut g = taxed("hq");
    let rd = install(&mut g, "ice_wall");
    let ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(ice);
    let hq = install(&mut g, "ice_wall");
    install(&mut g, "network_exchange");
    let uid = incoming(&mut g, "palisade");
    g.corp.credits = 0;
    assert!(at(&g, uid, "hq").is_none());
    let install = at(&g, uid, "rd").unwrap();
    // Both defenses have the same print. Only the R&D copy can pay down
    // this position, even when the order satisfies the minimum count.
    let before = serde_json::to_value(&g).unwrap();
    for invalid in [vec![], vec![hq]] {
        assert_eq!(
            g.check_install_plan(&install, &invalid),
            Err(crate::install_plan::INVALID)
        );
        assert!(g.apply_install_plan(install.clone(), invalid).is_err());
        assert_eq!(serde_json::to_value(&g).unwrap(), before);
    }
    let mut reviewed = restore(&g);
    reviewed.check_install_plan(&install, &[rd]).unwrap();
    reviewed
        .apply_install_plan(install.clone(), vec![rd])
        .unwrap();
    g.apply(install).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(rd)).unwrap();
    for branch in [&g, &reviewed] {
        assert!(branch.corp.discard.iter().any(|p| p.uid == rd));
        assert_eq!(branch.server("hq").unwrap().ice[0].uid, hq);
        assert_eq!(branch.server("rd").unwrap().ice[0].uid, uid);
        assert_eq!(branch.corp.credits, 0);
        assert_eq!(branch.corp.clicks, 2);
    }
}

fn eden(g: &mut Game) {
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("eden_fragment").unwrap();
    agenda.faceup = true;
    g.corp.scored.push(agenda);
    g.this_turn.installed_ice = false;
}

#[test]
fn the_first_free_ice_ignores_outer_tax_and_keeps_the_designated_charge() {
    let mut g = taxed("hq");
    install(&mut g, "ice_wall");
    install(&mut g, "network_exchange");
    eden(&mut g);
    let uid = incoming(&mut g, "archer");
    g.corp.credits = 30;
    g.apply(at(&g, uid, "hq").unwrap()).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.server("hq").unwrap().ice[1].uid, uid);
    assert_eq!(g.corp.credits, 29);
}

#[test]
fn a_restricted_install_requires_the_designated_fee_but_can_use_install_money() {
    let mut g = taxed("hq");
    let uid = incoming(&mut g, "panic_button");
    g.corp.credits = 0;
    let quote = g.hand_quote(g.piece(uid).unwrap());
    assert_eq!(quote.cost, Some(1));
    assert_eq!(
        quote.blocker,
        Some(crate::play::HandBlock::Credits {
            required: 1,
            available: 0
        })
    );
    assert!(at(&g, uid, "hq").is_none());
    let bank = install(&mut g, "cybersand_harvester");
    g.piece_mut(bank).unwrap().credits = 1;
    let mut g = restore(&g);
    assert!(g.hand_quote(g.piece(uid).unwrap()).blocker.is_none());
    let action = at(&g, uid, "hq").unwrap();
    assert!(matches!(action, Action::Install { cost: 1, .. }));
    g.apply(action).unwrap();
    if g.actions().contains(&Action::Answer(false)) {
        g.apply(Action::Answer(false)).unwrap();
    }
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(g.corp.credits, 0);
    assert!(g.server("hq").unwrap().root.iter().any(|p| p.uid == uid));
}

#[test]
fn an_older_catalog_cannot_discount_an_additional_cost_on_resume() {
    for pool in [5, crate::CURRENT_CARD_POOL] {
        let mut g = taxed("hq");
        g.pool_version = pool;
        let guard = install(&mut g, "ice_wall");
        eden(&mut g);
        let uid = incoming(&mut g, "archer");
        g.corp.credits = 0;
        let g = restore(&g);
        assert!(at(&g, uid, "hq").is_none());
        let surcharge = g.designated_install_tax("hq");
        for price in [
            InstallPrice::Discount(1),
            InstallPrice::Split(3),
            InstallPrice::WaiveCredits,
        ] {
            let fee = price.fee(1, surcharge);
            assert_eq!(fee, 1);
            assert!(!g.affordable_site(id("archer").unwrap(), "hq", fee));
        }
        assert!(g.corp.hand.iter().any(|p| p.uid == uid));
        assert_eq!(g.server("hq").unwrap().ice[0].uid, guard);
    }
}

#[test]
fn mandatory_install_charges_leave_the_whole_allowance_for_rez() {
    let mut g = taxed("hq");
    let card = incoming(&mut g, "enigma");
    g.corp.credits = 1;
    g.install_and_rez(card, "hq".into(), 1, 3).unwrap();
    g.settle().unwrap();
    for _ in 0..4 {
        if g.server("hq")
            .unwrap()
            .ice
            .iter()
            .any(|p| p.uid == card && p.rezzed)
        {
            break;
        }
        g = restore(&g);
        let actions = g.actions();
        let choice = actions
            .iter()
            .find(|a| {
                matches!(
                    a,
                    Action::Answer(true)
                        | Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(0))
                )
            })
            .unwrap_or_else(|| panic!("{actions:?}"));
        g.apply(choice.clone()).unwrap();
    }
    let ice = &g.server("hq").unwrap().ice[0];
    assert_eq!(ice.uid, card);
    assert!(ice.rezzed);
    assert_eq!(g.corp.credits, 0);
}

#[test]
fn a_paid_subroutine_checks_the_only_legal_server_before_offering_an_upgrade() {
    for credits in [0, 1] {
        let mut g = taxed("hq");
        install(&mut g, "scatter_field");
        let hq = incoming(&mut g, "panic_button");
        g.corp.hand[1].id = id("bamboo_dome").unwrap();
        let rd = g.corp.hand[1].uid;
        g.corp.credits = credits;
        g.active = crate::Side::Runner;
        g.side = g.active;
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            if !g.actions().contains(&Action::Continue) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let mut g = restore(&g);
        assert_eq!(g.actions().contains(&Action::Select(hq)), credits == 1);
        assert!(g.actions().contains(&Action::Select(rd)));
        let (uid, site) = if credits == 0 { (rd, "rd") } else { (hq, "hq") };
        g.apply(Action::Select(uid)).unwrap();
        g.apply(at(&g, uid, site).unwrap()).unwrap();
        assert_eq!(g.server(site).unwrap().root[0].uid, uid);
        assert_eq!(g.corp.credits, 0);
    }
}

#[test]
fn a_same_server_pick_commits_the_site_and_collects_the_tax_after_review() {
    let mut g = taxed("hq");
    g.corp.identity.id = id("asa_group_security_through_vigilance").unwrap();
    let first = incoming(&mut g, "ice_wall");
    g.corp.hand[1].id = id("palisade").unwrap();
    let second = g.corp.hand[1].uid;
    g.corp.credits = 3;
    g.apply(at(&g, first, "hq").unwrap()).unwrap();
    let pick = Action::Select(second);
    assert!(g.actions().contains(&pick));
    let mut g = restore(&g);
    assert_eq!(g.fixed_install(&pick), Some((second, "hq", 2)));
    assert_eq!(g.selected_price(&pick), (Some(2), None));
    assert_eq!(g.server_quote(&pick, 1).unwrap().credits, Some(1));
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.corp.credits, 2);
    assert!(decline.corp.hand.iter().any(|p| p.uid == second));

    let mut reviewed = restore(&g);
    reviewed
        .apply_install_plan(pick.clone(), vec![first])
        .unwrap();
    assert_eq!(reviewed.corp.credits, 1);
    assert_eq!(reviewed.server("hq").unwrap().ice[0].uid, second);
    g.apply(pick).unwrap();
    assert_eq!(g.corp.credits, 2);
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.server("hq").unwrap().ice[1].uid, second);
}

#[test]
fn a_waived_install_during_a_run_pays_the_server_charge_but_ignoring_all_costs_does_not() {
    for budget in [0, 1] {
        let mut g = taxed("rd");
        let mine = install(&mut g, "minelayer");
        let ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
        g.server_mut("rd").unwrap().ice.push(ice);
        let card = incoming(&mut g, "palisade");
        g.corp.credits = budget;
        g.active = crate::Side::Runner;
        g.side = g.active;
        g.apply(Action::Run("rd".into())).unwrap();
        for _ in 0..32 {
            if g.fixed_ice_install().is_some() || !g.actions().contains(&Action::Continue) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        if budget == 0 {
            assert!(!g.actions().contains(&Action::Select(card)));
            assert!(g.corp.hand.iter().any(|p| p.uid == card));
            assert!(g.fixed_ice_install().is_none());
            continue;
        }
        assert_eq!(g.fixed_ice_install(), Some(("rd", 1)));
        let mut g = restore(&g);
        let pick = Action::Select(card);
        assert!(g.actions().contains(&pick));
        let review = &crate::view::action(&g, &pick)["serverInstall"];
        assert_eq!(review["costsByRemoval"], serde_json::json!([1, 1]));
        assert_eq!(review["cost"], 1);
        assert_eq!(review["emptyCost"], 1);
        // A fixed site still has a specific row. The incoming card can
        // never be one of the layers the Corp offers to remove.
        assert_eq!(
            g.check_install_plan(&pick, &[card]),
            Err(crate::install_plan::INVALID)
        );
        g.check_install_plan(&pick, &[mine]).unwrap();
        let mut removed = g.clone();
        removed
            .apply_install_plan(pick.clone(), vec![mine])
            .unwrap();
        assert_eq!(removed.corp.credits, 0);
        assert_eq!(removed.server("rd").unwrap().ice[0].uid, card);
        let mut kept = g.clone();
        kept.check_install_plan(&pick, &[]).unwrap();
        kept.apply_install_plan(pick.clone(), vec![]).unwrap();
        g.apply(pick).unwrap();
        g.apply(Action::Answer(false)).unwrap();
        let row = |g: &Game| {
            g.server("rd")
                .unwrap()
                .ice
                .iter()
                .map(|p| p.uid)
                .collect::<Vec<_>>()
        };
        for branch in [&g, &kept] {
            assert_eq!(row(branch), [mine, card]);
            assert_eq!(branch.corp.credits, 0);
        }

        let other = incoming(&mut g, "archer");
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id("timely_public_release").unwrap();
        agenda.agenda = 1;
        agenda.faceup = true;
        let source = agenda.uid;
        g.corp.scored.push(agenda);
        g.run = None;
        g.phase = Phase::Response;
        g.active = Corp;
        g.side = Corp;
        let use_counter = Action::Ability {
            uid: source,
            index: 0,
        };
        assert!(g.actions().contains(&use_counter), "{:?}", g.actions());
        g.apply(use_counter).unwrap();
        g.apply(Action::Select(other)).unwrap();
        g.apply(Action::CorpChoice(
            crate::corp_extra::orders::Choice::IceSlot {
                server: "rd".into(),
                position: 2,
            },
        ))
        .unwrap();
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(row(&g), [mine, card, other]);
        assert_eq!(g.corp.credits, 0);
    }
}

#[test]
fn protected_rows_require_funds_at_the_actual_destination() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 0;
    install(&mut g, "architect");
    let other = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(other);
    let guard = install(&mut g, "architect");
    let card = incoming(&mut g, "palisade");
    for site in ["hq", "rd"] {
        assert!(at(&g, card, site).is_none());
        assert!(
            g.apply(Action::Install {
                uid: card,
                server: Some(site.into()),
                cost: 1
            })
            .is_err()
        );
        assert!(g.corp.hand.iter().any(|p| p.uid == card));
    }
    let funds = install(&mut g, "dedicated_technician_team");
    g.piece_mut(funds).unwrap().credits = 2;
    let mut g = restore(&g);
    assert!(at(&g, card, "rd").is_none());
    g.apply(at(&g, card, "hq").unwrap()).unwrap();
    assert!(g.piece(guard).unwrap().rezzed);
    assert_eq!(
        g.server("hq")
            .unwrap()
            .ice
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [guard, card]
    );
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.piece(funds).unwrap().credits, 1);
}

fn score(g: &mut Game, print: &str) {
    let a = install(g, print);
    g.piece_mut(a).unwrap().advancement = 6;
    g.phase = Phase::Response;
    g.active = Corp;
    g.side = Corp;
    g.apply(Action::Score(a)).unwrap();
}

#[test]
fn a_paused_install_sequence_reads_both_the_original_copy_and_its_committed_site() {
    use serde_json::json;
    let mut g = table();
    let first = incoming(&mut g, "pad_campaign");
    g.corp.hand[1].id = id("palisade").unwrap();
    let ice = g.corp.hand[1].uid;
    score(&mut g, "director_haas_pet_project");
    g.apply(Action::Select(first)).unwrap();
    let pick = Action::Select(ice);
    let mut key = None;
    for previous in [json!(first), json!({"site":{"Remote":1}})] {
        let wire = json!({"Corp":{"BuildRemote":{"previous":previous, "left":2}}});
        g.prompt.as_mut().unwrap().effect = serde_json::from_value(wire.clone()).unwrap();
        let mut m = restore(&g);
        assert_eq!(json!(m.prompt.unwrap().effect), wire);
        assert_eq!(m.fixed_install(&pick), Some((ice, "remote1", 0)));
        let terms = json!(m.offer_terms(&pick));
        assert_eq!(key.get_or_insert(terms.clone()), &terms);
        m.apply(pick.clone()).unwrap();
        assert_eq!(m.server("remote1").unwrap().ice[0].uid, ice);
    }
}

#[test]
fn a_second_install_keeps_the_remote_when_asa_replaces_the_first_asset() {
    use crate::{Effect, Side::Runner, corp_extra::orders::Choice::Amount, effects::Task};
    use trace7_cards::{CorpEffect, orders::InstallSite, selection::Site};
    let bound = InstallSite::Bound {
        site: Site::Remote(1),
    };
    for pet_project in [true, false] {
        let mut g = table();
        g.corp.identity.id = id("asa_group_security_through_vigilance").unwrap();
        let first = incoming(&mut g, "pad_campaign");
        g.corp.hand[1].id = id("marilyn_campaign").unwrap();
        g.corp.hand[2].id = id("palisade").unwrap();
        let replacement = g.corp.hand[1].uid;
        let ice = g.corp.hand[2].uid;
        if pet_project {
            score(&mut g, "director_haas_pet_project");
        } else {
            for _ in 0..2 {
                let mut agenda = g.corp.deck.pop().unwrap();
                agenda.id = id("hostile_takeover").unwrap();
                g.enter_score_area(agenda, Runner, false).unwrap();
            }
            g.corp.hand[3].id = id("fast_break").unwrap();
            let operation = g.corp.hand[3].uid;
            g.active = Corp;
            g.side = Corp;
            g.corp.clicks = 3;
            let play = g
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Play {uid, ..} if *uid == operation))
                .unwrap();
            g.apply(play).unwrap();
            g.apply(Action::CorpChoice(Amount(0))).unwrap();
        }
        g.apply(Action::Select(first)).unwrap();
        if !pet_project {
            let mut restored = restore(&g);
            restored.apply(at(&g, first, "new").unwrap()).unwrap();
            g = restored;
        }
        assert_eq!(
            g.prompt.unwrap().effect,
            Effect::Corp(CorpEffect::InstallAtSubject(bound))
        );
        assert_eq!(
            g.fixed_install(&Action::Select(replacement)),
            Some((replacement, "remote1", 0))
        );
        let mut old = g.clone();
        let parent = old
            .queue
            .iter_mut()
            .find_map(|t| match t {
                Task::Apply { effect, .. } => super::site_reference(effect),
                _ => None,
            })
            .unwrap();
        assert_eq!(*parent, bound);
        *parent = InstallSite::Incoming(first);
        old.prompt.as_mut().unwrap().effect =
            Effect::Corp(CorpEffect::InstallAtSubject(InstallSite::Incoming(first)));
        let signed = |m: &Game| {
            serde_json::json!((
                m.decision_scope(),
                m.offer_terms(&Action::Select(replacement))
            ))
        };
        let legacy = restore(&old);
        assert_eq!(signed(&legacy), signed(&old));
        for mut play in [g.clone(), restore(&g), legacy] {
            let credits = play.corp.credits;
            play.apply(Action::Select(replacement)).unwrap();
            assert!(play.corp.discard.iter().any(|p| p.uid == first));
            assert_eq!(play.server("remote1").unwrap().root[0].uid, replacement);
            assert!(play.actions().contains(&Action::Select(ice)));
            let mut play = restore(&play);
            assert_eq!(
                play.fixed_install(&Action::Select(ice)),
                Some((ice, "remote1", 0))
            );
            play.apply(Action::Select(ice)).unwrap();
            assert_eq!(play.server("remote1").unwrap().ice[0].uid, ice);
            assert_eq!(play.corp.credits, credits);
            if pet_project {
                assert!(play.actions().contains(&Action::Select(first)));
                play.apply(Action::Answer(false)).unwrap();
            }
            assert!(!play.actions().contains(&Action::Select(ice)));
        }
    }
}

#[test]
fn the_installation_server_is_fixed_even_if_the_subject_moves_or_its_remote_closes() {
    for (identity, same) in [
        ("asa_group_security_through_vigilance", true),
        ("a_teia_ip_recovery", false),
    ] {
        let mut g = table();
        g.side = Corp;
        g.active = Corp;
        g.corp.clicks = 3;
        g.corp.identity.id = id(identity).unwrap();
        let first = incoming(&mut g, "pad_campaign");
        g.corp.hand[1].id = id("palisade").unwrap();
        let ice = g.corp.hand[1].uid;
        let pick = Action::Select(ice);
        let mut remote = crate::Server::new("remote1".into());
        let mut old = g.corp.deck.pop().unwrap();
        old.id = id("marilyn_campaign").unwrap();
        remote.root.push(old);
        g.servers.push(remote);
        g.next_remote = 2;
        g.apply(at(&g, first, "new").unwrap()).unwrap();
        let site = if same { "remote2" } else { "remote1" };
        assert_eq!(g.fixed_install(&pick), Some((ice, site, 0)));
        // Isolate a sibling moving the triggering card while both servers
        // survive. A later move of the copy cannot change either condition.
        let original = g.server_mut("remote2").unwrap().root.pop().unwrap();
        let existing = g.server_mut("remote1").unwrap().root.pop().unwrap();
        g.server_mut("remote1").unwrap().root.push(original);
        g.server_mut("remote2").unwrap().root.push(existing);
        let mut moved = restore(&g);
        assert_eq!(moved.fixed_install(&pick), Some((ice, site, 0)));
        moved.apply(pick.clone()).unwrap();
        assert_eq!(moved.server(site).unwrap().ice[0].uid, ice);
        if same {
            let closing = g.server_mut("remote2").unwrap().root.pop().unwrap();
            g.corp.discard.push(closing);
            g.servers.retain(|s| s.id != "remote2");
            let mut expired = restore(&g);
            assert_eq!(expired.fixed_install(&pick), None);
            assert!(!expired.actions().contains(&pick));
            expired.apply(Action::Answer(false)).unwrap();
            assert!(expired.corp.hand.iter().any(|p| p.uid == ice));
        }
    }
}

#[test]
fn an_unaffordable_existing_remote_leaves_only_the_new_remote() {
    let mut g = table();
    let guard = install(&mut g, "architect");
    let mut remote = crate::Server::new("remote1".into());
    remote
        .ice
        .push(g.server_mut("hq").unwrap().ice.pop().unwrap());
    g.servers.push(remote);
    g.next_remote = 2;
    g.corp.deck[0].id = id("ice_wall").unwrap();
    let card = g.corp.deck[0].uid;
    g.corp.credits = 0;
    score(&mut g, "remote_enforcement");
    let mut g = restore(&g);
    g.apply(Action::Select(card)).unwrap();
    assert!(at(&g, card, "remote1").is_none());
    if let Some(new) = at(&g, card, "new") {
        g.apply(new).unwrap();
    }
    assert!(g.piece(card).unwrap().rezzed);
    assert!(g.piece(guard).unwrap().rezzed);
    assert!(
        g.servers
            .iter()
            .any(|s| s.id != "remote1" && s.ice.iter().any(|p| p.uid == card))
    );
    assert_eq!(g.corp.credits, 0);
}

#[test]
fn installing_from_the_deck_or_archives_waives_only_the_base_price() {
    for source in ["architect", "interns", "team_sponsorship"] {
        let mut g = taxed("hq");
        install(&mut g, "architect");
        let card = if source == "architect" {
            g.corp.deck[0].id = id("ice_wall").unwrap();
            g.corp.deck[0].uid
        } else {
            let mut p = g.corp.deck.pop().unwrap();
            p.id = id("ice_wall").unwrap();
            let uid = p.uid;
            g.corp.discard.push(p);
            uid
        };
        let before = g.corp.credits;
        match source {
            "architect" => {
                g.side = crate::Side::Runner;
                g.active = g.side;
                g.apply(Action::Run("hq".into())).unwrap();
                for _ in 0..32 {
                    if !g.actions().contains(&Action::Continue) {
                        break;
                    }
                    g.apply(Action::Continue).unwrap();
                }
            }
            "interns" => {
                let op = incoming(&mut g, "interns");
                g.apply(Action::Play { uid: op, cost: 0 }).unwrap();
            }
            _ => {
                install(&mut g, "team_sponsorship");
                score(&mut g, "vanity_project");
            }
        }
        let mut g = restore(&g);
        let select = Action::Select(card);
        assert!(g.actions().contains(&select), "{source} {:?}", g.actions());
        g.apply(select).unwrap();
        let mut g = restore(&g);
        let action = at(&g, card, "hq").unwrap();
        assert!(
            matches!(action, Action::Install { cost: 1, .. }),
            "{source}"
        );
        g.apply(action).unwrap();
        assert_eq!(g.server("hq").unwrap().ice[1].uid, card, "{source}");
        assert_eq!(g.corp.credits, before - 1, "{source}");
    }
}

// CR 8.5.6b. Ordinary charges still apply when a position is specified.
// The remaining inward installs in printed effects are free.
#[test]
fn removing_two_ice_together_lowers_the_price_without_moving_the_declared_gap() {
    let mut g = table();
    g.phase = Phase::Action;
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let [first, middle, last] = ["tithe", "palisade", "tithe"].map(|name| install(&mut g, name));
    let ice = incoming(&mut g, "ansel_1_0");
    g.corp.credits = 1;
    let full = match at(&g, ice, "hq").unwrap() {
        Action::Install { cost, .. } => cost,
        _ => unreachable!(),
    };
    assert_eq!(full, 3);
    g.reserve_install(
        ice,
        "hq".into(),
        full,
        Some(1),
        None,
        super::Disclosure::Printed,
    )
    .unwrap();
    for uid in [last, first] {
        assert!(!g.actions().contains(&Action::Answer(false)));
        g.apply(Action::Select(uid)).unwrap();
        g = restore(&g);
    }
    assert_eq!(g.server("hq").unwrap().ice.len(), 3);
    g.begin_recording();
    g.apply(Action::Answer(false)).unwrap();
    let row = &g.server("hq").unwrap().ice;
    assert_eq!(row.iter().map(|p| p.uid).collect::<Vec<_>>(), [ice, middle]);
    let trashed = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            crate::Occurrence::Trash { card, by, .. } => {
                assert_eq!(by, Some(Corp), "Corp pays replacement costs");
                Some((card.uid, e.origin))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(trashed.len(), 2);
    assert_eq!(trashed[0].1, trashed[1].1);
    assert!(trashed.iter().any(|(uid, _)| *uid == first));
    assert!(trashed.iter().any(|(uid, _)| *uid == last));
    assert_eq!(g.corp.credits, 0);
}
