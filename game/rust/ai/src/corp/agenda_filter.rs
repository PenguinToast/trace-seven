//! Search offers can name a pile before they reveal an available agenda.
//! Never inspect R&D here. Score known remaining prints until the actual
//! search menu supplies the candidates, then reevaluate each copy.
use super::*;

struct Destination {
    priority: i64,
    keep: bool,
}

fn bury(priority: i64) -> Destination {
    Destination {
        priority,
        keep: false,
    }
}
fn take(priority: i64) -> Destination {
    Destination {
        priority,
        keep: true,
    }
}

impl Seat<'_> {
    fn reveal_destination(&self, p: &Seen) -> Option<Destination> {
        let print = printed(p)?;
        if print.kind != Kind::Agenda {
            return None;
        }
        let points = i64::from(print.points.unwrap_or_default());
        let c = &self.view.corp;
        let steals = near_win(&self.view.runner, points);
        let wins = near_win(c, points);
        let open = !self.guard(self.server("hq"), self.credits).stop;
        if self.hand.iter().any(|f| f.uid == p.uid) {
            if wins
                && self.clicks > left(p)
                && !self.blocks_same_turn_score(p)
                && left(p) <= self.credits
            {
                return Some(bury(-1));
            }
            let (before, _) = self.hq_risk(None, 1);
            let (after, _) = self.hq_risk(Some(p), 1);
            if open && before > after {
                return Some(bury(30 + points));
            }
            if open
                && (steals || left(p) > 4 || self.hand.iter().filter(|c| agenda(*c)).count() > 1)
            {
                return Some(bury(10 + points));
            }
            return Some(bury(-1));
        }
        let archived = c.discard.iter().any(|f| f.uid == p.uid);
        let remains = c.deck - i64::from(!archived) > 0;
        if self.clicks > left(p)
            && left(p) <= self.credits
            && !self.blocks_same_turn_score(p)
            && (wins || remains)
        {
            return Some(take(if wins { 100 } else { 40 + points }));
        }
        let available = self.clicks > 0
            && self.view.servers.iter().filter(|s| remote(s)).any(|s| {
                s.root_slots()
                    .iter()
                    .all(|p| printed(p).is_some_and(|f| f.kind == Kind::Upgrade))
                    && self.guard(s, self.credits).stop
            });
        if remains
            && wins
            && available
            && !self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
        {
            return Some(take(38));
        }
        if archived {
            return Some(bury(15 + points + 20 * i64::from(steals)));
        }
        if remains && !steals && !open && !self.hand.iter().any(agenda) {
            return Some(take(8 + points));
        }
        Some(bury(2 + points))
    }

    pub(super) fn agenda_filter(&self, a: &Offer) -> Option<i64> {
        match a.pick_purpose? {
            PickPurpose::SearchAgendaPile => {
                let score = |p: &Seen| self.reveal_destination(p).map(|t| t.priority);
                Some(match a.mode.as_deref()? {
                    "rd" => match self.remaining_corp_deck() {
                        Some(pool) => pool
                            .keys()
                            .filter_map(|id| {
                                score(&Seen {
                                    id: Some(*id),
                                    ..Default::default()
                                })
                            })
                            .max()
                            .unwrap_or(-1),
                        None => {
                            if self.view.corp.deck > 0 {
                                1
                            } else {
                                -1
                            }
                        }
                    },
                    "hq" => self.hand.iter().filter_map(score).max().unwrap_or(-1),
                    "archives" => self
                        .view
                        .corp
                        .discard
                        .iter()
                        .filter_map(score)
                        .max()
                        .unwrap_or(-1),
                    "decline" => 0,
                    _ => return None,
                })
            }
            PickPurpose::RevealAgenda | PickPurpose::PlaceRevealed => {
                let seen = Seen {
                    id: a.id,
                    ..Default::default()
                };
                let uid = a
                    .card
                    .as_ref()
                    .or_else(|| self.view.focus.as_ref().map(|f| &f.uid));
                let piece = self
                    .hand
                    .iter()
                    .chain(&self.view.corp.discard)
                    .find(|p| Some(&p.uid) == uid)
                    .unwrap_or(&seen);
                let route = self.reveal_destination(piece)?;
                if a.pick_purpose == Some(PickPurpose::PlaceRevealed) {
                    Some(if (a.mode.as_deref() == Some("hq")) == route.keep {
                        100
                    } else {
                        -10
                    })
                } else {
                    Some(if route.priority > 0 {
                        150 + route.priority
                    } else {
                        route.priority
                    })
                }
            }
            _ => None,
        }
    }
}

use trace7_rules::cards::{Event, effects};

/// Operations that can supply multiple tags at once or consume a tag
/// as the cost of dealing damage. Preserve either half of that sequence.
pub(super) fn setup_for_damage(d: &Definition) -> bool {
    d.tag_cost_damage().is_some() || d.play.iter().any(|e| matches!(e, Effect::Tag(2..)))
}

