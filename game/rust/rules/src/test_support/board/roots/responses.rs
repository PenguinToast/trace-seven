//! Trigger windows, paid reactions and beneficiary identity in rootsResponses.test.ts.
use super::*;
use crate::corp_extra::orders::Choice;
use trace7_cards::orders::modes::ModeId;

fn rez(b: &mut Board, uid: Uid) {
    let handle = b.game.uid(uid);
    b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
}

fn new_remote(b: &mut Board) {
    if b.game.phase != Phase::Action
        && b.offers()
            .iter()
            .any(|a| a["server"] == "new" || a["mode"] == "new")
    {
        b.choose(|a| a["server"] == "new" || a["mode"] == "new");
    }
}

#[test]
fn mandatory_draw_keeps_the_selected_copy_on_install_exchange_or_return() {
    for print in [
        "jinja_city_grid",
        "political_dealings",
        "raman_rai",
        "daily_business_show",
        "open_forum",
    ] {
        for accept in [true, false] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let other = archived(&mut b, "palisade");
            let first = top(
                &mut b,
                if print == "political_dealings" {
                    "project_atlas"
                } else {
                    "ice_wall"
                },
            );
            let second = b.game.corp.deck[1].uid;
            begin(&mut b);
            match print {
                "daily_business_show" | "open_forum" => {
                    let chosen = if accept { first } else { second };
                    select(&mut b, root, chosen);
                    finish(&mut b);
                    let deck = &b.game.corp.deck;
                    let card = if print == "open_forum" {
                        deck.first()
                    } else {
                        deck.last()
                    };
                    assert_eq!(card.unwrap().uid, chosen, "{print}");
                }
                "raman_rai" => {
                    if accept {
                        select(&mut b, root, other)
                    } else {
                        decline(&mut b, root)
                    }
                    finish(&mut b);
                    assert_eq!(has(&b.game.corp.hand, other), accept);
                    assert_eq!(b.game.corp.clicks, 3 - u8::from(accept));
                }
                _ => {
                    answer(&mut b, root, accept);
                    if print == "political_dealings" && accept {
                        new_remote(&mut b);
                    }
                    finish(&mut b);
                    assert_eq!(installed(&b, first), accept, "{print}");
                    assert_eq!(has(&b.game.corp.hand, first), !accept, "{print}");
                }
            }
        }
    }
}

