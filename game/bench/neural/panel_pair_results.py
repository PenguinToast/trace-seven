"""E379 terminal evidence, without extracting or deserializing model weights.

From game/ run python -B bench/neural/panel_pair_results.py ATTEMPT [--controller LOG].
Only a complete pair of uninterrupted runs on each device earns a pooled clock.
"""
import argparse
from dataclasses import replace
import json
from math import fsum
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
from cycle_results import _activity, _hash, AUDIT_TIMES
from dual_report import require
from duplex_evidence import _recovery
import heads_replicates as heads
from panel_overlap_clock import measure
import panel_pair_plan as plan
from queue_panel_pair import PAIRS, SCRIPTS
from scorecard import FINAL
from training_phases import slot_load


# E367 policy_probe.ts --seed NAME --rounds 4 --shards 1 --shard 0
WORKLOADS = {
    'panel-a': '6655aa277f480d0b3ad9bc1ae3565e0fffab79b1bcc8db61a2e2df9d2795f877',
    'panel-b': 'deb9b84b53f397bd0436823df13cb30a56ed0aedbaf442a2ebf4b3bf116436de',
}
# Both modes use the ordinary two-pass, no-prefill control from the sample recipe.
PROTOCOL = replace(plan.HORIZON, key='sample', root=plan.TARGET.name, rounds=4,
                   arms={'serial': {}, 'overlap': {}}, seeds={k: v[0] for k, v in PAIRS.items()},
                   manifest=plan.PLAN, launch=plan.LAUNCH)


