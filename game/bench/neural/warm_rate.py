"""Fork E428 lane 0 at update 40 with fresh deals and preserved AdamW.

From game/: python -B bench/neural/warm_rate.py E428_ATTEMPT
The offline check reads JSON and hashes bytes. It never deserializes a model.
The future packager must stage the exact 0039.pt as scratch.pt instead of
running a conversion, pin the new workloads and this adapter, and inject()
only into the E428 worker. Use partial(stage, seed) for horizon_inputs.transfer
inside curve.prepare. Like E455, generate both workload files with
the same fresh <job>-0 label. Bind trial.check_conversion to the function
below while summarizing. The sparse queue must authenticate restores.

Use the same new seed in both lanes. CLI, checkpoint and optimizer group
rates stay at 3e-6. The existing epoch_scope sets the actual rate before
each step, including after a lazy queue restore. File indices, games, PPO
epoch counters and RNG streams are local to the fork. Adam steps continue.
This compares rates conditional on two parents, not warm vs cold starts.
"""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import tarfile


ORIGINAL = '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2'
TRANSFER = '5bf66678dd7cb15d7ea410abc8376f41cb47396deba8b77e3b4d7a2d71b9667c'
FULL = '927d13209718102a202e1eaca06040910e5c6ba6267a5e833269f911030f189c'
PROFILE = 'manual-compact-9-pass'
BASE, LOWER = 3e-6, 1.5e-6
PARENTS = {
    673: dict(job='ppo-428-a', seed=601, adam_steps=15112,
              archive='52965d57717712d8ae4c5b140d497a4ea5a26c84bd7444d770a24e77c4cf0ffd',
              checkpoint='533bc5eaeca449635b1c77c62099def4cdeaeb30a2789c36ab28ec5cbbb9c8f3',
              workload='27eb9927add99946d0e3cccbafa55b0833a8536adae8a5a1935ef578217b1274'),
    677: dict(job='ppo-428-b', seed=613, adam_steps=15522,
              archive='c65cc6cad44c9f4f315fdf5fdf11e1108462f88b6f29fde9d16c07939c311ac8',
              checkpoint='0cb293c5e5a99ccf68f69ddd1619b5d36ac365aec5bd9ab08ca1224171fc6571',
              workload='a8931098e966792bbe8123368468071d63da35671e3234cc30e863dc64d39bef'),
}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def verify_archive(path, seed):
    """Recheck the original E461 archive seal, lineage and all lane-0 receipts."""
    import ordered_learner
    parent = PARENTS[seed]
    prefix = '.neural/'+parent['job']+'/'
    markers = [f'lane0/{i:04d}.ready.json' for i in range(40)]
    selected = {'experiment.json', 'queue.json', *markers}
    expected = {'scratch.pt': TRANSFER, 'lane0/0039.pt': parent['checkpoint'],
                'lane0-workload.json': parent['workload']}
    docs, hashes = {}, {}
    with Path(path).open('rb') as raw:
        require(file_digest(raw, 'sha256').hexdigest() == parent['archive'], 'Wrong E428 terminal archive')
        raw.seek(0)
        with tarfile.open(fileobj=raw, mode='r|gz') as tar:
            for m in tar:
                if not m.name.startswith(prefix):
                    continue
                k = m.name[len(prefix):]
                if k not in selected and k not in expected:
                    continue
                require(m.isfile() and k not in hashes and 0 < m.size <= (64 << 20), 'Invalid E428 member')
                with tar.extractfile(m) as src:
                    if k in selected:
                        require(m.size <= 1 << 20, 'Oversized E428 metadata')
                        raw_json = src.read()
                        hashes[k] = sha256(raw_json).hexdigest()
                        docs[k] = json.loads(raw_json)
                    else:
                        hashes[k] = file_digest(src, 'sha256').hexdigest()
    require(docs.keys() == selected and expected.items() <= hashes.items(), 'Missing or changed ancestor')
    q, exp = docs['queue.json'], docs['experiment.json']
    require(q['worker'] == ORIGINAL and q['parent'] == exp['parent'] == FULL
            and exp['teacher_free'] is True and exp['profile'] == 'v9-pass'
            and exp['initial'] == TRANSFER and exp['seeds'][0] == parent['seed']
            and exp['workloads'][parent['job']+'-0'] == parent['workload'], 'Wrong E428 lineage')
    identity = docs[markers[0]]['identity']
    require(identity['initial'] == TRANSFER and identity['experiment'] == hashes['experiment.json']
            and identity['worker'] == ORIGINAL and identity['workload'] == parent['workload']
            and docs[markers[-1]]['files']['.pt'] == parent['checkpoint'], 'Changed E428 parent')
    steps = 0
    for i, k in enumerate(markers):
        log = docs[k]['log']
        audit, = (r for r in log if 'verified' in r)
        require(docs[k]['identity'] == identity and log[-4]['iteration'] == i
                and log[-4]['teacher_free'] is True and log[-4]['games'] == audit['verified'] == 432
                and log[-1]['effective_lr'] == BASE, 'Invalid E428 training receipt')
        steps += sum(p['backward'] for p in ordered_learner.verify(log)['passes'])
    require(steps == parent['adam_steps'], 'Changed E428 AdamW count')
    return dict(parent, worker=ORIGINAL, initial=TRANSFER, full=FULL, lane=0, update=40)


