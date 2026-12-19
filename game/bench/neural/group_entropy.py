"""E549. Matched Scratch forks at the standard E475 endpoints.

Package this as warm_rate.py beside span_parents.py. Keep the common
command line, rollout policy and optimizer untouched. Only the arguments
passed into the two PPO epochs use the assigned entropy coefficient.
"""
from copy import copy
from hashlib import sha256
import json

from span_parents import PARENTS as SOURCES


ORIGINAL = '1ea4832c7ca2a1de740f90a2f4eff5f473b72ed61eb7be7b5ef28325e3f34015'
PROFILE = 'manual-compact-9-pass'
BASE = LOWER = 3e-6  # queue_warm checks both lane rates.
CONTROL, HIGH = .003, .009
SEEDS = {'group-a': (827, 827), 'group-b': (829, 829)}
TREATMENT = {'group-a': 1, 'group-b': 0}
PARENTS = {'group-a': SOURCES['span-a'], 'group-b': SOURCES['span-b']}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid entropy assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=BASE,
                entropy=HIGH if TREATMENT[name] == slot else CONTROL)


def stage(seed, source, dest, base, profile, teacher_free):
    parent = assignment(seed, 'lane0', None)['parent']
    require(teacher_free is True and profile == PROFILE and base['version'] == 2
            and source.resolve(strict=True) == source.absolute() and source.is_file()
            and dest.name == 'scratch.partial' and not dest.is_symlink(), 'Invalid Scratch handoff')
    raw = source.read_bytes()
    require(sha256(raw).hexdigest() == parent['checkpoint'], 'Changed E475 parent')
    dest.write_bytes(raw)


def admit(args, spec, raw, rounds):
    lane, root = args.output.name, args.output.parent
    record = assignment(args.seed, lane, sha256(raw).hexdigest())
    sibling = 'lane1' if lane == 'lane0' else 'lane0'
    small = args.device == 'cpu'
    require(root.name in SEEDS and args.seed == SEEDS[root.name][int(lane[-1])]
            and args.checkpoint == root/'scratch.pt' and not args.checkpoint.is_symlink()
            and args.workload == root/(lane+'-workload.json')
            and len(rounds) == args.iterations
            and all(r['seed'] == f'{root.name}-0/{i}/0' and r['games'] == (2 if small else 432)
                    for i, r in enumerate(rounds))
            and record['workload'] not in {p['workload'] for p in PARENTS.values()}
            and not args.transfer and spec['profile'] == PROFILE and args.device in ('cpu', 'cuda')
            and args.lr == BASE and args.epochs == 2 and args.length == 16 and args.batch == 1024
            and args.kl_penalty == .2 and args.entropy == CONTROL
            and all(getattr(args, k, False) is True for k in (
                'forced_passes', 'current_links', 'ppo_no_prefill', 'stream_audit', 'persistent_audit',
                'overlap_credit', 'catalogue_padding', 'packed_rollout', 'defer_hashes', 'repair_mismatches'))
            and not any(hasattr(args, k) for k in ('conversion_rounds', 'runner_critic', 'block_sample',
                                                  'resume', 'resumable', 'queued_ppo'))
            and (args.iterations, args.parallel, args.audit_workers)
                == ((4, 2, 2) if small else (40, 384, 12)), 'Changed entropy training settings')
    require((root/(sibling+'-workload.json')).read_bytes() == raw, 'Different lane workloads')
    require(sha256(args.checkpoint.read_bytes()).hexdigest() == record['parent']['checkpoint'],
            'Wrong E475 starting weights')
    return record


def _check_arm(args, record):
    lane, name = args.output.name, args.output.parent.name
    require(record == assignment(args.seed, lane, record['workload']) and name in SEEDS
            and args.seed == SEEDS[name][int(lane[-1])] and args.lr == BASE
            and args.epochs == 2 and args.entropy == CONTROL, 'Wrong entropy arm')


def ppo_args(args, record):
    """Keep queue identity and all simulator arguments at their original values."""
    _check_arm(args, record)
    local = copy(args)
    local.entropy = record['entropy']
    return local


def restore(model, opt, state, args, record):
    from native_resume import _names, _optimizer
    _check_arm(args, record)
    parent, meta = record['parent'], state['metadata']
    require(state['schema'] == model.spec and state['config'] == model.config
            and meta['teacher_free'] is True and meta['profile'] == PROFILE
            and meta['ppo_no_prefill'] is True and meta['catalogue_padding'] is True,
            'Invalid Scratch state')
    old = meta.get('warm_rate')
    if meta['source'] == str(args.checkpoint):
        # queue_native restores this lane's optimizer and shuffle at its
        # first resumed epoch, after restoring the rollout RNG streams.
        require(old == record and 0 < state['step'] < args.iterations*2 and state['step'] % 2 == 0
                and meta['games'] == state['step']//2 * (2 if args.device == 'cpu' else 432),
                'Wrong entropy restart')
        return
    require(meta['source'] == '.neural/'+parent['job']+'/scratch.pt'
            and state['step'] == 80 and meta['games'] == 17280
            and isinstance(old, dict) and 'entropy' not in old and old['seed'] == parent['seed']
            and old['workload'] == parent['workload'] and old['parent']['checkpoint'] == parent['initial']
            and old['rate'] == record['rate'] == BASE, 'Expected the E475 standard-rate endpoint')
    names = _names(model, opt)
    params = dict(model.named_parameters())
    require(names == [list(params)] and [k for k in state['model'] if k in params] == names[0]
            and all(s['step'].item() == parent['adam_steps'] for s in state['optimizer']['state'].values()),
            'Changed optimizer order or age')
    _optimizer(state, model, opt, names, True)


def check_conversion(folder, saved, meta, count, switch):
    record = assignment(saved['seed'], folder.name, saved['workload_sha256'])
    require(switch is None and saved['iterations'] == count and count in (4, 40)
            and folder.parent.name in SEEDS and saved['seed'] == SEEDS[folder.parent.name][0]
            and saved['checkpoint_sha256'] == record['parent']['checkpoint']
            and saved['lr'] == BASE and saved['entropy'] == CONTROL and saved['epochs'] == 2
            and meta.get('warm_rate') == record and meta['source'] == saved['checkpoint']
            and all('conversion_rounds' not in s and s.get('ppo_no_prefill') is True
                    for s in (saved, meta)), 'Wrong entropy endpoint')
    rows = map(json.loads, folder.with_suffix('.log').read_bytes().splitlines())
    timers = [r for r in rows if 'total_s' in r]
    require(len(timers) == count and all(t.get('warm_rate') == record and t.get('ppo_no_prefill') is True
            and t.get('effective_lr') == BASE and t.get('effective_entropy') == record['entropy']
            for t in timers), 'Wrong entropy prefix')


def inject(data):
    """Only adapt the ordered PPO call and its timer in the sealed E542 worker."""
    require(sha256(data).hexdigest() == ORIGINAL, 'Changed E542 native worker')
    text = data.decode()
    for old, new in (
        ('        epochs = [staged]\n',
         '        epochs = [staged]\n        ppo_args = warm_rate.ppo_args(args, warm)\n'),
        ('ordered.run(epoch, model, opt, sequences, args, rng,',
         'ordered.run(epoch, model, opt, sequences, ppo_args, rng,'),
        ('dict(warm_rate=warm, ordered_ppo=coverage,',
         'dict(warm_rate=warm, effective_entropy=ppo_args.entropy, ordered_ppo=coverage,'),
    ):
        require(text.count(old) == 1, 'Changed entropy hook')
        text = text.replace(old, new)
    compile(text, 'native.py', 'exec')
    return text.encode()
