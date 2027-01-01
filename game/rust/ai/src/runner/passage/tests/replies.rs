use super::*;
use responses::Reply;
use trace7_rules::{Action, Phase};

fn finish_run(p: &mut Pilot, reveal: bool) {
    for _ in 0..100 {
        if p.game.run.is_none() && matches!(p.game.phase, Phase::Action | Phase::Response) {
            return;
        }
        let menu = p.game.actions();
        let v = p.observe();
        let pick = v
            .offers
            .iter()
            .position(|o| {
                o.kind == "jack-out"
                    || (reveal && o.kind == "rez")
                    || o.server.as_deref() == Some("hq")
            })
            .or_else(|| {
                menu.iter()
                    .position(|a| matches!(a, Action::Continue | Action::Answer(true)))
            })
            .unwrap_or(0);
        p.apply(menu[pick].clone());
    }
    panic!("did not resolve run");
}

// runTriggers:10
#[test]
fn repeated_pass_rewards_require_a_pass_and_jack_income_requires_a_jack_out() {
    for stop in [false, true] {
        let mut p = table(
            json!([{"id":"ice_wall","rezzed":false}]),
            json!(["pichacao", "kyuban", "au_revoir"]),
            &["sure_gamble", "sure_gamble"],
        );
        let uid = p.game.server("hq").unwrap().ice[0].uid;
        for tool in &mut p.game.rig[..2] {
            tool.host = Some(uid);
        }
        let mut source = p.game.corp.deck.pop().unwrap();
        source.id = id("georgia_emelyov").unwrap();
        source.rezzed = true;
        p.game.server_mut("hq").unwrap().root.push(source);
        p.game.runner.clicks = 1;
        p.game.runner.credits = 0;
        let (clicks, keep) = definition(id("pichacao").unwrap())
            .unwrap()
            .ai
            .iter()
            .find_map(|hint| {
                if let Hint::PassClicks { gain, keep_through } = *hint {
                    Some((gain, keep_through))
                } else {
                    None
                }
            })
            .unwrap();
        let income = routes::gain_on(id("kyuban").ok(), Event::HostPassed)
            + routes::gain_on(id("au_revoir").ok(), Event::JackedOut);
        let hit = effects(id("georgia_emelyov").unwrap(), Event::FailedRunEndedHere)
            .find_map(|e| {
                if let Effect::Damage(_, n) = e {
                    Some(n as usize)
                } else {
                    None
                }
            })
            .unwrap();
        for attempt in 0..2 {
            p.until_action();
            p.apply(Action::Run("hq".to_owned()));
            let reveal = stop && attempt == 1;
            finish_run(&mut p, reveal);
            let passes = attempt + 1 - u8::from(reveal);
            let returned = passes > keep;
            assert_eq!(p.game.server("hq").unwrap().ice[0].rezzed, reveal);
            assert_eq!(p.game.runner.clicks, passes * clicks - attempt);
            assert_eq!(i64::from(p.game.runner.credits), i64::from(passes) * income);
            assert_eq!(
                p.game.runner.hand.len(),
                2 + usize::from(returned) - (usize::from(attempt) + 1) * hit
            );
            assert_eq!(
                p.game.rig.iter().any(|p| p.id.name() == "pichacao"),
                !returned
            );
        }
    }
}

#[test]
fn take_the_free_pass_click_then_weigh_returning_the_hosted_copy() {
    for (clicks, tags, occupied, take_again) in [
        (3, 0, true, false),
        (1, 0, true, true),
        (2, 1, true, true),
        (3, 0, false, true),
    ] {
        let mut p = table(
            json!([{"id":"ice_wall","rezzed":false}]),
            json!(["pichacao"]),
            &[],
        );
        host(&mut p);
        p.game.corp.credits = 0;
        if occupied {
            let card = p.game.corp.deck.pop().unwrap();
            p.game.corp.hand.push(card);
        }
        p.game.runner.clicks = clicks;
        p.game.runner.tags = tags;
        let uid = p.game.rig[0].uid;
        for (prior, take) in [true, take_again].into_iter().enumerate() {
            p.until_action();
            p.apply(Action::Run("hq".into()));
            for _ in 0..24 {
                if p.game.actions().contains(&Action::Answer(true)) {
                    break;
                }
                p.pass();
            }
            let mut view = p.observe();
            assert_eq!(view.runner.passage.click_gains, prior as u8);
            assert_eq!(view.offers.len(), 2);
            for _ in 0..2 {
                for level in APPRENTICE..=ARCHITECT {
                    let i = choose(&view, level).unwrap();
                    assert_eq!(view.offers[i].answer, Some(take));
                }
                view.offers.reverse();
            }
            assert_eq!(p.step().answer, Some(take));
            assert_eq!(p.game.runner.clicks, clicks - 1 + u8::from(take));
            let returned = prior > 0 && take;
            assert_eq!(p.game.rig.iter().any(|p| p.uid == uid), !returned);
            assert_eq!(p.game.runner.hand.iter().any(|p| p.uid == uid), returned);
            if prior == 0 {
                finish_run(&mut p, false);
            }
        }
    }
}

