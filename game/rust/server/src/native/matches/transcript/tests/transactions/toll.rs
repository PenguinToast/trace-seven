use super::*;

#[test]
fn hq_tax_names_both_sources_and_ignores_unrelated_tolls() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"earth_station_sea_headquarters","credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":6,"deck":["diesel"]},
        "servers":[
            {"id":"hq","root":[{"id":"reduced_service","rezzed":true,"counters":{"power":1}}]},
            {"id":"rd","root":[{"id":"cold_site_server","rezzed":true,"counters":{"power":1}}]}
        ]
    }));
    let g = t.game.trusted_game();
    let station = g.handle(&g.corp.identity);
    let service = g.handle(&g.server("hq").unwrap().root[0]);
    t.step(Action::Run("hq".into()));
    assert_eq!(t.game.trusted_game().runner.credits, 3);
    for seat in ["corp", "runner", "public", "omni"] {
        let v = perspective::project(t.last(), seat).unwrap();
        let resources = v["resources"].as_array().unwrap();
        assert_eq!(resources.len(), 1);
        let charge = &resources[0];
        assert_eq!(charge["side"], "runner");
        assert_eq!(charge["kind"], "credits");
        assert_eq!(charge["reason"], "paid");
        assert_eq!(charge["amount"], -3);
        assert_eq!(
            charge["source"],
            "Earth Station: SEA Headquarters + Reduced Service"
        );
        assert_eq!(
            charge["sourceMessage"],
            json!({"key":"@join","args":{
                "0":{"key":"@card","args":{"0":"Earth Station: SEA Headquarters"}},
                "1":{"key":"@card","args":{"0":"Reduced Service"}},"separator":" + "
            }})
        );
        assert!(charge.get("sourceId").is_none());
        let log = v["log"].as_array().unwrap();
        let caption =
            "runner pays 3 credits to run · Earth Station: SEA Headquarters · Reduced Service";
        let line = log.iter().position(|line| line == caption).unwrap();
        assert_eq!(
            charge["owner"],
            v["logCount"].as_u64().unwrap() - log.len() as u64 + line as u64 + 1
        );
        assert_eq!(charge["cause"]["kind"], "event");
        let event = v["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["eventId"] == charge["cause"]["event"])
            .unwrap();
        assert_eq!(event["at"], charge["owner"]);
        assert_eq!(event.get("action"), charge.get("action"));
        assert_eq!(
            event["cause"],
            json!({"kind":"sources","sources":[
                {"kind":"card","id":"earth_station_sea_headquarters","uid":station},
                {"kind":"card","id":"reduced_service","uid":service}
            ]})
        );
    }
}
