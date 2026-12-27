//! tests/rulings/historicalIceRulings.test.ts
use super::*;

fn yes(a: &[Action]) -> Option<Action> {
    a.contains(&Action::Answer(true))
        .then_some(Action::Answer(true))
}

fn basic(g: &Game, breaker: Uid) -> Option<Action> {
    g.actions().into_iter().find(|a|matches!(a,Action::Encounter(Choice::Break{uid,..}|Choice::Interface(uid)) if *uid==breaker))
}

fn event(g: &mut Game, print: &str) {
    let op = add(g, print);
    drive(g, |g| g.phase == Phase::Action, |_, _| None);
    choose(g, |a| matches!(a,Action::Play{uid,..}if *uid==op));
}

// historicalIceRulings:8
#[test]
fn a_tied_strength_five_trace_applies_only_the_zodiac_bonus() {
    ruling!(
        [12, 18, 1109],
        "a tied strength-five trace still gives exactly one zodiac effect"
    );
    for ice in ["sagittarius", "taurus", "virgo"] {
        let (mut g, source) = setup(ice, 0);
        let programs = if ice == "taurus" {
            ["docklands_pass", "cyberfeeder"]
        } else {
            ["mimic", "corroder"]
        };
        let victims = programs.map(|name| put(&mut g, name, ""));
        row(&mut g, source, 0, |g, a| bids(g, a, 3, 5));
        assert_eq!(g.runner.tags, u16::from(ice == "virgo"));
        assert_eq!(
            victims
                .iter()
                .filter(|p| has(&g.runner.discard, **p))
                .count(),
            usize::from(ice != "virgo")
        );
    }
}

// historicalIceRulings:19
#[test]
fn hippo_trashes_kakugo_before_the_pass_can_deal_net_damage() {
    ruling!(
        [39],
        "Hippo removes Kakugo during the encounter before it can cause pass damage"
    );
    let mut g = table();
    grip(&mut g, 1);
    let ice = rez(&mut g, "kakugo", "hq");
    put(&mut g, "hippo", "");
    let breaker = put(&mut g, "corroder", "");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| g.run.is_none(),
        |g, a| full(g, breaker).or_else(|| yes(a)),
    );
    assert!(has(&g.corp.discard, ice));
    assert_eq!(g.runner.hand.len(), 1);
}

// historicalIceRulings:29
#[test]
fn seidr_counts_itself_and_only_its_own_servers_unrezzed_ice() {
    ruling!(
        [48],
        "Seidr Adaptive Barrier counts itself and unrezzed ice at its own server"
    );
    let mut g = table();
    let ice = rez(&mut g, "seidr_adaptive_barrier", "hq");
    let base = piece(&g, ice).id.card().strength.unwrap();
    assert_eq!(strength(&g, ice), Some(base + 1));
    put(&mut g, "ice_wall", "hq");
    put(&mut g, "ice_wall", "rd");
    assert_eq!(strength(&g, ice), Some(base + 2));
}

// historicalIceRulings:36
#[test]
fn fairchild_never_consumes_partial_credits_when_only_trashing_is_affordable() {
    ruling!(
        [60, 82],
        "Fairchild forces a payable alternative and never takes a partial payment"
    );
    for (n, print) in [(1, "fairchild_1_0"), (2, "fairchild_2_0")] {
        let (mut g, ice) = setup(print, 0);
        g.runner.credits = n;
        first(&mut g, ice, 0);
        assert_eq!(g.runner.credits, 0);
        let victim = put(&mut g, "corroder", "");
        g.runner.credits = n - 1;
        first(&mut g, ice, 0);
        assert!(has(&g.runner.discard, victim));
        first(&mut g, ice, 0);
        assert_eq!(g.runner.credits, n - 1);
    }
}

fn operative(g: &mut Game) -> Uid {
    g.successful.push("hq".into());
    put(g, "political_operative", "")
}

fn use_operative(g: &mut Game, source: Uid, target: Uid) {
    g.phase = Phase::Response;
    g.side = Runner;
    ability(g, source);
    play(g, |_, a| pick(a, target));
}

// historicalIceRulings:52
#[test]
fn political_operative_pays_the_printed_trash_cost_for_rezzed_ice() {
    ruling!(
        [61],
        "Political Operative pays the printed trash cost of rezzed Chrysalis"
    );
    let mut g = table();
    let ice = rez(&mut g, "chrysalis", "hq");
    let op = operative(&mut g);
    let price = piece(&g, ice).id.card().trash.unwrap();
    let balance = g.runner.credits;
    use_operative(&mut g, op, ice);
    assert_eq!(g.runner.credits, balance - price);
    assert!(has(&g.corp.discard, ice));
}

