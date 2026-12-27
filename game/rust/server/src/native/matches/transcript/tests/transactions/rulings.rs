//! Price attribution and disclosure in the published ruling cases.
//! Table captures both seats and the restored transaction after each choice.
use super::*;
use trace7_rules::{Phase, Uid, id, puzzle::Position};

pub(super) fn fixture(corp: Value, mut runner: Value, servers: Value, side: &str) -> Table {
    let rig = runner
        .as_object_mut()
        .unwrap()
        .remove("rig")
        .unwrap_or_else(|| json!([]));
    let position: Position = serde_json::from_value(json!({
        "id":"quoted","target":{"kind":"points"},"side":side,"clicks":3,
        "corp":corp,"runner":runner,"servers":servers,"rig":rig
    }))
    .unwrap();
    let mut game = position.open().unwrap();
    game.objective = None;
    Table::new(ManualMatch::opened(game))
}

pub(super) fn rows<'a>(
    t: &'a Table,
    side: usize,
    column: &'a str,
) -> impl Iterator<Item = &'a Value> {
    t.frames
        .iter()
        .flat_map(move |f| f.seats[side][column].as_array().into_iter().flatten())
}

pub(super) fn has_message(v: &Value, expected: &Value) -> bool {
    v == expected
        || match v {
            Value::Array(a) => a.iter().any(|x| has_message(x, expected)),
            Value::Object(m) => m.values().any(|x| has_message(x, expected)),
            _ => false,
        }
}

fn assert_rez(t: &Table, target: &str, source: &str, quotes: &[(i16, i16)]) {
    let source = view::printed_title(id(source).unwrap());
    let message = json!({"key":"Corp rezzes {card} for {credits}","args":{
        "card":view::printed_title(id(target).unwrap()),"credits":credit_message(quotes.last().unwrap().1 as u16)
    }});
    for side in 0..2 {
        let messages = rows(t, side, "logMessages").collect::<Vec<_>>();
        assert!(
            messages
                .iter()
                .any(|v| has_message(v, &message) && has_message(v, &source)),
            "{messages:?}"
        );
        let prices = rows(t, side, "boardReceipts")
            .filter(|v| v["kind"] == "price")
            .collect::<Vec<_>>();
        assert_eq!(prices.len(), quotes.len(), "{side} {prices:?}");
        for (receipt, &(base, paid)) in prices.into_iter().zip(quotes) {
            assert_eq!(receipt["base"], base);
            assert_eq!(receipt["paid"], paid);
            assert_eq!(
                receipt["parts"],
                json!([{"label":source,"amount":paid-base}])
            );
            assert!(receipt.get("extra").is_none());
        }
    }
}

/// Select by the live offer's physical card or destination. No label text is
/// used to recognize the action, including on restored pending choices.
pub(super) fn choose(t: &mut Table, pick: impl Fn(&Value) -> bool) {
    for _ in 0..12 {
        let g = t.game.trusted_game();
        let menu = t.game.menu(g.side);
        if let Some(a) = menu.iter().find(|a| pick(&view::action(g, a))) {
            return t.apply(a.clone());
        }
        assert!(menu.contains(&Action::Continue), "{menu:?}");
        t.apply(Action::Continue);
    }
    panic!("unavailable offer");
}

pub(super) fn choose_card(t: &mut Table, target: Uid) {
    let handle = t.game.trusted_game().uid(target);
    choose(t, |a| a["card"] == handle);
}

pub(super) fn until_action(t: &mut Table) {
    for _ in 0..48 {
        let g = t.game.trusted_game();
        if g.phase == Phase::Action || g.winner.is_some() {
            return;
        }
        let menu = t.game.menu(g.side);
        let answer = menu
            .iter()
            .find(|a| {
                matches!(
                    a,
                    Action::Continue
                        | Action::Answer(false)
                        | Action::Encounter(RunChoice::Leave | RunChoice::Central)
                )
            })
            .or_else(|| (menu.len() == 1).then(|| &menu[0]))
            .unwrap_or_else(|| panic!("{menu:?}"));
        t.apply(answer.clone());
    }
    panic!("did not settle")
}

