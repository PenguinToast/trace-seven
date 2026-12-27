//! Test the seat projections for rulings that include log or payment assertions.
use super::*;
use trace7_rules::runner::Choice;

fn fixture(side: &str, hand: Value, deck: Value, rig: Value, servers: Value) -> Table {
    Table::position(json!({
       "id":"quoted","target":{"kind":"points"},"side":side,"clicks":3,
       "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"deck":deck,"hand":if side=="corp"{hand.clone()}else{json!([])}},
       "runner":{"identity":"the_catalyst_convention_breaker","credits":20,"hand":if side=="runner"{hand}else{json!([])}},
       "rig":rig,"servers":servers
    }))
}

fn launch(t: &mut Table) {
    t.choose(|a| matches!(a, Action::Play { .. }));
}

// Runs:90
#[test]
fn the_approach_toll_waits_for_all_four_accounts_and_publishes_one_receipt() {
    let setup = fixture(
        "runner",
        json!(["overclock"]),
        json!([]),
        json!([{"id":"penumbral_toolkit","counters":{"credit":4}},"the_twinning"]),
        json!([{"id":"hq","root":[{"id":"manegarm_skunkworks","rezzed":true}]}]),
    );
    let mut g = setup.game.trusted_game().clone();
    let event = g.runner.hand[0].uid;
    g.bad_pub = 2;
    let mut t = Table::new(ManualMatch::opened(g));
    t.game.set_manual_funding([false, true]);
    launch(&mut t);
    t.step(Action::Runner(Choice::Run("hq".into())));
    let pay = Action::Encounter(RunChoice::Pay(5));
    for _ in 0..24 {
        if t.game
            .trusted_game()
            .run
            .as_ref()
            .is_some_and(|r| r.phase == trace7_rules::run::Window::ApproachCost)
            && t.game.menu(t.game.trusted_game().side).contains(&pay)
        {
            break;
        }
        t.apply(Action::Continue);
    }
    t.game.set_manual_funding([false, true]);
    t.apply(pay);
    for (assigned, n) in [(vec![], 1), (vec![1], 2), (vec![1, 2], 1)] {
        let g = t.game.trusted_game();
        let funding = g.funding.as_ref().unwrap();
        assert_eq!(funding.cost, 5);
        assert_eq!(funding.assigned, assigned);
        assert_eq!(g.run.as_ref().unwrap().credits, 2);
        assert_eq!(g.piece(event).unwrap().credits, 5);
        let shown = &t.last()[Runner as usize]["funding"];
        assert_eq!(shown["cost"], 5);
        assert!(shown.to_string().contains("Manegarm Skunkworks"), "{shown}");
        assert!(!t.lines("corp").iter().any(|s| s.contains("pays 5 credits")));
        t.game.set_manual_funding([false, true]);
        t.apply(Action::Funding(n));
    }
    let g = t.game.trusted_game();
    assert_eq!(
        (
            g.run.as_ref().unwrap().credits,
            g.piece(event).unwrap().credits
        ),
        (1, 3)
    );
    assert_eq!(
        (g.runner.credits, g.rig[0].credits, g.rig[1].power),
        (18, 3, 1)
    );
    for seat in VIEWERS {
        let lines = t.lines(seat);
        let charges = lines
            .iter()
            .filter(|s| s.contains("pays 5 credits") || s.starts_with("Spent "))
            .collect::<Vec<_>>();
        assert_eq!(
            charges,
            [
                "Runner pays 5 credits · Manegarm Skunkworks · 1 from run credits · 2 from Overclock · 1 from Penumbral Toolkit · 1 from pool"
            ],
            "{seat}"
        );
    }
}