impl Seat<'_> {
    /// Compare an exposed agenda in the final hand with one fresh
    /// R&D sample after returning that card. Ignore all other
    /// shuffles and give the Runner free entry at R&D.
    fn discard_to_shelter(&self, id: PrintId) -> bool {
        let hq = self.server("hq");
        let size = self.view.corp.limit;
        let visits = self.hq_visits(self.guard(hq, self.credits));
        if visits == 0
            || size <= 0
            || !matches!(self.attack_stake(hq, id), Some((0, _)))
            || self.steal_once(false)
        {
            return false;
        }
        let rd = self.central_access_width("rd", false) as f64 / (self.view.corp.deck + 1) as f64;
        rd < self.hq_share(size as usize, visits)
    }

    /// A recycler with two slots can rescue only two physical agendas,
    /// including those already committed to Archives.
    pub(super) fn protected_discard(&self, a: &Offer) -> Option<i64> {
        let id = a.id?;
        if id.card().kind != Kind::Agenda || self.level != ARCHITECT {
            return None;
        }
        let sites = || self.view.servers.iter().flat_map(|s| s.root_contents());
        // Give up a repeatable draw ability only to move a vulnerable
        // prize into the safer pile. Smart timing offers a free
        // recycler on approach to Archives or to its own server.
        let transfer = || {
            a.pick_purpose == Some(PickPurpose::Discard)
                && self.view.active.is_corp()
                && self.clicks == 0
                && self.hand.len() as i64 > self.view.corp.limit
                && self.shared_hard_policy()
                && self.opponent.is_some()
                && self.discard_to_shelter(id)
        };
        let mut safer = None;
        let slots = sites()
            .filter_map(|p| {
                let r = p.archive_recovery?;
                if p.suppressed || r.rez != 0 || r.draws > 0 {
                    return None;
                }
                let spent = p.rezzed && rules(p).is_some_and(|d| d.abilities.len() == 1);
                if !spent && !*safer.get_or_insert_with(transfer) {
                    return None;
                }
                Some(usize::from(r.slots))
            })
            .sum::<usize>();
        if slots == 0 {
            return None;
        }
        // The discard is atomic. Earlier selected copies remain in HQ until
        // the last choice and disappear only from the pending menu.
        let remaining = |p: &&Seen| {
            self.view
                .offers
                .iter()
                .any(|o| o.card.as_ref() == Some(&p.uid) && !o.unselect)
        };
        let held = || self.hand.iter().filter(agenda).filter(remaining);
        let reserved = self.hand.iter().filter(agenda).count() - held().count();
        let committed = self.view.corp.discard.iter().filter(agenda).count() + reserved;
        if slots <= committed {
            return None;
        }
        let points = i64::from(id.card().points?);
        let installs = sites()
            .filter_map(|p| p.id)
            .any(crate::income::scores_from_archives);
        let fuel = sites()
            .filter(|p| !p.suppressed)
            .any(|p| rules(p).and_then(recycle::capacity).is_some());
        let keep = held().min_by_key(|p| {
            let n = p.id.and_then(|id| id.card().points).map_or(0, i64::from);
            (
                i64::from(!(fuel && near_win(&self.view.corp, n) && left(p) <= 4)),
                left(p),
                -n,
            )
        })?;
        if !installs && keep.id == Some(id) && held().filter(|p| p.id == Some(id)).count() == 1 {
            return None;
        }
        Some(
            240 + if installs {
                points
            } else {
                left(&Seen {
                    id: Some(id),
                    ..Default::default()
                })
            },
        )
    }

    /// Value of keeping a particular print available in HQ. A temporary
    /// return to R&D and an optional trash have different starting scores
    /// but preserve the same scoring tools, protection and income.
    pub(super) fn hq_preservation(&self, id: PrintId) -> i64 {
        // A tag payoff and its setup are complements. Keep the
        // trace across a quiet turn even when it isn't a legal play
        // yet. The discard evaluator already discounts extra copies.
        if self.level == ARCHITECT
            && let Some((_, tags)) = payments::terminal_tag_trace(id)
            && self.available_tag_hit(tags, None)
        {
            return 150;
        }
        if self.saved_response(id, self.hq_copies(id)) || self.bank_trace(id) {
            return 120;
        }
        let face = id.card();
        if face.kind == Kind::Agenda {
            return 200;
        }
        if face.unique
            && self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .any(|p| p.id == Some(id))
        {
            return 0;
        }
        if let Some(value) = definition(id).and_then(|d| {
            self.tagged_board_value(
                d,
                i64::from(face.cost.unwrap_or_default()),
                i64::from(trace7_rules::printed_play_clicks(id)),
            )
        }) {
            // A tag may disappear before the next play. Preserve a
            // strong current payoff but never at the price of an agenda.
            return self.print_preservation(id).max(value);
        }
        self.print_preservation(id)
    }

    /// Evaluate an installed copy without treating it as its own duplicate.
    pub(super) fn print_preservation(&self, id: PrintId) -> i64 {
        let face = id.card();
        if let Some(d) = definition(id) {
            if remotes::placement(d) {
                return 100;
            }
            // Retention spans turns. A counter placement restricted to
            // an older installation still accelerates a future score.
            if setup_for_damage(d)
                || placement_count(d.play, true).is_some()
                || d.tag_placement().is_some()
                || self.operation_clicks(d).is_some_and(|n| n > 1)
            {
                return 80;
            }
            if research::recycler(d).is_some() {
                return 70;
            }
            if income(d)
                || d.fixed_start_income().is_some()
                || d.damage_mode().is_some()
                || self.level == ARCHITECT && (d.play_tag_offer().is_some() || d.requires_tagged())
                || effects(id, Event::TurnStarted)
                    .any(|e| matches!(e, Effect::Gain(1..) | Effect::Take(1..)))
            {
                return 60;
            }
        }
        if face.has_subtype("transaction") {
            60
        } else if face.kind == Kind::Ice {
            40
        } else {
            20
        }
    }

    pub(super) fn hand_exchange(&self, a: &Offer) -> Option<i64> {
        if matches!(
            a.interaction,
            Some(trace7_rules::observation::Interaction::ShuffleFromHq)
        ) {
            return self.protect_hq_pick(a);
        }
        let purpose = a.pick_purpose?;
        if !matches!(
            purpose,
            PickPurpose::ShuffleHq
                | PickPurpose::ShuffleOptional
                | PickPurpose::TrashHq
                | PickPurpose::TopHq
        ) {
            return None;
        }
        if a.unselect {
            return Some(-100);
        }
        let p = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
        let remain = || {
            self.view
                .offers
                .iter()
                .filter(|other| other.pick_purpose == Some(purpose) && !other.unselect)
        };
        let target = self.hand.iter().filter(agenda).min_by_key(|p| left(p));
        let alert = target.is_some_and(|p| {
            near_win(
                &self.view.corp,
                printed(p).and_then(|f| f.points).map_or(0, i64::from),
            ) && left(p) <= self.clicks
                && self.hand.iter().any(|f| {
                    rules(f).is_some_and(|d| {
                        placement_count(d.play, false).is_some()
                            || self.operation_clicks(d).is_some_and(|n| n > 1)
                    })
                })
        });
        if let Some(value) = self.delayed_keep_value(p) {
            return Some(value);
        }
        if purpose == PickPurpose::TopHq
            && self
                .hand
                .iter()
                .any(|q| self.delayed_keep_value(q).is_some_and(|s| s < 0))
        {
            return Some(match printed(p)?.kind {
                Kind::Agenda | Kind::Ice => -20,
                Kind::Asset => 100,
                _ => 70,
            });
        }
        if purpose == PickPurpose::TopHq {
            return Some(190 - self.hq_preservation(p.id?));
        }
        if agenda(p) {
            let value = printed(p).and_then(|f| f.points).map_or(0, i64::from);
            let surplus = remain().filter(|p| agenda(*p)).count() > 1;
            let exposure = !self.guard(self.server("hq"), self.credits).stop;
            if alert && target.is_some_and(|t| t.uid == p.uid) {
                return Some(-40);
            }
            if purpose == PickPurpose::ShuffleOptional {
                if near_win(&self.view.runner, value)
                    && exposure
                    && self.guard(self.server("rd"), self.credits).stop
                {
                    return Some(180);
                }
                if !exposure {
                    let copies = remain().filter(|q| q.id == p.id).count();
                    let pair = remain().any(|other| {
                        other.id != p.id
                            && agenda(other)
                            && near_win(
                                &self.view.corp,
                                value + printed(other).and_then(|f| f.points).map_or(0, i64::from),
                            )
                    });
                    if pair {
                        return Some(if copies > 1 { 170 } else { -20 });
                    }
                }
                return Some(if surplus { 150 + left(p) } else { -20 });
            }
            return Some(
                if purpose == PickPurpose::TrashHq || (!surplus && !exposure) {
                    -20
                } else {
                    140 + left(p)
                },
            );
        }
        if purpose == PickPurpose::ShuffleOptional {
            return Some(
                if remain().count() as i64 > self.view.corp.limit + self.clicks {
                    120
                } else {
                    -10
                },
            );
        }
        let d = rules(p)?;
        let accelerates = placement_count(d.play, false).is_some()
            || self.operation_clicks(d).is_some_and(|n| n > 1)
            || recycle::capacity(d).is_some();
        if accelerates && target.is_some() {
            return Some(-15);
        }
        // A permanent trash is an HQ discard. Preserve useful singletons
        // and keep duplicate copies available for forced costs.
        if purpose == PickPurpose::TrashHq {
            return Some(self.discard_from_hq(a));
        }
        let redundant = self.hand.iter().filter(|q| q.id == p.id).count() > 1;
        Some(if income(d) {
            90
        } else if redundant {
            80
        } else {
            75
        })
    }
}
