"""Change only the varied training registrations of a finished native trial.

Use the original frozen trainer, Rust binary, Bun referee, checkpoint,
development deals and controls. Run one lineage per invocation. The
intervention generator is separate from the frozen simulator source.
"""
import argparse
from contextlib import redirect_stdout
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from time import perf_counter


def read(path):
    return json.loads(path.read_bytes())


def run(args):
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    # Import all training and evaluation code from the locked experiment.
    sys.path.insert(0, str(args.driver.resolve()))
    import torch
    import native
    import native_trial
    import panel
    from collect import sim_command
    from profile_trial import checked, contrast
    from scorecard import FINAL, read_rows

    driver = args.driver.resolve()
    for name in ('native', 'native_trial', 'panel', 'collect', 'profile_trial', 'scorecard', 'arena'):
        module = sys.modules.get(name)
        if module and Path(module.__file__).resolve().parent != driver:
            raise ValueError('Trainer loaded from a different experiment: ' + name)

    torch.set_num_threads(2)
    baseline, output, lane = args.baseline, args.output, args.lane
    plan = read(baseline/'experiment.json')
    spec = plan['arguments']
    schedule = baseline/'workload.json'
    initial = baseline/(lane+'.pt')
    arm = plan['arm']
    n, slots = spec['iterations'], spec['slots']
    if (spec['smoke'] or arm != 'v6-pass' or not spec['packed_rollout'] or not spec['run_history']
            or not spec['deals'] or spec['deals'] == spec['seed']
            or panel.digest(schedule) != plan['workload']
            or any(panel.digest(Path(spec[k])) != v for k, v in plan['frozen'].items())):
        raise ValueError('Expected pinned, full compact 6 self-play and separate development deals')
    spec0 = native.manual_schema(spec['runtime'], True, True, True, True, True)
    _, state = native.load(initial, spec0, 'cpu')
    if (state['metadata']['transfer_from'] != plan['frozen'][lane]
            or state['metadata']['teacher_free'] is not (lane == 'scratch')):
        raise ValueError('Incorrect checkpoint ancestry')
    del state
    def versions():
        return {name: panel.digest(Path(__file__).with_name(name))
                for name in ('exchange_workload.ts', 'exchange.ts', 'decks.ts', 'families.ts')}

    generator = versions()
    command = [*sim_command(spec['runtime'])[:-1], Path(__file__).with_name('exchange_workload.ts'),
               '--workload', schedule, '--name', args.name, '--seed', spec['seed']]
    payload = subprocess.check_output(command)
    old = native.schedules(read(schedule), n, slots)
    new = native.schedules(json.loads(payload), n, slots)
    changes = check(old, new)
    output.mkdir(parents=True, exist_ok=False)
    source = output/'workload.json'
    source.write_bytes(payload)
    pins = dict(name=args.name, lane=lane, driver=str(args.driver), baseline=str(baseline),
                checkpoint=panel.digest(initial), baseline_workload=plan['workload'],
                workload=panel.digest(source), changed=changes, generator=generator)
    (output/'exchange.json').write_text(json.dumps(pins, indent=2))
    print(json.dumps(pins), flush=True)
    if args.prepare_only:
        return

    base = baseline/lane
    options = read(base/'args.json')
    if (not options['stream_audit'] or not options['repair_mismatches'] or not options['packed_rollout']
            or options['audit_workers'] != spec['workers'] or not options['forced_passes']
            or options['workload_sha256'] != plan['workload'] or options['checkpoint_sha256'] != pins['checkpoint']
            or options['parallel'] != slots or options['iterations'] != n or options['epochs'] < 1
            or options['transfer'] or options['reference'] or options['runtime'] != spec['runtime']
            or options['profile'] != spec0['profile'] or panel.digest(Path(options['exe'])) != plan['frozen']['exe']):
        raise ValueError('Inconsistent native training options')
    before = native_trial.summary(base, old, lane, read(baseline/'performance.json')[lane]['wall_s'], True)

    def panel_rows(folder, model):
        return checked(read_rows([folder/(opponent+'.jsonl') for opponent in FINAL]),
                       spec['games'], arm, panel.digest(model))

    final = f'{n-1:04d}.pt'
    baseline_panel = panel_rows(baseline/(lane+'-after'), base/final)
    # A private copy keeps the original experiment immutable.
    cache = output/'controls'
    shutil.copytree(baseline/'controls', cache)
    def entries():
        return {str(p.relative_to(cache)): panel.digest(p) for p in cache.rglob('*.json')}
    controls = entries()
    if not controls:
        raise ValueError('Missing fixed controls')

    folder = output/lane
    opts = {k: v for k, v in options.items() if k not in ('checkpoint_sha256', 'workload_sha256')}
    opts.update(output=folder, workload=source, checkpoint=initial, exe=Path(options['exe']), profile=True)
    os.environ['TRACE7_POLICY_THREADS'] = str(spec['threads'])
    start = perf_counter()
    with folder.with_suffix('.log').open('x', encoding='utf8') as log, redirect_stdout(log):
        native.run(argparse.Namespace(**opts))
    elapsed = perf_counter() - start
    expected = dict(options, output=str(folder), workload=str(source), checkpoint=str(initial),
                    workload_sha256=pins['workload'])
    if read(folder/'args.json') != expected:
        raise ValueError('Training configuration changed')
    after = native_trial.summary(folder, new, lane, elapsed, True)
    checkpoint = folder/final
    _, result = native.load(checkpoint, spec0, 'cpu')
    if (result['metadata']['games'] != after['games'] or result['metadata']['teacher_free'] is not (lane == 'scratch')
            or not all(torch.isfinite(v).all() for v in result['model'].values())):
        raise ValueError('Invalid final checkpoint')
    del result
    if torch.cuda.is_available():
        torch.cuda.empty_cache()
    test = output/(lane+'-after')
    fields = [test, '--checkpoint', checkpoint, '--past', spec['past'], '--control-cache', cache,
              '--games', spec['games'], '--workers', spec['workers'], '--parallel', spec['parallel'],
              '--runtime', spec['runtime'], '--deals', spec['deals'], '--temperature', '.6', '--manual',
              '--sample', '--deterministic', '--binary', '--headless', '--profile', '--compact']
    if panel.run(panel.arguments(list(map(str, fields)))) or entries() != controls:
        raise ValueError('Incomplete evaluation or changed reference')
    if (versions() != generator or panel.digest(schedule) != pins['baseline_workload']
            or panel.digest(source) != pins['workload'] or panel.digest(initial) != pins['checkpoint']
            or any(panel.digest(Path(spec[k])) != v for k, v in plan['frozen'].items())):
        raise ValueError('Inputs changed during comparison')
    rows = list(contrast(baseline_panel, panel_rows(test, checkpoint)))
    result = dict(lane=lane, original=before, exchanged=after, rows=rows)
    (output/'comparison.json').write_text(json.dumps(result, indent=2, allow_nan=False))
    print(json.dumps(result, allow_nan=False))


