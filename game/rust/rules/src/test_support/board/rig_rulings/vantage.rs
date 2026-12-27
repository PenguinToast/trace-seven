//! Rulings from tests/rulings/rigRulingsVantage.test.ts.
use super::{liberation::remote, *};
use crate::Occurrence;

pub(super) fn top(g: &mut Game, print: &str) -> Uid {
    let id = id(print).unwrap();
    let p = &mut g.player_mut(id.card().side).deck[0];
    p.id = id;
    p.uid
}

fn buy(g: &mut Game, print: &str) -> Uid {
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    let uid = add(g, print);
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install {uid: u,..} if *u==uid))
        .unwrap();
    g.apply(a).unwrap();
    settle(g);
    uid
}

#[test]
fn flip_switch_pays_jack_out_costs_and_trashes_before_trace_bids() {
    ruling!(
        [368],
        "Flip Switch pays extra jack-out costs and its trace interrupt is a trash ability (fixture)"
    );
    for pay in [false, true] {
        let mut g = table();
        rez(&mut g, "port_anson_grid", "hq");
        let p = pay.then(|| rig(&mut g, "leech"));
        let flip = rig(&mut g, "flip_switch");
        approach(&mut g, "hq");
        drive(&mut g, |g| ability(g, flip).is_some(), |_, _| None);
        activate(&mut g, flip);
        settle(&mut g);
        assert_eq!(ended(&g), pay);
        if let Some(uid) = p {
            assert!(has(&g.runner.discard, uid));
        }
    }
    let mut g = table();
    let ice = rez(&mut g, "trebuchet", "hq");
    let flip = rig(&mut g, "flip_switch");
    rig(&mut g, "reaver");
    encounter(&mut g, ice);
    fire(&mut g, ice, 1);
    let mut bids = 0;
    play(&mut g, |g, m| {
        if let Some(crate::Effect::Trace(b)) = g.prompt.map(|p| p.effect) {
            bids += 1;
            assert_eq!(b.base, 0);
            assert!(has(&g.runner.discard, flip));
            prefer(m, Action::Bid(0))
        } else {
            prefer(m, Answer(true))
        }
    });
    assert_eq!(bids, 2);
    assert_eq!(g.runner.hand.len(), 1);
}

#[test]
fn bling_hosts_faceup_and_the_same_copy_can_be_played_or_installed_after_restore() {
    for print in ["sure_gamble", "gordian_blade"] {
        let mut g = table();
        let host = buy(&mut g, "bling");
        let held = top(&mut g, print);
        buy(&mut g, "bookmark");
        drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
        assert_eq!(piece(&g, held).host, Some(host));
        assert!(piece(&g, held).faceup);
        let mut g = super::super::ice_rows::restore(&g);
        for seat in [Runner, Corp] {
            let board = view::view(&g, seat, &[]);
            let bling = board["rig"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["uid"] == g.uid(host))
                .unwrap();
            assert_eq!(bling["hosted"][0]["id"], print);
            assert_eq!(bling["hosted"][0]["uid"], g.uid(held));
            assert_eq!(board["runner"]["hand"].as_array().unwrap().len(), 0);
        }
        let a = g
            .actions()
            .into_iter()
            .find(|a| {
                matches!(
                    a, Action::Play {uid,..} | Action::Install {uid,..} if *uid == held
                )
            })
            .unwrap_or_else(|| panic!("missing held {print} in {:?}", g.actions()));
        let credits = g.runner.credits;
        g.apply(a).unwrap();
        settle(&mut g);
        assert!(!has(&g.hosted, held));
        if print == "sure_gamble" {
            assert!(has(&g.runner.discard, held));
            assert_eq!(g.runner.credits, credits + 4);
        } else {
            assert!(has(&g.rig, held));
            assert_eq!(g.runner.credits, credits - 4);
        }
        assert_eq!(piece(&g, held).host, None);
    }
}