fn replies(p: &Pilot, via: &str, pool: &[(&str, u8)]) -> Vec<Reply> {
    let v = p.observe();
    let x = Seat::new(&v, &p.memory, p.context());
    let route = attack(&x, via);
    let pool = pool
        .iter()
        .map(|&(s, n)| (id(s).unwrap(), n.into()))
        .collect();
    route.replies(&pool).collect()
}
fn pay(print: &str, fee: i64) -> Reply {
    Reply::Pay(responses::Rez {
        id: id(print).unwrap(),
        fee,
        keep: false,
    })
}

// runTriggers:49
#[test]
fn running_interference_repeats_the_printed_price_but_not_the_tax() {
    let mut p = table(
        json!([{"id":"ice_wall","rezzed":false}]),
        json!(["xanadu"]),
        &["running_interference"],
    );
    p.game.corp.credits = 3;
    assert_eq!(
        replies(
            &p,
            "running_interference",
            &[("ice_wall", 1), ("tollbooth", 1)]
        ),
        [pay("ice_wall", 3), Reply::Decline]
    );
    p.choose(|o| o.kind == "play");
    finish_run(&mut p, true);
    assert!(p.game.server("hq").unwrap().ice[0].rezzed);
    assert_eq!(p.game.corp.credits, 0);
}

fn move_to_score(p: &mut Pilot, name: &str, agenda: i16) {
    let mut card = p.game.corp.deck.pop().unwrap();
    card.id = id(name).unwrap();
    card.agenda = agenda;
    p.game.corp.scored.push(card);
}

// runTriggers:66
#[test]
fn imputed_ice_uses_public_modifiers_on_other_servers_and_scored_counters() {
    for name in ["reverb", "ivik", "next_diamond"] {
        let mut p = table(json!([{"id":name,"rezzed":false}]), json!([]), &[]);
        for (ice, rezzed) in [("next_bronze", true), ("ice_wall", false)] {
            let mut card = p.game.corp.deck.pop().unwrap();
            card.id = id(ice).unwrap();
            card.rezzed = rezzed;
            p.game.server_mut("rd").unwrap().ice.push(card);
        }
        move_to_score(&mut p, "braintrust", 1);
        let hidden = &p.game.server("hq").unwrap().ice[0];
        let fee = p.game.ice_rez_cost(hidden).unwrap();
        assert_eq!(fee, hidden.id.card().cost.unwrap() - 2);
        p.game.corp.credits = fee;
        assert_eq!(
            replies(&p, "", &[(name, 1), ("tollbooth", 0)]),
            [pay(name, i64::from(fee)), Reply::Decline]
        );
    }
}

#[test]
fn reverb_counts_hidden_ice_on_a_public_host_but_not_a_hosted_asset() {
    for (host, child, discount) in [
        ("awakening_center", "eli_1_0", 1),
        ("full_immersion_recstudio", "pad_campaign", 0),
    ] {
        let mut p = table(json!([{"id":"reverb","rezzed":false}]), json!([]), &[]);
        let mut parent = p.game.corp.deck.pop().unwrap();
        parent.id = id(host).unwrap();
        parent.rezzed = true;
        let mut card = p.game.corp.deck.pop().unwrap();
        card.id = id(child).unwrap();
        card.host = Some(parent.uid);
        p.game.server_mut("rd").unwrap().root.extend([parent, card]);
        let hidden = &p.game.server("hq").unwrap().ice[0];
        let fee = hidden.id.card().cost.unwrap() - discount;
        assert_eq!(p.game.ice_rez_cost(hidden), Some(fee));
        p.game.corp.credits = fee;
        assert_eq!(
            replies(&p, "", &[("reverb", 1), ("tollbooth", 0)]),
            [pay("reverb", i64::from(fee)), Reply::Decline]
        );
    }
}