// historicalIceRulings:61
#[test]
fn nfr_gains_power_for_each_encounter_before_the_twins_spends_its_copy() {
    ruling!(
        [74],
        "Nfr gains power before The Twins repeats the encounter and gains it again"
    );
    let mut g = table();
    rez(&mut g, "ice_wall", "hq");
    let nfr = put(&mut g, "nfr", "");
    let spare = add(&mut g, "ice_wall");
    rez(&mut g, "the_twins", "hq");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| g.run.is_none(),
        |g, a| {
            if let Some(target) = pick(a, spare) {
                assert_eq!(piece(g, nfr).power, 1);
                return Some(target);
            }
            full(g, nfr).or_else(|| basic(g, nfr)).or_else(|| yes(a))
        },
    );
    assert!(has(&g.corp.discard, spare));
    assert_eq!(piece(&g, nfr).power, 2);
}

// historicalIceRulings:77
#[test]
fn troll_is_fully_broken_without_any_individual_break_by_golden() {
    ruling!(
        [76],
        "the Runner can fully break an empty Troll but Golden cannot derez it"
    );
    let mut g = table();
    let troll = rez(&mut g, "troll", "hq");
    let killer = put(&mut g, "golden", "");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| {
            g.phase == Phase::Run
                && g.run
                    .as_ref()
                    .is_some_and(|r| r.phase == Window::EncounterIce)
        },
        |g, a| {
            let lose = Action::Encounter(Choice::Spend(1));
            bids(g, a, 0, 0).or_else(|| a.contains(&lose).then_some(lose))
        },
    );
    let mut g = restore(&g);
    let r = g.run.as_ref().unwrap();
    assert!(r.subs.is_empty() && r.full_break_triggered);
    assert!(
        !g.actions()
            .contains(&Action::Encounter(Choice::Interface(killer)))
    );
    enter(&mut g, Window::Movement);
    assert!(g.run.as_ref().unwrap().broken_ice.contains(&troll));
    assert!(piece(&g, troll).rezzed);
}

// historicalIceRulings:88
#[test]
fn mongoose_may_revisit_its_first_sentry_but_cannot_break_another_copy() {
    ruling!(
        [143],
        "Mongoose can break the same sentry twice, but cannot switch copies during the run"
    );
    let mut g = table();
    let other = rez(&mut g, "tithe", "hq");
    let same = rez(&mut g, "tithe", "hq");
    let spare = add(&mut g, "tithe");
    rez(&mut g, "the_twins", "hq");
    let mongoose = put(&mut g, "mongoose", "");
    approach(&mut g, "hq");
    for _ in 0..2 {
        drive(
            &mut g,
            |g| {
                g.phase == Phase::Run
                    && g.run
                        .as_ref()
                        .is_some_and(|r| r.phase == Window::EncounterIce)
            },
            |_, a| pick(a, spare).or_else(|| yes(a)),
        );
        assert_eq!(g.run.as_ref().unwrap().ice, Some(same));
        g.apply(full(&g, mongoose).unwrap()).unwrap();
        assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
        g.apply(Action::Continue).unwrap();
        if g.actions().contains(&Action::Continue) {
            g.apply(Action::Continue).unwrap();
        }
    }
    enter(&mut g, Window::EncounterIce);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(other));
    assert!(full(&g, mongoose).is_none() && basic(&g, mongoose).is_none());
}

#[test]
fn reinstalling_mongoose_releases_its_first_sentry_restriction() {
    let mut g = table();
    let inner = rez(&mut g, "tithe", "hq");
    let outer = rez(&mut g, "tithe", "hq");
    let mongoose = put(&mut g, "mongoose", "");
    let chip = put(&mut g, "simulchip", "");
    approach(&mut g, "hq");
    enter(&mut g, Window::EncounterIce);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(outer));
    g.apply(full(&g, mongoose).unwrap()).unwrap();
    enter(&mut g, Window::Movement);
    enter(&mut g, Window::EncounterIce);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(inner));
    assert!(full(&g, mongoose).is_none() && basic(&g, mongoose).is_none());
    ability(&mut g, chip);
    pick_one(&mut g, mongoose);
    assert!(has(&g.runner.discard, mongoose));
    let mut g = restore(&g);
    pick_one(&mut g, mongoose);
    let mut g = restore(&g);
    g.apply(full(&g, mongoose).unwrap()).unwrap();
    let run = g.run.as_ref().unwrap();
    assert_eq!(run.ice, Some(inner));
    assert!(run.subs.iter().all(|s| s.broken));
}