#[test]
fn send_a_message_waives_all_rez_costs_including_piranhas_bad_publicity() {
    ruling!(
        [548],
        "Send a Message also ignores non-credit rez costs (fixture)"
    );
    let mut t = fixture(
        json!({"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]}),
        json!({"identity":"the_catalyst_convention_breaker","credits":5,"rig":["fransofia_ward"],"deck":["sure_gamble"]}),
        json!([{"id":"rd","ice":[{"id":"piranhas","rezzed":false}]},{"id":"remote1","root":[{"id":"send_a_message","counters":{"advancement":id("send_a_message").unwrap().card().advancement.unwrap()}}]}]),
        "corp",
    );
    let game = t.game.trusted_game();
    let agenda = game.server("remote1").unwrap().root[0].uid;
    let ice = game.server("rd").unwrap().ice[0].uid;
    assert_eq!(game.ice_rez_tax(game.piece(ice).unwrap()), 1);
    t.step(Action::Score(agenda));
    if !t.game.trusted_game().piece(ice).unwrap().rezzed {
        choose_card(&mut t, ice);
    }
    until_action(&mut t);
    let game = t.game.trusted_game();
    assert!(game.piece(ice).unwrap().rezzed);
    assert_eq!(game.bad_pub, 0);
    assert_eq!(game.corp.credits, 5);
    assert_rez(&t, "piranhas", "send_a_message", &[(5, 0)]);
}

#[test]
fn eminent_domain_shares_a_single_discount_between_installation_and_rez() {
    ruling!(
        [1041, 1044],
        "Eminent Domain splits five credits across install and Logjam rez"
    );
    let mut t = fixture(
        json!({"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["eminent_domain","logjam"],"deck":["hedge_fund"]}),
        json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}),
        json!([{"id":"rd","ice":["palisade"]}]),
        "corp",
    );
    let fresh = t
        .game
        .trusted_game()
        .corp
        .hand
        .iter()
        .find(|p| p.id.name() == "logjam")
        .unwrap()
        .uid;
    let before = t.game.trusted_game();
    let private = before.uid(
        before
            .corp
            .hand
            .iter()
            .find(|p| p.id.name() == "eminent_domain")
            .unwrap()
            .uid,
    );
    choose(&mut t, |a| a["kind"] == "expend");
    if t.game.menu(Corp).contains(&Action::Select(fresh)) {
        t.apply(Action::Select(fresh));
    }
    t.step(Action::Install {
        uid: fresh,
        server: Some("rd".into()),
        cost: 0,
    });
    until_action(&mut t);
    let game = t.game.trusted_game();
    assert!(game.piece(fresh).unwrap().rezzed);
    assert_eq!(game.piece(fresh).unwrap().advancement, 2);
    assert_eq!(game.corp.credits, 2);
    assert_rez(&t, "logjam", "eminent_domain", &[(1, 0), (6, 2)]);
    // The printed title pays for the discount. The original HQ handle
    // remains private even when the same activation spans multiple answers.
    for column in ["events", "logMessages", "boardReceipts", "resources"] {
        for value in rows(&t, 1, column) {
            assert!(!has_message(value, &json!(private)), "{column}: {value}");
        }
    }
}

#[test]
fn red_herrings_hides_an_unpaid_rd_agenda_from_every_unauthorized_viewer() {
    hidden_agenda("rd", "red_herrings", "hostile_takeover", [0, 10]);
}

fn hidden_agenda(site: &str, tax: &str, agenda: &str, credits: [i16; 2]) {
    for credits in credits {
        let mut t = fixture(
            json!({"identity":"the_syndicate_profit_over_principle","credits":5,"deck":[agenda]}),
            json!({"identity":"the_catalyst_convention_breaker","credits":credits,"deck":["sure_gamble"]}),
            json!([{"id":site,"root":[{"id":tax,"rezzed":true}]}]),
            "runner",
        );
        t.step(Action::Run("rd".into()));
        until_action(&mut t);
        let target = view::printed_title(id(agenda).unwrap());
        for (seat, visible) in [
            ("runner", true),
            ("corp", false),
            ("public", false),
            ("omni", true),
        ] {
            assert_eq!(
                t.frames
                    .iter()
                    .any(|f| has_message(&f.view(seat)["logMessages"], &target)),
                visible,
                "{seat} {credits}"
            );
        }
        assert_eq!(t.game.trusted_game().corp.deck[0].id.name(), agenda);
    }
}

#[test]
fn yagi_gives_an_immediate_jack_out_and_discloses_only_the_returned_ice() {
    ruling!(
        [387],
        "Yagi swaps an installed position, preserves the approach and offers an immediate jack out"
    );
    use trace7_rules::run::Window;
    for (phase, manual) in [
        (Window::ApproachIce, false),
        (Window::ApproachIce, true),
        (Window::EncounterIce, false),
        (Window::EncounterIce, true),
    ] {
        let mut t = fixture(
            json!({"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"],
                "hand":["tithe"],"scored":[{"id":"project_yagi_uda","counters":{"agenda":1}}]}),
            json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}),
            json!([{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]),
            "runner",
        );
        t.step(Action::Run("rd".into()));
        for _ in 0..12 {
            let g = t.game.trusted_game();
            if g.side == Corp && g.run.as_ref().is_some_and(|r| r.phase == phase) {
                break;
            }
            t.apply(Action::Continue);
        }
        t.game.set_priority([manual, false], false, false);
        let g = t.game.trusted_game();
        assert_eq!(g.run.as_ref().unwrap().phase, phase);
        let old = g.server("rd").unwrap().ice[0].uid;
        let slot = g.uid(old);
        let new = g.corp.hand[0].uid;
        t.apply(Action::Ability {
            uid: g.corp.scored[0].uid,
            index: 0,
        });
        if manual {
            assert_eq!(t.game.menu(Corp), [Action::Select(old)]);
            t.apply(Action::Select(old));
            assert_eq!(t.game.menu(Corp), [Action::Select(new)]);
            t.apply(Action::Select(new));
        }
        // Neither singleton can stand in for the Runner's jack-out decision.
        assert_eq!(t.game.trusted_game().side, Runner);
        assert!(t.game.menu(Runner).contains(&Action::Answer(true)));
        assert!(t.game.menu(Runner).contains(&Action::Answer(false)));
        let hidden = id("tithe").unwrap();
        let confirmation = view::forced_choice(
            trace7_rules::ForcedPrompt::Swap {
                source: id("project_yagi_uda").unwrap(),
                incoming: true,
            },
            hidden,
        );
        assert_eq!(
            rows(&t, 0, "logMessages").any(|m| has_message(m, &confirmation)),
            !manual
        );
        for viewer in ["runner", "public"] {
            for frame in &t.frames {
                let v = frame.view(viewer);
                assert!(!has_message(&v, &view::printed_title(hidden)));
                assert!(!has_message(&v, &json!(hidden.name())));
            }
        }
        t.apply(Action::Answer(false));
        let g = t.game.trusted_game();
        assert!(g.corp.hand.iter().any(|p| p.uid == old && !p.rezzed));
        let ice = &g.server("rd").unwrap().ice[0];
        assert_eq!(ice.uid, new);
        assert!(!ice.rezzed);
        let r = g.run.as_ref().unwrap();
        // The unfinished encounter is displaced, never transferred to
        // the incoming ice. Only an approach follows the new occupant.
        if phase == Window::ApproachIce {
            assert_eq!(r.ice, Some(new));
        } else {
            assert_ne!(r.ice, Some(new));
            assert!(r.subs.is_empty());
        }
        let returned = rows(&t, 1, "events")
            .find(|e| e["kind"] == "return")
            .unwrap();
        assert_eq!(returned["uid"], slot);
        assert_eq!(returned["id"], "palisade");
        assert_eq!(returned["destination"], "hand");
        assert!(returned.get("handUid").is_none());
        assert!(
            returned["offset"].as_u64().is_some_and(|n| n > 0),
            "{returned}"
        );
    }
}