// runTriggers:82
#[test]
fn a_forfeit_is_a_distinct_uncertain_defense_even_with_an_empty_bank() {
    let mut p = table(json!([{"id":"tithonium","rezzed":false}]), json!([]), &[]);
    p.game.corp.credits = 0;
    assert_eq!(replies(&p, "", &[("tithonium", 1)]), [Reply::Decline]);
    move_to_score(&mut p, "offworld_office", 0);
    assert_eq!(
        replies(&p, "", &[("tithonium", 1)]),
        [Reply::Uncertain, Reply::Decline]
    );
    p.apply(Action::Run("hq".to_owned()));
    finish_run(&mut p, true);
    assert!(p.game.server("hq").unwrap().ice[0].rezzed);
    assert!(p.game.corp.scored.is_empty());
}

#[test]
fn a_public_forfeit_replacement_enables_mandatory_costs_but_no_discount() {
    let mut p = table(json!([{"id":"archer","rezzed":false}]), json!([]), &[]);
    p.game.corp.credits = id("archer").unwrap().card().cost.unwrap();
    move_to_score(&mut p, "word_on_the_street", 0);
    p.game.corp.scored[0].score_value = Some(-1);
    p.game.corp.points = -1;
    let mut bow = p.game.corp.deck.pop().unwrap();
    bow.id = id("reboot_bowstring").unwrap();
    p.game.server_mut("rd").unwrap().ice.push(bow);
    let possible = [("archer", 1), ("tithonium", 1)];
    assert_eq!(replies(&p, "", &possible), [Reply::Decline]);
    p.game.server_mut("rd").unwrap().ice[0].rezzed = true;
    assert_eq!(
        replies(&p, "", &possible),
        [Reply::Uncertain, Reply::Decline]
    );
    assert_eq!(replies(&p, "", &[("tithonium", 1)]), [Reply::Decline]);
}

#[test]
fn bloop_is_a_possible_reply_only_with_a_rezzed_harmonic() {
    let mut p = table(json!([{"id":"bloop","rezzed":false}]), json!([]), &[]);
    let mut donor = p.game.corp.deck.pop().unwrap();
    donor.id = id("echo").unwrap();
    p.game.server_mut("rd").unwrap().ice.push(donor);
    let possible = [("bloop", 1)];
    assert_eq!(replies(&p, "", &possible), [Reply::Decline]);
    p.game.server_mut("rd").unwrap().ice[0].rezzed = true;
    assert_eq!(
        replies(&p, "", &possible),
        [Reply::Uncertain, Reply::Decline]
    );
}

#[test]
fn hypothetical_guards_use_post_launch_clicks_and_additional_payments() {
    // Warehouse reduces the normal price as low as zero. Cortez still
    // charges the full additional cost and checks the Corp's current bank.
    let mut p = table(
        json!([{"id":"eli_1_0","rezzed":false}]),
        json!(["hernando_cortez"]),
        &[],
    );
    let mut asset = p.game.corp.deck.pop().unwrap();
    asset.id = id("brain_taping_warehouse").unwrap();
    asset.rezzed = true;
    p.game.server_mut("rd").unwrap().root.push(asset);
    p.game.runner.identity.id = id("reina_roja_freedom_fighter").unwrap();
    for (bank, current, after) in [(10, 3, 2), (9, 1, 0)] {
        p.game.runner.clicks = 4;
        p.game.corp.credits = bank;
        let v = p.observe();
        let x = Seat::new(&v, &p.memory, p.context());
        let route = attack(&x, "");
        let layer = &route.site.ice[0];
        assert!(layer.print().is_none());
        let candidate = id("eli_1_0").unwrap();
        assert_eq!(route.estimate(layer, candidate), Some(current));
        assert_eq!(route.later_price(layer, candidate), Some(after));
        p.game.runner.clicks -= 1;
        let physical = &p.game.server("hq").unwrap().ice[0];
        assert_eq!(p.game.ice_rez_cost(physical).map(i64::from), Some(current));
    }
}
