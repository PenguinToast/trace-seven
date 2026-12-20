"""Three independent policies share two collector slots and one ordered learner.

Only empty signals cross processes. Each stream must publish its own save
before its next collection. The other stream's verified signal releases a
collector slot even if the learner is still busy with an earlier update.
"""
import json
import math
import time

from duplex_worker import PHASES
from stream_fixture import require


ACTOR, LEARNER = .16, .47
STRIDE = 3
SIGNALS = ('collected', 'verified', 'saved')


class Gate:
    def __init__(self, folder, slot, deadline, cuda):
        require(type(slot) is int and 0 <= slot < STRIDE and math.isfinite(deadline)
                and 0 < ACTOR < LEARNER and 2*ACTOR+LEARNER < 1, 'Invalid triple gate')
        self.folder, self.slot, self.deadline, self.cuda = folder, slot, deadline, cuda
        self.index, self.step = slot, 0
        self.trace = folder/f'{slot}.jsonl'
        self.trace.touch(exist_ok=False)
        self.total = cuda.get_device_properties(0).total_memory if cuda else 0
        if cuda:
            cuda.set_per_process_memory_fraction(ACTOR)

    def signal(self, key):
        (self.folder/key).touch(exist_ok=False)

    def wait(self, key):
        start = time.monotonic()
        while not (self.folder/key).is_file():
            if time.monotonic() >= self.deadline:
                raise TimeoutError(f'Triple handoff expired while waiting for {key}')
            time.sleep(.005)
        return time.monotonic()-start

    def event(self, name):
        require(name == PHASES[self.step], 'Out-of-order triple phase')
        i, cuda = self.index, self.cuda
        if cuda:
            cuda.synchronize()
            if name in ('collected', 'saved'):
                cuda.empty_cache()
                cuda.set_per_process_memory_fraction(ACTOR)
        reserved = cuda.memory_reserved() if cuda else 0
        require(0 <= reserved <= ACTOR*self.total, 'Lost actor memory headroom')
        requested = time.monotonic()
        waited = 0.
        if name == 'rollout':
            if i:
                waited += self.wait(f'collected-{i-1}')
            if i >= 2:
                waited += self.wait(f'verified-{i-2}')
        elif name == 'learning':
            # Called immediately after _EarlyRelease.verified(), including
            # the final repair and credit. Only the learner waits for save.
            self.signal(f'verified-{i}')
            if i:
                waited = self.wait(f'saved-{i-1}')
            if cuda:
                cuda.set_per_process_memory_fraction(LEARNER)
        with self.trace.open('a') as out:
            print(json.dumps(dict(event=name, index=i, slot=self.slot, requested=requested,
                                  clock=time.monotonic(), wait_s=waited, reserved=reserved,
                                  total=self.total, actor=ACTOR, learner=LEARNER)), file=out)
        if name in ('collected', 'saved'):
            self.signal(f'{name}-{i}')
        if name == 'saved':
            self.index += STRIDE
        self.step = (self.step + 1) % len(PHASES)


def validate(root, rounds):
    """Check all recorded dependencies. The interval excludes launch and shutdown."""
    require(type(rounds) is int and rounds > 0, 'Invalid update count')
    count = STRIDE*rounds
    for name in SIGNALS:
        paths = list(root.glob(f'{name}-*'))
        require({p.name for p in paths} == {f'{name}-{i}' for i in range(count)}
                and all(p.is_file() and p.stat().st_size == 0 for p in paths), 'Missing or stale signal')
    rows = [None]*count
    peaks = []
    totals = set()
    for slot in range(STRIDE):
        events = list(map(json.loads, (root/f'{slot}.jsonl').read_bytes().splitlines()))
        windows = json.loads((root/f'{slot}.handoff.json').read_bytes())
        require(len(events) == rounds*len(PHASES) and len(windows) == rounds, 'Incomplete stream')
        previous = 0.
        for r, window in enumerate(windows):
            i = r*STRIDE+slot
            require(window['index'] == i, 'Unexpected handoff identity')
            batch = events[r*len(PHASES):(r+1)*len(PHASES)]
            for name, e in zip(PHASES, batch, strict=True):
                require((e['slot'], e['index'], e['event']) == (slot, i, name), 'Unexpected stream identity')
                t, request, wait = e['clock'], e['requested'], e['wait_s']
                require(previous <= request <= t and math.isfinite(t) and 0 <= wait <= t-request+1e-8
                        and (name in ('rollout', 'learning') or not wait), 'Invalid event timing')
                previous = t
                require(e['actor'] == ACTOR and e['learner'] == LEARNER
                        and 0 <= e['reserved'] <= ACTOR*e['total'], 'Bad handoff memory')
                peaks.append(e['reserved'])
                totals.add(e['total'])
            rollout, collected, learning, saved = batch
            start, release = rollout['clock'], collected['clock']
            end, verified = window['primary_end'], window['verified']
            if 'released_at' in window:
                n = window['released_at']
                require(0 < n <= 32 and 0 < window['tail_frames'] <= window['tail_rows']
                        <= n*window['tail_frames'] and release <= end, 'Invalid tail handoff')
            else:
                require(start <= end <= collected['requested'], 'Invalid final handoff')
            require(max(end, release) <= verified <= learning['requested'], 'Learning preceded verification')
            rows[i] = dict(index=i, slot=slot, rollout=start, release=release, primary_end=end,
                           verified=verified, signal=learning['requested'], learning=learning['clock'],
                           saved=saved['clock'], rollout_wait_s=rollout['wait_s'], learner_wait_s=learning['wait_s'])
    require(len(totals) == 1, 'Different device sizes')
    for i, row in enumerate(rows):
        if i:
            require(rows[i-1]['release'] <= row['rollout'], 'Concurrent full collectors')
            require(rows[i-1]['saved'] <= row['learning'], 'Concurrent learners')
        if i >= 2:
            require(rows[i-2]['signal'] <= row['rollout'], 'Reused occupied actor slot')
    overlap = sum(max(0., min(a['release'], b['saved'])-max(a['rollout'], b['learning']))
                  for a in rows for b in rows)
    return dict(updates=count, seconds=rows[-1]['saved']-rows[0]['rollout'],
                release_s=sum(r['release']-r['rollout'] for r in rows),
                tail_s=sum(max(0., r['primary_end']-r['release']) for r in rows),
                post_s=sum(r['verified']-max(r['release'], r['primary_end']) for r in rows),
                learning_s=sum(r['saved']-r['learning'] for r in rows),
                rollout_wait_s=sum(r['rollout_wait_s'] for r in rows),
                learner_wait_s=sum(r['learner_wait_s'] for r in rows),
                overlap_s=overlap, actor_peak_MiB=max(peaks)/2**20, windows=rows)
