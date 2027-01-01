//! Each pair of branches in tests/matches/hardware.test.ts:88 forks at the
//! first matching decision. Require the planned answer on the current real
//! menu, and resume through the same cold comparison on every submission.
use super::*;
use crate::{Occurrence, Phase, Side, runner};
mod branches;
mod prevention;
mod runs;
mod turns;

const DECK: [&str; 7] = [
    "corroder",
    "clone_chip",
    "daily_casts",
    "diesel",
    "sure_gamble",
    "easy_mark",
    "mimic",
];
const CORP: [&str; 5] = [
    "hedge_fund",
    "beanstalk_royalties",
    "ice_wall",
    "greenmail",
    "tithe",
];

fn open(print: &str, setup: Value) -> Board {
    let field = |name: &str, fallback: Value| setup.get(name).cloned().unwrap_or(fallback);
    let mut servers = vec![json!({"id":"hq","ice":field("ice",json!([]))})];
    if let Some(root) = setup.get("root") {
        servers.push(json!({"id":"remote1","root":root}));
    }
    let mut b = Board::open(json!({
    "id":"pressure-test","side":"runner","target":{"kind":"points"},"clicks":field("clicks",json!(4)),"turns":3,
    "active":if setup["preceding"]==true{"corp"}else{"runner"},
    "runner":{"identity":"the_professor_keeper_of_knowledge","credits":field("runnerCredits",json!(30)),
    "hand":field("hand",json!(["diesel","corroder","sure_gamble"])),"deck":field("stack",json!(DECK)),
    "tags":field("tags",json!(0)),"discard":field("heap",json!([]))},
    "corp":{"identity":"weyland_consortium_built_to_last","credits":30,"hand":field("hq",json!(["hedge_fund"])),
    "deck":field("rd",json!(CORP)),"discard":field("archives",json!([])),"scored":field("scored",json!([]))},
    "flags":field("flags",json!({})),"servers":servers,"rig":field("rig",json!([print]))
    }));
    if let Some(cards) = setup["held"].as_array() {
        let host = b.game.rig[0].uid;
        for print in cards {
            let card = b
                .game
                .create_copy(id(print.as_str().unwrap()).unwrap())
                .unwrap();
            b.game.host_card(card, host, true).unwrap();
        }
    }
    if setup["rezzedThisTurn"] == true {
        let rezzed = b
            .game
            .server("hq")
            .unwrap()
            .ice
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        for uid in rezzed {
            b.game.runner_state.this_turn.rezzed_ice.record(uid);
        }
    }
    b
}

