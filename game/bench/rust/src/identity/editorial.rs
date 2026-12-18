//! The first gain consumes the trigger, including when the Corp declines.
//! Preserve the interrupted effect and never project hidden R&D positions.
use super::{Action, Game, Phase, Side, card};
use crate::catalog::Kind;
use crate::deal::CardId;
use crate::servers::{self, Site};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Resume {
    Nihilo(Site),
    Borehole(Site),
    Score(Phase),
    Steal(CardId),
    Liability(Site),
    Rez,
    Operation,
    Success,
    Kompromat,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Pending {
    resume: Resume,
    selecting: bool,
}

pub(crate) fn bad_pub(g: &mut Game) -> bool {
    g.bad_pub += 1;
    let matched = super::first_corp(g, "editorial_division_ad_nihilum");
    if matched {
        crate::reactions::immediate(g, "badPub", g.identities[0]);
    }
    matched
}

pub(crate) fn gain(g: &mut Game, resume: Resume) -> bool {
    if !bad_pub(g) {
        return false;
    }
    g.identity.editorial = Some(Pending {
        resume,
        selecting: false,
    });
    if let Resume::Steal(id) = resume {
        g.run.as_mut().unwrap().stolen_focus = Some(id);
        g.servers.agenda_turn = Some(g.serial);
    }
    g.side = Side::Corp;
    g.phase = Phase::Identity;
    true
}

fn eligible(id: CardId) -> bool {
    let c = card(id);
    c.kind != Kind::Agenda
        && c.subtypes
            .iter()
            .any(|s| matches!(s.as_str(), "gray ops" | "black ops" | "liability"))
}

impl Pending {
    pub(super) fn run_phase(self) -> &'static str {
        if matches!(self.resume, Resume::Steal(_)) {
            "breach"
        } else if matches!(self.resume, Resume::Success) {
            "success"
        } else if matches!(self.resume, Resume::Kompromat) {
            "run-end"
        } else {
            "approach-ice"
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        if !self.selecting {
            out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                ..choice
            }));
            return;
        }
        let start = out.len();
        for (i, &id) in g.deal.corp.deck.iter().enumerate() {
            if eligible(id) {
                out.push(Action {
                    kind: "select",
                    id: Some(id),
                    stack_slot: Some(i),
                    ..Default::default()
                });
            }
        }
        out[start..].sort_by_key(|a| a.id);
        out.push(Action {
            mode: Some("decline"),
            ..choice
        });
    }

    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut legal = Vec::new();
        self.options(g, &mut legal);
        if !legal.contains(&a) {
            return Err("Invalid Editorial Division answer");
        }
        if a.answer == Some(true) && g.deal.corp.deck.iter().copied().any(eligible) {
            g.identity.editorial = Some(Self {
                selecting: true,
                ..self
            });
            return Ok(());
        }
        // Saying no to the search leaves R&D alone. Starting a search
        // always shuffles, even when there are no targets or no card is taken.
        if self.selecting || a.answer == Some(true) {
            if g.run.as_ref().is_some_and(|r| {
                matches!(self.resume, Resume::Steal(_))
                    && (r.server == "rd" && r.central > 0
                        || r.server == "hq" && r.central > 0 && a.stack_slot.is_some())
            }) {
                return Err("Unsupported Editorial Division search during central multiaccess");
            }
            if let Some(i) = a.stack_slot {
                let next = g.deal.corp.hand.len();
                g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
                if let Some(r) = &mut g.run
                    && matches!(self.resume, Resume::Steal(_))
                {
                    r.add_hidden_hq(next..next + 1);
                }
            }
            if let Some(samples) = &mut g.samples {
                samples.extend((2..=g.deal.corp.deck.len()).rev());
            }
            g.deal.shuffle(true);
        }
        g.identity.editorial = None;
        match self.resume {
            Resume::Nihilo(site) => servers::roots::turn::after_publicity(g, site),
            Resume::Borehole(site) => servers::roots::turn::after_borehole(g, site),
            Resume::Score(phase) => {
                g.phase = phase;
                super::after_score(g)
            }
            Resume::Steal(_) | Resume::Success => crate::reactions::resume(g),
            Resume::Liability(site) => {
                // Piranhas pays the extra cost while it is still unrezzed.
                g.phase = Phase::ApproachIce;
                g.servers.get_mut(site).unwrap().rezzed = true;
                servers::after_ice_rez(g, site)
            }
            Resume::Rez => crate::reactions::restore_interrupt(g, "rez"),
            Resume::Operation => crate::effects::operations::after_publicity(g),
            Resume::Kompromat => {
                g.side = Side::Runner;
                crate::run::finish(g);
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn fixture(hand: &[&str]) -> Game {
        let mut g = test_game(Side::Corp, hand, 3, 10);
        g.identities[0] = id("editorial_division_ad_nihilum").unwrap();
        g.samples = Some(Vec::new());
        g
    }

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        actions
    }

    fn pick(g: &mut Game, predicate: impl Fn(&Action) -> bool) {
        let options = menu(g);
        let action = options
            .iter()
            .find(|a| predicate(a))
            .unwrap_or_else(|| panic!("Missing option: {options:?}"));
        g.apply(*action).unwrap()
    }

    fn packed(g: &Game) -> Vec<i16> {
        let mut packed = vec![];
        crate::tensor::Encoder::default().encode(g, &[], &menu(g), None, &mut packed);
        packed
    }

    #[test]
    fn vulture_fund_pays_and_gives_publicity_before_either_identity_then_finishes_once() {
        let fund = id("vulture_fund").unwrap();
        for (identity, prompt) in [
            ("editorial_division_ad_nihilum", Phase::Identity),
            ("the_zwicky_group_invisible_hands", Phase::Agenda),
        ] {
            let mut g = fixture(&["vulture_fund", "vulture_fund"]);
            g.identities[0] = id(identity).unwrap();
            pick(&mut g, |a| a.id == Some(fund));
            assert_eq!((g.phase, g.credits[0], g.bad_pub), (prompt, 17, 1));
            assert_eq!(g.resolving, Some(fund));
            assert!(g.discard[0].is_empty());
            pick(&mut g, |a| a.answer == Some(false));
            assert_eq!((g.phase, g.resolving), (Phase::Response, None));
            assert_eq!(g.discard[0], [fund]);
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
            pick(&mut g, |a| a.id == Some(fund));
            assert_eq!((g.phase, g.credits[0], g.bad_pub), (Phase::Response, 24, 2));
            assert_eq!(g.discard[0], [fund, fund]);
            assert!(g.samples.unwrap().is_empty());
        }
    }

    #[test]
    fn nihilo_search_intervenes_before_the_power_cost_and_hides_deck_order() {
        let mut g = fixture(&["nihilo_agent"]);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        pick(&mut g, |a| a.kind == "rez");
        g.deal.corp.deck = [
            "piranhas",
            "hedge_fund",
            "oppo_research",
            "witch_hunt",
            "grubber",
            "public_trail",
            "grubber",
            "orbital_superiority",
        ]
        .map(|name| id(name).unwrap())
        .to_vec();
        g.phase = Phase::End;
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        let site = ("remote1", false, 0);
        assert_eq!(
            (g.tags, g.bad_pub, g.servers.get(site).unwrap().power),
            (1, 1, 3)
        );
        assert_eq!((g.phase, g.side), (Phase::Identity, Side::Corp));
        pick(&mut g, |a| a.answer == Some(true));
        let names: Vec<_> = menu(&g)
            .iter()
            .filter_map(|a| a.id.map(|id| card(id).id.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                "grubber",
                "grubber",
                "oppo_research",
                "piranhas",
                "public_trail"
            ]
        );
        let mut permuted = g.clone();
        permuted.deal.corp.deck.reverse();
        assert_eq!(packed(&g), packed(&permuted));
        pick(&mut g, |a| a.id == id("public_trail").ok());
        assert_eq!(g.deal.corp.hand, [id("public_trail").unwrap()]);
        assert_eq!(g.samples.unwrap(), [7, 6, 5, 4, 3, 2]);
        assert_eq!(g.servers.get(site).unwrap().power, 2);
        assert_eq!((g.phase, g.side), (Phase::Start, Side::Runner));
    }

    #[test]
    fn declining_consumes_the_first_gain_but_only_an_accepted_search_shuffles() {
        let mut g = fixture(&[]);
        g.deal.corp.deck = ["hedge_fund", "offworld_office", "palisade"]
            .map(|name| id(name).unwrap())
            .to_vec();
        assert!(gain(&mut g, Resume::Score(Phase::Response)));
        pick(&mut g, |a| a.answer == Some(false));
        assert!(!gain(&mut g, Resume::Score(Phase::Response)));
        assert!(g.samples.as_ref().unwrap().is_empty());
        g.serial += 1;
        assert!(gain(&mut g, Resume::Score(Phase::Response)));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.phase, Phase::Response);
        assert!(g.deal.corp.hand.is_empty());
        assert_eq!(g.samples.unwrap(), [3, 2]);
    }

    #[test]
    fn piranhas_is_not_rezzed_until_the_cost_search_is_done() {
        let mut g = fixture(&["piranhas"]);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        for _ in 0..3 {
            pick(&mut g, |a| a.kind == "continue");
        }
        let site = ("hq", true, 0);
        pick(&mut g, |a| a.kind == "rez");
        assert!(!g.servers.get(site).unwrap().rezzed);
        assert_eq!((g.phase, g.bad_pub, g.credits[0]), (Phase::Identity, 1, 5));
        pick(&mut g, |a| a.answer == Some(false));
        assert!(g.servers.get(site).unwrap().rezzed);
        assert_eq!(
            (g.phase, g.bad_pub, g.credits[0]),
            (Phase::ApproachIce, 1, 5)
        );
    }
}
