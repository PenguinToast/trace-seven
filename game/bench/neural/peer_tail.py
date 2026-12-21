"""E1038. How does one training job run after its partner finishes?

Run peer_tail.py ATTEMPT... from the operator game directory with -IB.
Compare save intervals to the nearest earlier intervals from the same
job, lane, arm, verifier and position in the crossover block. Exclude any interval
touching the other job's finish. This is a post hoc sensitivity check
on a selected tail. Never replace the full paired throughput estimate.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gate_activity as gate
from checkpoint_window import regular, require


def match(samples, peer_end, *, updates=16):
    """Pair without replacement. Require a complete earlier comparison."""
    pools = {}
    pairs = []
    for row in samples:
        key = row['arm'], row['compact'], row['index'] % updates
        if row['end'] < peer_end:
            pools.setdefault(key, []).append(row)
        elif row['start'] > peer_end:
            require(pools.get(key), 'No earlier shared comparison')
            pairs.append((pools[key].pop(), row))
    return pairs


def summary(rows):
    seconds = sum(r['end']-r['start'] for r in rows)
    return dict(n=len(rows), seconds=seconds, games_h=len(rows)*432*3600/seconds,
                choices_s=sum(r['choices'] for r in rows)/seconds,
                indices=[r['index'] for r in rows], active=sum(r['active'] for r in rows),
                polls=sum(r['polls'] for r in rows))


def phases(pairs, peer_end):
    """Require the same child's entire update to have one concurrency level."""
    clean = [(a, b) for a, b in pairs if a['both'] and b['solo'] and b['previous'] > peer_end]
    result = dict(count=len(clean))
    if clean:
        for name, rows in zip(('shared', 'tail'), zip(*clean), strict=True):
            result[name] = dict(summary(rows),
                                per_update={key: sum(r['metrics'][key] for r in rows)/len(rows)
                                            for key in ('native_ex_wait', 'recovery', 'audit_tail', 'credit',
                                                        'staging_ex_wait', 'ppo', 'save')})
    return result


def report(attempt):
    require(attempt.resolve(strict=True) == attempt, 'Invalid deployment')
    reader, group, arms = gate.course(attempt.parent.name)
    updates = 2*gate.block_rounds(arms[1])
    raw = regular(attempt/(group+'.verified.json')).read_bytes()
    proof = json.loads(raw)
    require(proof['games'] == 414720 and proof['pooled']
            and proof == json.loads(json.dumps(reader.report(attempt), allow_nan=False)),
            'Unexpected result or interrupted worker')
    trace = regular(attempt/'load.jsonl').read_bytes()
    deploy = json.loads(regular(attempt/'deployed.json').read_bytes())
    spec = reader.protocol()
    header, ticks, limit = gate.activity.monitor(trace, deploy, spec.launch, attempt.name)
    jobs = []
    for device, clock, files in gate.activity._devices(attempt, proof, spec):
        origin = clock['unix_start']-clock['start']-header['start_unix']
        finish = origin+clock['end']
        require(0 <= origin+clock['start'] < finish <= limit, 'Unmonitored interval')
        blocks = gate.blocks_for(reader, group, files, device, clock)
        gate.windows(clock, blocks, arms[1], arms, False)
        stamp = {e['index']: origin+e['clock'] for r in clock['runs']
                 for e in r['events'] if e['event'] == 'saved'}
        indices = [2*i+r['slot'] for r in clock['runs'] for i in range(240)]
        metrics = dict(zip(indices, gate.activity.curve_phases.measurements(clock, files), strict=True))
        require(set(metrics) == set(range(480)), 'Incomplete training metrics')
        alone = [i == device['slot'] for i in range(2)]
        samples = []
        for block in blocks:
            j = 2*block['start']
            for k in range(j, j+updates):
                log = json.loads(files[f'lane{k%2}/{k//2:04d}.ready.json'])['log']
                update, = [e for e in log if 'iteration' in e]
                require(update['iteration'] == k//2 and update['games'] == 432, 'Changed update')
                a, b = stamp[k-1], stamp[k]
                polls = [m['busy'] for _, m in ticks if a <= m['t'] < b]
                # A child trains alternate updates. Its work can begin
                # before its sibling saves. Inspect the entire child span.
                span = [m['busy'] for _, m in ticks if stamp[k-2] <= m['t'] < b]
                samples.append(dict(index=k, start=a, end=b, arm=block[arms[1]],
                                    previous=stamp[k-2], metrics=metrics[k],
                                    both=bool(span) and all(v == [True, True] for v in span),
                                    solo=bool(span) and all(v == alone for v in span),
                                    compact=block.get('compact'), choices=update['decisions'], polls=len(polls),
                                    active=polls.count([True, True])))
            require(sum(r['choices'] for r in samples[-updates:]) == block['decisions'], 'Changed choices')
        jobs.append((finish, device['job'], samples))
    (early, _, a), (late, name, b) = sorted(jobs)
    require(all(x['arm'] != y['arm'] for x, y in zip(a, b, strict=True)), 'Inconsistent arms')
    pairs = match(b, early, updates=updates)
    result = dict(group=group, report=sha256(raw).hexdigest(), load=sha256(trace).hexdigest(),
                  last=name, difference_s=late-early, pairs=len(pairs), phases=phases(pairs, early))
    if pairs:
        prior, tail = (summary(list(rows)) for rows in zip(*pairs))
        result.update(shared=prior, tail=tail, games_ratio=tail['games_h']/prior['games_h'],
                      choices_ratio=tail['choices_s']/prior['choices_s'])
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', nargs='+', type=Path)
    for path in cli.parse_args().attempt:
        print(json.dumps(report(path.absolute()), allow_nan=False), flush=True)
