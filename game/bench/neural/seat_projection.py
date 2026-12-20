"""E638. Train only the new fork. Reuse E633's dense training controls.

From game/ run python -IB bench/neural/seat_projection.py CONTROL NEW --run.
Omit --run for readback. Use --evaluate with CUDA hidden for the six fresh
CPU panels, then --panels to read the same results without playing again.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_matched as training
from choice_temperature import PAST_SHA
from controls import reference_hash
from native_trial import check_prefix, records
from stream_fixture import require

REFERENCE = '755fcfea5d6a1dc6a41fae35aa3420299952340b97eeff4d0695a115818b1d93'


def separation(path):
    """Check that both independent projections have fully stepped AdamW moments."""
    state = torch.load(path, weights_only=True, map_location='cpu')
    meta = state['metadata']
    require(state['config'] == dict(width=192, depth=3, mechanics=True, seat_projection=True)
            and meta['seat_projection'] is True and meta['resume']['config']['seat_projection'] is True,
            'Checkpoint missing split readout')
    names, = meta['resume']['parameter_names']
    opt = state['optimizer']
    group, = opt['param_groups']
    slots = dict(zip(names, group['params'], strict=True))
    steps = set()
    for prefix in ('policy.1', 'runner_projection'):
        for param in ('weight', 'bias'):
            key = prefix + '.' + param
            item = opt['state'][slots[key]]
            steps.add(item['step'].item())
            require(torch.isfinite(item['exp_avg']).all() and item['exp_avg_sq'].sum() > 0,
                    'Missing projection updates')
    w = state['model']
    corp, runner = (w[k+'.weight'] for k in ('policy.1', 'runner_projection'))
    distance = float((runner-corp).norm()/corp.norm())
    require(len(steps) == 1 and min(steps) > 0 and 0 < distance < float('inf'),
            'Projections did not separate or missed steps')
    return dict(relative_distance=distance, adam_steps=min(steps))


def compare(base, root, arm):
    control, fork = base/f'{arm}-dense', root/f'{arm}-split'
    rows = {}
    for label, folder in [('dense', control), ('split', fork)]:
        result, shuffle, settings = training.result(folder)
        require(Path(settings.pop('workload')) == folder.parent/(arm+'.json')
                and settings.pop('seat_projection', False) is (label == 'split')
                and 'shared_encoder' not in json.loads((folder/'args.json').read_bytes()),
                'Unexpected fork or training schedule')
        if label == 'dense':
            reference = settings, shuffle
        else:
            require((settings, shuffle) == reference, 'Changed training protocol or first shuffle')
            result['projection'] = [separation(folder/f'{i:04d}.pt') for i in range(3)]
        passes = [r['ppo'] for r in records(folder) if 'ppo' in r]
        result['second_pass'] = [{k: p[k] for k in ('behavior_kl', 'clip_fraction', 'entropy')}
                                 for p in passes[1::2]]
        rows[label] = result
    check_prefix(control, fork, 1, identical_updates=False)
    return rows


def collect(base, root):
    require(training.digest(training.EXE) == '88b381ff711e6a88dfacf3a11562988a3fa7cb8c2ad02ddfa6ec6b8bca6a7191',
            'Different local simulator')
    root.mkdir()
    for arm in 'ab':
        control = base/f'{arm}-dense'
        training.result(control)
        name = f'{arm}-split'
        require(training.digest(training.BASE/(arm+'.pt')) == training.PARENTS['span-'+arm]['checkpoint'],
                'Wrong Scratch parent')
        (root/(arm+'.json')).write_bytes((base/(arm+'.json')).read_bytes())
        training.run_one(root, name, [*training.command(root, name, root/name), '--seat-projection'])
        check_prefix(control, root/name, 1, identical_updates=False)
        print('Verified first rollout for', arm, file=sys.stderr, flush=True)


def evaluate(base, root, *, reference=None, candidate='split', suite='seat-e638', rounds=3):
    """Reuse one independently generated control set on each fresh 12 x 12 grid."""
    require(not torch.cuda.is_available() and reference_hash() == REFERENCE
            and training.digest(training.BASE/'past.pt') == PAST_SHA, 'Wrong CPU evaluation environment')
    if reference is None:
        if candidate == 'split':
            report(base, root, False)
        else:
            require(candidate == 'graph' and suite == 'stretch-e657' and rounds == 12,
                    'Unknown independent development suite')
    else:
        require(reference != root and candidate not in ('parent', 'dense', 'split'),
                'Expected a separate challenger')
    panels = root/'panels'
    panels.mkdir()

    def play(name):
        arm, mode = name.split('-')
        policy = (training.BASE/(arm+'.pt') if mode == 'parent'
                  else (base if mode == 'dense' else root)/name/f'{rounds-1:04d}.pt')
        cmd = [sys.executable, '-IB', 'bench/neural/panel.py', panels/name, '--checkpoint', policy,
               '--past', training.BASE/'past.pt', '--games', '144', '--workers', '6', '--parallel', '144',
               '--runtime', 'bun', '--manual', '--sample', '--deterministic', '--binary', '--headless',
               '--profile', '--compact', '--deals', suite+'-'+arm+'-dev', '--temperature', '0.6',
               '--control-cache', (reference or root)/(arm+'-controls')]
        with (panels/(name+'.log')).open('xb') as out:
            process = subprocess.run(cmd, stdout=out, stderr=subprocess.STDOUT)
        # A scientifically negative verdict is a complete result.
        require(process.returncode in (0, 1) and (panels/name/'report.json').is_file(),
                'Incomplete panel '+name)

    with ThreadPoolExecutor(max_workers=4) as pool:
        if reference is not None:
            list(pool.map(play, [arm+'-'+candidate for arm in 'ab']))
        else:
            list(pool.map(play, ['a-parent', 'b-parent']))
            list(pool.map(play, ['a-dense', 'b-'+candidate, 'b-dense', 'a-'+candidate]))


def report(base, root, panels, *, reference=None, candidate='split', comparison=compare, suite='seat-e638'):
    reference = reference or root
    output = {}
    initial, old, new, seen = [], [], [], set()
    for arm in 'ab':
        row = output[arm] = comparison(base, root, arm)
        if panels:
            folders = [reference/'panels'/f'{arm}-dense', root/'panels'/f'{arm}-{candidate}']
            parent = reference/'panels'/f'{arm}-parent'
            diff, _, source, _, before = training.matched_panels(folders[0], parent)
            change, test, ref, current, prior = training.matched_panels(*reversed(folders))
            controls = set(test['controls'].values())
            require(diff == change == 'checkpoint' and test['checkpoint'] == row[candidate]['checkpoints'][-1]
                    and ref['reference'] == REFERENCE and source['checkpoint'] == training.PARENTS['span-'+arm]['checkpoint']
                    and ref['checkpoint'] == row['dense']['checkpoints'][-1]
                    and ref['deals'] == suite+'-'+arm+'-dev' and ref['pool'] == 'dev'
                    and ref['seed'] == 17 and len(current) == len(prior) == 144
                    and ref['past'] == PAST_SHA and ref['temperature'] == .6
                    and ref['manual'] and ref['sample'] and ref['search'] == 0 and ref['refinement'] is None
                    and ref['runtime'] == 'bun' and ref['deterministic'] and ref['split_controls']
                    and ref['profiles'] == {'net': 'manual-compact-9-pass'} and ref['max_steps'] == 6000
                    and ref['workers'] == 6 and ref['parallel'] == 144 and ref['groups'] == 1
                    and ref['binary'] and ref['headless'] and not ref['selective'] and not ref['routes']
                    and len(controls) == 4 and None not in controls and not controls & seen,
                    'Changed evaluation protocol or reused development controls across parents')
            seen.update(controls)
            row['parent_panel_s'] = training.timings(parent, False, ref['controls'])
            for folder, label in zip(folders, ('dense', candidate), strict=True):
                row[label]['panel_s'] = training.timings(folder, True, ref['controls'])
            row['performance'] = training.summary(prior, current)
            initial.extend(before)
            old.extend(prior)
            new.extend(current)
    if panels:
        output['combined'] = training.summary(old, new)
        output['from_parent'] = {'dense': training.summary(initial, old), candidate: training.summary(initial, new)}
    return output


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base', type=Path)
    p.add_argument('root', type=Path)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--run', action='store_true')
    mode.add_argument('--evaluate', action='store_true')
    mode.add_argument('--panels', action='store_true')
    args = p.parse_args()
    if args.run:
        collect(args.base, args.root)
    if args.evaluate:
        evaluate(args.base, args.root)
    print(json.dumps(report(args.base, args.root, args.panels or args.evaluate), allow_nan=False))
