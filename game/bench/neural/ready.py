"""Record and replay delivery order when training workers advance independently."""
import hashlib
import json
import math

import numpy as np


class ReadySchedule:
    def __init__(self, target, delay_ms, replay=None):
        if type(target) is not int or target < 1 or not math.isfinite(delay_ms) or delay_ms < 0:
            raise ValueError('Expected positive worker count and nonnegative wait')
        self.target, self.delay = target, delay_ms * .001
        self.batches = []
        self.replay = replay

    def next(self, sim):
        if self.replay is None:
            group = sim.ready(self.target, self.delay)
        else:
            if len(self.batches) == len(self.replay):
                raise ValueError('Ready schedule ended early')
            group = tuple(self.replay[len(self.batches)])
        if (not group or any(type(w) is not int or w < 0 or w >= len(sim.remaining)
                             or not sim.remaining[w] for w in group) or tuple(sorted(set(group))) != group):
            raise ValueError('Invalid worker dispatch in ready schedule')
        self.batches.append(group)
        return group

    def finish(self):
        if self.replay is not None and len(self.batches) != len(self.replay):
            raise ValueError('Unconsumed worker batches in ready schedule')


def fingerprint(results, seqs):
    digest = hashlib.sha256(json.dumps(results, sort_keys=True).encode())
    learner_steps = decisions = 0
    for seq in seqs:
        learner_steps += len(seq)
        for row, logp, value, hidden in seq:
            digest.update(row)
            digest.update(np.asarray([logp, value]))
            digest.update(hidden)
            # Only the learner is recorded, and a forced prompt has no
            # alternative for the policy to learn to prefer.
            decisions += int(row[1] > 1)
    return digest.hexdigest(), learner_steps, decisions


class DispatchLog:
    """One immutable schedule and trajectory digest per on-policy update.

    Sampling stays local to each deal. Worker availability changes the shapes
    of neural batches, so a seed alone cannot reproduce a live CUDA rollout.
    Validate the recorded traversal before performing the corresponding update.
    """

    def __init__(self, path, iterations, workers, delay_ms, replay=None):
        self.workers, self.delay_ms = workers, delay_ms
        self.path = path
        self.entries = None
        if replay is not None:
            self.entries = [json.loads(line) for line in replay.read_text(encoding='utf8').splitlines()]
            if len(self.entries) != iterations:
                raise ValueError('Unexpected number of updates in dispatch log')
        self.path.open('x').close()

    def plan(self, iteration, config, jobs):
        raw = json.dumps([config, jobs], sort_keys=True, allow_nan=False).encode()
        self.deals = hashlib.sha256(raw).hexdigest()
        replay = None
        if self.entries is not None:
            entry = self.entries[iteration]
            if entry['iteration'] != iteration or self.deals != entry['deals']:
                raise ValueError('Dispatch replay requires identical simulator settings and jobs')
            replay = entry['batches']
            if not isinstance(replay, list):
                raise ValueError('Missing worker dispatches')
        return ReadySchedule(self.workers, self.delay_ms, replay)

    def verify(self, iteration, plan, results, trajectories):
        digest, steps, decisions = fingerprint(results, trajectories)
        if self.entries is not None and self.entries[iteration]['digest'] != digest:
            raise ValueError('Replayed training trajectories differ before PPO')
        record = dict(iteration=iteration, deals=self.deals, batches=plan.batches, digest=digest)
        with self.path.open('a', encoding='utf8') as f:
            print(json.dumps(record, separators=(',', ':')), file=f)
        return dict(digest=digest, steps=steps, decisions=decisions, batches=len(plan.batches))
