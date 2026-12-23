//! The policy sees typed effects only. Resolution still uses each legal
//! menu, including target selection, prevention and auto-resolving rows.
use super::*;
use trace7_rules::{Uid, observation::Row};

fn encounter(t: &mut Office, ice: Uid, prevent: Option<Uid>) -> (Vec<Offer>, Vec<bool>) {
    let target = t.site(ice);
    t.apply(Action::Run(target));
    let mut played = Vec::new();
    let mut broken = Vec::new();
    for _ in 0..80 {
        let r = t.game.run.as_ref().expect("run ended during the encounter");
        if !r.subs.is_empty() {
            broken = r.subs.iter().map(|s| s.broken).collect();
        }
        if matches!(
            r.phase,
            Window::Movement | Window::JackOut | Window::ApproachServer
        ) {
            return (played, broken);
        }
        if t.game.side == Corp || broken.is_empty() {
            t.pass();
        } else if let Some(uid) = prevent
            && t.observe()
                .offers
                .iter()
                .any(|a| a.kind == "ability" && a.card == t.handle(uid))
        {
            let card = t.handle(uid);
            played.push(t.choose(|a| a.kind == "ability" && a.card == card));
        } else {
            played.push(t.step());
        }
    }
    panic!("encounter did not settle");
}

#[test]
fn use_the_install_bonus_instead_of_paying_to_pump_another_breaker() {
    let mut t = actor(true);
    let wall = t.live("palisade", "new");
    t.rig("cleaver");
    let drill = t.rig("gauss");
    let initial = t.game.runner.credits;
    let (played, broken) = encounter(&mut t, wall, None);
    assert_eq!(played[0].card, t.handle(drill));
    assert_eq!(played[0].credit_cost, 1);
    assert!(broken[0]);
    assert_eq!(initial - t.game.runner.credits, 1);
}

#[test]
fn leave_the_self_trash_instruction_unbroken() {
    let mut t = actor(true);
    let wall = t.live("envelopment", "hq");
    t.game.piece_mut(wall).unwrap().power = 4;
    t.rig("cleaver");
    let initial = t.game.runner.credits;
    let (_, broken) = encounter(&mut t, wall, None);
    assert_eq!(broken, [true, true, true, true, false]);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == wall));
    assert_eq!(initial - t.game.runner.credits, 6);
}

#[test]
fn price_both_stops_but_collect_the_last_row_payout() {
    for (name, payout) in [("little_engine", 5), ("reboot_little_engine", 4)] {
        let mut t = actor(true);
        let wall = t.live(name, "hq");
        t.rig("gordian_blade");
        let v = t.observe();
        let guard = &v.servers.iter().find(|s| s.id == "hq").unwrap().ice[0];
        let price = Seat::new(&v, &t.memory, t.context())
            .route_price(guard)
            .unwrap();
        t.game.runner.credits = (price + 1).try_into().unwrap();
        let (_, broken) = encounter(&mut t, wall, None);
        assert_eq!(broken, [true, true, false], "{name}");
        assert_eq!(t.game.runner.credits, 1 + payout, "{name}");
    }
}

#[test]
fn no_second_payment_for_a_prevented_stop() {
    let mut t = actor(true);
    let wall = t.live("ice_wall", "hq");
    let banner = t.rig("banner");
    t.rig("corroder");
    let (_, broken) = encounter(&mut t, wall, Some(banner));
    assert!(!broken[0]);
}

#[test]
fn count_unknown_grants_and_replacements_even_in_a_shifted_layout() {
    let mut t = actor(true);
    t.live("little_engine", "hq");
    let mut v = t.observe();
    let ice = &mut v.servers.iter_mut().find(|s| s.id == "hq").unwrap().ice[0];
    // A live observation always has the card-owned effect. A granted
    // unknown row cannot inherit the printed reward by ordinal.
    ice.subs.insert(
        0,
        Row {
            granted: true,
            ..Row::default()
        },
    );
    let count = |v: &trace7_rules::observation::Observation| {
        let site = v.servers.iter().find(|s| s.id == "hq").unwrap();
        Seat::new(v, &t.memory, t.context()).breaks_needed(&site.ice[0])
    };
    assert_eq!(count(&v), 3);
    let site = v.servers.iter_mut().find(|s| s.id == "hq").unwrap();
    site.ice[0].subs[3].effect = Default::default();
    site.ice[0].subs[3].effect.end = Some("run");
    assert_eq!(count(&v), 4);
    let site = v.servers.iter_mut().find(|s| s.id == "hq").unwrap();
    site.ice[0].subs[3].effect = Default::default();
    site.ice[0].subs[1].effect.damage = Some(1);
    assert_eq!(count(&v), 4);
}

#[test]
fn use_two_clicks_for_the_critical_rows_after_a_prefix_grant() {
    let mut t = actor(true);
    let wall = t.live("ansel_2_0", "hq");
    let resource = t.rig("stick_and_poke");
    t.add("sure_gamble");
    t.game.runner.clicks = 3;
    let (_, broken) = encounter(&mut t, wall, None);
    assert_eq!(broken, [false, true, false, false, true]);
    assert_eq!(t.game.runner.clicks, 0);
    assert!(t.game.installed().any(|p| p.uid == resource));
}

#[test]
fn damage_per_tag_is_visible_only_after_rez() {
    let mut t = actor(true);
    let wall = t.put("vicsek", "rd");
    let estimate = |t: &Office| {
        let v = t.observe();
        let ice = &v.servers.iter().find(|s| s.id == "rd").unwrap().ice[0];
        ice.id?;
        Some(Seat::new(&v, &t.memory, t.context()).unbroken_damage(ice))
    };
    assert_eq!(estimate(&t), None);
    let p = t.game.piece_mut(wall).unwrap();
    p.faceup = true;
    p.rezzed = true;
    assert_eq!(estimate(&t), Some(0));
    t.game.runner.tags = 3;
    assert_eq!(estimate(&t), Some(3));
}
