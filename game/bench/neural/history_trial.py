"""E737–738. Fit a separate actor bootstrap and reuse captured input preparation.

From game/ use --stage once, then --check. After E726 control use --train own
and --train joint. Read with --report and offer_panels.py --history.
"""
import argparse
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
from encoder_overlap import same
import frame_records
from history_critic import BATCH, Critic
import native
import runner_trial
from stream_fixture import require


BASE = Path('.neural/history-e737')
MODES = ('own', 'joint')
CONTROL = runner_trial.BASE/'control'


def config(mode):
    require(mode in MODES, 'Expected own or joint critic')
    return dict(runner_trial.config('control'), history_critic=mode)


def stage():
    training.check(CONTROL, runner_trial.config('control'))
    BASE.mkdir()
    for mode in MODES:
        root = BASE/mode
        root.mkdir()
        for arm in 'ab':
            with (root/(arm+'.json')).open('xb') as out:
                out.write((CONTROL/(arm+'.json')).read_bytes())


def recipe(opts):
    return {k: v for k, v in opts.items() if k not in ('output', 'workload', 'history_critic')}


def check():
    protocol = runner_trial.check()
    require(runner_trial.plan().rounds == len(frame_records.ORDER)*frame_records.BLOCK,
            'Changed storage crossover length')
    for slot, arm in enumerate('ab'):
        def options(root, setup):
            command = training.command(root, slot, root/'graph'/(arm+'-graph'), setup)
            return vars(native.arguments(command))
        ordinary = options(CONTROL, runner_trial.config('control'))
        for mode in MODES:
            opts = options(BASE/mode, config(mode))
            require(opts['history_critic'] == mode and recipe(opts) == recipe(ordinary),
                    'Changed training schedule')
    return protocol


def verify_update(update, primary, proof, meta, mode, i):
    require((primary.get('frame_storage_rows') == primary['neural_steps']) if frame_records.enabled(i)
            else 'frame_storage_rows' not in primary, 'Wrong observation storage')
    scatter = proof['scatter']
    require(0 < scatter['calls'] <= primary['batches'] and 0 < scatter['rows'] <= primary['neural_steps']
            and scatter['graphs'] > 0 and scatter['bytes'] > 0, 'Missing capture coverage')
    metrics = update['history_critic']
    fit = metrics['critic']
    critic = Critic(mode)
    critic.load_state_dict(meta['resume']['history_state'])
    require(fit['mode'] == mode and fit['rows'] == update['decisions']
            and fit['batches'] == (fit['rows']+BATCH-1)//BATCH and fit['adam_steps'] == critic.adam_steps
            and fit['updates'] == critic.updates == i+1 and update['history_s'] > 0
            and metrics['games'] == 432 and metrics['tail_lambda'] == .8
            and (update['baseline_behavior_sha256'] == update['behavior_sha256']) == (i == 0),
            'Wrong history critic step or unchanged credit')
    for seat in ('corp', 'runner'):
        s = metrics[seat]
        require(fit[seat]['rows'] == s['voluntary'] and 0 < s['prior'] <= s['voluntary']
                and (s['changed'] == fit[seat]['changed'] == 0) == (i == 0)
                and (s['base_sha256'] == s['shifted_sha256']) == (i == 0),
                'Incorrect first prediction or missing seat')


def summarize(updates, proofs):
    result = dict(seconds=sum(u['history_s'] for u in updates),
                  scatter={k: sum(p['scatter'][k] for p in proofs) for k in ('calls', 'rows', 'bytes')})
    steps = 0
    for u in updates:
        fit = u['history_critic']['critic']
        steps += fit['batches']
        require(fit['adam_steps'] == steps, 'Discontinuous history AdamW')
    for seat in ('corp', 'runner'):
        trials = [u['history_critic'] for u in updates[1:]]
        metrics = [t['critic'][seat] for t in trials]
        rows = sum(r['rows'] for r in metrics)
        result[seat] = dict(rows=rows, flips=sum(t[seat]['flips'] for t in trials),
                            changed=sum(t[seat]['changed'] for t in trials),
                            **{k: sum(r['rows']*r[k] for r in metrics)/rows
                               for k in ('base_brier', 'critic_brier', 'blended_brier')})
    return result


def compare_opening(folder, original):
    # The first two behavior policies and rollout targets before credit
    # adjustment are identical. After the second update they can diverge.
    training.check_prefix(folder, original, 2, identical_updates=False, standard_credit=True)
    training.check_prefix(folder, original, 1, identical_updates=False)
    def checkpoint(path):
        return torch.load(path/'0000.pt', weights_only=True, map_location='cpu')
    a, b = checkpoint(folder), checkpoint(original)
    for key in ('model', 'optimizer'):
        same(a[key], b[key])
    same(a['metadata']['resume']['rng'], b['metadata']['resume']['rng'])


def result(mode):
    total, details = training.report(BASE/mode, config(mode))
    for arm in 'ab':
        original = CONTROL/'graph'/(arm+'-graph')
        opts = json.loads((original/'args.json').read_bytes())
        del opts['shared_encoder']
        require(recipe(opts) == recipe(details[arm][2]), 'Changed settings after launch')
        compare_opening(BASE/mode/'graph'/(arm+'-graph'), original)
    total['storage'] = frame_records.measure(
        [r['events'] for r in total['timeline']['runs']],
        [training.records(BASE/mode/'graph'/(arm+'-graph')) for arm in 'ab'])
    return total


def report():
    runs = {'control': training.report(CONTROL, runner_trial.config('control'))[0]}
    for mode in MODES:
        runs[mode] = result(mode)
    return runs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    task = parser.add_mutually_exclusive_group(required=True)
    task.add_argument('--stage', action='store_true')
    task.add_argument('--check', action='store_true')
    task.add_argument('--train', choices=MODES)
    task.add_argument('--verify', choices=MODES, help='Read one completed arm without launching anything')
    task.add_argument('--report', action='store_true')
    args = parser.parse_args()
    if args.stage:
        stage()
    protocol = check()
    if args.stage or args.check:
        return protocol
    if args.verify:
        return result(args.verify)
    if args.train:
        root = BASE/args.train
        require(not (root/'graph').exists() and (CONTROL/'trained.json').is_file(),
                'Previous training output or missing baseline')
        training.train(root, config(args.train))
        return result(args.train)
    return report()


if __name__ == '__main__':
    print(json.dumps(main(), allow_nan=False))