def check(old, new):
    """Also check counts in the actual payload delivered to the trainer."""
    from collections import Counter
    changed = []
    for a, b in zip(old, new, strict=True):
        if any(a[k] != b[k] for k in ('seed', 'games', 'parallel')):
            raise ValueError('Deal schedule changed')
        count = []
        for seat in range(2):
            left, right = Counter(), Counter()
            edits = 0
            for x, y in zip(a['pairs'], b['pairs'], strict=True):
                d, e = x[seat], y[seat]
                if {k: v for k, v in d.items() if k != 'cards'} != {k: v for k, v in e.items() if k != 'cards'}:
                    raise ValueError('Different registration metadata')
                if d['format'] != 'open' and list(d['cards'].items()) != list(e['cards'].items()):
                    raise ValueError('Changed a protected deck')
                if list(d['cards'].values()) != list(e['cards'].values()):
                    raise ValueError('Changed per-slot quantities')
                left.update(d['cards'])
                right.update(e['cards'])
                edits += d['cards'] != e['cards']
            if left != right or not edits:
                raise ValueError('Different card counts or empty intervention')
            count.append(edits)
        changed.append(count)
    return changed


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('baseline', type=Path)
    p.add_argument('output', type=Path)
    p.add_argument('--driver', type=Path, required=True, help='Frozen bench/neural directory')
    p.add_argument('--lane', choices=('scratch', 'imitation'), default='scratch')
    p.add_argument('--name', required=True, help='Independent exchange seed prefix')
    p.add_argument('--prepare-only', action='store_true')
    run(p.parse_args())
