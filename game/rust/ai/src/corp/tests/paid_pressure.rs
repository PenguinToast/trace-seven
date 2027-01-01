//! tests/ai/paidPressure.test.ts. Resolve the live access or play into
//! its optional prompt. Only the Corp's legal menu and authorized lists
//! cross into the decision function.
use super::office::Office;
use trace7_rules::observation::PickPurpose;
use trace7_rules::{
    Action,
    Side::{Corp, Runner},
    id,
};

fn payment(t: &mut Office) -> bool {
    let g = &t.game;
    assert_eq!(g.side, Corp);
    let mut own = crate::List::new();
    for p in g
        .corp
        .hand
        .iter()
        .chain(&g.corp.deck)
        .chain(&g.corp.discard)
        .chain(&g.corp.resolving)
        .chain(&g.runner.scored)
        .chain(g.servers.iter().flat_map(|s| s.root.iter().chain(&s.ice)))
    {
        *own.entry(p.id).or_default() += 1;
    }
    t.own = own;
    let v = t.observe();
    assert!(
        v.offers.iter().any(|a| a.answer == Some(true)),
        "{:?}",
        v.offers
    );
    assert!(v.offers.iter().any(|a| a.answer == Some(false)));
    let a = t.pick();
    assert_eq!(a.pick_purpose, Some(PickPurpose::Optional), "{a:?}");
    a.answer.unwrap()
}

fn access(t: &mut Office, trap: &str, clicks: u8) -> bool {
    t.top(trap);
    access_server(t, "rd", clicks)
}

fn access_server(t: &mut Office, server: &str, clicks: u8) -> bool {
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = clicks + 1;
    t.apply(Action::Run(server.into()));
    for _ in 0..32 {
        let m = t.game.actions();
        if m.contains(&Action::Answer(true)) && t.game.side == Corp {
            assert_eq!(t.game.runner.clicks, clicks);
            return payment(t);
        }
        let a = m
            .iter()
            .find(|a| matches!(a, Action::Continue))
            .unwrap_or_else(|| panic!("unhandled access menu {m:?}"))
            .clone();
        t.apply(a);
    }
    panic!("missing optional access payment")
}

fn play(t: &mut Office, op: &str, bank: i16) -> bool {
    t.add(op);
    t.game.corp.credits = 30;
    t.choose(|a| a.kind == "play" && a.id == id(op).ok());
    // The TypeScript fixture starts at the card's effect, after its printed
    // play cost and any initial payout already resolved.
    t.game.corp.credits = bank;
    payment(t)
}

fn steal(t: &mut Office) {
    let p = t.copy("send_a_message");
    t.game.runner.scored.push(p);
    t.game.runner.points = 3;
    t.game.last_runner.trashed_corp = true;
}

#[test]
fn additional_tag_pressure_depends_on_available_payoffs_and_clears() {
    for (pile, clicks, welcomes, answer) in [
        ("none", 0, false, false),
        ("deck", 0, false, true),
        ("spent", 0, false, false),
        ("hand", 0, true, true),
        ("none", 2, false, true),
        ("none", 2, true, false),
    ] {
        let mut t = Office::listed(&[(
            if welcomes {
                "manuel_lattes_de_moura"
            } else {
                "daily_casts"
            },
            3,
        )]);
        match pile {
            "hand" => {
                t.add("end_of_the_line");
            }
            "deck" => {
                t.top("end_of_the_line");
            }
            "spent" => {
                let p = t.copy("end_of_the_line");
                t.game.corp.discard.push(p);
            }
            _ => {}
        }
        if clicks > 0 {
            t.rig("daily_casts");
        }
        t.game.runner.credits = 4;
        t.game.corp.credits = 6;
        assert_eq!(
            access(&mut t, "behold", clicks),
            answer,
            "{pile} {clicks} {welcomes}"
        );
    }
}

#[test]
fn only_lethal_damage_outranks_the_scoring_reserve() {
    for (trap, grip, shield, answer) in [
        ("byte", 2, 0, true),
        ("byte", 3, 0, false),
        ("byte", 2, 3, false),
        ("snare", 2, 0, true),
        ("snare", 2, 1, false),
    ] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        if shield > 0 {
            let uid = t.rig("airbladex_jsrf_ed");
            t.game.piece_mut(uid).unwrap().power = shield;
        }
        let uid = t.put("offworld_office", "new");
        t.game.piece_mut(uid).unwrap().advancement = 1;
        for _ in 0..grip {
            t.add("sure_gamble");
        }
        t.game.corp.credits = 4;
        assert_eq!(access(&mut t, trap, 0), answer, "{trap} {grip} {shield}");
    }
}

#[test]
fn pay_for_extra_tags_only_with_a_funded_live_follow_up() {
    const DAMAGE: &str = "end_of_the_line";
    const PER_TAG: &str = "mindscaping";
    for (tool, bank, tags, hardware, pile, answer) in [
        (DAMAGE, 6, 0, false, "hand", true),
        (DAMAGE, 5, 0, false, "hand", false),
        (DAMAGE, 6, 4, false, "hand", false),
        (PER_TAG, 7, 1, false, "deck", true),
        (PER_TAG, 7, 1, false, "discard", false),
        (PER_TAG, 7, 3, false, "deck", false),
        ("retribution", 7, 0, false, "hand", false),
        ("retribution", 7, 0, true, "hand", true),
    ] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        steal(&mut t);
        if hardware {
            t.rig("solidarity_badge");
        }
        match pile {
            "hand" => {
                t.add(tool);
            }
            "deck" => {
                t.top(tool);
            }
            _ => {
                let p = t.copy(tool);
                t.game.corp.discard.push(p);
            }
        }
        t.game.runner.tags = tags;
        t.game.runner.credits = 4;
        assert_eq!(
            play(&mut t, "oppo_research", bank),
            answer,
            "{tool} {bank} {tags} {hardware} {pile}"
        );
    }
}