// Vantage:151
#[test]
fn cultivate_keeps_both_rd_choices_out_of_the_runner_log() {
    ruling!([1356], "Cultivate logs the deck choices only to the Corp");
    let mut t = fixture(
        "corp",
        json!(["cultivate"]),
        json!(["palisade", "nico_campaign"]),
        json!([]),
        json!([]),
    );
    launch(&mut t);
    for _ in 0..20 {
        let g = t.game.trusted_game();
        if g.phase == Phase::Action || g.winner.is_some() {
            break;
        }
        let next = t.game.menu(g.side)[0].clone();
        t.apply(next);
    }
    assert_eq!(
        t.game
            .trusted_game()
            .corp
            .discard
            .iter()
            .filter(|p| !p.faceup)
            .count(),
        1
    );
    for print in ["nico_campaign", "palisade"] {
        for seat in ["public", "runner"] {
            assert!(!named(&t, seat, print), "{print} {seat}");
        }
    }
}

// Runs:183
#[test]
fn an_off_run_encounter_ends_without_consuming_the_next_access() {
    ruling!(
        [443],
        "Ganked! via Deep Dive ends only the encounter, then a second card can be accessed"
    );
    let setup = fixture(
        "runner",
        json!(["deep_dive"]),
        json!(["offworld_office", "ganked"]),
        json!([{"id":"penumbral_toolkit","counters":{"credit":4}}]),
        json!([{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]),
    );
    let mut g = setup.game.trusted_game().clone();
    g.successful = ["hq".into(), "rd".into(), "archives".into()].into();
    let (agenda, trap) = (g.corp.deck[0].uid, g.corp.deck[1].uid);
    let mut t = Table::new(ManualMatch::opened(g));
    launch(&mut t);
    let mut off = false;
    for _ in 0..60 {
        let g = t.game.trusted_game();
        if g.phase == Phase::Action || g.winner.is_some() {
            break;
        }
        if let Some(r) = &g.run
            && r.ice.is_some()
        {
            off = true;
            assert!(r.off_run());
            assert_eq!(trace7_rules::pay::ordinary(g), g.runner.credits);
        }
        let menu = t.game.menu(g.side);
        let next = menu
            .iter()
            .find(
                |a| matches!(a,Action::Runner(Choice::Pick(uid))|Action::Select(uid) if *uid==trap),
            )
            .or_else(|| {
                menu.iter().find(|a| {
                    matches!(
                        a,
                        Action::Answer(true)
                            | Action::Continue
                            | Action::Encounter(RunChoice::Steal)
                    )
                })
            })
            .unwrap_or(&menu[0])
            .clone();
        t.apply(next);
    }
    let g = t.game.trusted_game();
    assert!(off, "{:?}", t.lines("corp"));
    assert_eq!(g.rig[0].credits, 4);
    assert!(g.corp.discard.iter().any(|p| p.uid == trap));
    assert!(g.runner.scored.iter().any(|p| p.uid == agenda));
    assert!(
        t.lines("corp")
            .iter()
            .any(|s| s.contains("Encounter Palisade") && s.contains("Ganked")),
        "{:?}",
        t.lines("corp")
    );
    let v = t
        .frames
        .iter()
        .flat_map(|f| f.seats[Runner as usize]["events"].as_array().unwrap())
        .find(|e| e["kind"] == "steal")
        .unwrap();
    assert_eq!(v["from"], "rd", "{v}");
}

/// Use typed choices at timing boundaries. Captions are checked independently
/// after each frame is authenticated, restored, and projected for both seats.
fn settle_actions(t: &mut Table, mut pick: impl FnMut(&Game, &[Action]) -> Option<Action>) {
    for _ in 0..80 {
        let g = t.game.trusted_game();
        if g.phase == Phase::Action || g.winner.is_some() {
            return;
        }
        let menu = t.game.menu(g.side);
        let a = pick(g, menu)
            .or_else(|| {
                menu.iter()
                    .find(|a| {
                        matches!(
                            a,
                            Action::Continue | Action::Bid(0) | Action::Encounter(RunChoice::Leave)
                        )
                    })
                    .cloned()
            })
            .unwrap_or_else(|| menu[0].clone());
        t.apply(a);
    }
    panic!("unsettled transaction")
}

fn psi(g: &Game, menu: &[Action]) -> Option<Action> {
    let bid = Action::Bid(i16::from(g.side == Corp));
    menu.contains(&bid).then_some(bid)
}

// Early:166
#[test]
fn a_restricted_access_still_reveals_the_set_aside_agenda_to_both_players() {
    ruling!(
        [375],
        "Khusyuk reveals but cannot access set-aside cards through a self-only access restriction (Ash fixture)"
    );
    let mut t = fixture(
        "runner",
        json!(["khusyuk"]),
        json!(["offworld_office"]),
        json!(["cleaver"]),
        json!([{"id":"rd","root":[{"id":"adrian_seis","rezzed":true}]}]),
    );
    launch(&mut t);
    settle_actions(&mut t, psi);
    for seat in ["corp", "runner"] {
        assert!(
            named(&t, seat, "offworld_office"),
            "{seat} {:?}",
            t.lines(seat)
        );
        assert!(!t.frames.iter().any(|f| {
            f.view(seat)["events"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["kind"] == "access")
        }));
    }
    assert_eq!(t.game.trusted_game().corp.deck.len(), 1);
}

// Early:258
#[test]
fn passing_the_same_unrezzed_wall_twice_awards_bravado_only_once() {
    ruling!(
        [392, 407],
        "Letheia forces a second pass but Bravado counts each unrezzed ice only once"
    );
    let mut t = fixture(
        "runner",
        json!(["bravado"]),
        json!([]),
        json!([]),
        json!([{"id":"hq","root":[{"id":"letheia_nisei","rezzed":true}],"ice":[{"id":"palisade","rezzed":false}]}]),
    );
    let cost = id("bravado").unwrap().card().cost.unwrap();
    let grid = t.game.trusted_game().server("hq").unwrap().root[0].uid;
    launch(&mut t);
    let mut count = 0;
    settle_actions(&mut t, |g, menu| {
        if let Some(r) = &g.run {
            count = count.max(r.passed)
        }
        psi(g, menu).or_else(|| {
            menu.iter()
                .find(|a| {
                    matches!(a, Action::Answer(yes) if *yes==(g.side==Corp))
                        || matches!(a,Action::Runner(Choice::Run(site)) if site=="hq")
                })
                .cloned()
        })
    });
    assert_eq!(count, 2);
    let g = t.game.trusted_game();
    assert!(g.corp.discard.iter().any(|p| p.uid == grid));
    let lines = t.lines("runner");
    assert!(
        lines
            .iter()
            .any(|s| s == "Runner moves to the outermost position of HQ · Letheia Nisei"),
        "{lines:?}"
    );
    assert_eq!(g.runner.credits, 27 - cost);
}

// Early:381
#[test]
fn the_redirected_server_drives_the_final_success_reaction_before_breach() {
    ruling!(
        [435],
        "Hyoubu ends a successful run before breach on the final server (Sneakdoor fixture)"
    );
    let mut t = Table::position(json!({
    "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
    "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"hand":["hyoubu_precog_manifold"]},
    "runner":{"identity":"the_catalyst_convention_breaker","credits":20,"hand":["maintenance_access"]}
    }));
    launch(&mut t);
    settle_actions(&mut t, |_, menu| {
        menu.iter()
            .find(|a| matches!(a,Action::Runner(Choice::Assign(Some(site))) if site=="hq"))
            .cloned()
    });
    let mut g = t.game.trusted_game().clone();
    g.generation = 0;
    g.active = Runner;
    g.side = Runner;
    g.runner.clicks = 3;
    let mut t = Table::new(ManualMatch::opened(g));
    launch(&mut t);
    settle_actions(&mut t, psi);
    let lines = t.lines("runner");
    assert!(
        lines
            .iter()
            .any(|s| s == "Run redirected to HQ · Maintenance Access"),
        "{lines:?}"
    );
    let g = t.game.trusted_game();
    assert_eq!(g.successful.servers(), ["hq"]);
    assert!(!g.breached.iter().any(|s| s == "hq"));
}

// Borealis:252
#[test]
fn pinhole_access_and_the_trap_encounter_keep_the_attacked_server_and_separate_causes() {
    ruling!(
        [633, 634, 635, 636],
        "Pinhole access and Ganked encounter preserve the attacked server without a breach (server ability fixture)"
    );
    let mut t = fixture(
        "runner",
        json!(["pinhole_threading"]),
        json!([]),
        json!([]),
        json!([{"id":"remote1","ice":[{"id":"palisade","rezzed":true}],"root":[{"id":"ganked","rezzed":true}]}]),
    );
    let s = t.game.trusted_game().server("remote1").unwrap();
    let (ice, trap) = (s.ice[0].uid, s.root[0].uid);
    launch(&mut t);
    let mut encounter = false;
    let mut access = false;
    settle_actions(&mut t, |g, menu| {
        access |= g.accessed_card() == Some(trap);
        if let Some(r) = &g.run
            && r.ice.is_some()
        {
            encounter = true;
            assert_eq!(r.server, "archives");
            assert_eq!(r.ice, Some(ice));
            assert_ne!(r.server, "remote1");
        }
        menu.iter().find(|a|matches!(a,Action::Runner(Choice::Run(site)) if site=="archives")||matches!(a,Action::Runner(Choice::Pick(uid))|Action::Select(uid) if *uid==trap||*uid==ice)||matches!(a,Action::Answer(true))).cloned()
    });
    assert!(encounter && access);
    assert!(t.game.trusted_game().breached.is_empty());
    let lines = t.lines("runner");
    for expected in [
        "Access Ganked! · Pinhole Threading",
        "Encounter Palisade · Ganked!",
    ] {
        assert!(lines.iter().any(|s| s == expected), "{lines:?}");
    }
}

#[test]
fn pinhole_trash_payment_is_visible_to_both_players_and_replays() {
    let mut t = fixture(
        "runner",
        json!(["pinhole_threading"]),
        json!([]),
        json!([]),
        json!([{"id":"remote1","root":[{"id":"manegarm_skunkworks","rezzed":false}]}]),
    );
    let target = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
    launch(&mut t);
    t.step(Action::Runner(Choice::Run("archives".into())));
    settle_actions(&mut t, |_, menu| {
        menu.iter()
            .find(|a| {
                matches!(a, Action::Select(uid) if *uid == target)
                    || matches!(a, Action::Encounter(RunChoice::Trash(3)))
            })
            .cloned()
    });
    let g = t.game.trusted_game();
    assert!(g.corp.discard.iter().any(|p| p.uid == target));
    assert!(g.breached.is_empty());

    // Table compares each live receipt to the one restored from that step.
    for seat in ["runner", "corp"] {
        let mut charges = 0;
        for frame in &t.frames {
            let v = frame.view(seat);
            for row in v["resources"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["reason"] == "paid" && r["side"] == "runner" && r["amount"] == -3)
            {
                charges += 1;
                assert_eq!(row["kind"], "credits");
                assert_eq!(row["sourceId"], "manegarm_skunkworks");
                let payment = super::super::ledger::owner(&v, row);
                assert_eq!(payment["type"], "payment");
                assert_eq!(
                    payment["cause"],
                    json!({"kind":"card","id":"manegarm_skunkworks"})
                );
            }
        }
        assert_eq!(charges, 1, "{seat}");
    }
}

// Borealis:353
#[test]
fn terminal_resolution_offers_eligible_scoring_before_the_clicks_end() {
    ruling!(
        [679],
        "Big Deal can score before terminal closes the action phase, subject to eligibility"
    );
    for eligible in [true, false] {
        let setup = fixture(
            "corp",
            json!(["big_deal"]),
            json!([]),
            json!([]),
            json!([{"id":"remote1","root":["offworld_office"]}]),
        );
        let mut g = setup.game.trusted_game().clone();
        let source = g.corp.hand[0].uid;
        if !eligible {
            g.score_locks.push(trace7_rules::ScoreLock {
                target: None,
                declaration: None,
                scope: trace7_rules::ScoreScope::Score,
            });
        }
        let mut t = Table::new(ManualMatch::opened(g));
        launch(&mut t);
        settle_actions(&mut t, |_, menu| {
            menu.iter()
                .find(|a| matches!(a, Action::Answer(true) | Action::Score(_)))
                .cloned()
        });
        let g = t.game.trusted_game();
        assert_eq!(g.corp.scored.len(), usize::from(eligible));
        let lines = t.lines("runner");
        assert_eq!(
            lines
                .iter()
                .any(|s| s == "Corp scores Offworld Office · 2 points · Big Deal"),
            eligible,
            "{lines:?}"
        );
        assert_eq!(g.corp.clicks, 0);
        assert!(g.corp.removed.iter().any(|p| p.uid == source));
    }
}

// Early:211
#[test]
fn operation_repeats_are_quoted_and_logged_between_the_draw_batches() {
    ruling!(
        [386],
        "Fully Operational counts defended occupied remotes after the first choice, then locks the count (install-on-draw fixture)"
    );
    use trace7_rules::{cards::orders::modes::ModeId, corp_extra::orders::Choice};
    let mut t = fixture(
        "corp",
        json!(["fully_operational"]),
        json!(vec!["hedge_fund"; 6]),
        json!([]),
        json!([{"id":"remote1","root":["nico_campaign"],"ice":["palisade"]},{"id":"remote2","root":["nico_campaign"]}]),
    );
    launch(&mut t);
    for taken in 0..=1 {
        let view = t.frames.last().unwrap().view("corp");
        let menu = &view["effectChoices"];
        assert_eq!(menu["limit"].as_u64(), (taken > 0).then_some(2), "{menu}");
        let draw = menu["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["mode"] == "draw-2-cards")
            .unwrap();
        assert_eq!(draw["taken"], taken);
        t.apply(Action::CorpChoice(Choice::Mode(ModeId::DrawCards)));
    }
    assert_eq!(t.game.trusted_game().corp.hand.len(), 4);
    for seat in ["corp", "runner"] {
        let lines = t.lines(seat);
        let operation = lines
            .iter()
            .map(String::as_str)
            .filter(|l| l.contains("Fully Operational"))
            .skip(1)
            .collect::<Vec<_>>();
        assert_eq!(
            operation,
            [
                "Corp draws 2 cards · Fully Operational",
                "Fully Operational · 1 repeat",
                "Corp draws 2 cards · Fully Operational"
            ],
            "{lines:?}"
        );
    }
}

// Elevation:172
#[test]
fn peer_review_keeps_the_newly_drawn_agenda_private_during_installation() {
    ruling!(
        [1181, 1182],
        "Peer Review conceals the install and lets Zwicky draw the card to install first"
    );
    let mut t = Table::position(json!({
        "id":"review","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_zwicky_group_invisible_hands","credits":20,"deck":["offworld_office"],"hand":["peer_review","palisade","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":20}
    }));
    let g = t.game.trusted_game();
    let source = g
        .corp
        .hand
        .iter()
        .find(|p| p.id.name() == "peer_review")
        .unwrap()
        .uid;
    let agenda = g.corp.deck[0].uid;
    t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==source));
    settle_actions(&mut t, |_, menu| {
        menu.iter()
            .find(|a| matches!(a,Action::Select(uid)|Action::Install{uid,..} if *uid==agenda))
            .cloned()
    });
    let g = t.game.trusted_game();
    let p = g
        .servers
        .iter()
        .flat_map(|s| &s.root)
        .find(|p| p.uid == agenda)
        .unwrap();
    assert!(!p.faceup && !p.rezzed);
    for seat in ["runner", "public"] {
        assert!(
            !named(&t, seat, "offworld_office"),
            "{seat} {:?}",
            t.lines(seat)
        );
    }
}

