//! All branches of the alternate-cost table from ice.test.ts.
use super::*;

#[test]
fn alternate_costs_leave_every_unselected_resource_unchanged() {
    let cases = cases! {
        "authenticator", "yes" => { tags:1 },
        "authenticator", "no" => { corp:2, end:true },
        "ballista", "end" => { end:true },
        "ballista", "trash crypsis" => { trash:&["crypsis"] },
        "biawak", "decline" => { end:true },
        "biawak", "corroder daily_casts" => { trash:&["corroder","daily_casts"], end:true },
        "bloodletter", "stack" => { stack:-2 },
        "bloodletter", "program crypsis" => { trash:&["crypsis"] },
        "boto", "decline decline" => { hand:-2 },
        "boto", "decline ice_wall" => { hand:-2, hq:-1, end:true },
        "data_raven", "take-tag" => { tags:1 },
        "data_raven", "end" => { end:true },
        "funhouse", "end" => { end:true },
        "funhouse", "take-tag pay" => { tags:1, credits:-4 },
        "empiricist", "decline" => { hq:1, tags:1, hand:-3 },
        "empiricist", "project_atlas" => { tags:1, hand:-3 },
        "event_horizon", "resolve crypsis pay" => { credits:-3, trash:&["crypsis"] },
        "event_horizon", "pay resolve" => { credits:-3, end:true },
        "formicary", "yes" => { hand:-2 },
        "formicary", "no" => { end:true },
        "hammer", "daily_casts" => { tags:1, trash:&["crypsis","daily_casts"] },
        "hammer", "desperado" => { tags:1, trash:&["crypsis","desperado"] },
        "kamali_1_0", "decline desperado crypsis" => { core:1, hand:-1, trash:&["crypsis","desperado"] },
        "lionsmane", "pay no" => { hand:-4, credits:-3 },
        "lionsmane", "resolve yes" => { hand:-4, end:true },
        "loot_box", "resolve" => { end:true },
        "loot_box", "pay sure_gamble" => { credits:-2, corp:5, hand:1, stack:-1 },
        "loot_box", "pay diesel" => { credits:-2, hand:1, stack:-1 },
        "loot_box", "pay corroder" => { credits:-2, corp:2, hand:1, stack:-1 },
        "meridian", "score" => {},
        "meridian", "end" => { corp:4, end:true },
        "mlinzi", "mill damage mill" => { stack:-6, hand:-2 },
        "reboot_red_carpet", "end" => { tags:2, end:true },
        "reboot_red_carpet", "pay" => { tags:2, credits:-2 },
        "reboot_talent_scout", "end" => { end:true },
        "reboot_talent_scout", "tag" => { tags:1, click:-1 },
        "semak_samun", "damage" => { hand:-3 },
        "semak_samun", "end" => { end:true },
        "seraph", "tag" => { credits:-3, tags:2, hand:-2 },
        "seraph", "net" => { credits:-3, tags:1, hand:-4 },
        "seraph", "credits" => { credits:-6, tags:1, hand:-2 },
        "tsurugi", "end" => { end:true },
        "tsurugi", "pay" => { corp:-1, hand:-3 },
    };
    for (print, path, e) in cases {
        let mut b = encounter(print);
        let installed = b.game.rig.clone();
        for answer in path.split_whitespace() {
            assert!(b.game.run.is_some(), "{print} {path}");
            choose(&mut b, answer);
            assert!(b.game.winner.is_none(), "{print} {path}");
            match (print, answer) {
                ("event_horizon", "pay") => assert_eq!(b.game.runner.credits, 13),
                ("event_horizon", "resolve") if !e.end => assert_eq!(b.game.runner.credits, 16),
                ("lionsmane", "pay") | ("mlinzi", "damage") => {
                    assert_eq!(b.game.runner.hand.len(), 3)
                }
                _ => (),
            }
        }
        resolve(&mut b);
        let r = &b.game.runner;
        assert_eq!(b.game.run.is_none(), e.end, "{print} {path}");
        assert_eq!(r.credits, 16 + e.credits, "{print} {path}");
        assert_eq!(b.game.corp.credits, 16 + e.corp, "{print} {path}");
        assert_eq!(r.tags, e.tags, "{print} {path}");
        assert_eq!(r.core, e.core, "{print} {path}");
        assert_eq!(r.clicks as i8, 3 + e.click, "{print} {path}");
        assert_eq!(r.hand.len() as isize, 5 + e.hand, "{print} {path}");
        assert_eq!(b.game.corp.hand.len() as isize, 4 + e.hq, "{print} {path}");
        assert_eq!(r.deck.len() as isize, 7 + e.stack, "{print} {path}");
        let mut lost: Vec<_> = installed
            .iter()
            .filter(|p| has(&r.discard, p.uid))
            .map(|p| p.id.name())
            .collect();
        lost.sort_unstable();
        assert_eq!(lost, e.trash, "{print} {path}");
        if print == "meridian" {
            assert_eq!(r.scored.len(), usize::from(!e.end));
        }
        if print == "loot_box" {
            assert_eq!(
                b.game.corp.discard.iter().any(|p| p.id.name() == print),
                !e.end
            );
        }
    }
}
