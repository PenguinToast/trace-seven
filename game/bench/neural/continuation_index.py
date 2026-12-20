"""Look up prior paired local Scratch launches by the training inputs.

From game/ run continuation_index.py to list the recorded starts. The
check in continued_training.train also runs under its existing GPU lock.
Matches are evidence of a previous attempt, never a substitute for a
verified endpoint. Keep interrupted attempts visible for recovery.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))


def identity(config, args):
    """Fingerprint exact recipe, parent, deal stream, seed and resume boundary."""
    data = dict(args)
    for name in ('workload', 'output', 'checkpoint', 'resume'):
        data.pop(name, None)
    source = 'resume_sha256' if data['start_iteration'] else 'checkpoint_sha256'
    for name in ('initial_sha256', source, 'workload_sha256'):
        if not isinstance(data.get(name), str) or len(bytes.fromhex(data[name])) != 32:
            raise ValueError('Missing '+name)
    if not data['start_iteration'] and data['initial_sha256'] != data['checkpoint_sha256']:
        raise ValueError('Unexpected starting checkpoint')
    return sha256(json.dumps([config, data], default=str, sort_keys=True, allow_nan=False).encode()).hexdigest()


def attempts(directory=Path('.neural')):
    # The local launcher uses PROJECT/graph and PROJECT/ARM/graph.
    # Read only small receipts. Do not traverse tapes, weights or caches.
    for pattern in ('*/graph/clock.json', '*/*/graph/clock.json'):
        for clock in sorted(directory.glob(pattern)):
            root = clock.parent.parent
            if clock.resolve() != clock.absolute():
                continue
            info = json.loads(clock.read_bytes())
            config = info.get('continuation')
            if not config:
                continue
            for arm in 'ab':
                path = clock.parent/(arm+'-graph')/'args.json'
                if not path.is_file() or path.resolve() != path.absolute():
                    continue
                args = json.loads(path.read_bytes())
                if Path(args['output']).absolute() != path.parent.absolute():
                    continue  # A copied receipt is not another launch.
                yield dict(root=str(root), arm=arm, seed=args['seed'], start=args['start_iteration'],
                           exited=(clock.parent/'finish.json').is_file(), key=identity(config, args))


def requested(root, config, plan):
    import continued_training
    import native
    for slot, arm in enumerate('ab'):
        folder = root/'graph'/(arm+'-graph')
        options = native.arguments(continued_training.command(root, slot, folder, config))
        args = dict(vars(options), profile='manual-compact-9-pass', start_iteration=0,
                    initial_sha256=plan.fingerprints[arm], checkpoint_sha256=plan.fingerprints[arm],
                    workload_sha256=plan.pins[arm])
        if config.get('scatter_crossover'):
            import scatter_resume as recovery
            if root == recovery.ROOT:
                args.update(checkpoint_sha256=None, start_iteration=recovery.START,
                            resume_sha256=recovery.HASHES[slot])
        if config.get('anchor_credit') and args.get('resume'):
            from anchor_trial import START
            args.update(checkpoint_sha256=None, start_iteration=START)
        if config.get('reference_kl') and args.get('resume'):
            from reference_trial import START
            args.update(checkpoint_sha256=None, start_iteration=START)
        if args.get('mechanics_weight') == .2:
            args.pop('mechanics_weight')
        if args.get('action_attention_lr') is None:
            args.pop('action_attention_lr', None)
        yield identity(config, args)


def check_fresh(keys, previous):
    wanted = set(keys)
    if len(wanted) != 2:
        raise ValueError('Expected two distinct Scratch learners')
    for record in previous:
        if record['key'] in wanted:
            prior = record['root']+'/graph/'+record['arm']+'-graph'
            action = 'Verify the existing run' if record['exited'] else 'Check the interrupted run for recovery'
            raise FileExistsError(f'Identical local training inputs at {prior}. {action} before retraining.')


if __name__ == '__main__':
    rows = list(attempts())
    print(json.dumps(dict(learners=rows, starts=len(rows), distinct=len({r['key'] for r in rows})), indent=2))
