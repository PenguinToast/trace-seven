//! Policy terms for individual legal moves. Do not copy an action verbatim
//! into the observation: targets can be hidden, particularly in Archives.
mod choices;
mod encounter;
mod picks;
use super::*;
use crate::{
    Effect, Phase, Piece, Uid, definition, run, runner,
    visibility::{Board, Zone},
};
use trace7_cards::{Cost, Warning};

impl Offer {
    fn mode(&mut self, id: &str) {
        self.mode = Some(id.into());
    }

    fn target(&mut self, board: &Board<'_>, uid: Uid) {
        let Some(p) = board.g.piece(uid) else { return };
        self.card = Some(board.g.handle(p));
        if board.visible(p, Zone::Hand) {
            self.id = Some(p.id);
        }
    }

    fn pick(&mut self, b: &Board<'_>, uid: Uid, purpose: Option<&'static str>) {
        self.kind = "select";
        self.card_pick = true;
        self.pick_purpose = purpose;
        self.target(b, uid);
    }

    fn ability(&mut self, b: &Board<'_>, p: &Piece, index: usize) {
        self.kind = "ability";
        self.target(b, p.uid);
        let Some(ability) = definition(b.g.ability_print(p)).and_then(|d| d.ability(index)) else {
            return;
        };
        if matches!(ability.cost, Cost::Expend { .. }) {
            self.kind = "expend";
        }
        if let Some(mode) = ability.mode {
            self.ability_mode = mode.id;
            self.ability_order = mode.order;
        }
        self.play_warning = b.g.ability_warning(p, ability).is_some();
        if self.break_quote
            && let Some(r) = &b.g.run
        {
            self.break_count =
                b.g.break_limits(p.uid)
                    .total
                    .min(r.subs.iter().filter(|s| !s.broken && !s.fired).count())
                    as i64;
        }
    }
}

impl Board<'_> {
    pub(super) fn observed_offer(&self, a: &Action) -> Offer {
        use Action::*;
        let g = self.g;
        let terms = g.action_terms(a);
        let servers = g.offered_servers(a);
        let lacks_target = servers.as_ref().is_some_and(Vec::is_empty);
        let mut result = Offer {
            kind: "choice",
            trigger: matches!(
                a,
                Runner(runner::Choice::Order(_) | runner::Choice::OrderPart(..))
                    | Encounter(run::Choice::Order(_) | run::Choice::OrderPart(..))
            ) || !g.corp_instructions().is_empty(),
            early_answer: terms.early_answer,
            secondary: terms.secondary,
            click_cost: terms.clicks.unwrap_or_default().into(),
            credit_cost: terms.credits.unwrap_or_default().into(),
            break_quote: terms.has_break_quote(),
            run_targets: servers
                .unwrap_or_default()
                .into_iter()
                .map(String::from)
                .collect(),
            ..Offer::default()
        };
        let o = &mut result;
        match a {
            Keep => o.kind = "keep",
            Mulligan => o.kind = "mulligan",
            Continue => o.kind = "continue",
            EndTurn => o.kind = "end-turn",
            Credit => o.kind = "credit",
            Draw => o.kind = "draw",
            Discard(uid) => o.pick(self, *uid, Some("discard")),
            Play { uid, .. } => {
                o.kind = "play";
                o.target(self, *uid);
                if let Some(p) = g.piece(*uid)
                    && let Some(d) = definition(p.id)
                {
                    o.play_warning = lacks_target || g.play_warning(p, d).is_some();
                    o.secondary |= o.play_warning;
                }
            }
            Install { uid, server, .. } => {
                o.server = server.clone();
                if let Some(p) = g.piece(*uid) {
                    if server.is_some()
                        && (g.phase == Phase::Run
                            && g.run.as_ref().is_some_and(|r| r.installing == Some(p.uid))
                            || g.install_destination(p).is_some())
                    {
                        o.pick_purpose = Some("install");
                    } else {
                        o.kind = "play";
                        o.target(self, *uid);
                        o.play_warning = definition(p.id).and_then(|d| d.warning)
                            == Some(Warning::NoIceToMark)
                            && g.servers.iter().all(|s| s.ice.is_empty());
                    }
                }
            }
            Rez { uid, .. } | Advance(uid) | Score(uid) | Trash(uid) => {
                o.kind = match a {
                    Rez { .. } => "rez",
                    Advance(_) => "advance",
                    Score(_) => "score",
                    _ => "trash-resource",
                };
                o.target(self, *uid);
            }
            Ability { uid, index } => {
                if let Some(p) = g.piece(*uid) {
                    o.ability(self, p, *index);
                    o.play_warning |= lacks_target;
                    o.secondary |= lacks_target;
                }
            }
            Run(server) => {
                o.kind = "run";
                o.server = Some(server.clone());
            }
            RemoveTag => o.kind = "remove-tag",
            Purge => {
                o.kind = "purge";
                o.empty_purge = !g.has_purge_effect();
            }
            Select(uid) => o.select(self, *uid),
            Name(id) => o.id = Some(*id),
            CorpChoice(c) => o.corp(self, c),
            Answer(yes) => o.answer(g, *yes),
            Both(gain) => o.mode(if *gain { "gain-draw" } else { "draw-gain" }),
            Runner(c) => o.runner(self, c),
            Encounter(c) => o.encounter(self, *c),
            Funding(amount) | Bid(amount) | Deposit(amount) => o.amount = Some(i64::from(*amount)),
            Prevent(n) => {
                o.amount = Some(*n as i64);
                o.pick_purpose = Some("preventDamage");
            }
            RaidPayout(_) => {}
        }
        result
    }
}