#[test]
fn recovery_precedes_the_next_archives_access_and_hq_theft_is_a_new_event() {
    ruling!(
        [395],
        "Divested Trust resolves before choosing the next access and re-theft is a fresh event (fixture)"
    );
    let mut t = fixture(
        json!({"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"],
            "discard":["send_a_message","greenmail"],"scored":["divested_trust"]}),
        json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}),
        json!([]),
        "runner",
    );
    let first = t.game.trusted_game().corp.discard[0].uid;
    t.step(Action::Run("archives".into()));
    for _ in 0..48 {
        let g = t.game.trusted_game();
        if g.phase == Phase::Action && g.run.is_none() {
            break;
        }
        let menu = t.game.menu(g.side);
        let answer = [
            Action::Encounter(RunChoice::Archives(first)),
            Action::Encounter(RunChoice::Steal),
            Action::Answer(true),
            Action::Continue,
        ]
        .into_iter()
        .find(|x| menu.contains(x))
        .or_else(|| (menu.len() == 1).then(|| menu[0].clone()))
        .unwrap_or_else(|| panic!("{menu:?}"));
        t.apply(answer);
    }
    let g = t.game.trusted_game();
    assert_eq!(g.corp.hand[0].id.name(), "send_a_message");
    assert_eq!(g.runner.scored[0].id.name(), "greenmail");
    let points = g.runner.scored[0].id.card().points.unwrap();
    let returning = view::printed_title(id("send_a_message").unwrap());
    let source = view::printed_title(id("divested_trust").unwrap());
    assert!(
        rows(&t, 1, "logMessages").any(|m| has_message(m, &returning) && has_message(m, &source))
    );
    for side in 0..2 {
        let events = rows(&t, side, "events")
            .filter(|e| matches!(e["kind"].as_str(), Some("steal" | "return")))
            .collect::<Vec<_>>();
        assert_eq!(events.len(), 3, "{events:?}");
        assert_eq!(events[0]["kind"], "steal");
        assert_eq!(events[1]["kind"], "return");
        assert_eq!(events[1]["id"], "send_a_message");
        assert_eq!(events[1].get("handUid").is_some(), side == 0);
        assert_eq!(events[2]["kind"], "steal");
    }
    t.step(Action::Run("hq".into()));
    t.step(Action::Encounter(RunChoice::Steal));
    until_action(&mut t);
    assert_eq!(t.game.trusted_game().stolen_points - points, 6);
    assert_eq!(
        rows(&t, 1, "events")
            .filter(|e| e["kind"] == "steal")
            .count(),
        3
    );
}