// Elevation:183
#[test]
fn mitra_pays_out_with_or_without_swapping_and_never_trashes_the_approached_copy() {
    ruling!(
        [1183, 1184, 1185],
        "Mitra may pay out alone or swap from Archives with no trash or installation of other ice"
    );
    for swap in [false, true] {
        let mut t = Table::position(json!({
            "id":"swap","target":{"kind":"points"},"side":"runner","clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"discard":["whitespace"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":20},
            "servers":[{"id":"hq","root":[{"id":"mitra_aman","rezzed":true}],"ice":[{"id":"palisade","rezzed":true},{"id":"palisade","rezzed":true}]}]
        }));
        let g = t.game.trusted_game();
        let hq = g.server("hq").unwrap();
        let (grid, inner, outer) = (hq.root[0].uid, hq.ice[0].uid, hq.ice[1].uid);
        let incoming = g.corp.discard[0].uid;
        settle_actions(&mut t, |_, _| None);
        t.apply(Action::Run("hq".into()));
        settle_actions(&mut t, |g, menu| {
            assert!(!menu.contains(&Action::Select(inner)));
            assert!(!g.activity().events.iter().any(
                |e| matches!(e.fact,trace7_rules::Occurrence::Trash{card,..} if card.uid==outer)
            ));
            menu.iter().find(|a|matches!(a,Action::Select(uid) if swap&&*uid==incoming)).or_else(||menu.iter().find(|a| matches!(a,Action::Answer(yes) if *yes==!menu.contains(&Action::Select(incoming))))).cloned()
        });
        let g = t.game.trusted_game();
        assert_eq!(g.corp.credits, 23);
        assert!(g.corp.discard.iter().any(|p| p.uid == grid));
        assert_eq!(
            g.server("hq")
                .unwrap()
                .ice
                .iter()
                .map(|p| p.uid)
                .collect::<Vec<_>>(),
            [inner, if swap { incoming } else { outer }]
        );
        let lines = t.lines("runner");
        assert_eq!(
            lines
                .iter()
                .map(String::as_str)
                .find(|line| line.starts_with("Corp swaps")),
            swap.then_some("Corp swaps a card in HQ · Mitra Aman"),
            "{lines:?}"
        );
    }
}

