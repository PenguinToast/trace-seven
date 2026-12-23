//! End-to-end audience checks for tests/matches/rootsPassive.test.ts.
//! Confirm the access line while the reaction is unresolved and again after
//! the card has moved or been left in R&D. Later knowledge cannot amend it.
use super::*;

// engine/cards/historical/{reverieCorp,iceKitara}.ts. Only an exchange
// between two installed roots must fit both ways. The public move is a
// single operation even when neither root's print has been revealed.
#[test]
fn a_root_exchange_checks_both_destinations_and_keeps_one_public_receipt_after_restore() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "hand":["spin_doctor"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
        "servers":[
            {"id":"hq","root":[{"id":"red_herrings","rezzed":false}]},
            {"id":"remote1","root":[{"id":"daruma","rezzed":true},
                {"id":"offworld_office","rezzed":false},{"id":"crisium_grid","rezzed":false}]},
            {"id":"remote2","root":[{"id":"pad_campaign","rezzed":false}]}
        ]
    }));
    let g = t.game.trusted_game();
    let first = g
        .server("remote1")
        .unwrap()
        .root
        .iter()
        .find(|p| p.id.name() == "offworld_office")
        .unwrap();
    let second = &g.server("remote2").unwrap().root[0];
    let (a, b) = (first.uid, second.uid);
    let handles = [g.handle(first), g.handle(second)];
    let invalid = g.server("hq").unwrap().root[0].uid;
    let from_hand = g.corp.hand[0].uid;
    t.step(Action::Run("remote1".into()));
    t.step(Action::Answer(true));
    t.step(Action::Select(a));
    let menu = t.game.menu(Corp);
    assert!(!menu.contains(&Action::Select(invalid)));
    assert!(menu.contains(&Action::Select(from_hand)));
    t.apply(Action::Select(b));
    let g = t.game.trusted_game();
    assert!(g.server("remote1").unwrap().root.iter().any(|p| p.uid == b));
    assert_eq!(g.server("remote2").unwrap().root[0].uid, a);
    for seat in ["corp", "runner", "public", "omni"] {
        let v = t.frames.last().unwrap().view(seat);
        let moves = v["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "move")
            .collect::<Vec<_>>();
        assert_eq!(moves.len(), 2, "{seat}");
        assert_eq!(moves[0]["uid"], handles[0]);
        assert_eq!(moves[1]["uid"], handles[1]);
        assert_eq!(moves[0]["event"], moves[1]["event"]);
        assert!(moves[0]["event"].is_string());
        let logs = v["logMessages"].as_array().unwrap();
        assert_eq!(logs.len(), 1);
        for hidden in [
            "offworld_office",
            "pad_campaign",
            "Offworld Office",
            "PAD Campaign",
        ] {
            assert!(!v["logMessages"].to_string().contains(hidden));
        }
    }
}

fn access(print: &str, franchise: bool) -> Table {
    access_with_rig(print, franchise, json!([]))
}

fn access_with_rig(print: &str, franchise: bool, rig: Value) -> Table {
    let mut servers = vec![json!({"id":"hq","root":[],"ice":[{"id":"ice_wall","rezzed":false}]})];
    if franchise {
        servers.push(json!({"id":"remote1","root":[{"id":"franchise_city","rezzed":true}]}));
    }
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":[print,"hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["diesel","sure_gamble","cleaver","leech","mimic"],"deck":["diesel","sure_gamble"]},
        "servers":servers,"rig":rig
    }));
    t.step(Action::Run("rd".into()));
    for _ in 0..24 {
        let g = t.game.trusted_game();
        if t.last()[Runner as usize]["events"]
            .as_array()
            .is_some_and(|events| events.iter().any(|event| event["access"].is_object()))
        {
            return t;
        }
        let menu = t.game.menu(g.side);
        if menu.contains(&Action::Encounter(RunChoice::Central)) {
            t.apply(Action::Encounter(RunChoice::Central));
        } else {
            t.apply(Action::Continue);
        }
    }
    panic!("no R&D access for {print}");
}