#[test]
fn lightning_rezzes_two_echoes_together_and_derezzes_the_survivor_on_turn_end() {
    ruling!(
        [1054, 1055],
        "simultaneous Lightning rezzes give both Echoes two power and derez as many as possible"
    );
    let mut t = fixture(
        json!({"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]}),
        json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}),
        json!([{"id":"rd","ice":[{"id":"echo","rezzed":false},{"id":"echo","rezzed":false}]},
            {"id":"remote1","root":[{"id":"lightning_laboratory","counters":{"advancement":5}}]}]),
        "corp",
    );
    let g = t.game.trusted_game();
    let lab = g.server("remote1").unwrap().root[0].uid;
    let [first, second] = std::array::from_fn(|i| g.server("rd").unwrap().ice[i].uid);
    t.step(Action::Score(lab));
    assert_eq!(t.game.trusted_game().piece(lab).unwrap().agenda, 1);
    for _ in 0..3 {
        t.step(Action::Credit);
    }
    t.step(Action::EndTurn);
    t.step(Action::Run("rd".into()));
    t.step(Action::Answer(true));
    for _ in 0..12 {
        let g = t.game.trusted_game();
        if [first, second]
            .iter()
            .all(|&uid| g.piece(uid).unwrap().rezzed && g.piece(uid).unwrap().power == 2)
        {
            break;
        }
        let menu = t.game.menu(g.side);
        let choice = menu
            .iter()
            .find(|a| matches!(a, Action::Select(_) | Action::Answer(true)))
            .or_else(|| (menu.len() == 1).then(|| &menu[0]))
            .unwrap_or_else(|| panic!("{menu:?}"))
            .clone();
        t.apply(choice);
    }
    let mut g = t.game.trusted_game().clone();
    assert_eq!(g.piece(lab).unwrap().agenda, 0);
    assert_eq!(t.last()[1]["corp"]["scored"][0]["scoreEffect"], true);
    for uid in [first, second] {
        assert_eq!(g.piece(uid).unwrap().power, 2);
    }
    let echo = view::printed_title(id("echo").unwrap());
    let source = view::printed_title(id("lightning_laboratory").unwrap());
    let rez = json!({"key":"Corp rezzes {card} for {credits}","args":{"card":echo,"credits":credit_message(0)}});
    assert_eq!(
        rows(&t, 1, "logMessages")
            .filter(|m| has_message(m, &rez) && has_message(m, &source))
            .count(),
        2
    );
    g.trash(first).unwrap();
    g.run = None;
    g.phase = Phase::Action;
    g.side = Runner;
    g.runner.clicks = 0;
    // The second fixture starts with the delayed instruction still live
    // but one of the targeted copies gone.
    g.generation = 0;
    t = Table::new(ManualMatch::opened(g));
    t.step(Action::EndTurn);
    for _ in 0..12 {
        let g = t.game.trusted_game();
        if !g.piece(second).unwrap().rezzed {
            break;
        }
        let menu = t.game.menu(g.side);
        let choice = menu
            .iter()
            .find(|a| **a == Action::Select(second))
            .or_else(|| {
                menu.iter()
                    .find(|a| matches!(a, Action::Continue | Action::Discard(_)))
            })
            .unwrap_or_else(|| panic!("expected delayed derez in {menu:?}"))
            .clone();
        t.apply(choice);
    }
    assert!(!t.game.trusted_game().piece(second).unwrap().rezzed);
    let derez = json!({"key":"Corp derezzes {card}","args":{"card":echo}});
    assert!(rows(&t, 1, "logMessages").any(|m| has_message(m, &derez) && has_message(m, &source)));
    assert_ne!(t.last()[1]["corp"]["scored"][0]["scoreEffect"], true);
}

