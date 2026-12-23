//! Server-owned scenario inventory. Mirrors story/setup.ts. A per-lesson
//! setup replaces the default in full. Clients never submit this data.
use super::Pair;
use super::{Deck, Game, ManualMatch, Value};
use serde::Deserialize;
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
        Self::mission(seed, Pair::parse(bytes)?, mission, setup)
    }

    pub fn mission(
        seed: &str,
        pair: Pair,
        mission: &str,
        setup: Option<&Value>,
    ) -> Result<Self, String> {
        let setup = match setup {
            Some(value) => {
                Setup::deserialize(value).map_err(|e| format!("Invalid scenario placement: {e}"))?
            }
            None => preset(mission, &pair.0)?,
        };
        Ok(Self::opened(Game::recorded_deal(
            seed,
            pair.0,
            Some((Mission::new(mission)?, setup)),
        )?))
    }
}

fn preset(mission: &str, [corp, runner]: &[Deck; 2]) -> Result<Setup, String> {
    use trace7_rules::{id, setup::Site};
    fn prints(cards: &[&str]) -> Result<Vec<trace7_rules::PrintId>, String> {
        cards.iter().map(|&name| id(name)).collect()
    }
    fn site(server: &str, ice: &[&str]) -> Result<Site, String> {
        Ok(Site {
            id: server.to_owned(),
            ice: prints(ice)?,
            ..Site::default()
        })
    }
    let has = |deck: &Deck, name: &str| deck.copies.iter().any(|id| id.name() == name);
    let tool = if has(runner, "conduit") {
        "conduit"
    } else {
        "docklands_pass"
    };
    let mut setup = Setup::default();
    let publicity = ["sure_gamble", tool, "marjanah"];
    let mut hands = |corp: &[&str], runner: &[&str]| -> Result<(), String> {
        setup.corp.hand = prints(corp)?;
        setup.runner.hand = prints(runner)?;
        Ok(())
    };
    setup.servers = match mission {
        "theft" => vec![],
        "receipt" => {
            hands(&[], &["sure_gamble", "cleaver", "unity"])?;
            vec![site("archives", &["palisade"])?]
        }
        "terms" => {
            hands(&[], &["sure_gamble", "unity", "conduit"])?;
            vec![site("rd", &["whitespace"])?]
        }
        "license" => {
            hands(&["tomorrows_headline"], &publicity)?;
            vec![site("hq", &["ping"])?]
        }
        "line" => {
            hands(&["offworld_office", "hedge_fund", "whitespace"], &[])?;
            vec![site("remote1", &["palisade"])?]
        }
        "vault" => {
            hands(
                &["hedge_fund", "palisade", "pharos"],
                &["sure_gamble", "docklands_pass", "tailgate"],
            )?;
            vec![site("hq", &["whitespace"])?]
        }
        "clinic" => {
            hands(
                &["hedge_fund", "karuna", "urtica_cipher"],
                &["sure_gamble", "conduit", "devadatta_drone"],
            )?;
            vec![site("rd", &["bran_1_0"])?]
        }
        "photo" => {
            hands(&[], &["sure_gamble", "marrow", "chastushka"])?;
            setup.corp.discard = prints(&["hansei_review", "seamless_launch"])?;
            vec![site("archives", &["palisade"])?]
        }
        "fraud" => {
            hands(
                &["hedge_fund", "public_trail", "tomorrows_headline"],
                &publicity,
            )?;
            vec![site("hq", &["ping"])?, site("rd", &["ping"])?]
        }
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
            hands(&[], &["sure_gamble", "pinhole_threading", "bravado"])?;
            setup.shuffle_roots = true;
            roots
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    Ok(Site {
                        id: format!("remote{}", i + 1),
                        root: vec![id(name)?],
                        ice: prints(walls.get(i).copied().as_slice())?,
                    })
                })
                .collect::<Result<_, String>>()?
        }
        "ballots" => {
            hands(
                &["hedge_fund", "sericulture_expansion", "project_yagi_uda"],
                &["sure_gamble", "chastushka", "marrow"],
            )?;
            vec![
                site("remote1", &["palisade"])?,
                site("remote2", &["diviner"])?,
            ]
        }
        "renew" => {
            hands(&[], &["sure_gamble", tool, "mutual_favor"])?;
            let guard = if has(corp, "ping") { "ping" } else { "diviner" };
            vec![
                site("hq", &["palisade"])?,
                site("rd", &["whitespace"])?,
                site("archives", &[guard])?,
            ]
        }
        "seal" => {
            hands(
                &["hedge_fund", "offworld_office", "seamless_launch"],
                &["sure_gamble", tool],
            )?;
            if has(corp, "bran_1_0") {
                vec![
                    site("archives", &["palisade", "whitespace"])?,
                    site("remote1", &["whitespace"])?,
                ]
            } else {
                vec![
                    site("archives", &["palisade"])?,
                    site("remote1", &["whitespace", "palisade"])?,
                ]
            }
        }
        _ => return Err("Unknown mission".into()),
    };
    Ok(setup)
}
