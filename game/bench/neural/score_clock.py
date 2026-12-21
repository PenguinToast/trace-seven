"""E943. Separate the frozen CPU scorer's challenger clocks from cache fills.

Run from game/ with the operator .neural path. The four windows select
specific completed opponent logs, independent of later scoring or copied
file timestamps. The rates are per active arena second, not joint wall
throughput. Optional --replicas DIR checks two isolated warm Guarded runs
under DIR/{relay-a,relay-b} against their original ordered results.
"""
import argparse
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path


ORDER = ('guarded', 'past', 'medium', 'hard')
RELAY = 'relay-field-e859'
STRIDE = 'stride-field-e900'


def challenger(rows, rival, cold):
    """In the locked CPU eval, a cold control arena precedes the challenger."""
    device, = [r for r in rows if 'device' in r]
    cache, = [r for r in rows if 'control_cache_hits' in r]
    arenas = [r['arena'] for r in rows if 'arena' in r]
    n = 144 if rival == 'hard' else 288
    if not (device['device'] == 'cpu' and cache['control_games'] == n
            and cache['control_cache_hits'] == (0 if cold else n)
            and cache['challenger_games'] == 288 and cache['control_reference']
            and [a['games'] for a in arenas] == ([n, 288] if cold else [288])
            and [(r['side'], r['opponent'], r['pairs']) for r in rows if 'side' in r]
            == [('corp', rival, 144), ('runner', rival, 144)]):
        raise ValueError('Unexpected panel, control reuse or challenger coverage')
    a = arenas[-1]
    if not (a['workers'] == 6 and a['parallel'] == 144 and a['batches'] > 0
            and a['neural_steps'] > 0 and rows[-1].get('peak_MiB', False) is None
            and 'seconds' in rows[-1] and isfinite(rows[-1]['seconds']) and rows[-1]['seconds'] >= a['seconds'] > 0
            and all(0 <= a[k] <= a['seconds'] for k in ('inference_s', 'read_s', 'pack_s'))):
        raise ValueError('Invalid CPU arena clock')
    return dict(a, total_s=rows[-1]['seconds'], reference=cache['control_reference'], control_games=n)


def read(path, cold=False):
    return challenger([json.loads(line) for line in path.read_bytes().splitlines()], path.stem, cold)


def summary(arenas):
    def total(key):
        return sum(a[key] for a in arenas)
    seconds, steps, inference = total('seconds'), total('neural_steps'), total('inference_s')
    return dict(arenas=len(arenas), games=total('games'), neural_steps=steps,
                arena_s=round(seconds, 3), inference_s=round(inference, 3),
                read_s=round(total('read_s'), 3), pack_s=round(total('pack_s'), 3),
                mean_batch=round(steps/total('batches'), 2),
                inference_ms_per_decision=round(1000*inference/steps, 3),
                inference_pct=round(100*inference/seconds, 2),
                decisions_per_arena_s=round(steps/seconds, 2))


def windows(root):
    # E900 began during the final two E859 lane0 Hard opponents.
    def group(field, lane, age, rivals):
        for suffix in 'ab':
            job = field.split('-')[0]+'-'+suffix
            for rival in rivals:
                path = root/field/job/f'lane{lane}-{age}'/(rival+'.log')
                yield read(path, cold=(lane == age == 0))

    result = {}
    for age in (0, 120):
        result[f'relay_{age}'] = summary([a for lane in (0, 1) for a in group(RELAY, lane, age, ORDER)])
    result['relay_240_before_stride'] = summary(list(group(RELAY, 0, 240, ORDER[:3])))
    result['relay_and_stride'] = summary([*group(RELAY, 0, 240, ('hard',)),
                                          *group(RELAY, 1, 240, ORDER[:2]),
                                          *group(STRIDE, 0, 0, ORDER[:2])])
    return result


def paired(before, after, data, rerun):
    for k in ('reference', 'games', 'steps', 'neural_steps', 'batches', 'max_batch', 'control_games'):
        if before[k] != after[k]:
            raise ValueError(f'Changed control or workload {k}')
    count = before['games']+before['control_games']
    if len(data.splitlines()) != count or data != rerun:
        raise ValueError('Changed ordered evaluation results')
    return dict(rows=count, sha256=sha256(data).hexdigest(), original=summary([before]),
                replica=summary([after]), original_total_s=before['total_s'],
                replica_total_s=after['total_s'], arena_speedup=round(before['seconds']/after['seconds'], 3))


def compare(original, replica):
    left, right = original.with_suffix('.jsonl'), replica.with_suffix('.jsonl')
    if original.samefile(replica) or left.samefile(right):
        raise ValueError('Replica must be separate')
    return paired(read(original), read(replica), left.read_bytes(), right.read_bytes())


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('root', nargs='?', type=Path, default=Path('.neural'))
    cli.add_argument('--replicas', type=Path)
    args = cli.parse_args()
    report = windows(args.root)
    if args.replicas:
        report['guarded'] = {
            job: compare(args.root/RELAY/job/'lane0-240'/'guarded.log', args.replicas/job/'guarded.log')
            for job in ('relay-a', 'relay-b')}
    print(json.dumps(report, allow_nan=False, indent=2))