#[test]
fn bling_ignores_activation_cost_and_hosted_steelskin_is_not_trashed_from_grip() {
    ruling!(
        [1198, 1201, 1202],
        "Bling counts hosted install payments but not Paule’s activation; hosted Steelskin is not a grip loss"
    );
    let mut g = table();
    let market = rig(&mut g, "open_market");
    let cafe = rig(&mut g, "paules_cafe");
    let bling = buy(&mut g, "bling");
    buy(&mut g, "red_team");
    assert_eq!(piece(&g, market).credits, 1);
    assert!(!g.hosted.iter().any(|p| p.host == Some(bling)));
    let event = top(&mut g, "steelskin_scarring");
    let tool = add(&mut g, "gachapon");
    let p = g.take(tool).unwrap();
    g.host_card(p, cafe, true).unwrap();
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    g.combined = true;
    let a = ability(&g, cafe).unwrap();
    g.apply(a).unwrap();
    settle(&mut g);
    assert_eq!(piece(&g, event).host, Some(bling));
    assert_eq!(g.runner.credits, 27);
    g.trigger(bling, Event::DiscardEnded).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, event));
    assert!(g.runner.hand.is_empty());
}

#[test]
fn magdalene_installing_a_discard_hosts_the_stack_top_only_until_turn_end() {
    ruling!(
        [1203],
        "Magdalene’s free discard install hosts a card only until turn end"
    );
    let mut g = table();
    g.runner.identity.id = id("magdalene_keino_chemutai_cryptarchitect").unwrap();
    let bling = buy(&mut g, "bling");
    let q = discard(&mut g, "gachapon");
    let uid = g.runner.deck[0].uid;
    runner::install_from_discard(&mut g, vec![q]).unwrap();
    settle(&mut g);
    assert!(has(&g.rig, q));
    assert_eq!(piece(&g, uid).host, Some(bling));
    g.trigger(bling, Event::DiscardEnded).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, uid));
}

#[test]
fn hostile_architecture_damages_the_grip_before_gourmand_draws() {
    ruling!(
        [1204],
        "Hostile Architecture resolves both damage before Gourmand draws"
    );
    let mut g = table();
    let p = rez(&mut g, "hostile_architecture", "new");
    let server = remote(&g, p);
    rig(&mut g, "gourmand");
    grip(&mut g, 2);
    let top = g.runner.deck[0].uid;
    approach(&mut g, &server);
    let mut selected = false;
    drive(&mut g, done, |g, m| {
        let a = m
            .iter()
            .find(|a| view::action(g, a)["accessSource"] == "gourmand")
            .cloned();
        selected |= a.is_some();
        a
    });
    assert!(selected);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.hand[0].uid, top);
}

#[test]
fn ob_checks_printed_biawak_cost_and_greenmail_cannot_pay_its_own_rez() {
    ruling!(
        [1223, 1224, 1225, 1226],
        "Biawak requires four credits before Greenmail pays out, has printed cost fourteen, and may select a nonexistent program"
    );
    let mut g = table();
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ice = top(&mut g, "biawak");
    let agenda = scored(&mut g, "greenmail");
    let p = rez(&mut g, "envelopment", "hq");
    assert_eq!(piece(&g, ice).id.card().cost, Some(14));
    g.trash_by(Corp, p).unwrap();
    play(&mut g, |g, m| {
        assert!(target(g, m, ice).is_none());
        prefer(m, Answer(true))
    });
    let fresh = put(&mut g, "biawak", "hq");
    g.corp.credits = 0;
    assert!(g.discounted_rez_cost(piece(&g, fresh), 0).is_none());
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==fresh))
    );
    assert!(!piece(&g, fresh).rezzed);
    assert!(has(&g.corp.scored, agenda));
    g.corp.credits = 4;
    let cost = g.discounted_rez_cost(piece(&g, fresh), 0).unwrap();
    g.begin_rez(fresh, cost).unwrap();
    play(&mut g, |g, m| target(g, m, agenda));
    assert!(piece(&g, fresh).rezzed);
    assert_eq!(g.corp.credits, 4);
}