#[test]
fn the_payment_for_azef_can_overwrite_it_privately_or_rez_a_new_score_observer() {
    ruling!(
        [704, 714, 720, 721],
        "paying Azef allows Ob to install Malapert for the score, or overwrite Azef and abort"
    );
    for overwrite in [true, false] {
        let (paid, prize) = if overwrite {
            ("bass_ch1r180g4", "nico_campaign")
        } else {
            ("nico_campaign", "malapert_data_vault")
        };
        let mut t = fixture(
            json!({"identity":"ob_superheavy_logistics_extract_export_excel","credits":5,"deck":[prize,"hedge_fund"]}),
            json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"],"hand":["dirty_laundry","sure_gamble","pennyshaver"]}),
            json!([{"id":"remote1","root":[{"id":"azef_protocol","counters":{"advancement":3}}]},
                {"id":"remote2","root":[{"id":paid,"rezzed":true}]}]),
            "corp",
        );
        let g = t.game.trusted_game();
        let agenda = g.server("remote1").unwrap().root[0].uid;
        let sacrificed = g.server("remote2").unwrap().root[0].uid;
        let installed = g.corp.deck[0].uid;
        let bonus = g.corp.deck[1].uid;
        t.step(Action::Score(agenda));
        if t.game.trusted_game().piece(sacrificed).unwrap().rezzed {
            choose_card(&mut t, sacrificed);
        }
        t.step(Action::Answer(true));
        choose_card(&mut t, installed);
        choose(&mut t, |x| {
            x["server"] == "remote1" || x["mode"] == "remote1"
        });
        let mut search = false;
        for _ in 0..12 {
            let g = t.game.trusted_game();
            if g.phase == Phase::Action {
                break;
            }
            let menu = t.game.menu(g.side);
            let next = if g.phase == Phase::Replace {
                // Only an asset displaces the agenda. Malapert is an
                // upgrade and may be installed beside the scoring copy.
                let pick = if overwrite && menu.contains(&Action::Select(agenda)) {
                    Action::Select(agenda)
                } else {
                    Action::Answer(false)
                };
                assert!(menu.contains(&pick), "{menu:?}");
                pick
            } else if g.corp.scored.iter().any(|p| p.uid == agenda)
                && menu.contains(&Action::Select(installed))
            {
                // Order the newly installed score trigger before dealing damage.
                Action::Select(installed)
            } else if menu.contains(&Action::Select(bonus))
                && g.corp.scored.iter().any(|p| p.uid == agenda)
            {
                search = true;
                Action::Select(bonus)
            } else {
                [Action::Answer(true),Action::Continue].into_iter().find(|a|menu.contains(a))
                    .or_else(||(menu.len()==1).then(||menu[0].clone()))
                    .unwrap_or_else(||panic!("overwrite={overwrite} agenda={agenda} installed={installed} bonus={bonus} phase={:?} {menu:?}",g.phase))
            };
            t.apply(next);
        }
        let g = t.game.trusted_game();
        assert!(
            g.server("remote1")
                .unwrap()
                .root
                .iter()
                .any(|p| p.uid == installed && p.rezzed)
        );
        assert_eq!(
            g.corp.discard.iter().any(|p| p.uid == agenda),
            overwrite,
            "overwrite={overwrite}"
        );
        assert_eq!(g.corp.scored.iter().any(|p| p.uid == agenda), !overwrite);
        assert_eq!(search, !overwrite, "overwrite={overwrite}");
        if overwrite {
            let sacrificed = view::printed_title(id(paid).unwrap());
            let hidden = view::printed_title(id("azef_protocol").unwrap());
            let messages = rows(&t, 1, "logMessages").collect::<Vec<_>>();
            assert!(messages.iter().any(|m| has_message(
                m,
                &json!({"key":"Trashed {card}","args":{"card":sacrificed}})
            )));
            assert!(
                messages
                    .iter()
                    .any(|m| has_message(m, &language::msg("Trashed a facedown card")))
            );
            assert!(messages.iter().all(|m| !has_message(m, &hidden)));
        }
    }
}

