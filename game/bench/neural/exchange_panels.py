"""E673. Reuse E657's development field for three new Scratch endpoints.

From game/ with CUDA hidden, use exchange_panels.py control --evaluate,
then paired or zero with --evaluate --compare. Each treatment can also
run before control by leaving off --compare. Use --check to preflight
without playing and omit --evaluate to read completed evidence.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ControlCache
from dual_report import digest, require
import encoder_matched as training
import paired_training
from scorecard import FINAL, load, read_rows
from seat_projection import PAST_SHA, REFERENCE
from train import arena_config, arguments

ROOT = Path('.neural')
RUNS = dict(control=ROOT/'exchange-e667', paired=ROOT/'pair-e670', zero=ROOT/'entropy-e672')
FIELD = ROOT/'stretch-e657/graph'
FROZEN = ROOT/'reference-e673'
PAST = training.BASE/'past.pt'
# SHA-256 of the complete sorted settings from scorecard.load for each E657
# parent, including its own four independent control checksums and deal seed.
PINS = dict(a='af9cddd2618c83972c0ccdb481a75f1dfd118723dec6493de28ec0b14dbe7aeb',
            b='8407233021eed8a0f7b5803c52d5067eb2a50c72eb68c2bafff3cd3eeac5eb1c')


def parent(arm):
    return FIELD/'panels'/(arm+'-parent')


def panel(name, arm):
    return RUNS[name]/'graph/panels'/(arm+'-graph')


def settings(arm, *, check_cache=False):
    folder = parent(arm)
    rows = {o: list(read_rows([folder/(o+'.jsonl')])) for o in FINAL}
    spec, _, _ = load((r for group in rows.values() for r in group), 0, 144, False)
    require(digest(json.dumps(spec, sort_keys=True).encode()) == PINS[arm], 'Changed E657 reference')
    if check_cache:
        # Recreate the keys before launching either panel. In particular a
        # different Bun executable or Torch build would silently play controls.
        common = json.loads((folder/'plan.json').read_bytes())['common']
        inference = dict(temperature=1., precision='high', deterministic=True, dtype='torch.float32',
                         python=sys.version, torch=str(torch.__version__), numpy=np.__version__,
                         device='cpu', threads=2)
        for rival, games in rows.items():
            args = arguments(['eval', *common, '--opponent', rival])
            args.version = spec['version']
            jobs = [{k: r[k] for k in ('index', 'corp', 'runner')} for r in games]
            cache = ControlCache(FIELD/(arm+'-controls'), arena_config(args), jobs, REFERENCE,
                                 args.seed, args.sample, games[0]['past'], inference)
            require(cache.key == games[0]['control_key'], 'Changed control key for '+arm+' '+rival)
            expected = dict(checksum=spec['controls'][rival], controls=[games[i]['outcome'] for i in cache.controls])
            require(json.loads(cache.path.read_bytes()) == expected, 'Changed control outcomes for '+arm+' '+rival)
    return spec


def command(name, arm):
    policy = RUNS[name]/'graph'/(arm+'-graph')/'0011.pt'
    cmd = [sys.executable, '-IB', 'bench/neural/panel.py', panel(name, arm).resolve(),
           '--checkpoint', policy.resolve(), '--past', PAST.resolve(),
           '--games', '144', '--workers', '6', '--parallel', '144', '--runtime', 'bun',
           '--manual', '--sample', '--deterministic', '--binary', '--headless', '--profile', '--compact',
           '--deals', 'stretch-e657-'+arm+'-dev', '--temperature', '0.6',
           '--control-cache', (FIELD/(arm+'-controls')).resolve()]
    return list(map(str, cmd))


def evaluate(name):
    def play(arm):
        dest = panel(name, arm)
        if (dest/'report.json').is_file():
            return  # A completed sibling is still fully checked by report().
        require(not dest.exists(), 'Partial panel at '+str(dest))
        dest.parent.mkdir(exist_ok=True)
        with dest.with_suffix('.log').open('xb') as out:
            status = subprocess.run(command(name, arm), cwd=FROZEN, stdout=out, stderr=subprocess.STDOUT)
        require(status.returncode in (0, 1) and (dest/'report.json').is_file(), 'Incomplete panel '+str(dest))

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(play, 'ab'))


def report(name, runs, field):
    def panel_seconds(folder, spec):
        receipt = json.loads((folder/'report.json').read_bytes())
        require(receipt['settings'] == spec, 'Wrong panel receipt')
        return training.timings(folder, True, spec['controls'])

    baseline = 'control' if 'control' in runs and name != 'control' else 'parent'
    output = dict(candidate=name, baseline=baseline, games_h={k: r['total']['games_h'] for k, r in runs.items()})
    old, new = [], []
    for arm in 'ab':
        earlier = parent(arm) if baseline == 'parent' else panel(baseline, arm)
        change, test, ref, current, prior = training.matched_panels(panel(name, arm), earlier)
        expected = field[arm]
        if baseline != 'parent':
            expected = dict(expected, checkpoint=runs[baseline]['total']['learners'][arm]['checkpoints'][-1])
            panel_seconds(earlier, ref)
        endpoint = runs[name]['total']['learners'][arm]['checkpoints'][-1]
        require(change == 'checkpoint' and ref == expected and test['checkpoint'] == endpoint,
                'Wrong checkpoint, protocol or controls')
        output[arm] = dict(panel_s=panel_seconds(panel(name, arm), test),
                           before=ref['checkpoint'], after=endpoint, performance=training.summary(prior, current))
        old.extend(prior)
        new.extend(current)
    output['combined'] = training.summary(old, new)
    return output


def main(name, *, check=False, play=False, compare=False):
    if compare:
        require(name != 'control', 'Choose a treatment to compare to control')
        result = paired_training.compare(RUNS['control'], RUNS[name], zero_entropy=name == 'zero')
        runs = dict(control=result['control'])
        runs[name] = result['zero_entropy' if name == 'zero' else 'paired']
    else:
        runs = {name: paired_training.report(RUNS[name], name == 'paired', zero_entropy=name == 'zero')}
    field = {arm: settings(arm, check_cache=check or play) for arm in 'ab'}
    if check or play:
        probe = "import sys;sys.path.insert(0,'bench/neural');import controls;print(controls.reference_hash())"
        actual = subprocess.check_output([sys.executable, '-IB', '-c', probe], cwd=FROZEN, text=True).strip()
        require(not torch.cuda.is_available() and actual == REFERENCE and training.digest(PAST) == PAST_SHA,
                'Expected the frozen CPU evaluator and reserved Past')
        if check:
            return dict(reference=actual, commands=[command(name, arm) for arm in 'ab'])
        evaluate(name)
    return report(name, runs, field)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('name', choices=RUNS)
    p.add_argument('--compare', action='store_true')
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--evaluate', action='store_true')
    mode.add_argument('--check', action='store_true')
    args = p.parse_args()
    print(json.dumps(main(args.name, check=args.check, play=args.evaluate, compare=args.compare), allow_nan=False))
