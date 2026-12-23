//! Server-owned scenario inventory. Mirrors story/setup.ts. A per-lesson
//! setup replaces the default in full. Clients never submit this data.
use super::{Deck, Game, ManualMatch, Value};
use serde_json::json;
use trace7_rules::{mission::Mission, setup::Setup};

impl ManualMatch {
    pub fn offer_trial(&mut self, match_id: &str) {
        if let Some(raid) = &mut self.game.heist {
            raid.offer_trial(match_id);
        }
    }

    pub fn from_heist(
        seed: &str,
        attempt: trace7_heist::Attempt,
        deal: trace7_heist::setup::Deal,
    ) -> Result<Self, String> {
        Ok(Self::opened(Game::from_heist(seed, attempt, deal)?))
    }

    pub fn from_mission(
        seed: &str,
        bytes: &[u8],
        mission: &str,
        setup: Option<&Value>,
    ) -> Result<Self, String> {
        let decks = Self::parse_pair(bytes)?;
        let setup = match setup {
            Some(value) => value.clone(),
            None => preset(mission, &decks)?,
        };
        let setup: Setup = serde_json::from_value(setup)
            .map_err(|e| format!("Invalid scenario placement: {e}"))?;
        let game = Game::recorded_deal(seed, decks, Some((Mission::new(mission)?, setup)))?;
        Ok(Self::opened(game))
    }
}

fn preset(mission: &str, [corp, runner]: &[Deck; 2]) -> Result<Value, &'static str> {
    let has = |deck: &Deck, name: &str| deck.copies.iter().any(|id| id.name() == name);
    let tool = if has(runner, "conduit") {
        "conduit"
    } else {
        "docklands_pass"
    };
    let hand = |cards: &[&str]| json!({"hand":cards});
    let ice = |server: &str, print: &str| json!({"id":server,"ice":[print]});
    let publicity = hand(&["sure_gamble", tool, "marjanah"]);
    Ok(match mission {
        "theft" => json!({}),
        "receipt" => {
            json!({"runner":hand(&["sure_gamble","cleaver","unity"]),"servers":[ice("archives","palisade")]})
        }
        "terms" => {
            json!({"runner":hand(&["sure_gamble","unity","conduit"]),"servers":[ice("rd","whitespace")]})
        }
        "license" => {
            json!({"runner":publicity,"corp":hand(&["tomorrows_headline"]),"servers":[ice("hq","ping")]})
        }
        "line" => {
            json!({"corp":hand(&["offworld_office","hedge_fund","whitespace"]),"servers":[ice("remote1","palisade")]})
        }
        "vault" => {
            json!({"corp":hand(&["hedge_fund","palisade","pharos"]),"servers":[ice("hq","whitespace")],
            "runner":hand(&["sure_gamble","docklands_pass","tailgate"])})
        }
        "clinic" => {
            json!({"corp":hand(&["hedge_fund","karuna","urtica_cipher"]),"servers":[ice("rd","bran_1_0")],
            "runner":hand(&["sure_gamble","conduit","devadatta_drone"])})
        }
        "photo" => {
            json!({"corp":{"discard":["hansei_review","seamless_launch"]},"servers":[ice("archives","palisade")],
            "runner":hand(&["sure_gamble","marrow","chastushka"])})
        }
        "fraud" => json!({"corp":hand(&["hedge_fund","public_trail","tomorrows_headline"]),
            "servers":[ice("hq","ping"),ice("rd","ping")],"runner":publicity}),
        "envelopes" => {
            let (roots, walls): ([&str; 3], &[&str]) = if has(corp, "cerebral_overwriter") {
                (
                    ["urtica_cipher", "nico_campaign", "salvo_testing"],
                    &["hakarl_1_0", "palisade"],
                )
            } else {
                (
                    [
                        "federal_fundraising",
                        "working_prototype",
                        "balanced_coverage",
                    ],
                    &["ping"],
                )
            };
            let sites: Vec<_> = roots
                .iter()
                .enumerate()
                .map(|(i, root)| {
                    json!({"id":format!("remote{}",i+1),
                "root":[root],"ice":walls.get(i).as_slice()})
                })
                .collect();
            json!({"runner":hand(&["sure_gamble","pinhole_threading","bravado"]),"servers":sites,"shuffleRoots":true})
        }
        "ballots" => {
            json!({"corp":hand(&["hedge_fund","sericulture_expansion","project_yagi_uda"]),
            "servers":[ice("remote1","palisade"),ice("remote2","diviner")],"runner":hand(&["sure_gamble","chastushka","marrow"])})
        }
        "renew" => json!({"runner":hand(&["sure_gamble",tool,"mutual_favor"]),
            "servers":[ice("hq","palisade"),ice("rd","whitespace"),ice("archives",if has(corp,"ping"){"ping"}else{"diviner"})]}),
        "seal" => {
            let servers = if has(corp, "bran_1_0") {
                json!([{"id":"archives","ice":["palisade","whitespace"]},ice("remote1","whitespace")])
            } else {
                json!([ice("archives","palisade"),{"id":"remote1","ice":["whitespace","palisade"]}])
            };
            json!({"corp":hand(&["hedge_fund","offworld_office","seamless_launch"]),"servers":servers,
                "runner":hand(&["sure_gamble",tool])})
        }
        _ => return Err("Unknown mission"),
    })
}