#[test]
fn tucana_discount_still_requires_a_forfeit_to_rez_biawak() {
    ruling!(
        [1227],
        "Tucana must forfeit to complete a discounted Biawak rez if necessary"
    );
    let mut g = table();
    let grid = rez(&mut g, "tucana", "new");
    let server = remote(&g, grid);
    let q = put(&mut g, "offworld_office", &server);
    let ice = top(&mut g, "biawak");
    let agenda = scored(&mut g, "greenmail");
    g.corp.credits = 1;
    approach(&mut g, &server);
    drive(&mut g, done, |g, m| {
        if let Some(a) = target(g, m, agenda) {
            assert!(!m.contains(&Answer(false)));
            return Some(a);
        }
        target(g, m, ice)
            .or_else(|| target(g, m, q))
            .or_else(|| prefer(m, Answer(true)))
    });
    assert!(piece(&g, ice).rezzed);
    assert!(has(&g.corp.removed, agenda));
}

#[test]
fn flyswatter_purges_on_rez_with_no_decision() {
    ruling!([1229], "Flyswatter purge is mandatory on rez");
    let mut g = table();
    let virus = rig(&mut g, "fermenter");
    let ice = put(&mut g, "flyswatter", "hq");
    assert!(piece(&g, virus).virus > 0);
    approach(&mut g, "hq");
    g.rez(ice, 0).unwrap();
    play(&mut g, |_, m| panic!("unexpected menu {m:?}"));
    assert_eq!(piece(&g, virus).virus, 0);
}

#[test]
fn lamplighter_trashes_only_when_active_and_ob_searches_after_the_server_disappears() {
    ruling!(
        [1230, 1231],
        "Only active Lamplighter trashes itself and the empty server is gone before Ob searches"
    );
    for active in [false, true] {
        let mut g = table();
        g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let q = put(&mut g, "offworld_office", "new");
        let server = remote(&g, q);
        let ice = if active {
            rez(&mut g, "lamplighter", &server)
        } else {
            put(&mut g, "lamplighter", &server)
        };
        let reward = top(&mut g, "amaze_amusements");
        // Enter the breach from inside the outermost ice.
        run::begin(&mut g, &server, 0, None, trace7_cards::Run::ANY).unwrap();
        g.settle().unwrap();
        let mut checked = false;
        drive(&mut g, done, |g, m| {
            if let Some(a) = target(g, m, reward) {
                assert!(g.server(&server).is_none());
                checked = true;
                return Some(a);
            }
            target(g, m, q).or_else(|| prefer(m, Answer(true)))
        });
        assert_eq!(checked, active);
        assert_eq!(has(&g.corp.discard, ice), active);
        if active {
            assert!(piece(&g, reward).rezzed);
            assert_ne!(remote(&g, reward), server);
        } else {
            assert_eq!(remote(&g, ice), server);
        }
    }
}

#[test]
fn corsair_is_inactive_outside_encounters_and_lampades_cannot_price_agendas() {
    ruling!(
        [1285, 1286],
        "Corsair cannot reduce strength outside encounters; Lampades cannot price an agenda"
    );
    let mut g = table();
    let corsair = rig(&mut g, "corsair");
    rig(&mut g, "lampades");
    rig(&mut g, "mantle");
    g.combined = true;
    assert!(ability(&g, corsair).is_none());
    add(&mut g, "greenmail");
    approach(&mut g, "hq");
    drive(&mut g, |g| at(g, Window::Access), |_, _| None);
    assert!(
        !g.actions()
            .iter()
            .any(|a| view::action(&g, a)["accessSource"] == "lampades")
    );
}

