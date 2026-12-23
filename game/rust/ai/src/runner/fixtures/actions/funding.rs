use super::*;

// tests/ai/bioroidFunding.test.ts
#[test]
fn reserve_run_credits_for_inner_ice_but_stop_a_funded_bioroid_install() {
    for (cash, expected) in [(4, 2), (12, 0)] {
        let mut p = access_position(json!({
            "corp":{"hand":["hedge_fund"]},
            "runner":{"credits":cash,"hand":["overclock"]},
            "rig":["curupira","sang_kancil"],
            "servers":[{"id":"rd","ice":[{"id":"sleipnir","rezzed":true},{"id":"bran_1_0","rezzed":true}]}]
        }));
        p.level = 1;
        p.choose(|a| a.kind == "play" && a.id == id("overclock").ok());
        let mut clicks = 0;
        let mut picks = Vec::new();
        for _ in 0..100 {
            if p.game.winner.is_some() || p.game.phase == Phase::Action {
                break;
            }
            if p.game.side != Runner {
                let menu = p.game.actions();
                p.apply(if menu.contains(&Action::Continue) {
                    Action::Continue
                } else {
                    menu[0].clone()
                });
                continue;
            }
            let dest = |a: &Offer| a.pick_purpose == Some("run") && a.mode.as_deref() == Some("rd");
            let a = if p.game.run.is_none() && p.observe().offers.iter().any(dest) {
                p.choose(dest)
            } else {
                p.step()
            };
            if a.kind == "runner-ability" && a.id == id("bran_1_0").ok() {
                clicks += 1;
            }
            picks.push((a.kind, a.id.map(|x| x.name().to_owned()), a.ability_mode));
        }
        assert!(
            p.game.winner.is_some() || p.game.phase == Phase::Action,
            "{picks:?}"
        );
        assert_eq!(clicks, expected, "{cash} {picks:?}");
        assert!(
            p.observe().central_runs.iter().any(|s| s == "rd"),
            "{cash} {picks:?}"
        );
    }
}