#[test]
fn magistrate_hides_the_declined_or_unaffordable_agenda_from_the_corp_and_spectators() {
    ruling!(
        [1361],
        "no agenda reveal for Magistrate Revontulet on declined or unaffordable R&D theft"
    );
    hidden_agenda(
        "remote1",
        "magistrate_revontulet",
        "offworld_office",
        [2, 4],
    );
}

#[test]
fn warm_reception_derezzes_after_install_and_owns_only_the_second_derez_caption() {
    ruling!(
        [1056],
        "Warm Reception derezzes only after the installation choice"
    );
    let mut t = fixture(
        json!({"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["nico_campaign"],"deck":["hedge_fund"]}),
        json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}),
        json!([{"id":"remote1","root":[{"id":"warm_reception","rezzed":true}]},
            {"id":"remote2","root":[{"id":"bass_ch1r180g4","rezzed":true}]}]),
        "corp",
    );
    let mut g = t.game.trusted_game().clone();
    g.phase = Phase::Start;
    let warm = g.server("remote1").unwrap().root[0].uid;
    let bass = g.server("remote2").unwrap().root[0].uid;
    let nico = g.corp.hand[0].uid;
    t.game = ManualMatch::opened(g);
    let mut chose = false;
    for _ in 0..20 {
        let g = t.game.trusted_game();
        if g.phase == Phase::Action {
            break;
        }
        let menu = t.game.menu(g.side);
        let next = if menu.contains(&Action::Select(bass)) {
            assert!(g.installed().any(|p| p.uid == nico));
            chose = true;
            Action::Select(bass)
        } else {
            menu.iter()
                .find(
                    |x| matches!(x,Action::Install{uid,server:Some(s),..} if *uid==nico&&s=="new"),
                )
                .cloned()
                .or_else(|| {
                    [Action::Select(nico), Action::Answer(true), Action::Continue]
                        .into_iter()
                        .find(|x| menu.contains(x))
                })
                .or_else(|| (menu.len() == 1).then(|| menu[0].clone()))
                .unwrap_or_else(|| panic!("{menu:?}"))
        };
        t.apply(next);
    }
    let g = t.game.trusted_game();
    assert!(chose);
    assert!(!g.piece(warm).unwrap().rezzed && !g.piece(bass).unwrap().rezzed);
    let source = view::printed_title(id("warm_reception").unwrap());
    let target = view::printed_title(id("bass_ch1r180g4").unwrap());
    let self_derez = json!({"key":"Corp derezzes {card}","args":{"card":source}});
    let other = json!({"key":"Corp derezzes {card}","args":{"card":target}});
    let lines = rows(&t, 1, "logMessages")
        .filter(|m| has_message(m, &self_derez) || has_message(m, &other))
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["message"], self_derez);
    assert!(has_message(lines[1], &other) && has_message(lines[1], &source));
}