#[test]
fn baker_redirects_after_paid_windows_and_checks_only_defenses_on_the_destination() {
    ruling!(
        [1294, 1295, 1296, 1297],
        "Baker redirects after paid windows even if trashed, applying only destination defenses"
    );
    for defense in ["hq", "archives", "flagship"] {
        let mut g = table();
        let baker = rig(&mut g, "baker");
        for print in ["mantle", "knickknack_obrian", "docklands_pass"] {
            rig(&mut g, print);
        }
        put(&mut g, "amaze_amusements", "hq");
        let upgrade = if defense == "flagship" {
            rez(&mut g, "flagship", "hq")
        } else {
            rez(&mut g, "manegarm_skunkworks", defense)
        };
        for _ in 0..2 {
            add(&mut g, "hedge_fund");
        }
        g.begin_recording();
        activate(&mut g, baker);
        let mut changed = false;
        let mut taxed = false;
        drive(&mut g, done, |g, m| {
            if let Some(a) = prefer(m, Encounter(Choice::Redirect(trace7_cards::Target::Hq))) {
                changed = true;
                return Some(a);
            }
            if changed && g.run.as_ref().is_some_and(|r| r.server == "hq") {
                assert!(!m.iter().any(|a| matches!(a, Action::Rez { .. })));
            }
            taxed |= defense != "flagship"
                && (g.prompt.is_some_and(|p| p.source == upgrade) || at(g, Window::ApproachCost));
            prefer(m, Encounter(Choice::Central))
        });
        assert!(has(&g.runner.discard, baker));
        assert!(changed);
        assert_eq!(taxed, defense == "hq");
        assert_eq!(
            g.successful.servers().iter().any(|s| s == "hq"),
            defense == "archives"
        );
        assert!(g.activity().events.iter().any(
            |e| matches!(&e.fact,Occurrence::Redirected{server,..} if server=="hq")
                && e.origin.cause.source().is_some_and(|p| p.uid == baker)
        ));
        if defense == "flagship" {
            assert_eq!(g.activity().events.iter().filter(|e|matches!(e.fact,Occurrence::Accessed {card,..} if card.print.name()=="hedge_fund")).count(),1);
        }
    }
}

#[test]
fn beta_build_and_mayfly_can_resolve_in_either_order_and_nanuq_leaves_the_game() {
    ruling!(
        [1309, 1310, 1311, 1312],
        "Beta Build and Mayfly resolve in either order, while uninstalling Nanuq removes it"
    );
    for destination in ["discard", "deck", "removed"] {
        let mut g = table();
        rez(&mut g, "palisade", "hq");
        let breaker = top(
            &mut g,
            if destination == "removed" {
                "nanuq"
            } else {
                "mayfly"
            },
        );
        g.begin_recording();
        let event = cast(&mut g, "beta_build");
        let mut order = false;
        drive(&mut g, done, |g, m| {
            if m.contains(&Encounter(Choice::Order(breaker))) {
                order = true;
                return Some(Encounter(Choice::Order(if destination == "deck" {
                    event
                } else {
                    breaker
                })));
            }
            let pump = m
                .iter()
                .find(|a| matches!(a,Encounter(Choice::Pump{uid,..}) if *uid==breaker))
                .cloned();
            let can_break = g
                .run
                .as_ref()
                .is_some_and(|r| r.subs.iter().any(|s| !s.broken));
            breaking(m, breaker)
                .or_else(|| pump.filter(|_| can_break))
                .or_else(|| target(g, m, breaker).filter(|a| !matches!(a, Encounter(_))))
                .or_else(|| {
                    m.iter()
                        .find(|a| view::action(g, a)["server"] == "hq")
                        .cloned()
                })
        });
        assert_eq!(order, destination != "removed");
        let returned: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Returned { .. }))
            .collect();
        if destination == "deck" {
            assert_eq!(g.runner.deck[0].uid, breaker);
            assert_eq!(returned.len(), 1);
            let e = returned[0];
            assert_eq!(e.origin.cause.source().unwrap().uid, event);
            assert!(
                matches!(e.fact, Occurrence::Returned{card,hand:None,public:true,..} if card.uid==breaker && card.print.name()=="mayfly" && card.handle!=g.runner.deck[0].handle)
            );
        } else {
            assert!(returned.is_empty());
            assert!(has(
                if destination == "removed" {
                    &g.runner.removed
                } else {
                    &g.runner.discard
                },
                breaker
            ));
        }
    }
}

#[test]
fn touchstone_installed_by_the_first_event_cannot_charge_on_the_second() {
    ruling!(
        [1313],
        "Touchstone installed by a first event cannot charge on the second"
    );
    let mut g = table();
    let p = add(&mut g, "touchstone");
    cast(&mut g, "rigging_up");
    play(&mut g, |g, m| target(g, m, p));
    cast(&mut g, "sure_gamble");
    settle(&mut g);
    assert!(has(&g.rig, p));
    assert_eq!(piece(&g, p).credits, 0);
}