// historicalIceRulings:99
#[test]
fn bailiff_pays_for_both_rows_of_a_single_breach_activation() {
    ruling!(
        [171],
        "Bailiff pays for each arrow when Breach breaks Sub Boost and its printed arrow together"
    );
    let mut g = table();
    let ice = rez(&mut g, "bailiff", "hq");
    let breaker = put(&mut g, "breach", "");
    let sub = add(&mut g, "sub_boost");
    let card = g.take(sub).unwrap();
    g.play_card(card).unwrap();
    play(&mut g, |_, a| pick(a, ice));
    encounter(&mut g, ice);
    assert_eq!(g.run.as_ref().unwrap().subs.len(), 2);
    run::boost(&mut g, breaker, 4);
    let balance = g.corp.credits;
    g.apply(basic(&g, breaker).unwrap()).unwrap();
    play(&mut g, |_, a| pick_sub(a, 0));
    assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
    assert_eq!(g.corp.credits, balance + 2);
}

// historicalIceRulings:111
#[test]
fn copying_its_own_psi_row_removes_only_the_last_pool_credit() {
    ruling!(
        [177],
        "Upayoga can copy its own psi arrow and take the last credit in the pool"
    );
    let (mut g, ice) = setup("upayoga", 0);
    let ghost = put(&mut g, "ghost_runner", "");
    let n = piece(&g, ghost).credits;
    g.runner.credits = 1;
    row(&mut g, ice, 1, |g, a| {
        bids(g, a, 1, 0)
            .or_else(|| pick(a, ice))
            .or_else(|| pick_sub(a, 0))
    });
    assert_eq!(g.runner.credits, 0);
    assert_eq!(piece(&g, ghost).credits, n);
}

// historicalIceRulings:122
#[test]
fn waiver_treats_x_as_zero_on_a_trace_by_one() {
    ruling!(
        [188],
        "Waiver counts X-cost cards as zero when the trace succeeds by one"
    );
    let (mut g, ice) = setup("waiver", 0);
    let x = add(&mut g, "angel_arena");
    let keep = add(&mut g, "sure_gamble");
    row(&mut g, ice, 0, |g, a| bids(g, a, 0, 4));
    assert!(has(&g.runner.discard, x));
    assert!(has(&g.runner.hand, keep));
}

// historicalIceRulings:130
#[test]
fn active_side_orders_ankusa_and_paper_wall() {
    ruling!([191], "the active side resolves Ankusa or Paper Wall first");
    for active in [Runner, Corp] {
        let (mut g, ice) = setup("paper_wall", 4);
        let breaker = put(&mut g, "ankusa", "");
        g.active = active;
        g.apply(full(&g, breaker).unwrap()).unwrap();
        play(&mut g, |_, a| yes(a));
        assert!(
            has(
                if active == Runner {
                    &g.corp.hand
                } else {
                    &g.corp.discard
                },
                ice
            ),
            "{active:?}"
        );
    }
}

// historicalIceRulings:140
#[test]
fn savant_pays_the_batch_price_even_for_one_row() {
    ruling!(
        [207],
        "Savant breaks a lone code gate subroutine for the batch price"
    );
    let (mut g, _) = setup("pop_up_window", 4);
    let breaker = put(&mut g, "savant", "");
    let balance = g.runner.credits;
    g.apply(basic(&g, breaker).unwrap()).unwrap();
    play(&mut g, |_, _| None);
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    assert_eq!(g.runner.credits, balance - 2);
}

// historicalIceRulings:149
#[test]
fn executive_functioning_only_deals_core_after_winning() {
    ruling!(
        [216],
        "only a successful Executive Functioning trace does core damage"
    );
    let (mut g, ice) = setup("executive_functioning", 1);
    for n in [10, 0] {
        row(&mut g, ice, 0, |g, a| bids(g, a, 0, n));
        assert_eq!(g.runner.core, u8::from(n == 0));
    }
}

// historicalIceRulings:158
#[test]
fn nightdancer_grants_next_turn_clicks_even_against_zero_clicks() {
    ruling!(
        [281],
        "Nightdancer grants the Corp clicks even when the Runner has none left"
    );
    let (mut g, ice) = setup("nightdancer", 0);
    g.runner.clicks = 0;
    first(&mut g, ice, 0);
    first(&mut g, ice, 1);
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.next_clicks, 2);
}

