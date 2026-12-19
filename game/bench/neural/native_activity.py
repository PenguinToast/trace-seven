"""Attribute dual monitor polls to verified E344/E367 intervals.

Use the worker's archive mtimes. All clocks must be from a single live
attempt per arm. A snapshot restore can preserve playing-strength evidence
without preserving useful phase timings.
"""
import json
from math import isfinite

from dual_report import require
from native_load import intervals
from training_phases import bounded, slot_load


def windows(files, stamps, order, rounds):
    """Bound every update separately, allowing arbitrary overhead at either edge."""
    phases = {'native': [], 'ppo': [], 'panel': [], 'training': []}
    previous = 0.

    def add(label, begin, end):
        nonlocal previous
        require(all(isfinite(t) for t in (begin, end)) and 0 < begin < end and previous <= begin,
                'Nonmonotone training or evaluation clock')
        phases[label].append(dict(start=begin, end=end))
        previous = end

    def panel(name):
        add('panel', stamps[name+'/plan.json'], stamps[name+'/report.json'])

    panel('full')
    panel('direct')
    for arm in order:
        begin = start = stamps[arm+'/args.json']
        segment, last_wall = None, None
        for i in range(rounds):
            key = f'{arm}/{i:04d}.ready.json'
            ready = json.loads(files[key])
            if i == 0:
                segment = ready['segment']
            require(ready['segment'] == segment, 'Restarted training clock')
            end = stamps[key]
            wall = ready['wall_s']
            require(isfinite(wall) and 0 < end - start <= wall + .02 and (
                last_wall is None or abs((end - start) - (wall - last_wall)) <= .02),
                'Unrelated trainer and archive clocks')
            last_wall = wall
            timer, = [r for r in ready['log'] if 'total_s' in r]
            check, = [r for r in ready['log'] if 'verified' in r]
            # Compensate for filesystem timestamp granularity at either edge.
            # Avoid using the extra margin in more than one adjacent phase.
            block = dict(start=start-.01, end=end+.01)
            for span in bounded(block, intervals([timer], [check]), {'native', 'ppo'}):
                phases[span['phase']].append(span)
            start = end
        add('training', begin, end)
        panel(arm+'-after')
    for arm in order:
        panel(arm+'-mid')
    return phases


def panel_work(files, order, games):
    """Account for cold controls and warm cache hits outside the training clock."""
    panels = ['full', 'direct'] + [arm+suffix for suffix in ('-after', '-mid') for arm in order]
    costs = {}
    for rival in ('guarded', 'past', 'medium', 'hard'):
        controls = games if rival == 'hard' else 2*games
        sums = {}
        for panel in panels:
            log = [json.loads(line) for line in files[f'{panel}/{rival}.log'].splitlines()]
            receipt, = [r for r in log if 'control_cache_hits' in r]
            hits = receipt['control_cache_hits']
            arenas = [r['arena'] for r in log if 'arena' in r]
            require(receipt['challenger_games'] == 2*games and receipt['control_games'] == controls
                    and hits in (0, controls)
                    and [a['games'] for a in arenas] == ([] if hits else [controls]) + [2*games],
                    'Unexpected panel work or cached controls')
            for i, arena in enumerate(reversed(arenas)):
                group = sums.setdefault('control' if i else 'candidate', {})
                for key in ('games', 'seconds', 'batches', 'neural_steps', 'read_s', 'pack_s',
                            'inference_s', 'sample_record_s'):
                    n = arena[key]
                    require(type(n) in (float, int) and isfinite(n) and n >= 0, 'Invalid arena cost')
                    group[key] = group.get(key, 0) + n
            sums['cache_hits'] = sums.get('cache_hits', 0) + hits
        costs[rival] = sums
    return costs


def measure(path, slot, phases):
    """Summarize only interior polls, never interpolate through missing data."""
    stats = {}
    for name, spans in phases.items():
        require(spans, 'No attributable '+name+' windows')
        data = slot_load(path, [dict(slot=slot, blocks=spans)], slot, interior=True)
        require(data['samples'] > 0, 'No interior '+name+' polls')
        stats[name] = dict(samples=data['samples'], seconds=sum(s['end']-s['start'] for s in spans),
                           gpu=data['gpu'])
    require(stats['native']['samples'] + stats['ppo']['samples'] <= stats['training']['samples'],
            'Inconsistent GPU sample counts')
    return stats