#[test]
fn scoring_an_agenda_preserves_the_selected_reaction_and_beneficiary() {
    for print in [
        "vera_ivanovna_shuyskaya",
        "amani_senai",
        "phat_gioan_baotixita",
        "arella_salvatore",
        "malapert_data_vault",
        "tucana",
        "reboot_thistle",
    ] {
        let search = matches!(print, "malapert_data_vault" | "tucana");
        for result in ["accept", "decline", "fail"] {
            if !search && result == "fail" {
                continue;
            }
            let yes = result == "accept";
            let mut b = table();
            let root = if print == "reboot_thistle" {
                archived(&mut b, print)
            } else {
                live(&mut b, print, "new")
            };
            let server = if piece(&b, root).id.card().kind == crate::Kind::Upgrade {
                site(&b, root)
            } else {
                "new".into()
            };
            let agenda = install(&mut b, "project_atlas", &server);
            edit(&mut b, agenda).advancement = 3;
            if print == "phat_gioan_baotixita" {
                edit(&mut b, root).power = 2;
            }
            let leech = install(&mut b, "leech", "");
            let victim = b.game.runner.hand[0].uid;
            install(&mut b, "cleaver", "");
            let pad = hand(&mut b, "pad_campaign");
            let ice = top(&mut b, "palisade");
            top(&mut b, "ice_wall");
            start(&mut b);
            let count = b.game.corp.deck.len();
            choose_action(&mut b, Action::Score(agenda));
            let handle = b.game.uid(agenda);
            b.choose(|a| a["card"] == handle);
            match print {
                "arella_salvatore" if yes => select(&mut b, root, pad),
                "arella_salvatore" => decline(&mut b, root),
                "phat_gioan_baotixita" => amount(&mut b, root, 2 * i16::from(yes)),
                _ => answer(&mut b, root, result != "decline"),
            }
            match print {
                "amani_senai" if yes => select(&mut b, root, leech),
                "vera_ivanovna_shuyskaya" if yes => {
                    question(&mut b, root);
                    let title = piece(&b, victim).id.name();
                    b.choose(|a| {
                        a["id"] == title && a["pickByTitle"] == true && a["card"].is_null()
                    });
                }
                _ if search && yes => select(&mut b, root, ice),
                _ if result == "fail" => decline(&mut b, root),
                _ => {}
            }
            if yes && matches!(print, "tucana" | "arella_salvatore" | "reboot_thistle") {
                new_remote(&mut b);
            }
            finish(&mut b);
            let c = &b.game.corp;
            assert_eq!(c.points, 2, "{print}");
            if search {
                assert_eq!(c.deck.len(), count - usize::from(yes));
                assert_eq!(has(&c.deck, ice), !yes);
                assert_eq!(has(&c.hand, ice), yes && print == "malapert_data_vault");
                assert_eq!(installed(&b, ice), yes && print == "tucana");
            }
            match print {
                "malapert_data_vault" => assert_eq!(c.hand.len(), 7 + usize::from(yes)),
                "amani_senai" => assert_eq!(has(&b.game.runner.hand, leech), yes),
                "vera_ivanovna_shuyskaya" => assert_eq!(has(&b.game.runner.discard, victim), yes),
                "phat_gioan_baotixita" => {
                    assert_eq!(b.game.runner.hand.len(), if yes { 2 } else { 4 })
                }
                "arella_salvatore" => {
                    assert_eq!(c.hand.len(), 7 - usize::from(yes));
                    assert_eq!(piece(&b, pad).advancement, i16::from(yes));
                }
                "reboot_thistle" => {
                    assert_eq!(installed(&b, root), yes);
                    assert_eq!(has(&c.discard, root), !yes);
                }
                "tucana" => {}
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn reduced_service_charges_each_power_counter_after_rez() {
    for n in 0..=4 {
        let mut b = table();
        let root = install(&mut b, "reduced_service", "new");
        b.game.corp.credits = 20;
        let cost = piece(&b, root).id.card().cost.unwrap();
        start(&mut b);
        rez(&mut b, root);
        assert_eq!(b.game.corp.credits, 20 - cost);
        amount(&mut b, root, n);
        finish(&mut b);
        assert_eq!(piece(&b, root).power, n);
        assert_eq!(b.game.corp.credits, 20 - cost - n);
    }
}

#[test]
fn additional_rez_cost_forfeits_only_the_chosen_agenda_or_trashes_three_from_hq() {
    for print in [
        "corporate_town",
        "ibrahim_salem",
        "oberth_protocol",
        "plutus",
    ] {
        for forfeit in [true, false] {
            if !forfeit && print != "plutus" {
                continue;
            }
            let mut b = table();
            let root = install(&mut b, print, "new");
            let [keep, lose] = ["project_atlas", "hostile_takeover"].map(|p| {
                let card = copy(&mut b, p);
                let uid = card.uid;
                b.game.add_to_score_area(card, Corp, false).unwrap();
                uid
            });
            b.game.corp.credits = 20;
            start(&mut b);
            rez(&mut b, root);
            if print == "plutus" {
                answer(&mut b, root, forfeit);
            }
            if forfeit {
                select(&mut b, root, lose);
            } else {
                let chosen: Vec<_> = b.game.corp.hand[..3].iter().map(|p| p.uid).collect();
                for uid in chosen {
                    select(&mut b, root, uid);
                }
            }
            finish(&mut b);
            let c = &b.game.corp;
            assert!(piece(&b, root).rezzed);
            assert_eq!(
                (c.points, c.hand.len()),
                if forfeit { (2, 6) } else { (3, 3) }
            );
            assert!(has(&c.scored, keep));
            assert_eq!(has(&c.scored, lose), !forfeit);
        }
    }
}

#[test]
fn rez_marks_the_selected_copy_or_recycles_the_selected_pair() {
    for print in ["trieste_model_bioroids", "malia_z0l0k4", "reboot_acheron"] {
        let mut b = table();
        let root = install(&mut b, print, "new");
        let [first, second, last] = std::array::from_fn(|_| match print {
            "trieste_model_bioroids" => live(&mut b, "eli_1_0", "rd"),
            "malia_z0l0k4" => install(&mut b, "daily_casts", ""),
            _ => archived(&mut b, "hedge_fund"),
        });
        b.game.corp.credits = 20;
        start(&mut b);
        rez(&mut b, root);
        select(&mut b, root, second);
        if print == "reboot_acheron" {
            select(&mut b, root, last);
        }
        finish(&mut b);
        if print == "reboot_acheron" {
            assert!(has(&b.game.corp.discard, first));
            assert!(has(&b.game.corp.deck, second) && has(&b.game.corp.deck, last));
        } else {
            assert_eq!(b.game.rez_marks, [(root, second)]);
        }
    }
}

#[test]
fn install_rez_and_income_choose_the_printed_reward() {
    for print in [
        "amazon_industrial_zone",
        "tranquility_home_grid",
        "technoco",
        "nasx",
        "surat_city_grid",
    ] {
        for yes in [true, false] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let server = site(&b, root);
            let pad = install(
                &mut b,
                "pad_campaign",
                if print == "surat_city_grid" {
                    &server
                } else {
                    "new"
                },
            );
            let wall = install(&mut b, "ice_wall", "archives");
            let card = hand(
                &mut b,
                match print {
                    "technoco" => "leech",
                    "nasx" => "hedge_fund",
                    "amazon_industrial_zone" => "palisade",
                    _ => "pad_campaign",
                },
            );
            if print == "technoco" {
                runner(&mut b);
            } else {
                start(&mut b);
            }
            let credits = b.game.corp.credits;
            let hq = b.game.corp.hand.len();
            if print == "surat_city_grid" {
                rez(&mut b, pad);
            } else {
                let handle = b.game.uid(card);
                b.choose(|a| {
                    a["card"] == handle && (a["server"] == server || a["server"].is_null())
                });
            }
            if b.game.phase == Phase::Replace {
                choose_action(&mut b, Action::Answer(false));
            }
            match print {
                "tranquility_home_grid" => {
                    question(&mut b, root);
                    choose_action(
                        &mut b,
                        Action::CorpChoice(Choice::Mode(if yes {
                            ModeId::Gain
                        } else {
                            ModeId::Draw
                        })),
                    );
                }
                "surat_city_grid" if yes => select(&mut b, root, wall),
                "surat_city_grid" => decline(&mut b, root),
                "nasx" => amount(&mut b, root, 2 * i16::from(yes)),
                _ => answer(&mut b, root, yes),
            }
            finish(&mut b);
            let c = &b.game.corp;
            let n = i16::from(yes);
            match print {
                "tranquility_home_grid" => assert_eq!(
                    (c.credits, c.hand.len()),
                    (credits + 2 * n, hq - usize::from(yes))
                ),
                "amazon_industrial_zone" => assert_eq!(piece(&b, card).rezzed, yes),
                "surat_city_grid" => assert_eq!(piece(&b, wall).rezzed, yes),
                "technoco" => assert_eq!(
                    (c.credits, b.game.runner.credits),
                    (credits + n, 4 - piece(&b, card).id.card().cost.unwrap())
                ),
                "nasx" => assert_eq!(
                    (piece(&b, root).power, c.credits),
                    (2 * n, credits + 4 - 2 * n)
                ),
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn access_trash_options_keep_the_original_server_and_target_copies() {
    for print in [
        "calvin_b4l3y",
        "nanoetching_matrix",
        "overseer_matrix",
        "warroid_tracker",
        "vaporframe_fabricator",
    ] {
        let cases: &[_] = match print {
            "warroid_tracker" => &["accept"],
            "vaporframe_fabricator" => &["skip", "protect", "root"],
            _ => &["skip", "accept"],
        };
        for &result in cases {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let pad = hand(&mut b, "pad_campaign");
            let ice = hand(&mut b, "ice_wall");
            install(&mut b, "ice_wall", "new");
            let rig = [0, 1, 2].map(|_| install(&mut b, "cyberfeeder", ""));
            attack(&mut b, root);
            during(&mut b, |a| a["access"] == "trash");
            let yes = result == "accept";
            match print {
                "vaporframe_fabricator" if result == "skip" => decline(&mut b, root),
                "vaporframe_fabricator" => {
                    select(&mut b, root, if result == "root" { pad } else { ice });
                    new_remote(&mut b);
                }
                "warroid_tracker" => {
                    for &uid in &rig[1..] {
                        select(&mut b, root, uid);
                    }
                }
                _ => answer(&mut b, root, yes),
            }
            finish(&mut b);
            let c = &b.game.corp;
            assert!(has(&c.discard, root));
            match print {
                "calvin_b4l3y" => assert_eq!(c.hand.len(), if yes { 9 } else { 7 }),
                "nanoetching_matrix" => assert_eq!(c.credits, if yes { 7 } else { 5 }),
                "overseer_matrix" => assert_eq!(
                    (b.game.runner.tags, c.credits),
                    (u16::from(yes), 5 - i16::from(yes))
                ),
                "warroid_tracker" => {
                    assert!(installed(&b, rig[0]));
                    assert!(rig[1..].iter().all(|&uid| has(&b.game.runner.discard, uid)));
                }
                "vaporframe_fabricator" => {
                    assert_eq!(c.hand.len(), if result == "skip" { 7 } else { 6 });
                    assert_eq!(installed(&b, pad), result == "root");
                    assert_eq!(installed(&b, ice), result == "protect");
                }
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn accepting_or_declining_damage_replacements_and_advancement() {
    for print in ["tori_hanzo", "prana_condenser", "reconstruction_contract"] {
        for yes in [true, false] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let meat = print == "reconstruction_contract";
            let site = site(&b, root);
            let source = if meat {
                install(&mut b, "prisec", "new")
            } else {
                live(&mut b, "bathynomus", &site)
            };
            attack(&mut b, source);
            if meat {
                answer(&mut b, source, true);
            }
            answer(&mut b, root, yes);
            finish(&mut b);
            let r = &b.game.runner;
            match print {
                "reconstruction_contract" => {
                    assert_eq!(piece(&b, root).advancement, i16::from(yes))
                }
                "tori_hanzo" => {
                    assert_eq!((r.core, r.hand.len()), if yes { (1, 4) } else { (0, 2) })
                }
                _ => assert_eq!(
                    (piece(&b, root).power, r.hand.len()),
                    (i16::from(yes), 2 + usize::from(yes))
                ),
            }
        }
    }
}

#[test]
fn zaibatsu_preserves_each_prevention_cost_and_exposure_disclosure() {
    for result in ["skip", "no", "pay", "trash"] {
        let mut b = table();
        let root = install(&mut b, "zaibatsu_loyalty", "new");
        let target = install(&mut b, "project_atlas", "new");
        let event = hand(&mut b, "infiltration");
        runner(&mut b);
        let handle = b.game.uid(event);
        b.choose(|a| a["card"] == handle);
        choose_action(&mut b, Action::Answer(false));
        let handle = b.game.uid(target);
        b.choose(|a| a["card"] == handle);
        answer(&mut b, root, result != "skip");
        assert_eq!(piece(&b, root).rezzed, result != "skip");
        if result != "skip" {
            question(&mut b, root);
            choose_action(
                &mut b,
                match result {
                    "no" => Action::Answer(false),
                    "pay" => Action::CorpChoice(Choice::Amount(1)),
                    _ => Action::CorpChoice(Choice::Amount(0)),
                },
            );
        }
        let print = piece(&b, target).id;
        let revealed = b.game.activity().events.iter().any(|e| {
            matches!(
                &e.fact,
                crate::Occurrence::Reveal { side: Runner, ids, .. } if ids.contains(&print)
            )
        });
        finish(&mut b);
        let cost = if result == "skip" {
            0
        } else {
            id("zaibatsu_loyalty").unwrap().card().cost.unwrap()
        };
        assert_eq!(b.game.corp.credits, 5 - cost - i16::from(result == "pay"));
        assert_eq!(has(&b.game.corp.discard, root), result == "trash");
        assert_eq!(revealed, matches!(result, "skip" | "no"));
        assert_eq!(piece(&b, target).runner_seen, revealed);
    }
}
