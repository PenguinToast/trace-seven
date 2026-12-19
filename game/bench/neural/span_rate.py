"""E542. Continue standard-rate E475 models with four independent chance streams.

Installed as warm_rate.py in the isolated E475 learner. The warm_rate field
is present on BOTH the parent and local restart. Bind each by its actual
source, optimizer age, seed and workload. Never reset optimizer moments.
"""
from hashlib import sha256
import json
from pathlib import Path

from span_parents import PARENTS

PROFILE = 'manual-compact-9-pass'
BASE = 3e-6
SEEDS = {'span-a': (769, 773), 'span-b': (787, 797)}


def require(test, reason):
    if not test:
        raise ValueError(reason)


def assignment(seed, lane, workload):
    require(type(seed) is int and lane in ('lane0', 'lane1'), 'Invalid span assignment')
    name, = [k for k, pair in SEEDS.items() if seed == pair[int(lane[-1])]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=BASE)


def stage(seed, source, dest, base, profile, teacher_free):
    parent = assignment(seed, 'lane0', None)['parent']
    require(teacher_free is True and profile == PROFILE and base['version'] == 2
            and source.resolve(strict=True) == source.absolute() and source.is_file()
            and dest.name == 'scratch.partial' and not dest.is_symlink(), 'Invalid Scratch handoff')
    raw = source.read_bytes()
    require(sha256(raw).hexdigest() == parent['checkpoint'], 'Changed E475 parent')
    dest.write_bytes(raw)


def admit(args, spec, raw, rounds):
    lane = args.output.name
    root = args.output.parent
    record = assignment(args.seed, lane, sha256(raw).hexdigest())
    small = args.device == 'cpu'
    require(root.name in SEEDS and args.seed == SEEDS[root.name][int(lane[-1])]
            and args.checkpoint == root/'scratch.pt' and not args.checkpoint.is_symlink()
            and args.workload == root/(lane+'-workload.json')
            and len(rounds) == args.iterations
            and all(r['seed'] == f'{root.name}-{lane[-1]}/{i}/0' and r['games'] == (2 if small else 432)
                    for i, r in enumerate(rounds))
            and record['workload'] not in {p['workload'] for p in PARENTS.values()}
            and not args.transfer and spec['profile'] == PROFILE and args.device in ('cpu', 'cuda')
            and args.lr == BASE and args.epochs == 2 and args.length == 16 and args.batch == 1024
            and args.kl_penalty == .2 and args.entropy == .003
            and all(getattr(args, k, False) is True for k in (
                'forced_passes', 'current_links', 'ppo_no_prefill', 'stream_audit', 'persistent_audit',
                'overlap_credit', 'catalogue_padding', 'packed_rollout', 'defer_hashes', 'repair_mismatches'))
            and not any(hasattr(args, k) for k in ('conversion_rounds', 'runner_critic', 'block_sample',
                                                    'resume', 'resumable', 'queued_ppo'))
            and (args.iterations, args.parallel, args.audit_workers)
                == ((4, 2, 2) if small else (240, 384, 12)), 'Changed span training settings')
    require(sha256(args.checkpoint.read_bytes()).hexdigest() == record['parent']['checkpoint'],
            'Wrong E475 starting weights')
    return record


def restore(model, opt, state, args, record):
    from native_resume import _names, _optimizer
    parent = record['parent']
    meta = state['metadata']
    require(state['schema'] == model.spec and state['config'] == model.config
            and meta['teacher_free'] is True and meta['profile'] == PROFILE
            and meta['ppo_no_prefill'] is True and meta['catalogue_padding'] is True,
            'Invalid long-run Scratch state')
    old = meta['warm_rate']
    if meta['source'] == str(args.checkpoint):
        # queue_native restores this lane's optimizer and shuffle at the next
        # epoch and both Torch RNGs before the first resumed collection.
        require(old == record and 0 < state['step'] < args.iterations*2 and state['step'] % 2 == 0
                and meta['games'] == state['step']//2 * (2 if args.device == 'cpu' else 432),
                'Wrong long-run restart')
        return
    require(meta['source'] == '.neural/'+parent['job']+'/scratch.pt'
            and state['step'] == 80 and meta['games'] == 17280
            and old['seed'] == parent['seed'] and old['workload'] == parent['workload']
            and old['parent']['checkpoint'] == parent['initial'] and old['rate'] == record['rate'] == BASE,
            'Expected the E475 standard-rate endpoint')
    names = _names(model, opt)
    params = dict(model.named_parameters())
    require(names == [list(params)] and [k for k in state['model'] if k in params] == names[0]
            and all(s['step'].item() == parent['adam_steps'] for s in state['optimizer']['state'].values()),
            'Changed optimizer order or age')
    _optimizer(state, model, opt, names, True)


def check_conversion(folder, saved, meta, count, switch):
    record = assignment(saved['seed'], folder.name, saved['workload_sha256'])
    require(switch is None and saved['iterations'] == count and count in (4, 240)
            and saved['checkpoint_sha256'] == record['parent']['checkpoint']
            and saved['lr'] == BASE and meta.get('warm_rate') == record
            and meta['source'] == saved['checkpoint']
            and all('conversion_rounds' not in s and s.get('ppo_no_prefill') is True
                    for s in (saved, meta)), 'Wrong span endpoint')
    rows = map(json.loads, folder.with_suffix('.log').read_bytes().splitlines())
    timers = [r for r in rows if 'total_s' in r]
    require(len(timers) == count and all(t.get('warm_rate') == record and t.get('ppo_no_prefill') is True
            and t.get('effective_lr') == BASE for t in timers), 'Wrong span prefix')
