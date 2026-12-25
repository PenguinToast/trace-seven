//! A Runner can change targets after seeing the Corp invest in one server.
use super::office::{Office, pool};
use trace7_rules::{Action, Phase, Side::Runner};

#[test]
fn send_the_last_layer_where_the_visible_interface_can_reach_a_prize() {
    for (interface, defend) in [("hq_interface", "hq"), ("r_d_interface", "rd")] {
        let mut t = Office::listed(&[("sure_gamble", 8), (interface, 1)]);
        t.game.goal = 7;
        t.game.runner.points = 4;
        t.game.runner.credits = 5;
        t.game.corp.clicks = 1;
        t.game.corp.credits = 4;
        t.rig(interface);
        let wall = t.add("wall_of_static");
        t.add("project_atlas");
        t.add("retribution");
        t.add("retribution");
        t.top("project_atlas");
        t.top("hedge_fund");
        t.own = pool(&[
            ("wall_of_static", 1),
            ("project_atlas", 2),
            ("retribution", 2),
            ("hedge_fund", 9),
        ]);
        t.memory = t.memory.observed(&t.observe());
        t.memory
            .knowledge
            .remember_public(&["hedge_fund", "project_atlas"], &[]);

        // After the install one out of three HQ cards is worth two points.
        // Repeating a narrow R&D breach sees the same operation. A wide
        // breach reaches two points for certain without another run.
        let handle = t.handle(wall);
        let action = t.act();
        assert_eq!(action.card, handle, "{interface}: {action:?}");
        assert_eq!(t.site(wall), defend);
    }
}

#[test]
fn fund_both_central_stops_before_advancing_a_protected_match_point() {
    for (bank, expected) in [(5, "credit"), (10, "advance")] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        t.game.goal = 7;
        t.game.corp.points = 5;
        t.game.runner.points = 5;
        t.game.runner.credits = 4;
        t.game.corp.clicks = 1;
        t.game.corp.credits = bank;
        let gate = t.live("enigma", "new");
        let room = t.site(gate);
        let staged = t.put("offworld_office", &room);
        let hq = t.put("wall_of_static", "hq");
        let rd = t.put("wall_of_static", "rd");
        t.add("send_a_message");
        t.top("project_atlas");
        t.top("project_atlas");
        t.own = pool(&[
            ("enigma", 1),
            ("offworld_office", 1),
            ("wall_of_static", 2),
            ("project_atlas", 2),
            ("send_a_message", 1),
            ("hedge_fund", 8),
        ]);
        t.memory = t.memory.observed(&t.observe());
        t.memory
            .knowledge
            .remember_public(&["project_atlas", "project_atlas"], &[]);

        // Each stop costs three. Drawing the top card still leaves a
        // winning steal on each central. At ten credits both purchases
        // and all four advances fit, so keep the next-turn score.
        let action = t.act();
        assert_eq!(action.kind, expected, "bank={bank}: {action:?}");
        let ready = |o: &Office| {
            o.game.side == Runner && o.game.phase == Phase::Action && o.game.run.is_none()
        };
        t.ai_both_until(40, ready);
        for (site, ice) in [("hq", hq), ("rd", rd)] {
            t.apply(Action::Run(site.into()));
            t.ai_both_until(40, ready);
            assert!(t.piece(ice).rezzed);
        }
        if bank == 10 {
            assert_eq!(t.game.corp.credits, 3);
            t.ai_both_until(70, |o| o.scored(staged));
        }
    }
}

#[test]
fn the_last_credit_can_protect_more_than_a_new_installation() {
    for bank in [6, 7, 8] {
        let mut t = Office::listed(&[("sure_gamble", 8), ("reboot_yog_0", 1), ("corroder", 1)]);
        t.game.goal = 7;
        t.game.turn = 4;
        t.game.corp.clicks = 1;
        t.game.corp.credits = bank;
        t.game.runner.credits = 7;
        t.rig("reboot_yog_0");
        t.rig("corroder");
        let wall = t.put("tollbooth", "rd");
        t.add("reboot_news_hound");
        t.add("pop_up_window");
        t.add("reboot_predictive_algorithm");
        t.add("reboot_character_assassination");
        t.top("project_atlas");
        t.top("project_atlas");
        t.own = pool(&[
            ("tollbooth", 1),
            ("reboot_news_hound", 1),
            ("pop_up_window", 1),
            ("reboot_predictive_algorithm", 1),
            ("reboot_character_assassination", 1),
            ("project_atlas", 2),
            ("hedge_fund", 8),
        ]);
        t.memory = t.memory.observed(&t.observe());
        // Exactly seven credits puts the R&D stop a single wage
        // away. Six cannot fund it this turn. At eight, spend the
        // click on a second defense and keep the rez money.
        let choice = t.act();
        if bank == 7 {
            assert_eq!(choice.kind, "credit");
            t.ai_both_until(32, |o| {
                o.game.side == Runner && o.game.phase == Phase::Action
            });
            t.apply(Action::Run("rd".into()));
            t.ai_both_until(48, |o| o.game.run.is_none());
            assert!(t.piece(wall).rezzed);
            assert!(t.game.runner.scored.is_empty());
        } else {
            assert_eq!(choice.kind, "play");
            if bank == 8 {
                assert!(t.game.corp.credits >= 8);
            }
        }
    }
}