#[test]
fn an_unclearable_tag_counts_toward_the_damage_cap_after_paid_clears() {
    for capped in [false, true] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        steal(&mut t);
        if capped {
            t.informant();
        }
        t.game.runner.tags = 2;
        t.game.runner.credits = 4;
        t.add("mindscaping");
        // Two compulsory tags, then the Runner can clear two next turn.
        assert_eq!(play(&mut t, "oppo_research", 7), !capped);
    }
}

#[test]
fn shared_income_that_enables_the_last_tag_clear_is_unsafe() {
    for (credits, badge, answer) in [(4, false, false), (4, true, true), (6, false, true)] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        if badge {
            let uid = t.rig("solidarity_badge");
            t.game.piece_mut(uid).unwrap().power = 1;
        }
        t.game.runner.tags = 3;
        t.game.runner.credits = credits;
        assert_eq!(
            play(&mut t, "nonequivalent_exchange", 35),
            answer,
            "{credits} {badge}"
        );
    }
}

#[test]
fn shared_income_can_unlock_drawing_and_installing_the_missing_breaker() {
    for (credits, answer) in [(3, false), (10, true)] {
        let mut t = Office::listed(&[("sure_gamble", 8), ("marjanah", 1)]);
        let uid = t.live("palisade", "new");
        let site = t.site(uid);
        t.put("project_ingatan", &site);
        t.game.runner.credits = credits;
        t.top("marjanah");
        assert_eq!(
            play(&mut t, "nonequivalent_exchange", 35),
            answer,
            "{credits}"
        );
    }
}

#[test]
fn count_every_hq_trash_and_keep_the_only_agenda() {
    let mut t = Office::listed(&[("manuel_lattes_de_moura", 1)]);
    t.game.runner.identity.id = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
    t.rig("manuel_lattes_de_moura");
    t.game.corp.clicks = 1;
    t.game.corp.deck.truncate(5);
    t.game.runner.tags = 1;
    steal(&mut t);
    t.add("send_a_message");
    for allowed in [false, true] {
        t.add("seamless_launch");
        let menu = t.game.actions();
        let v = t.observe();
        let i = v
            .offers
            .iter()
            .position(|a| a.kind == "trash-resource")
            .unwrap();
        assert_eq!(t.game.action_terms(&menu[i]).trash_from_hq(), Some(2));
        assert!(t.game.observe(Runner, &menu).is_err());
        assert_eq!(t.pick().kind == "trash-resource", allowed);
    }
}

#[test]
fn buy_tags_that_put_an_agenda_in_scoring_range() {
    for (agenda, pay) in [("freedom_of_information", true), ("offworld_office", false)] {
        let mut t = Office::listed(&[("daily_casts", 3)]);
        t.add(agenda);
        t.game.runner.tags = 1;
        t.game.runner.credits = 4;
        t.game.corp.credits = 6;
        assert_eq!(access(&mut t, "behold", 0), pay);
    }
}

#[test]
fn pay_for_the_advanced_copy_even_when_core_damage_cannot_flatline() {
    for grip in [0, 3] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        t.identity("reboot_echo_memvaults_reality_reimagined");
        t.game.corp.identity.face = 1;
        t.game.runner.core = 2;
        for _ in 0..grip {
            t.add("sure_gamble");
        }
        // The first copy is empty. The accessed second copy can cut the limit to zero.
        t.put("reboot_cerebral_overwriter", "new");
        let advanced = t.put("reboot_cerebral_overwriter", "new");
        t.game.piece_mut(advanced).unwrap().advancement = 3;
        t.game.corp.credits = 4;
        let target = t.site(advanced);
        assert_eq!(access_server(&mut t, &target, 0), grip > 0);
    }
}

#[test]
fn take_the_agenda_access_payout_even_while_saving_for_a_score() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.top("explode_a_palooza");
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = 1;
    t.apply(Action::Run("rd".into()));
    for _ in 0..32 {
        if t.game.side == Corp && t.game.actions().contains(&Action::Answer(true)) {
            let cash = t.game.corp.credits;
            assert_eq!(t.step().answer, Some(true));
            assert_eq!(t.game.corp.credits, cash + 5);
            return;
        }
        t.apply(Action::Continue);
    }
    panic!("missing access decision")
}

#[test]
fn reveal_an_agenda_for_access_damage_but_keep_a_winning_steal_hidden() {
    for (points, show) in [(0, true), (5, false)] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        t.identity("bangun_when_disaster_strikes");
        t.game.runner.points = points;
        for _ in 0..4 {
            let card = t.copy("sure_gamble");
            t.game.runner.hand.push(card);
        }
        let target = t.add("offworld_office");
        t.choose(|a| a.id == id("offworld_office").ok() && a.server.as_deref() == Some("new"));
        assert_eq!(t.step().answer, Some(show));
        assert_eq!(t.piece(target).faceup, show);
    }
}

#[test]
fn use_a_charged_damage_asset_for_pressure_only_if_the_hit_gets_through() {
    for protected in [false, true] {
        let mut t = Office::standard();
        t.identity("jinteki_potential_unleashed");
        let weapon = t.put("ronin", "new");
        t.game.piece_mut(weapon).unwrap().advancement = 3;
        for _ in 0..4 {
            t.add("sure_gamble");
        }
        if protected {
            t.rig("feedback_filter");
            t.game.runner.credits = 9;
        }
        t.game.corp.credits = 10;
        t.turn(2);
        assert_eq!(t.game.runner.hand.len(), if protected { 4 } else { 1 });
        if protected {
            assert!(!t.piece(weapon).rezzed);
        }
    }
}
