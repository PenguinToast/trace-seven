//! Offline reachability, never command recovery. A retained move can omit
//! its target, and several legally distinct decisions can project to the
//! same board. Keep each compatible state, its own mapping of handles and
//! pending answers, and follow the actual parent chain through the result.
//! Even a single surviving path need not be the original hidden decision.
use super::*;
use trace7_rules::GameResult;

mod tests;

// Bound both the breadth-first census and the single-witness search.
// Neither may report success on a partial history.
const MAX_HISTORIES: usize = 64;
const MAX_EXTRA_STEPS: usize = 16_384;

pub(super) struct Successor {
    pub game: ManualMatch,
    pub bindings: Bindings,
    pub witness: search::Witness,
    pub omitted_bypass: bool,
}

#[derive(Clone, Copy, Default)]
struct Evidence {
    shuffles: usize,
    searches: usize,
    draws: usize,
    previews: usize,
    omitted_bypasses: usize,
    callback: bool,
    replacement: bool,
}

// These tokens exist only inside this offline traversal. They distinguish
// sibling paths at a given revision even if earlier or later moves also
// branch. No action key, card ID or private decision is reported.
#[derive(Clone, Copy)]
struct Fork {
    revision: i32,
    parent: usize,
    alternative: usize,
}

struct PathState {
    forks: Vec<Fork>,
    game: ManualMatch,
    bindings: Bindings,
    preview: preview::Preview,
    evidence: Evidence,
}

#[derive(Default)]
pub(super) struct Frontier {
    paths: Vec<PathState>,
    peak: usize,
    extra_steps: usize,
    first_split: Option<i32>,
    first_single: Option<i32>,
    discarded: BTreeMap<&'static str, usize>,
}

pub(super) struct Frame<'a> {
    pub(super) m: &'a Match,
    pub(super) policy: &'a Timing,
    pub(super) step: StepRef<'a>,
    pub(super) b: &'a Boundary,
    pub(super) command: &'a Value,
    pub(super) split: bool,
    pub(super) verbose: bool,
}

impl Frame<'_> {
    fn advance(&self, prior: Option<PathState>, pool: u8) -> Check<Vec<PathState>> {
        if !self.m.seed.is_empty() {
            return self.resolve(prior, pool);
        }
        let initial = prior.as_ref().map(|path| &path.game);
        let orders = search::orders(
            initial.map(|m| m.trusted_game()),
            self.command,
            &self.b.board,
            self.b.orders(initial.is_none())?,
        );
        let chance = match &prior {
            None => Selection::default(),
            Some(path) => self
                .step
                .selection(self.b, &path.bindings, &path.game, self.command)?,
        };
        scoped(orders, chance, || {
            let mut resolved = self.resolve(prior, pool)?;
            for path in &mut resolved {
                path.evidence.shuffles += verify(path.game.trusted_game())?
                    .into_iter()
                    .filter(|v| *v)
                    .count();
            }
            Ok(resolved)
        })
    }

    fn resolve(&self, prior: Option<PathState>, pool: u8) -> Check<Vec<PathState>> {
        let (m, b, policy) = (self.m, self.b, self.policy);
        let Some(mut prior) = prior else {
            let mut first = metadata::open(m, pool).map_err(|_| "setup")?;
            policy.configure(&mut first);
            let mut bindings = Bindings::default();
            let game = b.settle(first, None, policy.clone(), &bindings)?;
            bindings.verify_position(game.trusted_game(), &b.board, self.step.position)?;
            return Ok(vec![PathState {
                forks: Vec::new(),
                game,
                bindings,
                preview: Default::default(),
                evidence: Default::default(),
            }]);
        };
        if self.split {
            let mut window = policy.clone();
            window
                .update(Side::Runner, "stop/movement/always")
                .map_err(|_| "movement policy")?;
            window.configure(&mut prior.game);
        }
        let mut evidence = prior.evidence;
        evidence.callback |= breaks::callback(&prior.bindings, self.command, &b.board).is_some();
        let ordinary = transition(
            m,
            &prior.game,
            policy,
            self.step,
            b,
            &prior.bindings,
            self.verbose,
        );
        // The two passes can agree with both a plain pass and an
        // undisclosed early answer. Only a later revision may separate them.
        let previews = prior.preview.confirm(m, policy, self.step, b);
        let ordinary = match ordinary {
            Ok(paths) => paths,
            Err(error) if previews.is_empty() => return Err(error),
            Err(_) => Vec::new(),
        };
        let mut paths = Vec::new();
        for (
            queued,
            Successor {
                mut game,
                bindings,
                witness,
                omitted_bypass,
            },
        ) in ordinary
            .into_iter()
            .map(|p| (false, p))
            .chain(previews.into_iter().map(|p| (true, p)))
        {
            let mut evidence = evidence;
            evidence.previews += usize::from(queued);
            evidence.omitted_bypasses += usize::from(omitted_bypass);
            match witness {
                search::Witness::Search => evidence.searches += 1,
                search::Witness::Draw => evidence.draws += 1,
                search::Witness::PreRemovalPrice => evidence.replacement = true,
                search::Witness::Exact => (),
            }
            let mut preview = preview::Preview::default();
            if self.command["kind"] == "pass" {
                preview.retain(
                    &prior.game,
                    prior.game.trusted_game().side,
                    self.step.position,
                    b,
                    &bindings,
                );
            }
            if self.split {
                policy.configure(&mut game);
            }
            paths.push(PathState {
                forks: Vec::new(),
                game,
                bindings,
                preview,
                evidence,
            });
        }
        Ok(paths)
    }
}

