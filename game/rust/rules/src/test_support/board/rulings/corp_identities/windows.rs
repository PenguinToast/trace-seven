use super::search::destination;
use super::*;
const MAGDALENE: &str = "magdalene_keino_chemutai_cryptarchitect";
const LEO: &str = "leo_construction_labor_solutions";
const POETRI: &str = "poetri_luxury_brands_all_the_rage";
const BANGUN: &str = "bangun_when_disaster_strikes";
const SEBASTIAO: &str = "sebastiao_souza_pessoa_activist_organizer";

fn until_end(b: &mut Board) {
    roots::start(b);
    turn(b, Runner);
    for _ in 0..4 {
        exact(b, Action::Credit);
    }
}

#[test]
fn negative_hand_size_flatlines_before_a_discard_install_can_help() {
    ruling!(
        [1147],
        "negative hand size flatlines before Magdalene can install Memory Diamond"
    );
    let mut b = table();
    identity(&mut b, MAGDALENE);
    let diamond = hand(&mut b, "t400_memory_diamond");
    until_end(&mut b);
    b.game.runner.core = 6;
    exact(&mut b, Action::EndTurn);
    assert_eq!(b.game.winner, Some(Corp));
    assert_eq!(b.game.reason.as_deref(), Some("flatline"));
    assert!(has(&b.game.runner.hand, diamond));
}

#[test]
fn magdalene_draws_and_can_spend_the_new_hardware_before_the_turn_ends() {
    ruling!(
        [1148, 1149],
        "Magdalene can draw with LilyPAD and spend Coalescence before the turn ends"
    );
    let mut b = table();
    identity(&mut b, MAGDALENE);
    let lily = install(&mut b, "lilypad", "");
    let target = hand(&mut b, "coalescence");
    until_end(&mut b);
    exact(&mut b, Action::EndTurn);
    choose(&mut b, target);
    choose(&mut b, target);
    assert_eq!(b.game.prompt.as_ref().unwrap().source, lily);
    assert_eq!(piece(&b, target).power, 2);
    b.hold(Runner, "end-window");
    boolean(&mut b, true);
    let before = b.game.runner.credits;
    roots::activate(&mut b, target);
    assert_eq!(b.game.runner.credits, before + 2);
    turn(&mut b, Corp);
    assert_eq!(b.game.runner.hand.len(), 6);
}

#[test]
fn a_blank_root_still_supplies_a_bioroid_to_pay_the_identity() {
    ruling!(
        [1157],
        "blanking the attacked root leaves its bioroid subtype available to LEO"
    );
    let mut b = setup(Runner);
    let source = identity(&mut b, LEO);
    let bot = live(&mut b, "mercia_b4ll4rd", "new");
    let server = site(&b, bot);
    install(&mut b, "palisade", &server);
    run::start(
        &mut b.game,
        &server,
        None,
        trace7_cards::Run {
            suppress_root: true,
            ..trace7_cards::Run::ANY
        },
    )
    .unwrap();
    b.game.settle().unwrap();
    assert!(b.game.suppressed(bot));
    resolve(&mut b, |b, a| {
        b.game
            .actions()
            .iter()
            .position(|x| matches!(x,Action::Ability{uid,..} if *uid==source))
            .or_else(|| card(b, a, bot))
    });
    assert!(has(&b.game.corp.discard, bot));
    assert!(b.game.successful.is_empty() && b.game.run.is_none());
}

#[test]
fn the_maintenance_redirect_is_after_the_last_identity_window() {
    ruling!(
        [1158],
        "Maintenance Access changes server after LEO’s last opportunity"
    );
    let mut b = setup(Runner);
    let source = identity(&mut b, LEO);
    live(&mut b, "mercia_b4ll4rd", "hq");
    b.game.runner.clicks = 2;
    play(&mut b, "maintenance_access");
    resolve(&mut b, |b, _| {
        assert!(
            !b.game
                .actions()
                .iter()
                .any(|x| matches!(x,Action::Ability{uid,..} if *uid==source))
        );
        None
    });
    assert!(b.game.successful.servers().iter().any(|s| s == "hq"));
}