def assignment(seed, lane, workload):
    require(type(seed) is int and seed in PARENTS and lane in ('lane0', 'lane1'), 'Unknown rate fork')
    parent = PARENTS[seed]
    lower = lane == ('lane1' if seed == 673 else 'lane0')
    return dict(parent=dict(parent, worker=ORIGINAL, lane=0, update=40),
                seed=seed, workload=workload, rate=LOWER if lower else BASE)


def stage(seed, source, dest, base, profile, teacher_free):
    """For queue_duplex.preserve: authenticate before copying any parent bytes."""
    require(type(seed) is int and seed in PARENTS and teacher_free is True
            and profile == PROFILE and base['version'] == 2
            and source.resolve(strict=True) == source.absolute() and source.is_file()
            and dest.name == 'scratch.partial' and not dest.is_symlink(),
            'Expected an E428 compact Scratch fork')
    payload = source.read_bytes()
    require(sha256(payload).hexdigest() == PARENTS[seed]['checkpoint'], 'Wrong warm policy bytes')
    dest.write_bytes(payload)


def admit(args, spec, raw, rounds):
    """Check the actual parent before native.initialize can open a checkpoint."""
    record = assignment(args.seed, args.output.name, sha256(raw).hexdigest())
    root = args.output.parent
    sibling = 'lane1' if args.output.name == 'lane0' else 'lane0'
    require(args.checkpoint == root/'scratch.pt' and not args.checkpoint.is_symlink()
            and args.workload == root/(args.output.name+'-workload.json')
            and root.name not in {p['job'] for p in PARENTS.values()}
            and all(r['seed'] == f'{root.name}-0/{i}/0' for i, r in enumerate(rounds))
            and record['workload'] not in {p['workload'] for p in PARENTS.values()}
            and not args.transfer and spec['profile'] == PROFILE
            and args.lr == BASE and args.epochs == 2 and args.length == 16 and args.batch == 1024
            and args.kl_penalty == .2 and args.entropy == .003
            and all(getattr(args, k, False) is True for k in (
                'forced_passes', 'current_links', 'ppo_no_prefill', 'stream_audit', 'persistent_audit',
                'overlap_credit', 'catalogue_padding', 'packed_rollout', 'defer_hashes', 'repair_mismatches'))
            and not any(hasattr(args, k) for k in ('conversion_rounds', 'runner_critic', 'block_sample',
                                                    'resume', 'resumable', 'queued_ppo'))
            and (args.iterations, args.parallel, args.audit_workers)
                == ((4, 2, 2) if args.device == 'cpu' else (40, 384, 12))
            and len(rounds) == args.iterations and rounds[0]['games'] == (2 if args.device == 'cpu' else 432),
            'Expected a fresh matched E428 recipe')
    require((root/(sibling+'-workload.json')).read_bytes() == raw, 'Different lane workloads')
    require(args.checkpoint.is_file()
            and sha256(args.checkpoint.read_bytes()).hexdigest() == record['parent']['checkpoint'],
            'Changed E428 parent bytes')
    return record