#[test]
fn read_write_share_caps_held_cards_and_shuffles_them_without_revealing_their_faces() {
    ruling!(
        [1314, 1315, 1316],
        "Read-Write Share hosts at most four, even with an empty stack, and returns cards unseen"
    );
    let mut g = table();
    let host = rig(&mut g, "read_write_share");
    g.runner.deck.clear();
    for _ in 0..5 {
        let p = add(&mut g, "sure_gamble");
        g.trigger(host, Event::TurnStarted).unwrap();
        play(&mut g, |g, m| target(g, m, p));
    }
    assert_eq!(g.runner.hand.len(), 1);
    let slots: Vec<_> = g
        .hosted
        .iter()
        .filter(|p| p.host == Some(host))
        .map(crate::Source::from)
        .collect();
    assert_eq!(slots.len(), 4);
    let view = view::view(&g, Corp, &[]);
    let cards = view["rig"][0]["hosted"].as_array().unwrap();
    assert_eq!(cards.len(), 4);
    assert!(cards.iter().all(|p| p["id"].is_null()));
    g.begin_recording();
    activate(&mut g, host);
    settle(&mut g);
    assert_eq!(g.runner.discard.len(), 1);
    assert!(has(&g.runner.discard, host));
    assert_eq!(g.runner.deck.len(), 4);
    let mut returned = vec![];
    let mut batch = None;
    for e in &g.activity().events {
        match e.fact {
            Occurrence::Returned {
                card,
                from: crate::Location::Hosted,
                public,
                hand,
                reported,
            } => {
                assert!(!public && !reported && hand.is_none());
                returned.push(card);
            }
            Occurrence::Shuffled {
                side: Runner,
                batch: Some(crate::ShuffleBatch::Hosted(n)),
            } => batch = Some((e.origin.cause.source().unwrap().uid, n)),
            _ => {}
        }
    }
    assert_eq!(returned, slots);
    assert_eq!(batch, Some((host, 4)));
    for p in slots {
        assert_ne!(piece(&g, p.uid).handle, p.handle);
    }
}

#[test]
fn game_trash_of_held_cards_triggers_aniccam_but_not_hiram() {
    ruling!(
        [1317, 1319],
        "Game trash of hosted cards can trigger Aniccam but not Hiram"
    );
    let mut g = table();
    g.runner.identity.id = id("hiram_0mission_svensson_shadow_of_the_past").unwrap();
    rig(&mut g, "aniccam");
    let host = rig(&mut g, "read_write_share");
    let ids = ["sure_gamble", "docklands_pass"].map(|name| {
        let p = add(&mut g, name);
        let card = g.take(p).unwrap();
        g.host_card(card, host, false).unwrap();
        p
    });
    g.begin_recording();
    g.trash_by(Runner, host).unwrap();
    play(&mut g, |g, _| {
        assert!(!g.prompt.is_some_and(|p| p.source == g.runner.identity.uid));
        None
    });
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter(
                |e| matches!(e.fact,Occurrence::Trash{card,by:None,..} if ids.contains(&card.uid))
            )
            .count(),
        2
    );
}

#[test]
fn stowaway_installed_by_illumination_misses_the_installing_runs_success() {
    ruling!(
        [1324],
        "Stowaway installed by Illumination misses that run’s success trigger"
    );
    let mut g = table();
    let ice = put(&mut g, "palisade", "rd");
    let p = add(&mut g, "stowaway");
    cast(&mut g, "illumination");
    drive(&mut g, done, |g, m| {
        target(g, m, p)
            .or_else(|| target(g, m, ice).filter(|a| !matches!(a, Action::Rez { .. })))
            .or_else(|| {
                m.iter()
                    .find(|a| view::action(g, a)["server"] == "rd")
                    .cloned()
            })
    });
    assert_eq!(piece(&g, p).host, Some(ice));
    assert_eq!(g.runner.credits, 30);
    approach(&mut g, "rd");
    pass(&mut g);
    assert_eq!(g.runner.credits, 32);
}

