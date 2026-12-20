"""E815. Cross over the collector handoff, leaving learning and audit gates intact.

Use plan = Crossover(tuple(SEEDS)). In each opted-in child replace
early_duplex.install() with plan.install(folder, slot, queue). The original
worker owns admission and atomic publication. Its ready markers gain a
top-level handoff record, including on the default 32-game path.

On the operator wrap the grouped report in plan.clock_check(). Call
plan.verify_archive(job, files) on resumed runs and plan.blocks(job, files,
clock) on uninterrupted runs. Only the operator needs native_dispatch and
duplex_clock. No native.py patch, command line flag or global default change.
"""
from contextlib import contextmanager
from dataclasses import dataclass
import json
from math import isfinite
from pathlib import Path
import re
from unittest.mock import patch


LANES = ('lane0', 'lane1')
COUNTS = ('released_at', 'tail_frames', 'tail_rows')


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def schedule(device):
    """Both lanes use their own absolute iteration, including after a restore."""
    require(type(device) is int and device in (0, 1), 'Expected a paired device')
    return (32,)*8 + tuple(96 if mode ^ device else 32
                           for mode in (0, 1, 1, 0, 1, 0, 0, 1) for _ in range(4))


@dataclass(frozen=True)
class Crossover:
    jobs: tuple[str, str]

    def __post_init__(self):
        require(type(self.jobs) is tuple and len(self.jobs) == 2 and self.jobs[0] != self.jobs[1]
                and all(type(k) is str and re.fullmatch('[a-z0-9]+(-[a-z0-9]+)*', k) for k in self.jobs),
                'Expected distinct jobs in GPU order')

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        """Verify the durable part even when the original coordinator clock was lost."""
        require(type(smoke) is bool and type(i) is int and 0 <= i < (4 if smoke else 40)
                and lane in LANES, 'Bad handoff update')
        target = schedule(self.jobs.index(job))[i]
        w = row.get('handoff')
        updates = [r for r in row['log'] if 'iteration' in r]
        require(type(w) is dict and w.keys() == {'job', 'lane', 'iteration', 'threshold', *COUNTS}
                and (w['job'], w['lane'], w['iteration'], w['threshold']) == (job, lane, i, target)
                and all(type(w[k]) is int and w[k] >= 0 for k in ('iteration', 'threshold', *COUNTS))
                and len(updates) == 1 and updates[0]['iteration'] == i
                and updates[0]['games'] == (2 if smoke else 432) and updates[0]['teacher_free'] is True,
                'Changed collector handoff assignment')
        at, frames, rows = (w[k] for k in COUNTS)
        require((at <= target and frames and at+frames-1 <= rows <= at*frames)
                if at else frames == rows == 0, 'Impossible handoff counts')
        return w

    def verify_receipt(self, path, row, *, smoke=False):
        require(re.fullmatch(r'[0-9]{4}\.ready\.json', path.name), 'Expected a ready marker')
        return self.verify_marker(row, path.parent.parent.name, path.parent.name, int(path.name[:4]),
                                  smoke=smoke)

    @contextmanager
    def install(self, folder, slot, queue):
        """Intercept only primary frames and attach evidence before the ordinary commit."""
        import early_duplex
        info = queue.read(folder/'run.json')
        require(type(slot) is int and slot in (0, 1) and info['serial'] is False
                and info['rounds'] == (4 if info['smoke'] else 40), 'Unexpected duplex plan')
        lane = Path(info['commands'][slot][1])
        require(lane.name == LANES[slot], 'Changed handoff lane')
        job = lane.parent.name
        limits = schedule(self.jobs.index(job))
        for i in range(info['starts'][slot]):
            path = lane/f'{i:04d}.ready.json'
            self.verify_receipt(path, queue.read(path), smoke=info['smoke'])

        base, publish, gate = early_duplex.EarlyGate, queue.receipt, None

        class ScheduledGate(base):
            def __init__(self, *a, **kw):
                nonlocal gate
                super().__init__(*a, **kw)
                require(gate is None and self.slot == slot and self.index == 2*info['starts'][slot]+slot,
                        'Wrong handoff cursor')
                gate = self

            def frame(self, remaining):
                w = self.windows[self.index]
                require(type(remaining) is int and remaining >= 0 and 'primary_end' not in w,
                        'Unexpected primary frame')
                if not 0 < remaining <= limits[self.index//2]:
                    return
                if self.step == 1:
                    w['released_at'] = remaining
                    # As in EarlyGate.frame, release via the original duplex
                    # gate. EarlyGate.event records verification separately.
                    super(base, self).event('collected')
                require(self.step == 2 and remaining <= w['released_at'], 'Invalid tail size')
                w['tail_frames'] += 1
                w['tail_rows'] += remaining

        def checked(path, row):
            require(gate is not None and gate.step == 3 and 'handoff' not in row
                    and 'verified' in gate.windows[gate.index], 'Missing verified handoff')
            i = gate.index//2
            require(path == lane/f'{i:04d}.ready.json', 'Changed handoff destination')
            record = dict(job=job, lane=lane.name, iteration=i, threshold=limits[i],
                          **{k: gate.windows[gate.index][k] for k in COUNTS})
            tagged = dict(row, handoff=record)
            self.verify_receipt(path, tagged, smoke=info['smoke'])
            publish(path, tagged)

        with (patch.object(early_duplex, 'EarlyGate', ScheduledGate), early_duplex.install(),
              patch.object(queue, 'receipt', checked)):
            yield

    def verify_archive(self, job, files):
        """Reconstruct the first eligible frame from primary tapes, never repaired actions."""
        from native_dispatch import dispatch
        evidence = {}
        for slot, lane in enumerate(LANES):
            for i in range(40):
                stem = f'{lane}/{i:04d}'
                row = json.loads(files[stem+'.ready.json'])
                w = self.verify_marker(row, job, lane, i)
                tape = next((files[stem+suffix] for suffix in
                             ('.provisional.json', '.disputed.json', '.choices.json') if stem+suffix in files), None)
                require(tape is not None, 'Missing primary actions')
                lengths = [len(t) for t in json.loads(tape)]
                require(len(lengths) == 432, 'Incomplete primary tape')
                batches = dispatch(lengths, 384)
                tail = [n for n in batches if n <= w['threshold']]
                require(tuple(w[k] for k in COUNTS) == (tail[0] if tail else 0, len(tail), sum(tail)),
                        'Handoff differs from primary dispatch')
                evidence[2*i+slot] = w
        return evidence

    @contextmanager
    def clock_check(self):
        """Allow a wider tail only inside an offline verification of this exact job."""
        import duplex_clock
        verify, window = duplex_clock.verify, duplex_clock._window

        def checked(clock, files, runs, *, rounds, early):
            require(rounds == 40 and early is True, 'Expected full early clock')
            job = Path(json.loads(files['lane0/0000.ready.json'])['identity']['args'][1]).parent.name
            evidence = self.verify_archive(job, files)

            def check_window(block):
                w = block[1]['early']
                receipt = evidence[block[1]['index']]
                require(all(w[k] == receipt[k] for k in COUNTS), 'Changed clock handoff counts')
                if w['released_at'] <= 32:
                    return window(block)
                # The original _window hardcodes 32. Count bounds including
                # the assigned limit and the exact release are checked above.
                require(w.keys() == {*COUNTS, 'primary_end', 'verified'}
                        and all(type(w[k]) is int for k in COUNTS), 'Wrong handoff fields')
                release = block[1]['clock']
                primary, verified = (duplex_clock._number(w[k]) for k in ('primary_end', 'verified'))
                require(block[0]['clock'] < release <= primary <= verified
                        <= block[2]['clock']-block[2]['wait_s']+duplex_clock.EPS, 'Wrong handoff timing')
                return w

            with patch.object(duplex_clock, '_window', check_window):
                return verify(clock, files, runs, rounds=rounds, early=early)

        with patch.object(duplex_clock, 'verify', checked):
            yield

    def blocks(self, job, files, clock):
        """After clock verification. Also drop one full pair for a carryover sensitivity check."""
        evidence = self.verify_archive(job, files)
        saves = {}
        for run in clock['runs']:
            require(run['start_iteration'] == 0 and run['end_iteration'] == 40, 'Restarted handoff run')
            events = iter(run['events'])
            for i, (_, c, _, s) in enumerate(zip(events, events, events, events, strict=True)):
                j = 2*i+run['slot']
                require(j not in saves and c['index'] == s['index'] == j and s['event'] == 'saved'
                        and all(evidence[j][k] == c['early'][k] for k in COUNTS), 'Inconsistent handoff clock')
                saves[j] = s['clock']
        require(set(saves) == set(range(80)) and all(isfinite(t) and (not j or saves[j-1] < t)
                                                     for j, t in saves.items()), 'Missing or unordered saves')
        return [dict(start=i, threshold=evidence[2*i]['threshold'], games=8*432,
                     seconds=saves[2*i+7]-saves[2*i-1], interior_games=6*432,
                     interior_s=saves[2*i+7]-saves[2*i+1]) for i in range(8, 40, 4)]