// historicalIceRulings:166
#[test]
fn four_advancements_cover_asteroid_belt_even_with_a_run_tax() {
    ruling!(
        [469],
        "four advancements offset the full Asteroid Belt price under Tread Lightly"
    );
    let mut g = table();
    let ice = put(&mut g, "asteroid_belt", "hq");
    g.piece_mut(ice).unwrap().advancement = 4;
    g.corp.credits = 0;
    event(&mut g, "tread_lightly");
    drive(
        &mut g,
        |g| piece(g, ice).rezzed,
        |_, a| {
            a.iter()
                .find(|a| {
                    matches!(
                        a,
                        Action::Rez { .. } | Action::Runner(runner::Choice::Run(_))
                    )
                })
                .cloned()
        },
    );
    assert_eq!(g.corp.credits, 0);
}

// historicalIceRulings:178
#[test]
fn a_pair_of_otherwise_empty_ravanas_cannot_force_a_loop() {
    ruling!(
        [573],
        "a mandatory loop between otherwise empty Ravana copies resolves without effect"
    );
    let (mut g, ice) = setup("ravana_1_0", 3);
    rez(&mut g, "ravana_1_0", "rd");
    first(&mut g, ice, 0);
    assert!(!ended(&g));
}

// historicalIceRulings:186
#[test]
fn overmind_immediately_counts_its_own_memory_against_iains_limit() {
    ruling!(
        [1118],
        "Overmind counts its own memory when installed by Iain Stirling"
    );
    let mut g = table();
    g.runner.identity.id = crate::id("iain_stirling_retired_spook").unwrap();
    let p = put(&mut g, "overmind", "");
    assert_eq!(piece(&g, p).power, 3);
}

// historicalIceRulings:191
#[test]
fn blocked_spending_still_allows_zero_psi_and_zero_trash_costs() {
    ruling!(
        [1256],
        "RSVP permits trashing Byte! for zero and bidding zero in a psi game"
    );
    let (mut g, ice) = setup("rsvp", 3);
    let psi = rez(&mut g, "upayoga", "rd");
    let byte = add(&mut g, "byte");
    first(&mut g, ice, 0);
    let credits = g.runner.credits;
    row(&mut g, psi, 0, |g, a| {
        if g.side == Runner {
            assert_eq!(a, &[Action::Bid(0)])
        }
        bids(g, a, 0, 0)
    });
    g.corp.credits = 0;
    run::access_random_hq(&mut g).unwrap();
    play(&mut g, |_, a| {
        a.iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Trash(0))))
            .cloned()
    });
    assert!(has(&g.corp.discard, byte));
    assert_eq!(g.runner.credits, credits);
}

// historicalIceRulings:205
#[test]
fn minds_eye_can_use_exer_but_does_not_access_the_rd_root() {
    ruling!(
        [334],
        "Mind’s Eye allows eXer to extend its breach but skips R&D root upgrades"
    );
    let mut g = table();
    let eye = put(&mut g, "minds_eye", "");
    let root = put(&mut g, "manegarm_skunkworks", "rd");
    put(&mut g, "exer", "");
    g.piece_mut(eye).unwrap().power = 3;
    for _ in 0..2 {
        zone(&mut g, "offworld_office", "deck");
    }
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    g.begin_recording();
    ability(&mut g, eye);
    play(&mut g, |g, a| {
        assert!(!g.run.as_ref().is_some_and(|r| r.access == Some(root)));
        let steal = Action::Encounter(Choice::Steal);
        a.contains(&steal).then_some(steal).or_else(|| yes(a))
    });
    assert_eq!(g.runner.scored.len(), 2);
    assert_eq!(piece(&g, eye).power, 0);
    assert!(g.successful.is_empty());
}

// historicalIceRulings:219
#[test]
fn mache_only_gains_power_for_access_trash_in_the_current_access() {
    ruling!(
        [335],
        "trashing a previously accessed card with Political Operative does not charge Mâché"
    );
    let mut g = table();
    let first = rez(&mut g, "pad_campaign", "new");
    let mache = put(&mut g, "mache", "");
    let op = operative(&mut g);
    run::access_root(&mut g, first).unwrap();
    play(&mut g, |_, _| Some(Action::Encounter(Choice::Leave)));
    use_operative(&mut g, op, first);
    assert!(has(&g.corp.discard, first));
    assert_eq!(piece(&g, mache).power, 0);
    let second = add(&mut g, "pad_campaign");
    let trash = piece(&g, second).id.card().trash.unwrap();
    run::access_random_hq(&mut g).unwrap();
    play(&mut g, |_, a| {
        a.iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Trash(_))))
            .cloned()
    });
    assert_eq!(piece(&g, mache).power, trash);
}

