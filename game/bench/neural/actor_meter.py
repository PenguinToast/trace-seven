"""Offline batch evidence and live primary-actor timing. Collect no player inputs."""
from collections import Counter
import hashlib
import math
from struct import Struct


# Width bounds are inclusive. All measurements refer to actual policy rows.
LIMITS = (1, 8, 32, 63, 128, 256, 384)
TIMERS = ('read_s', 'pack_s', 'inference_s', 'sample_record_s', 'overlap_work_s')
SHAPE = Struct('<3I')
COUNTS = ('batches', 'neural_steps', 'upload_bytes', 'readback_bytes', 'captures')
BANDS = {'first_or_capture': (1, None), 'larger': (LIMITS[-1]+1, None)}
BANDS.update({str(hi): (lo+1, hi) for lo, hi in zip((0, *LIMITS[:-1]), LIMITS, strict=True)})


class Meter:
    """Measure deltas of the actor's existing clocks. Never inspect or store card features."""

    def __init__(self):
        self.totals = Counter()
        self.groups = {}
        self.frames = hashlib.sha256()
        self.first = True

    def observe(self, shape, cumulative, upload, captures):
        n, board, menu = shape
        if min(shape) < 1 or captures not in (0, 1):
            raise ValueError('Invalid actor graph or batch shape')
        current = {k: cumulative[k] for k in (*TIMERS, 'batches', 'neural_steps', 'readback_bytes')}
        current['upload_bytes'] = upload
        row = {k: v - self.totals[k] for k, v in current.items()}
        if (row['batches'] != 1 or row['neural_steps'] != n or
                any(not math.isfinite(v) or v < 0 for v in row.values())):
            raise ValueError('Noncontiguous actor clocks')
        self.totals = Counter(current)
        self.frames.update(SHAPE.pack(*shape))
        # Cold actor creation and new captures are included in the process
        # wall and reported separately from warm frames at the same widths.
        band = next((str(limit) for limit in LIMITS if n <= limit), 'larger')
        if self.first or captures:
            band = 'first_or_capture'
        self.first = False
        self.groups.setdefault(band, Counter()).update(row, captures=captures)

    def result(self, mode):
        if self.first:
            raise ValueError('Missing primary actor decisions')
        return dict(mode=mode, dispatch=self.frames.hexdigest(), bands=self.groups)


def measurements(records, mode, rounds):
    """Cross-check bands against each primary arena record. Never count a repair as a second update."""
    bands, dispatch = {}, []
    pending = False
    for index, row in enumerate(records):
        if 'actor' in row:
            if pending or not index or 'arena' not in records[index-1]:
                raise ValueError('Misplaced primary actor measurements')
            actor, stats = row['actor'], records[index-1]['arena']
            if (actor['mode'] != mode or 'first_or_capture' not in actor['bands']
                    or len(bytes.fromhex(actor['dispatch'])) != 32):
                raise ValueError('Invalid actor treatment or shape digest')
            total = Counter()
            for name, group in actor['bands'].items():
                if (name not in BANDS or set(group) != {*TIMERS, *COUNTS}
                        or any(type(group[k]) is not int for k in COUNTS)
                        or any(type(v) not in (int, float) or not math.isfinite(v) or v < 0 for v in group.values())
                        or not group['batches']):
                    raise ValueError('Invalid batch counters')
                low, high = BANDS[name]
                calls, rows = group['batches'], group['neural_steps']
                if (rows < low*calls or (high and rows > high*calls)
                        or (name == 'first_or_capture' and calls - group['captures'] not in (0, 1))
                        or (name != 'first_or_capture' and group['captures'])):
                    raise ValueError('Invalid batch width or graph capture')
                total.update(group)
                bands.setdefault(name, Counter()).update(group)
            if any(total[k] != stats[k] for k in ('batches', 'neural_steps', 'upload_bytes', 'readback_bytes')):
                raise ValueError('Incomplete actor frames')
            # The final result-only read has no call to the network.
            if (total['read_s'] > stats['read_s'] + .000051 or
                    any(abs(total[k] - stats[k]) > .000051 for k in TIMERS if k != 'read_s')):
                raise ValueError('Mismatched actor timing')
            dispatch.append(actor['dispatch'])
            pending = True
        if 'graphs' in row and row['oom']:
            raise ValueError('Out of memory while capturing actor graphs')
        if 'iteration' in row:
            if not pending or row['iteration'] != len(dispatch)-1:
                raise ValueError('Missing per-update actor measurements')
            pending = False
    if pending or len(dispatch) != rounds:
        raise ValueError('Incomplete actor benchmark')
    return dict(mode=mode, dispatch=dispatch, bands=bands)


def compare(first, second):
    if ({first['mode'], second['mode']} != {'stock', 'actor'}
            or first['dispatch'] != second['dispatch'] or first['bands'].keys() != second['bands'].keys()):
        raise ValueError('Actor comparison changed dispatch')
    for name, group in first['bands'].items():
        if any(group[k] != second['bands'][name][k] for k in COUNTS):
            raise ValueError('Actor comparison changed transfers or graph captures')


def graph_activity(records, rounds):
    """Reconcile cumulative CUDA counters with every rollout, including repairs.

    Capturing a new shape also replays it on that same call. Repair calls
    share the cache but do not belong to the primary actor's width bands.
    """
    previous = Counter()
    result = []
    arenas = []
    primary = snapshot = None
    for row in records:
        if 'arena' in row:
            calls = row['arena']['batches']
            if snapshot is not None or type(calls) is not int or calls <= 0:
                raise ValueError('Unexpected CUDA batch count or order')
            arenas.append(calls)
        if 'actor' in row:
            if len(arenas) != 1 or primary is not None or snapshot is not None:
                raise ValueError('Missing or duplicate primary arena')
            primary = row['actor']['bands']['first_or_capture']['captures']
        if 'graphs' in row:
            if (primary is None or snapshot is not None or row['oom'] != 0
                    or any(type(row[k]) is not int or row[k] < previous[k]
                           for k in ('graphs', 'replays', 'dynamic'))):
                raise ValueError('Invalid cumulative graph counters')
            current = Counter({k: row[k] for k in ('graphs', 'replays', 'dynamic')})
            new = current - previous
            repairs = sum(arenas[1:])
            if (new['replays'] + new['dynamic'] != sum(arenas)
                    or not primary <= new['graphs'] <= min(new['replays'], primary + repairs)):
                raise ValueError('CUDA activity differs from rollout batches')
            snapshot = dict(captures=new['graphs'], replays=new['replays'], dynamic=new['dynamic'],
                            repair_batches=repairs)
            previous = current
        if 'iteration' in row:
            if snapshot is None or row['iteration'] != len(result):
                raise ValueError('Missing graph activity for update')
            result.append(snapshot)
            arenas = []
            primary = snapshot = None
    if arenas or len(result) != rounds:
        raise ValueError('Incomplete graph activity')
    return result


def batch_cost(bands):
    """Disjoint primary call costs. Hashing overlaps the inference timer."""
    costs = {k: Counter() for k in ('first_or_capture', 'below64', 'at_least64')}
    for name, band in bands.items():
        key = name if name == 'first_or_capture' else 'below64' if BANDS[name][0] < 64 else 'at_least64'
        costs[key].update(band)
    for group in costs.values():
        group['timed_s'] = math.fsum(group[k] for k in TIMERS if k != 'overlap_work_s')
    return costs
