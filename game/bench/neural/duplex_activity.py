"""Sample device activity by concurrent host phases on a verified local clock.

Run from game/ with the same local timezone as the nvidia-smi recorder.
For example, duplex_activity.py .neural/extended-e689/graph
These descriptive samples cannot identify kernel stalls, utilization of
individual compute units or which process submitted a particular kernel.
"""
import argparse
from bisect import bisect_right
from collections import defaultdict
from datetime import datetime
import json
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from duplex_clock import PHASES
from stream_fixture import require


def phases(events, timers, slot, start, stop):
    """Estimate pass boundaries from learner durations ending at the save gate."""
    edges, states = [], ['']
    require(len(events) == 4*len(timers) > 0, 'Incomplete phase log')
    for i, timer in enumerate(timers, start):
        group = events[4*(i-start):4*(i-start+1)]
        require(tuple(e['event'] for e in group) == PHASES
                and all(e['index'] == 2*i+slot for e in group), 'Wrong phase sequence')
        collect, released, stage, saved = (e['clock'] for e in group)
        epochs = timer['epochs_s']
        require(len(epochs) == 2 and min(epochs) > 0 and timer['save_s'] > 0, 'Wrong update timers')
        save = saved - timer['save_s']
        learn = save - sum(epochs)
        require((not edges or edges[-1] <= collect) and collect <= released <= stage <= learn < save < saved <= stop,
                'Inconsistent gate and learner clocks')
        edges.extend((collect, released, stage, learn, save, saved))
        states.extend(('rollout', 'tail', 'stage', 'ppo', 'save', ''))
    return lambda t: states[bisect_right(edges, t)]


def summarize(samples, lanes, shift):
    groups = defaultdict(list)
    for t, activity in samples:
        pair = sorted(p for lane in lanes if (p := lane(t-shift)))
        require(len(pair) < 2 or pair[0] != pair[1] or pair[0] == 'tail', 'Concurrent exclusive phases')
        groups['+'.join(pair) or 'outside'].append(activity)
    gap = sum(100-a for t, a in samples)
    require(gap > 0, 'No observed activity gap')
    return {k: dict(samples=len(group), mean=statistics.mean(group),
                    gap_fraction=sum(100-a for a in group)/gap) for k, group in sorted(groups.items())}


def report(folder):
    clock = json.loads((folder/'clock.json').read_bytes())
    end = json.loads((folder/'finish.json').read_bytes())
    require(abs((end['unix_end']-clock['unix_start'])-(end['end']-clock['start'])) < .1
            and clock['tail_release'] and not clock['serial'], 'Unexpected clock')
    lanes = []
    for slot, arm in enumerate('ab'):
        events = list(map(json.loads, (folder/f'{slot}.jsonl').read_bytes().splitlines()))
        logs = map(json.loads, (folder/(arm+'-graph.log')).read_bytes().splitlines())
        timers = [r for r in logs if 'total_s' in r]
        start = clock['starts'][slot]
        require(len(timers) == clock['rounds']-start, 'Incomplete run')
        lanes.append(phases(events, timers, slot, start, end['end']))
    samples = []
    for line in (folder/'gpu.csv').read_text().splitlines():
        stamp, gpu, _, _ = line.split(',')
        wall = datetime.strptime(stamp, '%Y/%m/%d %H:%M:%S.%f').timestamp()
        t = clock['start'] + (wall - clock['unix_start'])
        require(0 <= float(gpu) <= 100 and (not samples or 0 < t-samples[-1][0] < 2), 'Bad sample or gap')
        samples.append((t, float(gpu)))
    require(abs(samples[0][0]-clock['start']) < 1 and abs(samples[-1][0]-end['end']) < 2,
            'Samples do not cover the local clock')
    return {s: summarize(samples, lanes, s) for s in (.25, 0., .5)}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False))