fn check_access(t: &Table, print: &str, public: bool) {
    let name = &trace7_live::manual::id(print).unwrap().card().title;
    for seat in ["runner", "corp", "public", "omni"] {
        let known = public || matches!(seat, "runner" | "omni");
        let log = t.lines(seat);
        assert_eq!(
            log.iter().any(|line| line.contains(name.as_str())),
            known,
            "{print} {seat} {log:?}"
        );
        let mut seen = 0;
        for frame in &t.frames {
            let v = frame.view(seat);
            for e in v["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["access"].is_object())
            {
                assert_eq!(e["access"]["id"], print);
                assert_eq!(e["access"]["from"], "rd");
                assert!(log[e["at"].as_u64().unwrap() as usize - 1].contains(name.as_str()));
                seen += 1;
            }
        }
        assert_eq!(seen, usize::from(known), "{seat} {print}");
    }
}

fn leave(t: &mut Table) {
    for _ in 0..24 {
        let g = t.game.trusted_game();
        if g.run.is_none() {
            return;
        }
        let menu = t.game.menu(g.side);
        if menu.contains(&Action::Encounter(RunChoice::Leave)) {
            t.apply(Action::Encounter(RunChoice::Leave));
        } else {
            t.apply(Action::Continue);
        }
    }
    panic!("run stalled")
}

#[test]
fn rd_access_logs_only_name_cards_the_viewer_may_see() {
    for print in [
        "behold",
        "breached_dome",
        "byte",
        "esca",
        "honeyfarm",
        "news_team",
        "nightmare_archive",
        "shock",
        "snare",
        "space_camp",
        "pad_campaign",
    ] {
        let mut t = access(print, false);
        check_access(&t, print, print != "pad_campaign");
        match print {
            "behold" | "byte" | "snare" | "space_camp" | "news_team" | "nightmare_archive" => {
                t.step(Action::Answer(print == "news_team"))
            }
            _ => {}
        }
        leave(&mut t);
        check_access(&t, print, print != "pad_campaign");
    }
}

#[test]
fn franchise_city_makes_the_steal_target_public_before_the_steal() {
    let mut t = access("project_atlas", true);
    assert_eq!(t.game.trusted_game().corp.points, 1);
    assert_eq!(t.game.trusted_game().runner.points, 0);
    check_access(&t, "project_atlas", true);
    t.step(Action::Encounter(RunChoice::Steal));
    leave(&mut t);
    assert_eq!(t.game.trusted_game().runner.points, 2);
    check_access(&t, "project_atlas", true);
}

#[test]
fn rezzing_an_advanced_asset_does_not_name_it_in_the_earlier_record() {
    let print = "haas_arcology_ai";
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
        "servers":[{"id":"remote1","root":[print]}]
    }));
    let g = t.game.trusted_game();
    let target = &g.server("remote1").unwrap().root[0];
    let title = target.id.card().title.as_str();
    let uid = target.uid;
    let handle = g.uid(uid);
    t.step(Action::Advance(uid));
    let advance = t.frames.len() - 1;
    t.choose(|a| matches!(a, Action::Rez { uid: id, .. } if *id == uid));
    for viewer in ["corp", "runner", "public", "omni"] {
        let frame = t.frames[advance].view(viewer);
        let before = frame.to_string();
        let known = matches!(viewer, "corp" | "omni");
        if !known {
            assert!(!before.contains(title), "{viewer}");
        }
        assert_eq!(before.contains(print), known, "{viewer}");
        let rows = frame["advancements"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["uid"], handle);
        assert_eq!(rows[0]["amount"], 1);
        assert!(
            t.frames
                .last()
                .unwrap()
                .view(viewer)
                .to_string()
                .contains(print)
        );
    }
}

#[test]
fn spending_a_public_reserve_does_not_link_an_unrezzed_install_to_hq() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,
            "hand":["palisade"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
        "servers":[{"id":"hq","ice":["ice_wall"]},
                   {"id":"remote1","root":[{"id":"cybersand_harvester","rezzed":true,"counters":{"credit":2}}]}]
    }));
    let g = t.game.trusted_game();
    let hand = g.uid(g.corp.hand[0].uid);
    let bank = g.uid(g.server("remote1").unwrap().root[0].uid);
    t.choose(|a| matches!(a, Action::Install {server: Some(site), ..} if site == "hq"));
    t.step(Action::Answer(false));
    let g = t.game.trusted_game();
    let ice = &g.server("hq").unwrap().ice[1];
    assert!(!ice.rezzed);
    let installed = g.uid(ice.uid);
    assert_ne!(hand, installed);
    for viewer in ["corp", "runner", "public", "omni"] {
        let private = matches!(viewer, "corp" | "omni");
        let view = t.frames.last().unwrap().view(viewer);
        let event = view["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["kind"] == "install")
            .unwrap();
        assert_eq!(event["uid"], installed);
        if private {
            assert_eq!(event["id"], "palisade", "{viewer}");
            assert_eq!(event["handUid"], hand, "{viewer}");
        } else {
            assert!(event.get("id").is_none() && event.get("handUid").is_none());
            for frame in &t.frames {
                let payload = frame.view(viewer).to_string();
                assert!(!payload.contains(&hand), "{viewer}");
                assert!(!payload.to_lowercase().contains("palisade"), "{viewer}");
            }
        }
        assert!(
            view["resources"].as_array().unwrap().iter().any(|row| {
                row["kind"] == "storedCredits" && row["bankUid"] == bank && row["amount"] == -1
            }),
            "{viewer}"
        );
    }
}

