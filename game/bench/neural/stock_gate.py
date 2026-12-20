"""E831. Cross stock and indexed primary uploads without changing the learner.

Use with an authenticated E815-style package providing Driver._requests.
The absolute update selects the mode, including on a restored worker.
The original EarlyGate controls release and the independent audit.
"""
from contextlib import ExitStack, contextmanager
from dataclasses import dataclass
from inspect import unwrap
import json
from math import isfinite
from pathlib import Path
import re
from unittest.mock import patch


LANES = ('lane0', 'lane1')
LIBRARY = Path('.neural/libframe_offsets.so')


def require(ok, why):
    if not ok:
        raise ValueError(why)


def enabled(device, iteration):
    require(type(device) is int and device in (0, 1) and type(iteration) is int and 0 <= iteration < 40,
            'Invalid upload cursor')
    return iteration >= 8 and bool(device ^ (0, 1, 1, 0, 1, 0, 0, 1)[(iteration-8)//4])


def primary(simulator, play, args, kwargs):
    # runpy executes native.py under a new name. Importing a second copy
    # here would silently bind a different driver. The early gate wraps
    # Manual.__call__ only after this lookup.
    from stock_upload import upload
    runtime = unwrap(type(simulator).__call__).__globals__
    require(runtime.get('Manual') is type(simulator) and hasattr(runtime['Driver'], '_requests')
            and simulator.shadow and simulator.defer_hashes and simulator.retry is None
            and kwargs['packed_rollout'] and not kwargs.get('pipeline') and not kwargs.get('early_frame'),
            'Expected a single audited shadow')
    with upload(runtime, LIBRARY) as actor:
        result = play(*args, simulator=simulator, **kwargs)
        receipt = actor.finish()
    return result, receipt


@dataclass(frozen=True)
class Crossover:
    jobs: tuple[str, str]

    def __post_init__(self):
        require(type(self.jobs) is tuple and len(self.jobs) == len(set(self.jobs)) == 2
                and all(type(j) is str and re.fullmatch(r'[a-z0-9]+(-[a-z0-9]+)*', j) for j in self.jobs),
                'Expected named job pair')

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        require(lane in LANES and type(smoke) is bool and (not smoke or 0 <= i < 4), 'Invalid upload slot')
        indexed = enabled(self.jobs.index(job), i)
        tag = row.get('upload')
        require(type(tag) is dict and set(tag) == {'job', 'lane', 'iteration', 'indexed', 'primary', 'arena'}
                and (tag['job'], tag['lane'], tag['iteration']) == (job, lane, i)
                and type(tag['iteration']) is int and tag['indexed'] is indexed, 'Wrong input assignment')
        updates = [r for r in row['log'] if 'iteration' in r]
        games = 2 if smoke else 432
        require(len(updates) == 1 and updates[0]['iteration'] == i and updates[0]['games'] == games
                and updates[0]['teacher_free'] is True, 'Wrong training receipt')
        arena, stats = tag['arena'], tag['primary']
        require(type(arena) is dict and arena['games'] == games
                and all(type(arena[k]) is int and arena[k] > 0 for k in ('batches', 'neural_steps'))
                and (smoke or type(arena.get('upload_bytes')) is int and arena['upload_bytes'] > 0),
                'Missing primary statistics')
        if not indexed:
            require(stats is None, 'Indexed receipt on stock primary')
        else:
            require(type(stats) is dict
                    and set(stats) == {'frames', 'rows', 'cold', 'dynamic', 'indexed', 'indexed_bytes', 'upload_bytes'}
                    and all(type(v) is int and v >= 0 for v in stats.values())
                    and stats['frames'] == arena['batches'] > 0
                    and stats['rows'] == arena['neural_steps'] == stats['cold']+stats['dynamic']+stats['indexed']
                    and stats['indexed'] > 0 and 0 < stats['indexed_bytes'] <= stats['upload_bytes']
                    == arena['upload_bytes'], 'Missing or inconsistent upload evidence')
        return tag

    def verify_receipt(self, path, row, *, smoke=False):
        require(re.fullmatch(r'[0-9]{4}\.ready\.json', path.name), 'Wrong upload receipt')
        return self.verify_marker(row, path.parent.parent.name, path.parent.name, int(path.name[:4]), smoke=smoke)

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=False):
        import early_duplex
        info = queue.read(folder/'run.json')
        require(type(slot) is int and slot in (0, 1) and info['serial'] is False
                and info['rounds'] == (4 if info['smoke'] else 40), 'Wrong duplex schedule')
        lane = Path(info['commands'][slot][1])
        job = lane.parent.name
        device = self.jobs.index(job)
        start = info['starts'][slot]
        require(lane.name == LANES[slot] and type(start) is int and 0 <= start <= info['rounds'],
                'Wrong upload start')
        for i in range(start):
            path = lane/f'{i:04d}.ready.json'
            self.verify_receipt(path, queue.read(path), smoke=info['smoke'])

        base, publish, gate = early_duplex.EarlyGate, queue.receipt, None
        pending = {}

        class Gate(base):
            def __init__(self, *args, **kwargs):
                nonlocal gate
                super().__init__(*args, **kwargs)
                require(gate is None and self.slot == slot and self.index == 2*start+slot, 'Wrong upload cursor')
                gate = self
                if streamed:
                    # Only here has the child selected the sealed learner's
                    # import path. E841 bypasses the original Resident hook.
                    # The final credited sequence is ready after TS repairs.
                    # CompactResident subclasses Resident. Bind the class
                    # before duplex_worker wraps the dense constructor.
                    import streaming_resident
                    import stream_epoch
                    prepare = stream_epoch.prepare

                    def stage(*args, **kwargs):
                        self.event('collected')
                        self.event('learning')
                        return prepare(*args, **kwargs)

                    hooks.enter_context(patch.object(stream_epoch, 'prepare', stage))

            def play(self, original, *args, simulator, **kwargs):
                if not simulator.shadow:
                    return super().play(original, *args, simulator=simulator, **kwargs)
                i = self.index//2
                require(not pending, 'Previous upload not committed')
                # Native's runpy logger receives only native.py output.
                # Preserve the arena's separate line and also bind its
                # primary counters to this ready marker before any retry.
                import arena
                records = []
                emit = getattr(arena, 'print', print)
                def report(line, **kw):
                    emit(line, **kw)
                    records.append(json.loads(line)['arena'])
                with patch.object(arena, 'print', report, create=True):
                    if enabled(device, i):
                        result, proof = primary(simulator, super().play, (original, *args), kwargs)
                    else:
                        result, proof = super().play(original, *args, simulator=simulator, **kwargs), None
                require(len(records) == 1, 'Missing primary arena clock')
                pending[i] = proof, records[0]
                return result

        def checked(path, row):
            require(gate is not None and gate.step == 3 and 'upload' not in row
                    and 'verified' in gate.windows[gate.index], 'Unverified primary')
            i = gate.index//2
            require(path == lane/f'{i:04d}.ready.json' and set(pending) == {i}, 'Missing primary')
            proof, arena = pending.pop(i)
            tag = dict(job=job, lane=lane.name, iteration=i, indexed=enabled(device, i), primary=proof, arena=arena)
            tagged = dict(row, upload=tag)
            self.verify_receipt(path, tagged, smoke=info['smoke'])
            publish(path, tagged)

        with (ExitStack() as hooks, patch.object(early_duplex, 'EarlyGate', Gate), early_duplex.install(),
              patch.object(queue, 'receipt', checked)):
            yield
        require(not pending, 'Uncommitted primary')

    def verify_archive(self, job, files):
        from native_dispatch import dispatch
        evidence = {}
        for slot, lane in enumerate(LANES):
            for i in range(40):
                stem = f'{lane}/{i:04d}'
                row = json.loads(files[stem+'.ready.json'])
                tag = self.verify_marker(row, job, lane, i)
                tape = next((files[stem+s] for s in ('.provisional.json', '.disputed.json', '.choices.json')
                             if stem+s in files), None)
                require(tape is not None, 'Missing primary tape')
                lengths = [len(m) for m in json.loads(tape)]
                arena = tag['arena']
                require(len(lengths) == 432 and arena['games'] == 432 and sum(lengths) == arena['neural_steps']
                        and len(dispatch(lengths, 384)) == arena['batches'], 'Wrong primary tape')
                evidence[2*i+slot] = tag
        return evidence

    def blocks(self, job, files, clock):
        # Call only after duplex_clock.verify. Measure the two overlapping
        # learners once, at the second save of each pair.
        evidence = self.verify_archive(job, files)
        saves = {}
        for run in clock['runs']:
            require(run['start_iteration'] == 0 and run['end_iteration'] == 40, 'Restarted upload run')
            for event in run['events']:
                if event['event'] == 'saved':
                    j = event['index']
                    require(j not in saves and j % 2 == run['slot'], 'Misassigned save')
                    saves[j] = event['clock']
        require(set(saves) == set(range(80)) and all(isfinite(t) and (not i or saves[i-1] < t)
                                                    for i, t in saves.items()), 'Invalid save order')
        return [dict(start=i, indexed=evidence[2*i]['indexed'], games=8*432, seconds=saves[2*i+7]-saves[2*i-1],
                     interior_games=6*432, interior_s=saves[2*i+7]-saves[2*i+1]) for i in range(8, 40, 4)]
