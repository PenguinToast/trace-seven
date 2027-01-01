//! Hard pilot driven through real decisions from the Reboot rulings fixture.
use super::*;

mod encounters;
mod events;
mod rig;

fn setup(position: Value) -> Pilot {
    let mut p = pilot("spar-shaper", position.clone());
    // These fixtures reveal the target agenda after installation.
    for site in position["servers"].as_array().into_iter().flatten() {
        for entry in site["root"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["faceup"] == true)
        {
            let id = id(entry["id"].as_str().unwrap()).unwrap();
            p.game
                .server_mut(site["id"].as_str().unwrap())
                .unwrap()
                .root
                .iter_mut()
                .find(|c| c.id == id)
                .unwrap()
                .faceup = true;
        }
    }
    p.own.clear();
    p
}

fn decide<T>(p: &Pilot, f: impl FnOnce(&Seat<'_>) -> T) -> T {
    let v = p.observe();
    f(&Seat::new(&v, &p.memory, p.context()))
}

fn act(p: &mut Pilot) -> Offer {
    let a = p.step();
    settle(p);
    a
}

fn finish_turn(p: &mut Pilot) {
    for _ in 0..24 {
        if p.game.is_finished() || p.game.runner.clicks == 0 {
            return;
        }
        assert_eq!((p.game.side, p.game.phase), (Runner, Phase::Action));
        act(p);
    }
    panic!("repeated action did not settle")
}

fn launch(p: &mut Pilot, site: &str) {
    p.apply(Action::Run(site.to_owned()));
    settle(p);
}

fn scored(p: &Pilot, uid: u32) -> bool {
    p.game.runner.scored.iter().any(|c| c.uid == uid)
}

fn successful(p: &Pilot, site: &str) -> usize {
    p.game
        .this_turn
        .successful
        .servers()
        .iter()
        .filter(|s| s.as_str() == site)
        .count()
}
mod defense;
