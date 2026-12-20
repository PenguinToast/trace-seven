"""E686. Continue two E542 policies, with a matched delayed-bootstrap fork.

From game/ use continued_training.py ROOT --stage, then --run [--dispatch].
Use a second ROOT with --two-step, then --compare CONTROL_ROOT for readback.
Use --after --stage for E699 before E689 finishes, then --after --run.
Use --dispatch --self-clone positive|uniform on separate roots for E711.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from delivery_training import Actor, coverage
import encoder_matched as training
import encoder_overlap
import encoder_stretch
import engine_release
from native_trial import records, check_prefix
from span_cross import ENDPOINTS, ADAM_STEPS
from stream_fixture import require

ROUNDS = 24
SEEDS = dict(a=1013, b=1019)
PINS = dict(a='aae9ce980708c0fb418dc82925d65f4ce8f1dd5c398aee584185885ce4e83d55',
            b='ea50ac93f8712b2aa71abb5375ffc609098b647bb3018bac78e39e55adf8e10d')
SOURCES = dict(a='a0', b='b1')
PARENTS = {a: Path('.neural/cross-e651')/(name+'.pt') for a, name in SOURCES.items()}


@dataclass(frozen=True)
class Schedule:
    rounds: int
    seeds: dict
    pins: dict
    parents: dict
    fingerprints: dict
    ages: dict
    exe: Path = engine_release.EXE
    exe_sha256: str = engine_release.EXE_SHA256


def schedule(config, root=None):
    if 'offset_pair' in config:
        import offset_pair
        return offset_pair.plan(config)
    if 'anchor_credit' in config or 'reference_kl' in config:
        mode = 'reference_kl' if 'reference_kl' in config else 'anchor_credit'
        require(config == dict(dispatch=False, two_step=False, scatter_crossover=True, **{mode: True})
                and all(type(v) is bool for v in config.values()), 'Reference trials require the E769 control')
        return schedule(dict(dispatch=False, two_step=False, scatter_crossover=True))
    if 'bounded_hedge' in config:
        if 'runner_trial' not in config:
            require(set(config) == {'dispatch', 'two_step', 'bounded_hedge'} and config['dispatch'] is True
                    and config['two_step'] is False and config['bounded_hedge'] is True,
                    'E792 requires ordinary E686')
            return schedule(dict(dispatch=True, two_step=False))
        base = dict(runner_trial=True, dispatch=False, two_step=False)
        require(config.keys() == base.keys() | {'bounded_hedge'} and config['bounded_hedge'] is True
                and all(config[k] is v for k, v in base.items()), 'E784 requires ordinary E726')
        return schedule(base)
    if 'terminal_mix' in config:
        base = dict(runner_trial=True, dispatch=False, two_step=False)
        require(config.keys() == base.keys() | {'terminal_mix'} and config['terminal_mix'] is True
                and all(config[k] is v for k, v in base.items()), 'E772 requires ordinary E726')
        return schedule(base)
    if 'scatter_crossover' in config:
        require(config == dict(dispatch=False, two_step=False, scatter_crossover=True)
                and all(type(v) is bool for v in config.values()), 'E769 requires the ordinary recipe')
        from e769_inputs import plan
        return plan()
    if 'play_prior' in config and 'runner_trial' not in config:
        # Replicate the selected E734 arm on the two E686 parents, keeping
        # E686's dispatch schedule and reusing the original control.
        require(set(config) == {'dispatch', 'two_step', 'play_prior'}
                and config['dispatch'] is True and config['two_step'] is False
                and config['play_prior'] == 'common', 'E766 requires the E686 ordinary recipe')
        return schedule(dict(dispatch=True, two_step=False))
    for key, modes in (('play_prior', ('offer', 'common')), ('history_critic', ('own', 'joint')),
                       ('runner_effects', ('first', 'second'))):
        if key in config:
            base = dict(runner_trial=True, dispatch=False, two_step=False)
            require(config[key] in modes and set(config) == set(base) | {key}
                    and all(config[k] is value for k, value in base.items()),
                    'Expected the E726 ordinary recipe')
            return schedule(base)
    if 'self_clone' in config:
        mode = config['self_clone']
        require(mode in ('positive', 'uniform') and set(config) == {'self_clone', 'dispatch', 'two_step'}
                and config['dispatch'] is True and config['two_step'] is False,
                'Self-cloning must match the E686 ordinary recipe')
        return schedule(dict(dispatch=True, two_step=False))
    require(all(type(v) is bool for v in config.values()), 'Unknown continuation')
    if config.get('runner_trial'):
        from runner_trial import plan
        require(config == dict(runner_trial=True, dispatch=False, two_step=config.get('two_step')),
                'E726 requires the new pair and standard dispatch')
        return plan()
    if config.get('after'):
        import after_training as after
        require(config == after.CONFIG, 'E699 requires ordinary PPO')
        proof = after.checked(root) if root is not None else after.source()
        parents = proof['parents']
        return Schedule(after.ROUNDS, after.SEEDS, after.PINS, {a: after.path(a) for a in 'ab'},
                        {a: p['checkpoint'] for a, p in parents.items()},
                        {a: p['adam_steps'] for a, p in parents.items()})
    if config.get('extend'):
        require(config == dict(extend=True, dispatch=False, two_step=False),
                'Continue ordinary PPO without toggling dispatch')
        from continued_source import SEEDS as seeds, PINS as pins, PARENTS as parents, ROUNDS as rounds
        return Schedule(rounds, seeds, pins, {a: p['path'] for a, p in parents.items()},
                        {a: p['checkpoint'] for a, p in parents.items()},
                        {a: p['adam_steps'] for a, p in parents.items()})
    require(set(config) == {'dispatch', 'two_step'}, 'Unknown continuation')
    return Schedule(ROUNDS, SEEDS, PINS, PARENTS, {a: ENDPOINTS[k] for a, k in SOURCES.items()},
                    {a: ADAM_STEPS[k] for a, k in SOURCES.items()})


def stage(root, config):
    if config.get('after'):
        import after_training as after
        require(config == after.CONFIG and all(type(v) is bool for v in config.values()), 'E699 requires ordinary PPO')
        script, pins = 'after_rotation.ts', after.PINS
    else:
        script = 'runner_rotation.ts' if config.get('runner_trial') else 'continued_rotation.ts'
        pins = schedule(config).pins
    options = ['--extend'] if config.get('extend') else []
    raw = {}
    for arm in 'ab':
        raw[arm] = subprocess.check_output(['bun', 'bench/neural/offline/'+script, '--arm', arm, *options])
        require(sha256(raw[arm]).hexdigest() == pins[arm], 'Changed registration schedule')
    root.mkdir()
    for arm in 'ab':
        (root/(arm+'.json')).write_bytes(raw[arm])


def check(root, config):
    plan = schedule(config, root)
    require(training.digest(plan.exe) == plan.exe_sha256, 'Changed pinned simulator')
    for arm in 'ab':
        require(training.digest(plan.parents[arm]) == plan.fingerprints[arm]
                and training.digest(root/(arm+'.json')) == plan.pins[arm], 'Changed starting policy or deals')
    return plan


def command(root, slot, target, config):
    plan = check(root, config)
    arm = 'ab'[slot]
    require(target == root/'graph'/(arm+'-graph'), 'Wrong learner path')
    args = training.command(root, target.name, target, seeds=plan.seeds, iterations=plan.rounds)
    args[args.index('--checkpoint')+1] = str(plan.parents[arm])
    args[args.index('--exe')+1] = str(plan.exe)
    if config.get('offset_pair'):
        from offset_pair import STREAM
        return args + ['--carry-adam', '--streaming-encoder', STREAM]
    if config.get('reference_kl'):
        from reference_trial import ROOT, RECOVERY, HASHES, checkpoint
        if root == RECOVERY:
            i = args.index('--checkpoint')
            args[i:i+2] = ['--resume', str(checkpoint(slot)), '--resume-sha256', HASHES[slot]]
        else:
            require(root == ROOT, 'Unexpected rolling reference trial')
        return args + ['--carry-adam', '--reference-kl']
    if config.get('anchor_credit'):
        from anchor_trial import ROOT, RECOVERY, HASHES, checkpoint
        if root == RECOVERY:
            i = args.index('--checkpoint')
            args[i:i+2] = ['--resume', str(checkpoint(slot)), '--resume-sha256', HASHES[slot]]
        else:
            require(root == ROOT, 'Unexpected reference directory')
        return args + ['--carry-adam', '--anchor-credit']
    if config.get('bounded_hedge'):
        return args + ['--carry-adam', '--bounded-hedge']
    if config.get('terminal_mix'):
        return args + ['--carry-adam', '--terminal-mix']
    for key in ('play_prior', 'history_critic', 'runner_effects'):
        if key in config:
            return args + ['--carry-adam', '--'+key.replace('_', '-'), config[key]]
    if config.get('self_clone'):
        return args + ['--carry-adam', '--self-clone', config['self_clone']]
    flag = '--runner-two-step-credit' if config.get('runner_trial') else '--two-step-credit'
    return args + ['--carry-adam'] + ([flag] if config['two_step'] else [])


def delayed(config, slot, index):
    # ABBA, reversed on the other GPU-sharing learner. Exclude warmup
    # separately, with both slow and fast paths present on each slot.
    return config['dispatch'] and ((index % 4 in (0, 3)) == (slot == 0))


class Dispatch(Actor):
    def __init__(self, args, play, slot, config):
        super().__init__(args, play)
        self.slot, self.config = slot, config

    def __call__(self, *args, simulator, **kw):
        resumed = self.config.get('anchor_credit') and getattr(self.args, 'resume', None) is not None
        if self.config.get('scatter_crossover') and self.session is None and not resumed:
            from scatter_crossover import attach
            self.session = attach(kw['graphs'], self.args, self.teacher_free)
        if self.config.get('reference_kl') and simulator.shadow and len(self.proofs) == 1:
            from reference_trial import opening, retry
            if getattr(self.args, 'resume', None):
                retry(self.args.output)
            else:
                opening(self.args.output)
        if self.config.get('anchor_credit') and simulator.shadow and len(self.proofs) in (1, 2):
            from anchor_trial import opening, check_replay
            if not resumed:
                opening(self.args.output, len(self.proofs))
            elif len(self.proofs) == 1:
                check_replay(self.args.output, self.slot)
        if self.config.get('bounded_hedge') and simulator.shadow and len(self.proofs) == 1:
            if self.config.get('runner_trial'):
                from terminal_trial import compare_opening
                compare_opening(self.args.output, hedge=True)
            else:
                from hedge_replica import compare_opening
                compare_opening(self.args.output)
        if self.config.get('terminal_mix') and simulator.shadow and len(self.proofs) == 1:
            from terminal_trial import compare_opening
            compare_opening(self.args.output)
        if self.config.get('runner_effects') and simulator.shadow and len(self.proofs) == 1:
            from effect_trial import compare_opening
            compare_opening(self.args.output)
        if self.config.get('history_critic'):
            from frame_records import enabled
            if simulator.shadow and enabled(len(self.proofs)):
                kw['frame_storage'] = True
            if self.session is None:
                from scatter_session import attach
                self.session = attach(kw['graphs'], self.args, self.teacher_free)
            if simulator.shadow and len(self.proofs) == 2:
                # Check the first changed update against the ordinary tape
                # before collecting any unpaired openings.
                from history_trial import CONTROL, compare_opening
                compare_opening(self.args.output, CONTROL/'graph'/self.args.output.name)
        if simulator.shadow and delayed(self.config, self.slot, len(self.proofs)):
            kw['dispatch_before_record'] = True
        return super().__call__(*args, simulator=simulator, **kw)


def train(root, config):
    with device_lock():
        staging = False
        if config.get('after'):
            import after_training, staging_crossover
            after_training.bind(root)
            staging = staging_crossover.activate(root)
        plan = check(root, config)
        # Match starts independent of output path. An interrupted prefix
        # is a recovery candidate even if it has no final training report.
        import continuation_index as index
        index.check_fresh(index.requested(root, config, plan), index.attempts())
        if config['dispatch']:
            from dispatch_trial import report as parity
            require(parity(Path('.neural/dispatch-e683'))['verified'] == 432, 'Dispatch parity missing')
        encoder_overlap.launch(root, root/'graph', tail_release=True, fresh='graph',
                               delivery=True, continuation=config, audit_staging=staging)


def matches_credit(data, config):
    scope = data.get('two_step_credit', False)
    if config.get('runner_trial') and config['two_step']:
        return scope == 'runner'
    return scope is config['two_step']


def measurements(folder, slot, config, *, plan=None):
    logs = records(folder)
    actors = [r['arena'] for r in logs if 'arena' in r]
    proofs = json.loads((folder/'delivery.json').read_bytes())
    batches = [r['ppo']['batches'] for r in logs if 'ppo' in r]
    require(all(r['ppo'].get('bounded_hedge') is config.get('bounded_hedge')
                for r in logs if 'ppo' in r), 'Changed actor gradient in a PPO pass')
    updates = [r for r in logs if 'iteration' in r]
    plan = plan or schedule(config)
    age = plan.ages['ab'[slot]]
    runner_only = config.get('runner_trial', False) and config['two_step']
    rows = []
    j = 0
    for i, (proof, update) in enumerate(zip(proofs, updates, strict=True)):
        primary = actors[j]
        steps = sum(proof['frames'])
        require(steps >= primary['batches'] > 0 and primary['games'] == 432, 'Wrong primary')
        enabled = delayed(config, slot, i)
        if enabled:
            require(primary['post_dispatch_batches'] == primary['batches']
                    and 0 < primary['post_dispatch_record_s'] <= primary['sample_record_s'], 'Missing send')
        while steps > 0:
            if not enabled or actors[j] is not primary:
                require('post_dispatch_batches' not in actors[j] and 'post_dispatch_record_s' not in actors[j],
                        'Wrong dispatch mode or modified recovery')
            if actors[j] is not primary or not config.get('history_critic'):
                require('frame_storage_rows' not in actors[j], 'Unexpected frame storage')
            steps -= actors[j]['batches']
            j += 1
        require(steps == 0, 'Mismatched recovery boundaries')
        state = torch.load(folder/f'{i:04d}.pt', map_location='cpu', weights_only=True)
        meta = state['metadata']
        age += sum(batches[2*i:2*i+2])
        moments = state['optimizer']['state']
        require(len(moments) == 100 and {float(s['step']) for s in moments.values()} == {age}
                and all(d.get('carry_adam') is True and matches_credit(d, config)
                        and d.get('self_clone') == config.get('self_clone')
                        and d.get('bounded_hedge') is config.get('bounded_hedge')
                        and d.get('play_prior') == config.get('play_prior')
                        and d.get('history_critic') == config.get('history_critic')
                        and d.get('runner_effects') == config.get('runner_effects')
                        and d.get('anchor_credit') is config.get('anchor_credit')
                        and d.get('reference_kl') is config.get('reference_kl')
                        and d.get('terminal_mix') is config.get('terminal_mix')
                        for d in [meta, meta['resume']['config']]), 'Changed age or learner treatment')
        if config.get('history_critic'):
            from history_trial import verify_update
            verify_update(update, primary, proof, meta, config['history_critic'], i)
        if config.get('play_prior'):
            from play_prior import PlayPrior
            prior = PlayPrior(state['schema'], config['play_prior'], 'cpu')
            require(meta['prior_sha256'] == prior.digest(), 'Changed exposure adjustment')
        if config['two_step']:
            import two_step_credit
            two_step_credit.check(update, runner_only=runner_only)
        else:
            require('two_step_credit' not in update, 'Changed ordinary credit')
        rows.append(dict(index=i, delayed=enabled, **{k: primary[k] for k in
                     ('seconds', 'batches', 'read_s', 'inference_s', 'sample_record_s', 'neural_steps')}))
        if config.get('terminal_mix'):
            from terminal_mix import verify
            verify(update['terminal_mix'], update['games'], update['decisions'])
            require(update['behavior_sha256'] != update['baseline_behavior_sha256']
                    and update['behavior_sha256'] == meta['resume']['audit']['behavior_sha256'],
                    'Changed or unrecorded actor credit')
            rows[-1]['terminal_mix'] = update['terminal_mix']
        if config.get('runner_effects'):
            r = meta['effect_receipt']
            require(r['mode'] == config['runner_effects'] and 0 < r['changed'] <= r['redirected']
                    <= r['eligible'] <= update['decisions'] and len(bytes.fromhex(r['sha256'])) == 32
                    and (r['mode'] == 'first' or r['redirected'] == r['eligible']),
                    'Missing or inconsistent mechanics targets')
            rows[-1]['effects'] = r
    require(len(rows) == plan.rounds and j == len(actors), 'Missing update')
    result = dict(final_step=age, primary=rows)
    if config.get('history_critic'):
        from history_trial import summarize
        result['history'] = summarize(updates, proofs)
    if config.get('runner_trial'):
        from credit_lifetime import release_times
        result['release'] = release_times([row for row in logs if 'total_s' in row])
        plays = [u['plays'] for u in updates]
        require(all(p['games'] == 432 and 0 <= p['low_selected'] <= p['selected'] <= p['offered']
                    and p['low_selected'] <= p['low_offered'] <= p['offered']
                    and p['play_menus'] <= p['main'] <= p['voluntary'] for p in plays),
                'Missing or inconsistent training play counts')
        result['plays'] = {k: sum(p[k] for p in plays) for k in plays[0]}
        result['play_count_s'] = sum(u['play_count_s'] for u in updates)
    if config['two_step']:
        result['credit'] = {}
        for seat in ('corp', 'runner'):
            receipts = [u['two_step_credit'][seat] for u in updates]
            totals = {k: sum(r[k] for r in receipts) for k in
                      ('voluntary', 'changed', 'flips', 'base_squared', 'shifted_squared', 'delta_squared')}
            n = totals['voluntary']
            expected = not runner_only or seat == 'runner'
            require(n > 0 and 0 <= totals['changed'] <= n and bool(totals['changed']) == expected,
                    'Actor treatment on wrong seat or missing')
            result['credit'][seat] = dict(choices=n, changed=totals['changed'], flips=totals['flips'],
                                          **{k+'_rms': (totals[k+'_squared']/n)**.5
                                             for k in ('base', 'shifted', 'delta')})
    return result


def report(root, config):
    plan = check(root, config)
    graph = root/'graph'
    info = json.loads((graph/'clock.json').read_bytes())
    require(info['continuation'] == config and info['delivery'] is True and not info.get('exchange'),
            'Wrong continuation clock')
    total, detail = encoder_stretch.session(root, 'graph', pins=plan.pins, seeds=plan.seeds,
                                            rounds=plan.rounds, parents=plan.parents)
    for slot, arm in enumerate('ab'):
        dest = graph/(arm+'-graph')
        streams = json.loads((graph/f'{slot}.streams.json').read_bytes())
        opts = detail[arm][2]
        require(set(streams) == {'actor', 'ppo'} and all(n > 1 and m == 1 for n, m in streams.values())
                and Path(opts['exe']).resolve() == plan.exe.resolve() and opts['carry_adam']
                and matches_credit(opts, config)
                and opts.get('play_prior') == config.get('play_prior')
                and opts.get('history_critic') == config.get('history_critic')
                and opts.get('runner_effects') == config.get('runner_effects')
                and opts.get('terminal_mix') is config.get('terminal_mix')
                and opts.get('anchor_credit') is config.get('anchor_credit')
                and opts.get('reference_kl') is config.get('reference_kl')
                and opts.get('bounded_hedge') is config.get('bounded_hedge')
                and opts.get('self_clone') == config.get('self_clone'), 'Wrong setup')
        total['learners'][arm].update(delivery=coverage(dest, rounds=plan.rounds, repairs=True),
                                      **measurements(dest, slot, config, plan=plan))
    if config.get('after') and info.get('audit_staging'):
        import staging_crossover
        total['staging'] = staging_crossover.readback(root, total)
    return total, detail


def compare(control, root, config):
    mode = config.get('self_clone')
    require(mode or config['two_step'], 'Choose the treatment root')
    baseline, first = report(control, {k: v for k, v in dict(config, two_step=False).items() if k != 'self_clone'})
    change, second = report(root, config)
    for arm in 'ab':
        old, new = [p/'graph'/(arm+'-graph') for p in (control, root)]
        # Credit forks change actor advantages. E711 must match all PPO input bytes.
        check_prefix(new, old, 1, identical_updates=False, standard_credit=config['two_step'])
        def recipe(entry):
            option = 'self_clone' if mode else 'two_step_credit'
            return {k: v for k, v in entry[2].items() if k not in ('workload', option)}
        require(first[arm][1] == second[arm][1] and recipe(first[arm]) == recipe(second[arm]),
                'Changed shuffle or other learner settings')
        require(first[arm][0]['checkpoints'][0] != second[arm][0]['checkpoints'][0],
                'Missing treatment checkpoint')
    name = 'runner' if config.get('runner_trial') else mode or 'two_step'
    return {'control': baseline, name: change}


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    p.add_argument('--dispatch', action='store_true')
    p.add_argument('--two-step', action='store_true')
    p.add_argument('--self-clone', choices=['positive', 'uniform'])
    p.add_argument('--common', action='store_true', help='Replicate common play exposure on E686')
    p.add_argument('--extend', action='store_true', help='Continue from the ordinary E686 endpoints')
    p.add_argument('--after', action='store_true', help='Continue from E689 with 144 fresh rounds')
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--stage', action='store_true')
    mode.add_argument('--run', action='store_true')
    p.add_argument('--compare', type=Path, help='Check the completed fork against its ordinary run')
    args = p.parse_args(argv)
    if args.compare and (args.stage or not (args.self_clone or args.two_step)
                         or args.root.resolve() == args.compare.resolve()):
        p.error('--compare requires a separate control and a treatment to run or read')
    config = dict(dispatch=args.dispatch, two_step=args.two_step)
    if args.common:
        if args.extend or args.after or args.self_clone or not args.dispatch or args.two_step or args.compare:
            p.error('E766 requires --dispatch and the ordinary E686 parents')
        config['play_prior'] = 'common'
    if args.self_clone:
        if args.extend or args.after or not args.dispatch or args.two_step:
            p.error('E711 requires --dispatch and the E686 parent')
        config['self_clone'] = args.self_clone
    if args.extend:
        config['extend'] = True
    if args.after:
        config['after'] = True
        if args.extend or args.dispatch or args.two_step or args.compare:
            p.error('E699 continues ordinary training only')
    if args.stage:
        stage(args.root, config)
        if not args.after:
            check(args.root, config)
    else:
        if args.run:
            train(args.root, config)
        result = compare(args.compare, args.root, config) if args.compare else report(args.root, config)[0]
        print(json.dumps(result, allow_nan=False))


if __name__ == '__main__':
    main()