// tests/engine/auditUpgradeEffects.test.ts. These reactions can reveal a
// previously unknown card, even when the player declines all optional effects.
#[test]
fn rd_access_reveals_mandatory_reactions_to_both_seats_and_keeps_other_cards_private() {
    for print in [
        "ganked",
        "increased_drop_rates",
        "mavirus",
        "cyberdex_virus_suite",
        "disposable_hq",
        "forced_connection",
        "intake",
        "product_placement",
        "tempus",
        "award_bait",
        "explode_a_palooza",
        "fetal_ai",
        "quantum_predictive_model",
        "tgtbt",
        "the_future_perfect",
        "breaker_bay_grid",
    ] {
        let mut t = Table::position(json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":[print,"hedge_fund"]},
            "runner":{"identity":"iain_stirling_retired_spook","credits":30,
                "hand":["sure_gamble","sure_gamble","sure_gamble"],"deck":["diesel"]},
        }));
        t.step(Action::Run("rd".into()));
        for _ in 0..100 {
            let g = t.game.trusted_game();
            if g.run.is_none() {
                break;
            }
            let menu = t.game.menu(g.side);
            let pick = [
                Action::Answer(false),
                Action::Bid(0),
                Action::Continue,
                Action::Encounter(RunChoice::Leave),
            ]
            .into_iter()
            .find(|a| menu.contains(a))
            .unwrap_or_else(|| menu[0].clone());
            t.apply(pick);
        }
        assert!(t.game.trusted_game().run.is_none(), "{print}");
        check_access(&t, print, print != "breaker_bay_grid");
    }
}

fn score_with_upgrade(print: &str, agenda: &str) -> Table {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
            "hand": if agenda == "vanity_project" { vec!["ice_wall"] } else { vec![] },
            "deck":["palisade","hedge_fund","hedge_fund"]},
        "runner":{"identity":"iain_stirling_retired_spook","credits":30,"deck":["diesel"]},
        "servers":[{"id":"remote1","root":[{"id":print,"rezzed":true},
            {"id":agenda,"counters":{"advancement":trace7_live::manual::id(agenda).unwrap().card().advancement.unwrap()}}]}],
    }));
    let uid = t.game.trusted_game().server("remote1").unwrap().root[1].uid;
    t.step(Action::Score(uid));
    let menu = t.game.menu(Corp);
    if menu.contains(&Action::Select(uid)) {
        t.apply(Action::Select(uid));
    }
    t
}

fn decline(t: &mut Table) {
    use trace7_rules::corp_extra::orders::Choice;
    t.choose(|a| {
        matches!(
            a,
            Action::Answer(false) | Action::CorpChoice(Choice::Decline | Choice::Done)
        )
    });
}