#[test]
fn knowledge_seeker_derezzes_before_sisyphus_can_offer_a_second_encounter() {
    ruling!(
        [1352],
        "Knowledge Seeker derezzes before Sisyphus can force a second encounter"
    );
    let mut g = table();
    let p = rez(&mut g, "knowledge_seeker", "hq");
    g.piece_mut(p).unwrap().virus = 2;
    let agenda = scored(&mut g, "sisyphus_protocol");
    let tool = rig(&mut g, "unity");
    let mut broken = false;
    g.begin_recording();
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        assert!(!g.prompt.is_some_and(|p| p.source == agenda));
        if !broken && at(g, Window::EncounterIce) {
            if let Some(a) = breaking(m, tool) {
                broken = true;
                return Some(a);
            }
            return m
                .iter()
                .find(|a| matches!(a,Encounter(Choice::Pump{uid,..}) if *uid==tool))
                .cloned();
        }
        m.iter()
            .rev()
            .find(|a| matches!(a, Encounter(Choice::Sub(_))))
            .cloned()
    });
    assert!(broken);
    assert!(!piece(&g, p).rezzed);
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Encountered { .. }))
            .count(),
        1
    );
}

#[test]
fn lionsmane_allows_effective_jack_out_outside_a_run() {
    ruling!(
        [1354],
        "Lionsmane offers an effective jack out outside a run"
    );
    let mut g = table();
    let ice = rez(&mut g, "lionsmane", "hq");
    fire(&mut g, ice, 2);
    let mut yes = false;
    play(&mut g, |_, m| {
        yes |= m.contains(&Answer(true));
        prefer(m, Answer(true))
    });
    assert!(yes);
    assert!(g.winner.is_none());
}

#[test]
fn lethe_can_return_a_fresh_ganked_but_its_neighbors_remain_visited() {
    ruling!(
        [1362],
        "Lethe returns a fresh Ganked to R&D, but previously accessed neighbors remain visited"
    );
    for repeat in [true, false] {
        let mut g = table();
        let ice = rez(&mut g, "lethe", "rd");
        for (p, print) in g
            .corp
            .deck
            .iter_mut()
            .zip(["hedge_fund", "ganked", "seamless_launch"])
        {
            p.id = id(print).unwrap();
        }
        let ganked = g.corp.deck[1].uid;
        g.begin_recording();
        run::begin(&mut g, "rd", 0, None, trace7_cards::Run::ANY).unwrap();
        run::extra_access(&mut g, 3).unwrap();
        g.settle().unwrap();
        let mut seen = 0;
        drive(&mut g, done, |g, m| {
            if g.run.as_ref().is_some_and(|r| r.phase == Window::Access)
                && m.contains(&Action::Select(ice))
            {
                seen += 1;
                return Some(if seen == 1 || repeat && seen == 2 {
                    Action::Select(ice)
                } else {
                    Answer(false)
                });
            }
            prefer(m, Encounter(Choice::Leave))
                .or_else(|| target(g, m, ice).filter(|a| !matches!(a, Action::Rez { .. })))
                .or_else(|| target(g, m, ganked))
        });
        let ids: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                Occurrence::Accessed { card, .. } => Some(card.print.name()),
                _ => None,
            })
            .collect();
        assert_eq!(seen, if repeat { 3 } else { 2 }, "{ids:?}");
        assert_eq!(
            ids.last().copied(),
            Some(if repeat { "ganked" } else { "seamless_launch" })
        );
        assert_eq!(ids.len(), 4);
    }
}

#[test]
fn tocsin_counts_dual_subtype_ice_for_either_search_but_never_twice() {
    ruling!(
        [1370],
        "Tocsin may count dual-subtype ice in either slot and find a second card (fixture)"
    );
    // Rainbow is printed both barrier and sentry, so no mocked print is needed.
    for other in ["tithe", "palisade"] {
        let mut g = table();
        let a = top(&mut g, "rainbow");
        let b = g.corp.deck[1].uid;
        g.corp.deck[1].id = id(other).unwrap();
        let source = add(&mut g, "tocsin");
        g.active = Corp;
        g.side = Corp;
        activate(&mut g, source);
        let (first, second) = if other == "tithe" { (a, b) } else { (b, a) };
        play(&mut g, |g, m| {
            target(g, m, first).or_else(|| target(g, m, second))
        });
        assert!(has(&g.corp.hand, a));
        assert!(has(&g.corp.hand, b));
    }
}
