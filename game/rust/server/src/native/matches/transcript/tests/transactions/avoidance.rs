use super::*;

// tests/engine/resourceChanges.test.ts:122. Save through the optional
// payment so the receipt cannot rely on inspecting a now-closed prompt.
#[test]
fn damage_buyout_only_reports_the_compound_price_on_acceptance() {
    for accept in [true, false] {
        let mut t = Table::position(json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":3,
            "corp":{"identity":"thule_subsea_safety_below","credits":8,
                "deck":["offworld_office","hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                "deck":["diesel"],"hand":["sure_gamble","diesel"]},
            "servers":[],"rig":[]
        }));
        t.step(Action::Run("rd".into()));
        t.step(Action::Encounter(RunChoice::Steal));
        let title = t.game.trusted_game().corp.identity.id.card().title.clone();
        t.step(Action::Answer(accept));
        let runner = &t.game.trusted_game().runner;
        assert_eq!(
            (runner.clicks, runner.credits, runner.core),
            if accept { (1, 3, 0) } else { (2, 5, 1) }
        );
        for seat in ["corp", "runner", "public", "omni"] {
            let logs = t.lines(seat);
            let payments = logs
                .iter()
                .filter(|s| s.starts_with("runner spends") || s.starts_with("runner pays"))
                .collect::<Vec<_>>();
            let line =
                format!("runner spends 1 click and 2 credits to avoid 1 core damage · {title}");
            assert_eq!(
                payments,
                accept.then_some(&line).into_iter().collect::<Vec<_>>(),
                "{seat} {logs:?}"
            );
            assert_eq!(
                logs.iter()
                    .any(|s| s.starts_with("Runner suffers 1 core damage")),
                !accept,
                "{seat} {logs:?}"
            );
        }
    }
}
