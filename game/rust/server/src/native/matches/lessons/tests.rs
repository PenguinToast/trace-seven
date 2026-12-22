use super::*;
#[test]
fn walkthroughs() {
    let mut passed = Vec::new();
    for script in LESSONS.iter() {
        let side = if script.side == Side::Corp {
            trace7_command::Side::Corp
        } else {
            trace7_command::Side::Runner
        };
        let result = (|| -> Result<()> {
            let input = json!({"runId":"lessons","side":side,"lesson":script.key});
            let deal = select(&input, side)?;
            assert!(select(&input, side.other()).is_err());
            let mut decks = [deal.player, deal.opponent];
            if side == trace7_command::Side::Runner {
                decks.swap(0, 1);
            }
            let game = script.game(&serde_json::to_vec(&decks).unwrap())?;
            script.verify(game)
        })();
        match result {
            Ok(()) => passed.push(script.key.as_str()),
            Err(error) => eprintln!("{} {error}", script.key),
        }
    }
    assert_eq!(passed.len(), 9, "verified {passed:?}");
}