#[test]
fn the_runner_decides_whether_to_access_the_new_remote_upgrade() {
    ruling!(
        [1160],
        "Poétrï cannot force access to a Byte installed during a breach"
    );
    for include in [true, false] {
        let mut b = setup(Runner);
        let prize = install(&mut b, "greenmail", "new");
        let upgrade = hand(&mut b, "byte");
        let server = site(&b, prize);
        identity(&mut b, POETRI);
        install(&mut b, "palisade", &server);
        let mut asked = false;
        start_run(&mut b, &server);
        resolve(&mut b, |b, a| {
            if installed(b, upgrade)
                && b.game.side == Runner
                && b.game.actions().contains(&Action::Answer(true))
            {
                asked = true;
                let v = frame(b, Runner);
                assert!(v.get("focus").is_none());
                return b
                    .game
                    .actions()
                    .iter()
                    .position(|x| *x == Action::Answer(include));
            }
            a.iter()
                .position(|x| x["access"] == "steal")
                .or_else(|| card(b, a, upgrade))
                .or_else(|| destination(b, &server))
        });
        assert!(asked);
        assert_eq!(b.accesses.len(), 1 + usize::from(include));
    }
}

#[test]
fn earned_power_can_be_spent_in_the_same_turn_start() {
    ruling!(
        [1170, 1171],
        "Âu Cơ can spend power earned during turn-start and publishes the R&D index only"
    );
    let mut b = setup(Corp);
    let who = identity(&mut b, "au_co_the_gold_standard_in_clones");
    let first = live(&mut b, "reaper_function", "new");
    let second = live(&mut b, "cohort_guidance_program", "new");
    let hq = b.game.corp.hand[0].uid;
    let target = b.game.corp.deck[2].uid;
    corp_assets::turn_start(&mut b);
    resolve(&mut b, |b, a| {
        [first, second, hq, target]
            .into_iter()
            .find_map(|u| card(b, a, u))
            .or_else(|| accept(b))
    });
    assert_eq!(piece(&b, who).power, 0);
    assert!(has(&b.game.corp.discard, target));
}

#[test]
fn phoenix_needs_a_resolved_subroutine_and_empties_hq_before_the_breach() {
    ruling!(
        [1186, 1187, 1188],
        "Phoenix triggers before breach and only on success with a resolved subroutine"
    );
    let mut b = setup(Runner);
    identity(&mut b, "ryo_phoenix_ono_out_of_the_ashes");
    start_run(&mut b, "archives");
    resolve(&mut b, |_, _| None);
    live(&mut b, "palisade", "rd");
    start_run(&mut b, "rd");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.hand.len(), 5);
    live(&mut b, "tithe", "hq");
    let target = b.game.corp.hand[1].uid;
    start_run(&mut b, "hq");
    resolve(&mut b, |b, a| {
        if b.game.side == Corp
            && let Some(index) = card(b, a, target)
        {
            assert_eq!(b.game.run.as_ref().unwrap().phase, run::Window::Success);
            return Some(index);
        }
        if b.game.accessed_card().is_some() {
            assert_eq!(b.game.corp.hand.len(), 4);
        }
        None
    });
    assert!(has(&b.game.corp.discard, target));
    assert_eq!(b.game.runner.credits, 6);
}

#[test]
fn topan_and_masterwork_are_offered_in_either_order() {
    ruling!(
        [1189],
        "Topan and Masterwork offer both orders upon completing an install"
    );
    let mut b = setup(Runner);
    let first = install(&mut b, "masterwork_v37", "");
    let id = identity(&mut b, "topan_ormas_leader");
    b.game.serial += 1;
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    turn(&mut b, Runner);
    let target = hand(&mut b, "t400_memory_diamond");
    b.game.runner.clicks = 2;
    roots::activate(&mut b, id);
    let mut seen = false;
    resolve(&mut b, |b, a| {
        if let Some(i) = card(b, a, first) {
            assert!(card(b, a, id).is_some());
            seen = true;
            return Some(i);
        }
        card(b, a, target)
    });
    assert!(seen);
}