def _commit(files, key, spec, timing):
    """After bounded.training verifies all raw artifacts, compare deterministic fields."""
    row = json.loads(files[key+'.ready.json'])
    log = row['log']
    verified, = (r for r in log if 'verified' in r)
    update, = (r for r in log if 'iteration' in r)
    epochs = [r['ppo'] for r in log if 'ppo' in r]
    timer = log[-1]
    events = [r.keys() & {'verified', 'iteration', 'ppo', 'total_s'} for r in log]
    require([e for e in events if e] == [{'verified'}, {'iteration'}, {'ppo'}, {'ppo'}, {'total_s'}],
            key+' out-of-order update')
    _recovery(files, key, spec, verified)
    end = row['segment'] + row['wall_s']
    expected = dict(i=update['iteration'], start=end-timer['total_s'], end=end,
                    games=update['games'], decisions=update['decisions'], ppo_s=fsum(timer['epochs_s']),
                    **{k: timer[k] for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')})
    require(timing == expected and update['iteration'] == int(key.split('/')[-1])
            and not {'runner_critic', 'uncertainty_gae'} & update.keys(), key+' changed update')
    audit = json.loads(files[key+'.audit.json'])
    for k in AUDIT_TIMES:
        del audit[k]
    del update['decisions_per_second']
    # The output path in args.json and the three audit timings differ by design.
    payload = row['files']
    del payload['args.json'], payload['.audit.json']
    return _hash([payload, audit, update, epochs, timer['reused_credit'],
                  row['shuffle'], row['cpu'], row['cuda']])


def _training(files, hashes, queue, study, order, specs, seed):
    runs, perf = study['runs'], study['performance']
    require(tuple(r['mode'] for r in runs) == order and perf.keys() == PROTOCOL.arms.keys(),
            'Changed panel scheduling order')
    training, proofs = {}, {}
    for run in runs:
        mode = run['mode']
        rows = perf[mode]
        keys = [f'{mode}/{i:04d}' for i in range(len(specs))]
        for suffix in ('.pt', '.ready.json'):
            require({k for k in hashes if k.startswith(mode+'/') and k.endswith(suffix)}
                    == {key+suffix for key in keys}, mode+' stale or missing artifacts')
        require(len({hashes[key+'.pt'] for key in keys} | {hashes['scratch.pt']}) == len(keys)+1
                and rows['wall_s'] == json.loads(files[keys[-1]+'.ready.json'])['wall_s'],
                mode+' repeated checkpoint or incorrect training wall')
        stats, _ = bounded.training(files, hashes, queue, mode, rows, specs, seed, protocol=PROTOCOL)
        training[mode] = {k: stats[k] for k in ('games', 'decisions', 'updates', 'epochs', 'segments',
                                               'replayed', 'disputed', 'reused_credit_rounds')}
        proofs[mode] = [_commit(files, key, spec, timing)
                        for key, spec, timing in zip(keys, specs, run['updates'], strict=True)]
    require(proofs['serial'] == proofs['overlap'], 'Different training updates, actions, audits or RNG')
    return training, proofs['serial']


def _hits(files, name, games=heads.GAMES, *, first='full'):
    hits = 0
    for opponent in FINAL:
        rows = [json.loads(line) for line in files[f'{name}/{opponent}.log'].splitlines()]
        receipt, = (r for r in rows if 'control_cache_hits' in r)
        n = receipt['control_cache_hits']
        count = games if opponent == 'hard' else 2*games
        require(receipt['control_games'] == count and receipt['challenger_games'] == 2*games
                and n in (0, count) and (name == first or n == count)
                and [r['arena']['games'] for r in rows if 'arena' in r]
                == ([] if n else [count])+[2*games], name+' changed control or challenger workload')
        hits += n
    return hits


def checked_panel(files, cache, queue, name, path, sha, protocol):
    root = queue['args'][0]
    deals = Path(root).name+'-dev'
    if protocol.root == 'cloud-late-e834':
        from queue_late import DEALS
        deals = DEALS[Path(root).name]
    cmd = ['--pool', 'dev', '--checkpoint', path, '--games', '144', '--deals', deals,
           '--workers', '12', '--parallel', '144', '--baseline', 'hard', '--runtime', 'bun',
           '--groups', '1', '--control-cache', root+'-controls', '--temperature', '0.6',
           '--max-steps', '6000', '--sample', '--manual', '--binary', '--profile', '--headless',
           '--deterministic']
    expected = dict(common=cmd, checkpoint=sha, past=queue['past'], opponents=list(FINAL))
    if name != 'full':
        cmd.append('--compact')
        expected['profiles'] = {'net': bounded.PROFILE}
    require(json.loads(files[name+'/plan.json']) == expected, name+' changed panel')
    return heads.panel(files, name, sha, queue['past'], deals, protocol,
                       profile=bounded.PROFILE, cache_hashes=cache)


def _panels(files, hashes, cache, queue, study):
    args = queue['args']
    root = args[0]
    reference = args[args.index('--scratch')+1]
    checkpoints = {'full': (reference, queue['parent']),
                   'serial-direct': (root+'/scratch.pt', hashes['scratch.pt']),
                   'overlap-direct': (root+'/scratch.pt', hashes['scratch.pt']),
                   'after': (root+'/serial/0003.pt', hashes['serial/0003.pt'])}
    require(len(cache) == len(FINAL) and study['hits'] == [_hits(files, n) for n in checkpoints],
            'Wrong cache or hit counts')
    panels = {}
    for name, (path, sha) in checkpoints.items():
        panels[name] = checked_panel(files, cache, queue, name, path, sha, PROTOCOL)
    require(all(hashes['serial-direct/'+o+'.jsonl'] == hashes['overlap-direct/'+o+'.jsonl'] for o in FINAL),
            'Changed direct games under overlap')
    changes = {label: list(heads.compare(panels[prior], panels['after']))
               for label, prior in [('full', 'full'), ('direct', 'serial-direct')]}
    require(changes == study['changes'], 'Inconsistent paired development outcomes')
    return changes


def _clock(study, files, order, *, smoke=False):
    runs = study['runs']
    for r in [study['full'], *runs, study['after']]:
        name = r['mode'] + ('-direct' if r['mode'] in order else '')
        require(json.loads(files[name+'/timer.json']) == {'seconds': r['panel_seconds']}
                and r['start'] <= r['panel'][0] < r['panel'][1] <= r['end']
                and 0 < r['panel_seconds'] <= r['panel'][1]-r['panel'][0]+1e-6, name+' wrong panel timer')
    require(study['full']['mode'] == 'full' and study['full']['end'] <= runs[0]['start']
            and study['after']['mode'] == 'after' and study['after']['start'] >= runs[-1]['end'],
            'Wrong full or endpoint window')
    if study['resumed'] is True:
        require(study['clock'] is None, 'Restored timing is ineligible')
        return None
    clock = measure(runs, order, smoke=smoke)
    require(study['resumed'] is False and clock == study['clock']
            and all(p['timing_segments'] == 1 for p in study['performance'].values()),
            'Changed clock or interrupted training')
    return clock


def _load(path, slot, r):
    window = dict(start=r['unix_start'], end=r['unix_end'])
    data = slot_load(path, [dict(slot=slot, blocks=[window])], slot)
    seconds = r['end'] - r['start']
    require(.85*seconds <= data['sampled_s'] <= seconds+.1, 'Incomplete GPU coverage')
    return data


def inputs(name, slot, args, queue, exp, files, hashes, pins, seed, order, protocol, workloads,
           *, worker=SCRIPTS['native.py'], trial=SCRIPTS['native_trial.py']):
    require(name == list(protocol.seeds)[slot] and queue['args'] == args[1:] and '4090' in queue['device']
            and queue['worker'] == worker == pins[args[0].replace('native_trial.py','native.py')]
            and queue['trial'] == trial == pins[args[0]]
            and queue['parent'] == pins[args[args.index('--scratch')+1]]
            and queue['past'] == pins[args[args.index('--past')+1]]
            and queue['simulator'] == pins[protocol.exe], 'Wrong queue, trainer, device or references')
    expected = dict(parent=queue['parent'], initial=hashes['scratch.pt'], workload=workloads[name],
                    seed=seed, profile='v9-pass', teacher_free=True, order=list(order))
    require(exp == expected and exp['teacher_free'] is True and exp['initial'] != exp['parent']
            and hashes['workload.json'] == workloads[name], 'Changed training inputs')
    return heads.workload(files['workload.json'], name, protocol, links='current')


def device(attempt, job, sha, slot, pins):
    name, args = job['name'], job['args']
    seed, order = PAIRS[name]
    cache = {}
    files, hashes = heads.read_archive(attempt/(name+'.tar.gz'), job, sha, cache_hashes=cache)
    queue, exp, study = (json.loads(files[k+'.json']) for k in ('queue', 'experiment', 'study'))
    specs = inputs(name, slot, args, queue, exp, files, hashes, pins, seed, order, PROTOCOL, WORKLOADS)
    training, proof = _training(files, hashes, queue, study, order, specs, seed)
    changes = _panels(files, hashes, cache, queue, study)
    clock = _clock(study, files, order)
    samples = {r['mode']: _load(attempt/'load.jsonl', slot, r) for r in study['runs']} if clock else {}
    return dict(job=name, slot=slot, archive=sha, seed=seed, order=order, initial=exp['initial'],
                endpoint=hashes['serial/0003.pt'], updates=proof, training=training, changes=changes,
                hits=study['hits'], clock=clock, samples=samples)


def pooled(devices):
    if any(d['clock'] is None for d in devices):
        return None
    modes = {}
    for mode in PROTOCOL.arms:
        rows = [d['clock']['modes'][mode] for d in devices]
        total = {k: sum(r[k] for r in rows) for k in rows[0] if k not in ('games_h', 'voluntary_s')}
        seconds = total.pop('seconds')
        modes[mode] = dict(total, gpu_seconds=seconds, games_h=total['games']*3600/seconds,
                           voluntary_s=total['decisions']/seconds,
                           activity=_activity([d['samples'][mode] for d in devices]))
    return dict(modes=modes, speedup=modes['serial']['gpu_seconds']/modes['overlap']['gpu_seconds'])


def report(attempt, controller=None):
    jobs, pins = heads.plan(attempt.parent, study=PROTOCOL)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=PROTOCOL)
    devices = [device(attempt, j, receipts[j['name']], i, pins) for i, j in enumerate(jobs)]
    a, b = devices
    require(a['initial'] == b['initial'] and a['endpoint'] != b['endpoint'], 'Wrong cross-seed checkpoints')
    return dict(devices=devices, pooled=pooled(devices),
                note='Two independent seeds, each replayed twice. Each timed window includes four updates '
                     'and one warm direct panel. Rates use only accepted training games per GPU-hour '
                     'of that window. Full and endpoint panels are outside it. Activity is poll-weighted. '
                     'Restored pairs provide equivalence evidence only.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), indent=2, allow_nan=False))
