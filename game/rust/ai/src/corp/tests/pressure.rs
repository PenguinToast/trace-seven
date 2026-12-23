use super::office::*;

#[test]
fn the_last_listed_copy_of_hq_multiaccess_closes_a_staging_window() {
    let mut t = Office::listed(&[("sure_gamble", 11)]);
    t.game.corp.credits = 12;
    t.game.runner.credits = 3;
    let ice = t.put("bran_1_0", "new");
    let room = t.site(ice);
    let agenda = t.add("send_a_message");
    t.add("offworld_office");
    for _ in 0..3 {
        t.add("hedge_fund");
        t.add("sure_gamble");
    }
    let commits = |t: &Office| {
        let play = t.pick();
        play.card == t.handle(agenda) && play.server.as_deref() == Some(room.as_str())
    };
    assert!(!commits(&t));
    t.opponent = pool(&[("sure_gamble", 8), ("tailgate", 3)]);
    assert!(commits(&t));
    t.game.runner.deck.drain(..3);
    for _ in 0..3 {
        let mut copy = t.copy("tailgate");
        copy.faceup = true;
        t.game.runner.discard.push(copy);
    }
    assert!(!commits(&t));
}