impl Frontier {
    pub(super) fn phase(&self) -> &'static str {
        self.paths
            .first()
            .map_or("opening", |p| p.game.trusted_game().phase_name())
    }

    pub(super) fn advance(&mut self, frame: Frame<'_>, pool: u8) -> Check<()> {
        let rev = frame.step.position.revision();
        if rev == 0 {
            self.paths = frame.advance(None, pool)?;
            return Ok(());
        }
        self.follow(rev, |path| frame.advance(Some(path), pool))
    }

    fn follow(
        &mut self,
        rev: i32,
        mut expand: impl FnMut(PathState) -> Check<Vec<PathState>>,
    ) -> Check<()> {
        self.extra_steps += self.paths.len().saturating_sub(1);
        if self.extra_steps > MAX_EXTRA_STEPS {
            return Err("history budget");
        }
        let mut failure = None;
        let mut next = Vec::new();
        for (parent, mut path) in self.paths.drain(..).enumerate() {
            let history = std::mem::take(&mut path.forks);
            match expand(path) {
                Ok(mut successors) => {
                    if next.len() + successors.len() > MAX_HISTORIES {
                        return Err("history budget");
                    }
                    if let [only] = successors.as_mut_slice() {
                        only.forks = history;
                    } else if !successors.is_empty() {
                        self.first_split.get_or_insert(rev);
                        for (alternative, child) in successors.iter_mut().enumerate() {
                            child.forks.clone_from(&history);
                            child.forks.push(Fork {
                                revision: rev,
                                parent,
                                alternative,
                            });
                        }
                    }
                    next.extend(successors);
                }
                Err(e) => {
                    *self.discarded.entry(e).or_default() += 1;
                    failure = Some(match failure {
                        Some(other) if other != e => "conflicting rejections",
                        _ => e,
                    });
                }
            }
        }
        if next.is_empty() {
            return Err(failure.unwrap_or("missing history"));
        }
        if next.len() == 1 && self.first_split.is_some() {
            self.first_single.get_or_insert(rev);
        }
        self.peak = self.peak.max(next.len());
        self.paths = next;
        Ok(())
    }

    /// Long lines with repeated searches for interchangeable copies can
    /// have exponentially many compatible prefixes. If counting them all
    /// is too expensive, seek one complete proof with a bounded depth-first
    /// search. Resume each alternative with its own game, bindings, pending
    /// previews and evidence. Never claim uniqueness on this path.
    pub(super) fn prove(
        length: usize,
        winner: Option<GameResult>,
        summary: &mut Value,
        mut advance: impl FnMut(&mut Frontier, usize) -> Check<()>,
    ) -> Check<()> {
        let mut deferred = Vec::new();
        let mut current = Frontier::default();
        let mut index = 0;
        for _ in 0..=length.saturating_add(MAX_EXTRA_STEPS) {
            if index == length {
                if current
                    .paths
                    .first()
                    .is_some_and(|p| p.game.trusted_game().result() == winner)
                {
                    current.first_split = None;
                    current.finish(winner, summary)?;
                    summary["reconstruction"] = "witness-only".into();
                    return Ok(());
                }
            } else if advance(&mut current, index).is_ok() && !current.paths.is_empty() {
                index += 1;
                if deferred.len() + current.paths.len() > MAX_HISTORIES {
                    return Err("history budget");
                }
                deferred.extend(current.paths.drain(1..).rev().map(|p| (index, p)));
                continue;
            }
            let Some((resume, alternative)) = deferred.pop() else {
                return Err("history budget");
            };
            index = resume;
            current = Frontier {
                paths: vec![alternative],
                ..Default::default()
            };
        }
        Err("history budget")
    }

    pub(super) fn finish(mut self, winner: Option<GameResult>, summary: &mut Value) -> Check<()> {
        self.paths
            .retain(|p| p.game.trusted_game().result() == winner);
        if self.paths.is_empty() {
            return Err("outcome");
        }
        if let Some(rev) = self.first_split {
            summary["firstSplit"] = rev.into();
            summary["peakPaths"] = self.peak.into();
            summary["discardedPaths"] = json!(self.discarded);
            summary["compatiblePaths"] = self.paths.len().into();
            summary["reconstruction"] = if self.paths.len() == 1 {
                "one-survivor"
            } else {
                "plausible"
            }
            .into();
            // Count only siblings of the same predecessor. Many survivors
            // of an earlier or later choice say nothing about this one.
            let mut families = BTreeMap::new();
            for fork in self.paths.iter().flat_map(|p| &p.forks) {
                families
                    .entry((fork.revision, fork.parent))
                    .or_insert_with(std::collections::BTreeSet::new)
                    .insert(fork.alternative);
            }
            let mut widths = BTreeMap::<i32, usize>::new();
            for ((at, _), siblings) in families {
                let width = widths.entry(at).or_default();
                *width = (*width).max(siblings.len());
            }
            summary["survivingSiblings"] = json!(widths);
            if let Some(later) = self.first_single {
                summary["firstNarrowing"] = later.into();
            }
        }
        // Use one *whole* compatible history. Combining the lowest count
        // of each kind independently could describe a path that never ran.
        // Ties are harmless here, after the last move and result check.
        let witness = self
            .paths
            .into_iter()
            .min_by_key(|p| {
                let e = p.evidence;
                (e.previews + e.searches + e.draws, e.previews, e.shuffles)
            })
            .ok_or("outcome")?;
        let evidence = witness.evidence;
        for (name, count) in [
            ("shuffles", evidence.shuffles),
            ("witnessSearches", evidence.searches),
            ("witnessDraws", evidence.draws),
            ("witnessPreviews", evidence.previews),
            ("tsOmittedBypasses", evidence.omitted_bypasses),
        ] {
            if count > 0 || name == "shuffles" {
                summary[name] = count.into();
            }
        }
        if evidence.callback {
            summary["tsCallbackBreakPrice"] = true.into();
        }
        if evidence.replacement {
            summary["tsPreRemovalInstallPrice"] = true.into();
        }
        Ok(())
    }
}