#[test]
fn hermes_can_only_choose_the_facedown_card_after_mitosis() {
    ruling!(
        [1211, 1212],
        "BANGUN can turn a Mitosis install faceup and Hermes cannot choose it"
    );
    let mut b = setup(Corp);
    identity(&mut b, BANGUN);
    let target = hand(&mut b, "greenmail");
    install(&mut b, "hermes", "");
    play(&mut b, "mitosis");
    resolve(&mut b, |b, a| card(b, a, target).or_else(|| accept(b)));
    assert!(piece(&b, target).faceup);
    let other = install(&mut b, "nico_campaign", "new");
    runner::notify(&mut b.game, crate::Event::Scored).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| {
        assert!(card(b, a, target).is_none());
        card(b, a, other)
    });
    assert!(has(&b.game.corp.hand, other) && installed(&b, target));
}

fn public_agenda() -> (Board, Uid) {
    let mut b = setup(Runner);
    identity(&mut b, BANGUN);
    let target = install(&mut b, "greenmail", "new");
    boolean(&mut b, true);
    assert!(piece(&b, target).faceup);
    (b, target)
}

#[test]
fn the_tag_install_follows_the_full_faceup_agenda_hit() {
    ruling!(
        [1213],
        "Sebastião gets the tag window only after BANGUN damage"
    );
    let (mut b, target) = public_agenda();
    identity(&mut b, SEBASTIAO);
    let contacts = [(); 3].map(|_| hand(&mut b, "avgustina_ivanovskaya"));
    let server = site(&b, target);
    start_run(&mut b, &server);
    let mut seen = false;
    resolve(&mut b, |b, a| {
        if contacts.iter().any(|&u| card(b, a, u).is_some()) {
            seen = true;
            assert_eq!(b.game.runner.discard.len(), 2);
            assert_eq!(b.game.runner.tags, 1);
        }
        a.iter().position(|x| x["access"] == "steal")
    });
    assert!(seen);
}

#[test]
fn whistleblower_steals_before_the_faceup_access_punishment() {
    ruling!(
        [1214],
        "Whistleblower steals the named agenda before BANGUN can punish its access"
    );
    let (mut b, target) = public_agenda();
    install(&mut b, "whistleblower", "");
    let server = site(&b, target);
    start_run(&mut b, &server);
    resolve(&mut b, |b, a| {
        b.game
            .actions()
            .iter()
            .position(|x| *x == Action::Name(id("greenmail").unwrap()))
            .or_else(|| a.iter().position(|x| x["id"] == "greenmail"))
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.runner.scored, target));
    assert_eq!((b.game.runner.tags, b.game.runner.hand.len()), (0, 5));
}

#[test]
fn zwicky_draws_before_mindscaping_can_return_the_third_card() {
    ruling!(
        [1215],
        "Zwicky draws after the first Mindscaping instruction and before the return"
    );
    let mut b = setup(Corp);
    let id = identity(&mut b, "the_zwicky_group_invisible_hands");
    let target = b.game.corp.deck[2].uid;
    let mut seen = false;
    play(&mut b, "mindscaping");
    resolve(&mut b, |b, a| {
        if b.game.prompt.is_some_and(|p| p.source == id) {
            assert_eq!(b.game.corp.hand.len(), 7);
            seen = true;
        }
        if let Some(i) = card(b, a, target) {
            assert!(seen);
            return Some(i);
        }
        Some(0)
    });
    assert_eq!(b.game.corp.deck[0].uid, target);
    assert_eq!(b.game.corp.hand.len(), 7);
}

#[test]
fn hospitality_draws_both_cards_before_the_once_per_turn_credit_reaction() {
    let mut b = setup(Corp);
    let id = identity(&mut b, "the_zwicky_group_invisible_hands");
    let target = roots::archived(&mut b, "greenmail");
    roots::archived(&mut b, "hedge_fund");
    let third = b.game.corp.deck[2].uid;
    play(&mut b, "corporate_hospitality");
    assert_eq!(b.game.prompt.unwrap().source, id);
    assert_eq!(b.game.corp.hand.len(), 7);
    assert_eq!(b.game.corp.deck[0].uid, third);
    let credits = b.game.corp.credits;
    b = b.reopen();
    resolve(&mut b, |b, a| card(b, a, target).or_else(|| accept(b)));
    assert_eq!(b.game.corp.credits, credits);
    assert_eq!(b.game.corp.hand.len(), 9);
    assert!(has(&b.game.corp.hand, third));
    assert!(has(&b.game.corp.hand, target));
}