def restore(model, opt, state, args, record):
    """Only import parent moments on a fresh branch. Queue restore takes precedence."""
    from native_resume import _names, _optimizer
    parent = record['parent']
    metadata = state['metadata']
    require(state['schema'] == model.spec and state['config'] == model.config
            and metadata['teacher_free'] is True and metadata['profile'] == PROFILE
            and metadata['ppo_no_prefill'] is True and metadata['catalogue_padding'] is True,
            'Invalid warm policy')
    if 'warm_rate' in metadata:
        # queue_native has verified the prefix. Its epoch wrapper restores the
        # current branch moments and RNG before the first resumed minibatch.
        require(metadata['warm_rate'] == record and metadata['source'] == str(args.checkpoint)
                and 0 < state['step'] < args.iterations*2 and state['step'] % 2 == 0
                and metadata['games'] == state['step']//2 * (2 if args.device == 'cpu' else 432),
                'Wrong resumed rate branch')
        return
    require(state['step'] == 80 and metadata['games'] == 17280
            and metadata['source'] == '.neural/'+parent['job']+'/scratch.pt',
            'Expected E428 lane 0 update 40')
    # E428 saved parameter ordinals, not names. Its exact checked worker and
    # model use model.parameters() in the original state-dict order.
    names = _names(model, opt)
    params = dict(model.named_parameters())
    require(names == [list(params)]
            and [k for k in state['model'] if k in params] == names[0]
            and all(s['step'].item() == parent['adam_steps'] for s in state['optimizer']['state'].values()),
            'Changed parameter order or AdamW age')
    _optimizer(state, model, opt, names, True)


def check_conversion(folder, saved, meta, count, switch):
    """Drop-in check for the E428 terminal summary, including restored timers."""
    record = assignment(saved['seed'], folder.name, saved['workload_sha256'])
    require(switch is None and saved['iterations'] == count and count in (4, 40)
            and saved['checkpoint_sha256'] == record['parent']['checkpoint']
            and saved['lr'] == BASE and meta.get('warm_rate') == record
            and meta['source'] == saved['checkpoint']
            and all('conversion_rounds' not in s and s.get('ppo_no_prefill') is True
                    for s in (saved, meta)), 'Changed warm training settings')
    rows = map(json.loads, folder.with_suffix('.log').read_bytes().splitlines())
    timers = [r for r in rows if 'total_s' in r]
    require(len(timers) == count and all(t.get('warm_rate') == record and t.get('ppo_no_prefill') is True
            and t.get('effective_lr') == record['rate'] for t in timers), 'Wrong warm rate or prefix')


def inject(raw):
    """Specialize only the pinned E428 native worker, retaining its queue hooks."""
    require(sha256(raw).hexdigest() == ORIGINAL, 'Wrong E428 worker')
    text = raw.decode()
    for anchor, replacement in (
        ('    return model, ancestry\n', '    return model, ancestry, state\n'),
        ('    resume = getattr(args, \'resume\', None)\n',
         '    import warm_rate\n    warm = warm_rate.admit(args, spec, raw, rounds)\n'
         '    resume = getattr(args, \'resume\', None)\n'),
        ('        model, teacher_free = initialize(args, spec, device)',
         '        model, teacher_free, parent_state = initialize(args, spec, device)'),
        ('    opt = native_optimizer(model, args.lr, attention_rate)',
         '    opt = native_optimizer(model, args.lr, attention_rate)\n'
         '    warm_rate.restore(model, opt, parent_state, args, warm)\n'
         '    treatment["warm_rate"] = warm\n    del parent_state'),
        ('    if boundary and not resume and boundary.initial != source_hash:',
         '    if source_hash != warm["parent"]["checkpoint"]:'),
        ('        timing = schedule.settings(args, i) if schedule else {}',
         '        timing = dict(schedule.settings(args, i), effective_lr=warm["rate"])'),
        ('dict(ordered_ppo=coverage, total_s=', 'dict(warm_rate=warm, ordered_ppo=coverage, total_s='),
    ):
        require(text.count(anchor) == 1, 'Changed E428 hook '+anchor)
        text = text.replace(anchor, replacement)
    compile(text, 'native.py', 'exec')
    return text.encode()


if __name__ == '__main__':
    import sys
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    attempt = parser.parse_args().attempt
    for seed, p in PARENTS.items():
        print(json.dumps(verify_archive(attempt/(p['job']+'.tar.gz'), seed)), flush=True)
