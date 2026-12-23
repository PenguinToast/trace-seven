//! A defending redirect is worth paying for only if it changes the
//! outcome. The policy chooses a specific encounter from the legal menu.
use super::*;

fn contest(source: &str, defended: bool, lethal: bool) -> Pilot {
    let target = if lethal { "archives" } else { "remote1" };
    let mut root = vec![];
    if !lethal {
        root.push(json!("offworld_office"));
    }
    let mut ice = vec![];
    let mut servers = vec![];
    let guards = vec!["tithe", "palisade"];
    if source == "konjin" {
        ice.push(source);
        if lethal {
            servers.push(json!({"id":"hq","ice":["palisade"]}));
            servers.push(json!({"id":"rd","ice":["tithe"]}));
        } else if defended {
            servers.push(json!({"id":"rd","ice":guards}));
        }
    } else {
        root.push(json!({"id":source,"rezzed":true}));
        if defended {
            ice = guards;
        }
    }
    servers.push(json!({"id":target,"root":root,"ice":ice}));
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":i16::from(lethal),"deck":vec!["sure_gamble";8],"hand":if defended&&!lethal{vec!["sure_gamble"]}else{vec![]}},
        "servers":servers
    }));
    if !lethal {
        p.game.runner.points = p.game.goal - 2;
    }
    p.until_action();
    // Start a Letheia contest just inside the protecting ice. A redirect
    // can still return the Runner to the outside of that same server.
    let i = p.game.servers.iter().position(|s| s.id == target).unwrap();
    let held = (source == "letheia_nisei").then(|| std::mem::take(&mut p.game.servers[i].ice));
    p.apply(Action::Run(target.into()));
    if let Some(ice) = held {
        p.game.servers[i].ice = ice;
    }
    for _ in 0..22 {
        if p.game.actions().contains(&Action::Bid(0)) {
            let v = p.observe();
            assert_eq!(v.side, Corp);
            assert_eq!(v.psi.as_ref().unwrap().id.name(), source);
            return p;
        }
        p.pass();
    }
    panic!("expected contested encounter")
}

fn follow_up(p: &mut Pilot, bid: i16) -> Offer {
    p.apply(Action::Bid(bid));
    p.apply(Action::Bid(0));
    let mut v = p.observe();
    assert_eq!(v.side, Corp);
    let list = List::from([(id("sure_gamble").unwrap(), 3)]);
    let choice = decide(
        &v,
        &Memory::default(),
        Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            roll: Some(0.),
            ..Default::default()
        },
    )
    .unwrap();
    v.offers.swap_remove(choice.index)
}

#[test]
fn a_redirect_needs_resistance_and_prefers_a_stop_to_harmless_damage() {
    for source in ["letheia_nisei", "konjin"] {
        for defended in [false, true] {
            let mut p = contest(source, defended, false);
            assert_eq!(
                bids(&p.observe()),
                [i64::from(defended)],
                "{source} {defended}"
            );
            if source == "letheia_nisei" {
                assert_eq!(follow_up(&mut p, 1).answer, Some(defended));
            } else if defended {
                assert_eq!(follow_up(&mut p, 1).id, id("palisade").ok());
            }
        }
    }
}

#[test]
fn forced_lethal_damage_precedes_any_chance_to_jack_out() {
    let mut p = contest("konjin", true, true);
    assert_eq!(bids(&p.observe()), [2]);
    assert_eq!(follow_up(&mut p, 2).id, id("tithe").ok());
}