// HQ draws two distinct slots from a seeded position. Put the two access
// targets into those slots without assigning priority to a card title.
fn hq_install_offer() -> Table {
    let cards = ["nico_campaign", "greenmail", "byte"];
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut t = fixture(
            json!({"identity":"poetri_luxury_brands_all_the_rage","credits":5,"hand":order.map(|i| cards[i]),"deck":["hedge_fund"]}),
            json!({"identity":"the_catalyst_convention_breaker","credits":5,"rig":["docklands_pass"],"deck":["sure_gamble"]}),
            json!([]),
            "runner",
        );
        t.step(Action::Run("hq".into()));
        let mut seen = false;
        for _ in 0..24 {
            let g = t.game.trusted_game();
            let menu = t.game.menu(g.side);
            if g.run.is_none() {
                break;
            }
            if let Some(access) = g.accessed_card() {
                let name = g.piece(access).unwrap().id.name();
                if !seen
                    && name == "nico_campaign"
                    && menu.contains(&Action::Encounter(RunChoice::Leave))
                {
                    let ids = t.last()[1]["corp"]["hand"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter_map(|p| p["id"].as_str())
                        .collect::<Vec<_>>();
                    assert_eq!(ids, ["nico_campaign"]);
                    seen = true;
                    t.apply(Action::Encounter(RunChoice::Leave));
                    continue;
                }
                if seen
                    && name == "greenmail"
                    && menu.contains(&Action::Encounter(RunChoice::Steal))
                {
                    t.apply(Action::Encounter(RunChoice::Steal));
                    return t;
                }
                break;
            }
            let action = menu
                .iter()
                .find(|a| {
                    matches!(
                        a,
                        Action::Answer(true)
                            | Action::Continue
                            | Action::Encounter(RunChoice::Central)
                    )
                })
                .unwrap_or_else(|| panic!("{menu:?}"))
                .clone();
            t.apply(action);
        }
    }
    panic!("expected two HQ accesses")
}

#[test]
fn only_the_known_hq_install_is_announced_and_remembered_during_a_breach() {
    ruling!(
        [1161],
        "only previously accessed HQ cards are visible during Poétrï installation"
    );
    for known in [true, false] {
        let mut t = hq_install_offer();
        let name = if known { "nico_campaign" } else { "byte" };
        let copy = t
            .game
            .trusted_game()
            .corp
            .hand
            .iter()
            .find(|p| p.id.name() == name)
            .unwrap()
            .uid;
        choose_card(&mut t, copy);
        if t.game
            .trusted_game()
            .corp
            .hand
            .iter()
            .any(|p| p.uid == copy)
        {
            choose(&mut t, |a| a["server"] == "new" || a["mode"] == "new");
        }
        until_action(&mut t);
        let v = &t.last()[1];
        assert!(
            v["corp"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p.get("id").is_none())
        );
        let root = v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["root"].as_array().into_iter().flatten())
            .next()
            .unwrap();
        assert!(root.get("id").is_none());
        assert_eq!(root["seenId"].as_str(), known.then_some("nico_campaign"));
        let line = json!({"key":"Corp installs {card} from {server}","args":{"card":view::printed_title(id("nico_campaign").unwrap()),"server":{"key":"HQ"}}});
        assert_eq!(
            rows(&t, 1, "logMessages").any(|r| has_message(r, &line)),
            known
        );
        let secret = view::printed_title(id("byte").unwrap());
        for column in ["events", "logMessages", "boardReceipts"] {
            assert!(
                !rows(&t, 1, column)
                    .any(|r| has_message(r, &secret) || has_message(r, &json!("byte")))
            );
        }
    }
}

#[test]
fn deck_install_announces_the_position_without_identifying_the_ice() {
    ruling!(
        [907, 908, 1159],
        "R&D installs disclose depth and pay the ice install cost"
    );
    for ability in [false, true] {
        let corp = if ability {
            "epiphany_analytica_nations_undivided"
        } else {
            "poetri_luxury_brands_all_the_rage"
        };
        let mut t = fixture(
            json!({"identity":corp,"credits":5,"deck":["hedge_fund","tithe","palisade"]}),
            json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}),
            json!([{"id":"rd","ice":[{"id":"palisade","rezzed":false}]},{"id":"remote1","root":[{"id":"global_food_initiative","counters":{"advancement":6}}]}]),
            "corp",
        );
        let g = t.game.trusted_game();
        let source = g.corp.identity.uid;
        let agenda = g.server("remote1").unwrap().root[0].uid;
        let ice = g.corp.deck[1].uid;
        if ability {
            let mut g = g.clone();
            g.corp.identity.power = 1;
            t = Table::new(ManualMatch::opened(g));
            let handle = t.game.trusted_game().uid(source);
            choose(&mut t, |a| a["kind"] == "ability" && a["card"] == handle);
        } else {
            t.step(Action::Score(agenda));
        }
        for _ in 0..16 {
            let g = t.game.trusted_game();
            if g.server("rd").unwrap().ice.iter().any(|p| p.uid == ice) {
                break;
            }
            let menu = t.game.menu(g.side);
            let choice = menu
                .iter()
                .find(|x| {
                    **x == Action::Select(ice)
                        || matches!(x,Action::Install{uid,server:Some(s),..} if *uid==ice&&s=="rd")
                })
                .or_else(|| {
                    menu.iter()
                        .find(|a| matches!(a, Action::Answer(true) | Action::Continue))
                })
                .or_else(|| menu.iter().find(|a| **a == Action::Answer(false)))
                .unwrap_or_else(|| panic!("{menu:?}"))
                .clone();
            t.apply(choice);
        }
        assert_eq!(t.game.trusted_game().corp.credits, 4);
        assert!(
            t.game
                .trusted_game()
                .server("rd")
                .unwrap()
                .ice
                .iter()
                .any(|p| p.uid == ice)
        );
        let line = json!({"key":"Corp installs card {n} from the top of {server}","args":{"n":2,"server":{"key":"R&D"}}});
        assert!(rows(&t, 1, "logMessages").any(|m| has_message(m, &line)));
        assert!(
            !rows(&t, 1, "logMessages")
                .any(|m| has_message(m, &view::printed_title(id("tithe").unwrap())))
        );
    }
}