#[derive(Debug, Clone, Copy)]
enum Step<'a> {
    Play(&'a str),
    Use(&'a str),
    Run(&'a str),
    Kind(&'a str),
    Answer(bool),
    Take(bool),
    Card(&'a str),
    Position(Option<i16>),
    Server(&'a str),
    AccessSource(&'a str),
    Prevent(usize),
    ById(&'a str),
    AbilityMode(&'a str),
    Count(i16),
    Type(crate::Kind),
    Reward(runner::Mode),
    Access(&'a str),
    Break,
}
use Step::*;

impl Step<'_> {
    fn offered(self, row: &Value, action: &crate::Action) -> bool {
        match self {
            Self::Play(print) => row["kind"] == "play" && row["id"] == print,
            Self::Use(print) => row["kind"] == "ability" && row["id"] == print,
            Self::Run(site) => row["kind"] == "run" && row["server"] == site,
            Self::Kind(k) => row["kind"] == k,
            Self::Answer(yes) => row["answer"] == yes,
            Self::Take(true) => row["kind"] == "select",
            Self::Take(false) => row["mode"] == "decline" || row["answer"] == false,
            Self::Card(print) => row["kind"] == "select" && row["id"] == print,
            Self::Type(kind) => *action == crate::Action::Runner(runner::Choice::Type(kind)),
            Self::Reward(key) => *action == crate::Action::Runner(runner::Choice::Mode(key)),
            Self::Count(n) => *action == crate::Action::Runner(runner::Choice::Amount(n)),
            Self::Server(server) => {
                matches!(action,crate::Action::Runner(runner::Choice::Run(site)) if site==server)
                    || (row["server"] == server && row["kind"] != "run")
            }
            Self::Prevent(n) => *action == crate::Action::Prevent(n),
            Self::AccessSource(name) => row["accessSource"] == name,
            Self::ById(name) => row["id"] == name,
            Self::AbilityMode(mode) => row["abilityMode"] == mode,
            Self::Position(choice) => {
                *action
                    == match choice {
                        Some(n) => crate::Action::Runner(runner::Choice::Amount(n)),
                        None => crate::Action::Answer(false),
                    }
            }
            Self::Access(a) => row["access"] == a,
            Self::Break => row["breakCount"].as_u64().is_some_and(|n| n > 0),
        }
    }
}

#[track_caller]
fn scenario(id: &str, setup: Value, commands: &[Step<'_>]) -> Board {
    record(id, setup, commands).0
}

#[track_caller]
fn record(id: &str, setup: Value, mut commands: &[Step<'_>]) -> (Board, Vec<Occurrence>) {
    let mut events = Vec::new();
    let mut b = open(id, setup);
    // Every port must reach a choice beyond the initial play or activation.
    assert!(commands.len() > 1);
    for _ in 0..45 {
        let offers = b.offers();
        let next = commands.first().and_then(|c| {
            offers
                .iter()
                .zip(b.game.actions())
                .position(|(a, action)| c.offered(a, &action))
        });
        let index = if let Some(i) = next {
            commands = &commands[1..];
            i
        } else if b.game.winner.is_some() || b.game.phase == Phase::Action {
            assert!(commands.is_empty(), "{id} missed {commands:?}: {offers:?}");
            return (b, events);
        } else {
            offers
                .iter()
                .position(|a| a["kind"] == "continue")
                .or_else(|| {
                    offers.iter().position(|a| {
                        a["mode"] == "done" || a["mode"] == "decline" || a["answer"] == false
                    })
                })
                .unwrap_or(0)
        };
        b.choose_index(index, None);
        events.extend(
            b.game
                .activity()
                .events
                .iter()
                .map(|event| event.fact.clone()),
        );
    }
    panic!("Unresolved {id}")
}

// hardware:bling,lilypad
#[test]
fn optional_host_or_draw_on_install_changes_only_the_chosen_pile() {
    for yes in [true, false] {
        let b = scenario(
            "bling",
            json!({"hand":["bookmark"]}),
            &[Play("bookmark"), Answer(yes)],
        );
        assert_eq!(b.game.runner.deck.len(), DECK.len() - usize::from(yes));
        let b = scenario("lilypad", json!({}), &[Play("corroder"), Answer(yes)]);
        assert_eq!(b.game.runner.hand.len(), 2 + usize::from(yes));
    }
}

// hardware:comet,patchwork
#[test]
fn additional_event_or_discount_is_optional_and_charges_the_correct_amount() {
    for take in [true, false] {
        let b = scenario(
            "comet",
            json!({"hand":["sure_gamble","easy_mark"]}),
            &[Play("sure_gamble"), Take(take)],
        );
        assert_eq!(b.game.runner.clicks, 3);
        assert_eq!(b.game.runner.credits, if take { 37 } else { 34 });
        let b = scenario("patchwork", json!({}), &[Play("corroder"), Take(take)]);
        assert_eq!(b.game.runner.credits, if take { 30 } else { 28 });
    }
}

// hardware:deep_red,gamedragon_pro,monolith
#[test]
fn optional_hosting_and_installation_are_independent_of_the_play_cost() {
    for take in [true, false] {
        let b = scenario(
            "deep_red",
            json!({"hand":["knight"],"ice":["ice_wall"]}),
            &[Play("knight"), Take(take)],
        );
        assert_eq!(installed(&b, "knight").unwrap().host.is_some(), take);
        let b = scenario(
            "gamedragon_pro",
            json!({"hand":["gamedragon_pro"],"rig":["corroder"]}),
            &[Play("gamedragon_pro"), Take(take)],
        );
        assert_eq!(
            installed(&b, "gamedragon_pro").unwrap().host.is_some(),
            take
        );
        let b = scenario(
            "monolith",
            json!({"rig":[],"hand":["monolith","corroder"]}),
            &[Play("monolith"), Take(take)],
        );
        assert_eq!(installed(&b, "corroder").is_some(), take);
    }
}

// hardware:gebrselassie,buffer_drive
#[test]
fn rehosting_and_recovering_choose_the_first_legal_copy() {
    let b = scenario(
        "gebrselassie",
        json!({"rig":["gebrselassie","corroder","mimic"]}),
        &[Use("gebrselassie"), Card("corroder")],
    );
    assert_eq!(
        installed(&b, "gebrselassie").unwrap().host,
        Some(installed(&b, "corroder").unwrap().uid)
    );
    let b = scenario(
        "buffer_drive",
        json!({"heap":["easy_mark","diesel"]}),
        &[Use("buffer_drive"), Card("easy_mark")],
    );
    assert_eq!(b.game.runner.deck[0].id.name(), "easy_mark");
}

// hardware:bookmark,capstone
#[test]
fn the_first_stored_or_discarded_card_can_be_replaced_by_a_draw() {
    for take in [true, false] {
        let b = scenario("bookmark", json!({}), &[Use("bookmark"), Take(take)]);
        assert_eq!(b.game.runner.hand.len(), 3 - usize::from(take));
    }
    for (answer, hand, draw) in [
        (Card("diesel"), 2, 0),
        (Card("corroder"), 3, 1),
        (Take(false), 3, 0),
    ] {
        let b = scenario(
            "capstone",
            json!({"rig":["capstone","corroder"]}),
            &[Use("capstone"), answer],
        );
        assert_eq!(b.game.runner.hand.len(), hand);
        assert_eq!(b.game.runner.deck.len(), DECK.len() - draw);
    }
}

// hardware:cortez_chip,spy_camera
#[test]
fn selecting_a_hidden_wall_spends_the_chip_and_the_camera_reorders_only_the_top_two() {
    let b = scenario(
        "cortez_chip",
        json!({"ice":[{"id":"ice_wall","rezzed":false},{"id":"vanilla","rezzed":false}]}),
        &[Use("cortez_chip"), Take(true)],
    );
    assert!(installed(&b, "cortez_chip").is_none());
    let b = scenario(
        "spy_camera",
        json!({"rig":["spy_camera","spy_camera"]}),
        &[Use("spy_camera"), Take(true)],
    );
    let mut top = pile(&b.game.runner.deck[..2]);
    top.sort_unstable();
    assert_eq!(top, ["clone_chip", "corroder"]);
}

// hardware:prognostic_q_loop,detente
#[test]
fn accepting_an_install_or_a_random_host_changes_the_original_pile() {
    for yes in [true, false] {
        let b = scenario(
            "prognostic_q_loop",
            json!({}),
            &[Use("prognostic_q_loop"), Answer(yes)],
        );
        assert_eq!(installed(&b, "corroder").is_some(), yes);
        let b = scenario("detente", json!({}), &[Run("hq"), Answer(yes)]);
        assert_eq!(b.game.corp.hand.len(), usize::from(!yes));
    }
}

// hardware:paragon
#[test]
fn only_an_accepted_look_can_move_the_top_program() {
    for (look, bottom) in [(false, false), (true, false), (true, true)] {
        let mut steps = vec![Run("hq"), Answer(look)];
        if look {
            steps.push(Answer(bottom));
        }
        let b = scenario("paragon", json!({}), &steps);
        assert_eq!(b.game.runner.credits, 30 + i16::from(look));
        assert_eq!(b.game.runner.deck[0].id.name(), DECK[usize::from(bottom)]);
    }
}

// hardware:knobkierie,masterwork_v37,methuselah
#[test]
fn the_run_can_place_a_virus_install_hardware_or_convert_hardware_to_credits() {
    for take in [true, false] {
        let b = scenario(
            "knobkierie",
            json!({"rig":["knobkierie","imp"]}),
            &[Run("hq"), Take(take)],
        );
        assert_eq!(installed(&b, "imp").unwrap().virus, i16::from(take));
        let b = scenario(
            "masterwork_v37",
            json!({"hand":["clone_chip"]}),
            &[Run("hq"), Take(take)],
        );
        assert_eq!(installed(&b, "clone_chip").is_some(), take);
        let b = scenario(
            "methuselah",
            json!({"hand":["clone_chip"]}),
            &[Run("hq"), Take(take)],
        );
        assert_eq!(
            installed(&b, "methuselah").unwrap().credits,
            if take { 2 } else { 0 }
        );
    }
}

// hardware:mu_safecracker,rotary
#[test]
fn an_extra_access_can_charge_stealth_or_a_tag() {
    for yes in [true, false] {
        let b = scenario(
            "mu_safecracker",
            json!({"rig":["mu_safecracker",{"id":"ghost_runner","counters":{"credit":2}}],"hq":&CORP[..2]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(
            installed(&b, "ghost_runner").unwrap().credits,
            2 - i16::from(yes)
        );
        let b = scenario(
            "rotary",
            json!({"hq":&CORP[..2]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(b.game.runner.tags, u16::from(yes));
    }
}

// hardware:reboot_furnace,mirror
#[test]
fn trashing_an_installed_chip_and_refilling_a_cloak_are_optional_targets() {
    for yes in [true, false] {
        let b = scenario(
            "reboot_furnace",
            json!({"rig":["reboot_furnace","clone_chip"],"hq":&CORP[..2]}),
            &[Run("hq"), Take(yes)],
        );
        assert_eq!(installed(&b, "clone_chip").is_some(), !yes);
        let b = scenario(
            "mirror",
            json!({"rig":["mirror",{"id":"cloak","counters":{"credit":0}}]}),
            &[Run("rd"), Take(yes)],
        );
        assert_eq!(installed(&b, "cloak").unwrap().credits, i16::from(yes));
    }
}

// hardware:reboot_refragmenter,minds_eye,maya
#[test]
fn setting_aside_bottoming_and_gaining_power_on_rd_are_independent_choices() {
    for yes in [true, false] {
        let b = scenario(
            "reboot_refragmenter",
            json!({"rig":[{"id":"reboot_refragmenter","counters":{"power":3}}]}),
            &[Run("rd"), Answer(yes)],
        );
        assert_eq!(b.game.corp.deck[0].id.name(), CORP[usize::from(yes)]);
        let b = scenario("minds_eye", json!({}), &[Run("rd"), Answer(yes)]);
        assert_eq!(installed(&b, "minds_eye").unwrap().power, i16::from(yes));
        let b = scenario("maya", json!({}), &[Run("rd"), Answer(yes)]);
        assert_eq!(b.game.runner.tags, u16::from(yes));
        assert_eq!(b.game.corp.deck[0].id.name(), CORP[usize::from(yes)]);
    }
}

// hardware:top_hat
#[test]
fn a_position_replaces_both_accesses_and_declining_preserves_them() {
    for yes in [true, false] {
        let b = scenario(
            "top_hat",
            json!({"rig":["top_hat","r_d_interface"],"rd":["hostile_takeover","project_atlas"]}),
            &[Run("rd"), Position(yes.then_some(1))],
        );
        assert_eq!(b.game.runner.points, if yes { 1 } else { 3 });
        assert_eq!(b.game.corp.deck.len(), usize::from(yes));
    }
}

// hardware:hijacked_router,record_reconstructor
#[test]
fn archives_can_fund_a_trash_cost_or_put_one_piece_of_ice_on_rd() {
    for yes in [true, false] {
        let b = scenario(
            "hijacked_router",
            json!({}),
            &[Run("archives"), Answer(yes)],
        );
        assert_eq!(installed(&b, "hijacked_router").is_some(), !yes);
        let b = scenario(
            "record_reconstructor",
            json!({"archives":["enigma"]}),
            &[Run("archives"), Take(yes)],
        );
        assert_eq!(
            b.game.corp.deck[0].id.name(),
            if yes { "enigma" } else { CORP[0] }
        );
    }
}

// hardware:turntable,pantograph,hermes
#[test]
fn agenda_access_can_open_an_exchange_a_grip_install_and_a_return() {
    for yes in [true, false] {
        let b = scenario(
            "turntable",
            json!({"hq":["hostile_takeover"],"scored":["project_atlas"]}),
            &[Run("hq"), Take(yes)],
        );
        assert_eq!(
            b.game.runner.scored[0].id.name(),
            if yes {
                "project_atlas"
            } else {
                "hostile_takeover"
            }
        );
        let b = scenario(
            "pantograph",
            json!({"hq":["hostile_takeover"]}),
            &[Run("hq"), Take(yes)],
        );
        assert_eq!(installed(&b, "corroder").is_some(), yes);
    }
    let b = scenario(
        "hermes",
        json!({"hq":["hostile_takeover"],"root":["pad_campaign","crisium_grid"]}),
        &[Run("hq"), Take(true)],
    );
    assert_eq!(b.game.corp.hand.len(), 1);
}

// hardware:mache,friday_chip
#[test]
fn paying_the_trash_price_can_earn_power_or_a_virus() {
    for yes in [true, false] {
        for print in ["mache", "friday_chip"] {
            let b = scenario(
                print,
                json!({"hq":["pad_campaign"]}),
                &[Run("hq"), Access("trash"), Answer(yes)],
            );
            let p = installed(&b, print).unwrap();
            if print == "mache" {
                assert_eq!(p.power, if yes { 4 } else { 0 });
            } else {
                assert_eq!(p.virus, i16::from(yes));
            }
        }
    }
}

// hardware:qianju_pt,supercorridor,jeitinho
#[test]
fn spending_clicks_gaining_credits_and_scoring_each_have_a_decline() {
    for yes in [true, false] {
        let steps = [Kind("credit"), Kind("end-turn"), Answer(yes)];
        let b = scenario("qianju_pt", json!({"preceding":true,"clicks":1}), &steps);
        assert_eq!(b.game.runner.clicks, if yes { 3 } else { 4 });
        let b = scenario(
            "supercorridor",
            json!({"clicks":1,"runnerCredits":29}),
            &steps,
        );
        assert_eq!(b.game.runner.credits, if yes { 32 } else { 30 });
        let b = scenario(
            "jeitinho",
            json!({"clicks":1,"flags":{"success:hq":1,"success:archives":1,"success:rd":1}}),
            &steps,
        );
        assert_eq!(b.game.runner.scored.len(), usize::from(yes));
    }
}

// hardware:acacia,amanuensis
#[test]
fn purging_or_removing_a_tag_can_fund_a_response() {
    for yes in [true, false] {
        let b = scenario(
            "acacia",
            json!({"preceding":true,"rig":["acacia",{"id":"imp","counters":{"virus":3}}]}),
            &[Kind("purge"), Answer(yes)],
        );
        assert_eq!(installed(&b, "imp").unwrap().virus, 0);
        assert_eq!(b.game.runner.credits, if yes { 33 } else { 30 });
        let b = scenario(
            "amanuensis",
            json!({"tags":1,"rig":[{"id":"amanuensis","counters":{"power":3}}]}),
            &[Kind("remove-tag"), Answer(yes)],
        );
        assert_eq!(b.game.runner.hand.len(), if yes { 5 } else { 3 });
    }
}

// hardware:lemuria_codecracker,reboot_lemuria_codecracker
#[test]
fn exposure_has_the_correct_price_on_both_prints() {
    for (name, credits) in [
        ("lemuria_codecracker", 29),
        ("reboot_lemuria_codecracker", 30),
    ] {
        let b = scenario(
            name,
            json!({"flags":{"success:hq":1},"ice":[{"id":"ice_wall","rezzed":false},{"id":"tithe","rezzed":false}]}),
            &[Use(name), Take(true)],
        );
        assert_eq!(b.game.runner.credits, credits);
    }
}

// hardware:sifr,devil_charm,polyhistor,lucky_charm,security_nexus,airbladex_jsrf_ed
#[test]
fn encounter_reactions_choose_whether_to_pay_their_printed_cost() {
    for yes in [true, false] {
        let b = scenario(
            "sifr",
            json!({"ice":["ice_wall"]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(runner::hand_size(&b.game), if yes { 4 } else { 5 });
        let b = scenario(
            "devil_charm",
            json!({"ice":["ice_wall"]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(installed(&b, "devil_charm").is_some(), !yes);
        let b = scenario(
            "polyhistor",
            json!({"ice":["pop_up_window"]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(b.game.runner.hand.len(), 3 + usize::from(yes));
        let b = scenario(
            "lucky_charm",
            json!({"flags":{"success:hq":1},"ice":["ice_wall"]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(installed(&b, "lucky_charm").is_some(), !yes);
        let b = scenario(
            "security_nexus",
            json!({"ice":["ice_wall"]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(b.game.runner.tags, u16::from(yes));
        let b = scenario(
            "airbladex_jsrf_ed",
            json!({"rig":[{"id":"airbladex_jsrf_ed","counters":{"power":3}}],"ice":["tollbooth"]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(b.game.runner.credits, if yes { 30 } else { 27 });
    }
}

// hardware:hippo,e3_feedback_implants
#[test]
fn after_breaking_the_first_row_an_optional_cost_changes_the_run() {
    for yes in [true, false] {
        let b = scenario(
            "hippo",
            json!({"rig":["hippo","corroder"],"ice":["ice_wall"]}),
            &[Run("hq"), Break, Answer(yes)],
        );
        assert_eq!(b.game.corp.discard.len(), usize::from(yes));
        let b = scenario(
            "e3_feedback_implants",
            json!({"rig":["e3_feedback_implants","corroder"],"ice":["spiderweb"]}),
            &[Run("hq"), Break, Answer(yes)],
        );
        assert_eq!(b.game.runner.credits, if yes { 28 } else { 29 });
    }
}

// hardware:madani,rubicon_switch,unregistered_s_w_35,boomerang
#[test]
fn hosting_derezzing_trashing_and_marking_use_an_explicit_target() {
    for yes in [true, false] {
        let b = scenario(
            "madani",
            json!({"hand":["corroder","mimic","diesel"]}),
            &[Use("madani"), Take(yes)],
        );
        assert_eq!(b.game.runner.hand.len(), if yes { 2 } else { 3 });
    }
    let b = scenario(
        "rubicon_switch",
        json!({"ice":["ice_wall","vanilla"],"rezzedThisTurn":true}),
        &[Use("rubicon_switch"), Take(true)],
    );
    assert_eq!(
        b.game
            .server("hq")
            .unwrap()
            .ice
            .iter()
            .filter(|p| p.rezzed)
            .count(),
        1
    );
    let b = scenario(
        "unregistered_s_w_35",
        json!({"flags":{"success:hq":1},"root":[{"id":"jackson_howard","rezzed":true},{"id":"ash_2x3zb9cy","rezzed":true}]}),
        &[Use("unregistered_s_w_35"), Take(true)],
    );
    assert_eq!(b.game.corp.discard.len(), 1);
    let b = scenario(
        "boomerang",
        json!({"rig":[],"ice":["ice_wall","vanilla"],"hand":["boomerang"]}),
        &[Play("boomerang"), Take(true)],
    );
    assert!(installed(&b, "boomerang").is_some());
}