// tests/engine/auditUpgradeChoices.test.ts. Assert both the order and the
// audience of a reveal, independently of the other seat's hidden search.
#[test]
fn search_rotates_rd_handles_and_reveals_malaperts_pick_after_the_shuffle() {
    for print in ["malapert_data_vault", "tucana"] {
        for choice in ["skip", "shuffle", "take"] {
            let mut t = score_with_upgrade(print, "offworld_office");
            let g = t.game.trusted_game();
            let ice = g.corp.deck[0].uid;
            let marker = g.corp.deck[1].uid;
            let before = g.uid(marker);
            t.step(Action::Answer(choice != "skip"));
            match choice {
                "skip" => {}
                "shuffle" => decline(&mut t),
                _ => {
                    t.step(Action::Select(ice));
                    if print == "tucana" {
                        let g = t.game.trusted_game();
                        if !g.installed().any(|p| p.uid == ice) {
                            t.choose(
                                |a| matches!(a, Action::Install { server: Some(s), .. } if s == "new"),
                            );
                        }
                    }
                }
            }
            let g = t.game.trusted_game();
            assert_eq!(g.uid(marker) == before, choice == "skip");
            for viewer in ["runner", "public"] {
                let views = t.frames.iter().map(|f| f.view(viewer)).collect::<Vec<_>>();
                let events = views
                    .iter()
                    .flat_map(|f| f["events"].as_array().unwrap())
                    .collect::<Vec<_>>();
                let shuffled = events.iter().position(|e| e["kind"] == "shuffle");
                assert_eq!(shuffled.is_some(), choice != "skip");
                let shown = events
                    .iter()
                    .position(|e| e["kind"] == "reveal" && e["ids"] == json!(["palisade"]));
                let logs = t.lines(viewer);
                if choice != "take" {
                    assert!(shown.is_none());
                    assert!(g.corp.hand.is_empty());
                    assert!(g.corp.deck.iter().any(|p| p.uid == ice));
                    assert!(!logs.iter().any(|l| l.contains("Palisade")));
                } else if print == "tucana" {
                    assert!(g.installed().any(|p| p.uid == ice && p.rezzed));
                } else {
                    assert!(g.corp.hand.iter().any(|p| p.uid == ice));
                    let (shuffled, shown) = (shuffled.unwrap(), shown.unwrap());
                    assert!(shuffled < shown);
                    let at = events[shown]["at"].as_u64().unwrap();
                    assert!(at > events[shuffled]["at"].as_u64().unwrap());
                    assert!(
                        logs[at as usize - 1].contains("reveals Palisade"),
                        "{logs:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn declining_install_keeps_the_drawn_or_held_ice_private_and_the_upgrade_in_place() {
    for print in ["arella_salvatore", "mercia_b4ll4rd", "jinja_city_grid"] {
        let mut t = if print == "arella_salvatore" {
            score_with_upgrade(print, "vanity_project")
        } else {
            let draw = print == "jinja_city_grid";
            let mut t = Table::position(json!({
                "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":1,
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
                    "hand": if draw { vec![] } else { vec!["ice_wall"] },
                    "deck": if draw { vec!["ice_wall","hedge_fund"] } else { vec!["hedge_fund"] }},
                "runner":{"identity":"iain_stirling_retired_spook","credits":30,"deck":["diesel"]},
                "servers":[{"id":"remote1","root":[{"id":print,"rezzed":true}]}]
            }));
            if draw {
                t.step(Action::Draw);
            } else {
                t.step(Action::Credit);
                t.step(Action::EndTurn);
            }
            t
        };
        decline(&mut t);
        let g = t.game.trusted_game();
        assert_eq!(g.server("remote1").unwrap().root[0].id.name(), print);
        assert!(g.corp.hand.iter().any(|p| p.id.name() == "ice_wall"));
        for viewer in ["runner", "public"] {
            assert!(!t.lines(viewer).iter().any(|line| line.contains("Ice Wall")));
            for f in &t.frames {
                let payload = f.view(viewer).to_string();
                assert!(!payload.contains("ice_wall"), "{viewer} {print}");
            }
        }
    }
}

#[test]
fn nihongai_can_skip_the_look_or_keep_all_five_cards_private_and_in_order() {
    for look in [false, true] {
        let mut t = Table::position(json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
                "hand":["palisade"],"deck":["hedge_fund","hedge_fund","hedge_fund","hedge_fund","hedge_fund","hedge_fund"]},
            "runner":{"identity":"iain_stirling_retired_spook","credits":30,"deck":["diesel"]},
            "servers":[{"id":"rd","root":[{"id":"nihongai_grid","rezzed":true}]}]
        }));
        let g = t.game.trusted_game();
        let hq = g.corp.hand[0].uid;
        let first_five = |g: &trace7_rules::Game| {
            g.corp
                .deck
                .iter()
                .take(5)
                .map(|p| p.uid)
                .collect::<Vec<_>>()
        };
        let before = first_five(g);
        t.step(Action::Run("rd".into()));
        t.step(Action::Answer(look));
        if look {
            decline(&mut t);
        }
        let g = t.game.trusted_game();
        assert_eq!(g.corp.hand.len(), 1);
        assert_eq!(g.corp.hand[0].uid, hq);
        assert_eq!(first_five(g), before);
        for viewer in ["corp", "runner", "public"] {
            let views = t.frames.iter().map(|f| f.view(viewer)).collect::<Vec<_>>();
            let looks = views
                .iter()
                .flat_map(|v| v["events"].as_array().unwrap())
                .filter(|event| event["kind"] == "look")
                .collect::<Vec<_>>();
            if viewer == "corp" && look {
                assert_eq!(looks.len(), 1);
                assert_eq!(looks[0]["ids"], json!(vec!["hedge_fund"; 5]));
            } else {
                assert!(looks.is_empty());
            }
            if viewer != "corp" {
                assert!(!t.lines(viewer).iter().any(|line| line.contains("Palisade")));
            }
        }
    }
}

#[test]
fn a_public_type_declaration_precedes_a_private_grip_inspection_even_on_a_miss() {
    use trace7_rules::{Kind, corp_extra::orders::Choice};
    for kind in trace7_rules::cards::selection::CARD_TYPES {
        let mut t = Table::position(json!({
            "id":"salem","target":{"kind":"points"},"side":"corp","active":"runner","clicks":0,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund","ice_wall"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble","corroder","daily_casts","astrolabe"]},
            "servers":[{"id":"remote1","root":[{"id":"ibrahim_salem","rezzed":true}]}]
        }));
        t.step(Action::EndTurn);
        let action = Action::CorpChoice(Choice::Type(*kind));
        for _ in 0..12 {
            let menu = t.game.menu(t.game.trusted_game().side);
            if menu.contains(&action) {
                break;
            }
            t.apply(Action::Continue);
        }
        let names = ["Sure Gamble", "Corroder", "Daily Casts", "Astrolabe"];
        assert!(t.lines("corp").iter().all(|line| !line.contains(names[0])));
        t.apply(action);
        let name = trace7_live::manual::view::kind_label(*kind);
        for seat in ["corp", "runner", "public", "omni"] {
            let lines = t.lines(seat);
            let naming = lines
                .iter()
                .position(|line| line.contains("Ibrahim Salem") && line.contains(name))
                .unwrap_or_else(|| panic!("{seat} {lines:?}"));
            let grip = lines
                .iter()
                .position(|line| names.iter().all(|name| line.contains(name)));
            if matches!(seat, "corp" | "omni") {
                assert!(grip.is_some_and(|at| at > naming), "{seat} {lines:?}");
            } else {
                assert_eq!(grip, None, "{seat} {lines:?}");
            }
        }
        assert_eq!(t.game.trusted_game().runner.hand.len(), 4);
        if matches!(
            kind,
            Kind::Event | Kind::Program | Kind::Resource | Kind::Hardware
        ) {
            assert!(matches!(t.game.menu(Corp), [Action::Select(_)]));
        }
    }
}

