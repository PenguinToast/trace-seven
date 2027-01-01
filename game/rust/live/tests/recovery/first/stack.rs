//! Rebuild only unresolved work. The saved position already contains
//! prior payments and movement, which must never be applied twice.
use super::*;
impl Question<'_> {
    pub(super) fn pending(&self, g: &mut Game) -> Vec<Task> {
        let Self {
            archive,
            spec,
            instruction,
            source,
            ..
        } = *self;
        let print = g.piece(source).unwrap().id;
        let owner = print.card().side;
        let mut stack = Vec::new();
        if instruction == "protect-break" {
            let run = g.run.as_mut().unwrap();
            let ice = run.ice.unwrap();
            // The old checkpoint provisionally marked the rows broken. The
            // native prompt retains those exact row IDs until protection ends.
            let rows = (0..run.subs.len())
                .map(|i| run.row_id(i).unwrap())
                .collect();
            for row in &mut run.subs {
                assert!(row.broken);
                row.broken = false;
                row.by = None;
            }
            stack.push(Task::ConfirmBreak {
                resolution: None,
                ice,
                source: ice,
                rows,
            });
        }
        if spec["finish"] == true {
            let top = archive.runtime.resolution.active.first().unwrap();
            let uid = physical_copy(archive, top.progress.get("p").unwrap());
            let played = g.piece(uid).unwrap().id;
            let owner = played.card().side;
            assert!(g.player(owner).resolving.iter().any(|p| p.uid == uid));
            stack.push(Task::FinishPlay {
                source: uid,
                owner,
                remove_after: definition(played).unwrap().remove_after_play,
            });
        }
        if instruction == "faceup" {
            let playing = self.lookup(spec["playing"].as_str().unwrap());
            let effect = Effect::Corp(CorpEffect::Orders(Orders::InstallPair {
                first: Some(source),
                counters: 2,
            }));
            stack.push(Task::Apply {
                owner: Corp,
                source: playing,
                event: None,
                sibling: None,
                subject: None,
                effect,
            });
        }
        if instruction == "offer-rez" {
            stack.push(Task::RevealIfUnrezzed(trace7_rules::Source::from(
                g.piece(source).unwrap(),
            )))
        }
        // The R&D reveal choice belongs to an already committed replacement.
        // Its trash can suspend before the run-end instruction resumes.
        if instruction == "reveal" {
            let run = g.run.as_mut().unwrap();
            assert_eq!(run.phase, Window::Success);
            assert_eq!(run.source, Some(source));
            run.breach.replaced = true;
        }
        if spec["endBreach"] == true || instruction == "reveal" {
            stack.push(Task::finish_breach(g).unwrap());
        }
        if instruction == "breach" {
            g.run.as_mut().unwrap().phase = Window::Success;
            stack.push(Task::begin_breach(g).unwrap())
        }
        if instruction == "archive" {
            stack.push(Task::ResumeArchive(self.pick("t")))
        }
        if instruction == "recover" {
            stack.push(Task::begin_breach(g).unwrap())
        }
        if instruction == "reward" {
            stack.push(Task::BeginDiscard)
        }
        if instruction == "reduce" {
            let mut bid = trace7_rules::cards::trace::Bid::ABILITY;
            let trace = spec["trace"]
                .as_str()
                .map(|name| self.lookup(name))
                .unwrap_or(g.corp.identity.uid);
            if let Some(n) = spec["arrow"].as_u64() {
                bid.row = Some(trace7_rules::cards::ice::Template::Printed(
                    g.piece(trace).unwrap().id,
                    n as u16,
                ));
                bid.base = trace7_rules::trace::rule(g, trace, bid).unwrap().base;
            } else {
                // The TS unit fixture emitted beforeTrace without an emitter.
                // Its synthetic trace has no continuation beyond bidding.
                bid.row = Some(trace7_rules::cards::ice::Template::Printed(
                    trace7_rules::id("hunter").unwrap(),
                    0,
                ));
                bid.base = spec["base"].as_i64().unwrap().try_into().unwrap()
            }
            stack.push(Task::TraceBids {
                source: trace,
                bid,
                reducers: None,
            });
        }
        if spec["gain"] == true {
            stack.push(Task::Apply {
                owner,
                source,
                event: None,
                sibling: None,
                subject: None,
                effect: Effect::Gain(1),
            })
        }

        stack
    }
}