// historicalIceRulings:232
#[test]
fn psych_mike_only_rewards_first_central_rd_accesses_and_excludes_the_root() {
    ruling!(
        [337],
        "Psych Mike pays for central R&D accesses only, even with a root upgrade"
    );
    let mut g = table();
    put(&mut g, "psych_mike", "");
    put(&mut g, "exer", "");
    put(&mut g, "manegarm_skunkworks", "rd");
    let credits = g.runner.credits;
    for _ in 0..2 {
        approach(&mut g, "rd");
        drive(
            &mut g,
            |g| g.run.is_none(),
            |_, a| {
                yes(a).or_else(|| {
                    a.contains(&Action::Encounter(Choice::Leave))
                        .then_some(Action::Encounter(Choice::Leave))
                })
            },
        );
        assert_eq!(g.runner.credits, credits + 2);
    }
}

// historicalIceRulings:242
#[test]
fn pantograph_installation_during_a_steal_cannot_extend_the_current_breach() {
    ruling!(
        [488],
        "Pantograph installing eXer after a steal cannot extend that breach"
    );
    let mut g = table();
    put(&mut g, "pantograph", "");
    let exer = add(&mut g, "exer");
    for _ in 0..2 {
        zone(&mut g, "offworld_office", "deck");
    }
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| g.run.is_none(),
        |_, a| {
            pick(a, exer)
                .or_else(|| {
                    a.contains(&Action::Encounter(Choice::Steal))
                        .then_some(Action::Encounter(Choice::Steal))
                })
                .or_else(|| yes(a))
        },
    );
    assert!(has(&g.rig, exer));
    assert_eq!(g.runner.scored.len(), 1);
}

// historicalIceRulings:252
#[test]
fn iq_prices_hq_and_next_diamond_counts_only_rezzed_next_at_payment() {
    let mut g = table();
    let iq = put(&mut g, "iq", "hq");
    add(&mut g, "hedge_fund");
    add(&mut g, "hedge_fund");
    for (site, ice, cost) in [("hq", Some(iq), 2), ("archives", None, 0)] {
        let uid = ice.unwrap_or_else(|| {
            rez(&mut g, "next_gold", "rd");
            put(&mut g, "next_silver", "rd");
            put(&mut g, "next_diamond", site)
        });
        let price = if ice.is_some() {
            cost
        } else {
            piece(&g, uid).id.card().cost.unwrap() - 1
        };
        let balance = g.corp.credits;
        approach(&mut g, site);
        drive(
            &mut g,
            |g| {
                g.actions()
                    .iter()
                    .any(|a| matches!(a,Action::Rez{uid:u,..}if *u==uid))
            },
            |_, _| None,
        );
        choose(&mut g, |a| matches!(a,Action::Rez{uid:u,..}if *u==uid));
        assert_eq!(g.corp.credits, balance - price);
        run::finish(&mut g).unwrap();
        g.settle().unwrap();
        drive(&mut g, |g| g.run.is_none(), |_, _| None);
    }
}

// historicalIceRulings:267
#[test]
fn resolving_ankusa_consumes_knifed_and_neither_wall_is_trashed() {
    ruling!(
        [191],
        "resolving Ankusa first consumes Knifed without trashing the ice from HQ"
    );
    let mut g = table();
    let inner = rez(&mut g, "ice_wall", "hq");
    let outer = rez(&mut g, "ice_wall", "hq");
    let ankusa = put(&mut g, "ankusa", "");
    let corroder = put(&mut g, "corroder", "");
    event(&mut g, "knifed");
    let dest = Action::Runner(runner::Choice::Run("hq".into()));
    drive(
        &mut g,
        |g| g.run.is_none() && g.phase == Phase::Response,
        |g, a| {
            let p = if g.run.as_ref().is_some_and(|r| r.ice == Some(outer)) {
                ankusa
            } else {
                corroder
            };
            a.contains(&dest).then_some(dest.clone())
            .or_else(||full(g,p))
            .or_else(||a.iter().find(|a|matches!(a,Action::Runner(runner::Choice::Order(uid))if *uid==ankusa)).cloned())
            .or_else(||pick(a,ankusa))
            .or_else(||yes(a))
        },
    );
    assert!(has(&g.corp.hand, outer));
    assert_eq!(ice_row(&g, "hq"), [inner]);
}