// tests/engine/outcomesCorpUpgrades.test.ts
#[test]
fn accepting_the_rd_purge_names_mavirus_in_the_corp_log() {
    let mut t = access_with_rig(
        "mavirus",
        false,
        json!([{"id":"pelangi","counters":{"virus":2}}]),
    );
    t.step(Action::Answer(true));
    leave(&mut t);
    assert_eq!(t.game.trusted_game().rig[0].virus, 0);
    assert_eq!(t.game.trusted_game().runner.hand.len(), 5);
    check_access(&t, "mavirus", true);
    assert!(t.lines("corp").iter().any(|line| line == "Access Mavirus"));
}

#[test]
fn expending_angelique_reveals_the_paid_copy_and_hyoubu_recovers_the_credit() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":1,
        "corp":{"identity":"hyoubu_institute_absolute_clarity","credits":5,
            "hand":["angelique_garza_correa"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["diesel","sure_gamble","cleaver","leech","mimic"],"deck":["diesel"]},
        "servers":[{"id":"remote1","root":[{"id":"bellona","counters":{"advancement":5}}]}]
    }));
    let g = t.game.trusted_game();
    let bellona = g.server("remote1").unwrap().root[0].uid;
    let card = g.corp.hand[0].uid;
    t.step(Action::Score(bellona));
    let before = t.game.trusted_game().corp.credits;
    t.choose(|a| matches!(a, Action::Ability { uid, .. } if *uid==card));
    let g = t.game.trusted_game();
    assert_eq!(g.corp.credits, before);
    assert_eq!(g.corp.clicks, 0);
    assert!(g.corp.discard.iter().any(|p| p.uid == card && p.faceup));
    assert_eq!(g.runner.hand.len(), 4);
    let events = t.last()[Runner as usize]["events"].as_array().unwrap();
    let reveal = events
        .iter()
        .position(|e| e["kind"] == "reveal" && e["ids"] == json!(["angelique_garza_correa"]))
        .unwrap();
    let trash = events
        .iter()
        .position(|e| e["kind"] == "trash" && e["id"] == "angelique_garza_correa")
        .unwrap_or_else(|| panic!("{events:?}"));
    let damage = events.iter().position(|e| e["kind"] == "damage").unwrap();
    assert!(reveal < trash && trash < damage);
    assert_eq!(events[reveal]["from"], "hand");
    assert_eq!(events[reveal]["side"], "corp");
    assert!(events[reveal]["eventId"].is_string());
    assert!(events[reveal].get("uid").is_none());
    assert_eq!(events[damage]["source"], "angelique_garza_correa");
}
