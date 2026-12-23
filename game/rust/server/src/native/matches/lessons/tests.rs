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
            let pair = trace7_live::manual::Pair::new(
                deal.player.registration,
                deal.opponent.registration,
            )?;
            let game = script.game(pair)?;
            script.verify(game)
        })();
        match result {
            Ok(()) => passed.push(script.key.as_str()),
            Err(error) => eprintln!("{} {error}", script.key),
        }
    }
    assert_eq!(passed.len(), 9, "verified {passed:?}");
}

#[test]
fn a_filtered_offer_cannot_shift_a_cue_to_the_next_signed_action() {
    let side = trace7_command::Side::Corp;
    let deal = select(
        &json!({"runId":"lessons","side":side,"lesson":"corpIntro"}),
        side,
    )
    .unwrap();
    let pair = trace7_live::manual::Pair::new(deal.player.registration, deal.opponent.registration)
        .unwrap();
    let game = find("corpIntro").unwrap().game(pair).unwrap();
    let v = game.observation(Side::Corp).unwrap();
    let make = |title: &str, kind: &str| {
        serde_json::from_value::<Step>(
            json!({"actor":"learner","title":title,"text":"cue","pick":{"kind":kind}}),
        )
        .unwrap()
    };
    let steps = [make("Redraw", "mulligan")];
    let second = steps[0].target(&v).unwrap();
    assert!(second > 0);
    let visible = [(second, "signed redraw".to_string())];
    let cue = steps[0]
        .instruction(&v, visible.clone().into_iter(), &steps, 0)
        .unwrap();
    assert_eq!(cue["key"], "signed redraw");
    let hidden = [make("Keep", "keep")];
    assert!(
        hidden[0]
            .instruction(&v, visible.into_iter(), &hidden, 0)
            .is_none()
    );
    let contract = |step: &Step| serde_json::to_vec(&step.contract()).unwrap();
    assert_eq!(
        contract(&steps[0]),
        contract(&make("Change hand", "mulligan"))
    );
    assert_ne!(contract(&steps[0]), contract(&hidden[0]));
}