// Liberation:399
#[test]
fn burner_tracks_the_selected_card_order_and_only_publishes_the_chosen_end() {
    ruling!(
        [1015, 1016],
        "Burner controls placement and order for both revealed cards"
    );
    for order in [[true, true], [false, false], [true, false], [false, true]] {
        let mut t = Table::position(json!({
            "id":"ends","target":{"kind":"points"},"side":"runner","clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"hand":["palisade","hedge_fund"],"deck":["tithe"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":20,"hand":["burner"]},
            "servers":[]
        }));
        let g = t.game.trusted_game();
        let first = g.corp.hand[1].uid;
        let second = g.corp.hand[0].uid;
        let mut expected = vec![g.corp.deck[0].uid];
        let mut n = 0;
        settle_actions(&mut t, |_, _| None);
        launch(&mut t);
        settle_actions(&mut t, |_, menu| {
            if menu.contains(&Action::Answer(true)) {
                let top = order[n];
                let card = [first, second][n];
                if top {
                    expected.insert(0, card)
                } else {
                    expected.push(card)
                }
                n += 1;
                Some(Action::Answer(top))
            } else {
                menu.iter().find(|a| matches!(a,Action::Runner(Choice::Pick(uid))|Action::Select(uid)if *uid==first)).cloned()
            }
        });
        assert_eq!(n, 2);
        assert_eq!(
            t.game
                .trusted_game()
                .corp
                .deck
                .iter()
                .map(|p| p.uid)
                .collect::<Vec<_>>(),
            expected
        );
        let puts = t
            .lines("corp")
            .into_iter()
            .filter(|s| s.starts_with("Runner puts"))
            .collect::<Vec<_>>();
        assert_eq!(
            puts,
            order.map(|top| if top {
                "Runner puts a card on top of R&D · Burner"
            } else {
                "Runner puts a card on the bottom of R&D · Burner"
            })
        );
    }
}