#[test]
fn a_negative_hand_limit_links_the_flatline_to_the_discard_check() {
    ruling!(
        [1147],
        "negative hand size flatlines before Magdalene can install Memory Diamond"
    );
    let base = fixture(
        json!({"identity":"the_syndicate_profit_over_principle", "credits":5, "deck":["hedge_fund"]}),
        json!({"identity":"magdalene_keino_chemutai_cryptarchitect", "credits":5, "hand":["t400_memory_diamond"], "deck":["sure_gamble"]}),
        json!([]),
        "runner",
    );
    let mut game = base.game.trusted_game().clone();
    game.runner.core = 6;
    game.runner.clicks = 0;
    let mut t = Table::new(ManualMatch::opened(game));
    t.step(Action::EndTurn);
    for v in t.last() {
        let facts = v["events"].as_array().unwrap();
        let check = facts.iter().find(|e| e["type"] == "handLimit").unwrap();
        let event = check["eventId"].as_str().unwrap();
        let rows = v["logMessages"].as_array().unwrap();
        let [.., limit, result] = rows.as_slice() else {
            panic!("{rows:?}")
        };
        assert_eq!(limit["cause"], json!({"kind":"rule","rule":"discard"}));
        assert_eq!(result["cause"], json!({"kind":"event","event":event}));
        assert_eq!(v["resultCause"], result["cause"]);
    }
}

#[test]
fn a_turn_start_trash_publishes_only_the_chosen_depth_in_rd() {
    ruling!(
        [1170, 1171],
        "Âu Cơ can spend power earned during turn-start and publishes the R&D index only"
    );
    let base = fixture(
        json!({"identity":"au_co_the_gold_standard_in_clones", "credits":5, "deck":["hedge_fund","tithe","palisade","byte","nico_campaign"]}),
        json!({"identity":"the_catalyst_convention_breaker", "credits":5, "hand":["sure_gamble"], "deck":["sure_gamble"]}),
        json!([]),
        "runner",
    );
    let mut game = base.game.trusted_game().clone();
    game.corp.identity.power = 2;
    game.runner.clicks = 0;
    let target = game.corp.deck[1].uid;
    let mut t = Table::new(ManualMatch::opened(game));
    t.step(Action::EndTurn);
    for _ in 0..12 {
        let g = t.game.trusted_game();
        if g.corp.discard.iter().any(|p| p.uid == target) {
            break;
        }
        let menu = t.game.menu(g.side);
        let next = menu
            .iter()
            .find(|x| **x == Action::Select(target))
            .or_else(|| {
                menu.iter()
                    .find(|a| matches!(a, Action::Answer(true) | Action::Continue))
            })
            .unwrap_or_else(|| panic!("{menu:?}"))
            .clone();
        t.apply(next);
    }
    assert!(
        t.game
            .trusted_game()
            .corp
            .discard
            .iter()
            .any(|p| p.uid == target)
    );
    let line = json!({"key":"Corp trashes card {n} from the top of {server}","args":{"n":2,"server":{"key":"R&D"}}});
    assert!(rows(&t, 1, "logMessages").any(|m| has_message(m, &line)));
    for field in ["events", "logMessages"] {
        assert!(!rows(&t, 1, field).any(|m| has_message(
            m,
            &view::printed_title(id("tithe").unwrap())
        ) || has_message(m, &json!("tithe"))));
    }
}
mod agendas;
