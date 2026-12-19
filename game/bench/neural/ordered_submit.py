"""Offline adapter for a paired E428 ordered PPO submission benchmark.

Apply inject(name, bytes) to ORIGINAL in a private copy of the E428 package.
Keep the rest, including resident.Schedule, byte-pinned to that plan. Use
the same native arguments on both arms and add --queued-ppo only to the
treatment. Verify each timer with verify(marker['log'], enabled) in addition
to the ordinary rollout, ordered coverage and checkpoint comparisons.
"""
from hashlib import sha256


ORIGINAL = {
    'native.py': '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2',
    'learning.py': '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c',
    'ordered_learner.py': '1fc6132b2ab71395e85d57ffc1933d9407ae916a1a0b177ea0d0de422ad3abe5',
}


def _require(ok, reason):
    if not ok:
        raise ValueError('Ordered submission: '+reason)


def inject(name, data):
    """Instrument the existing queue path. Never replace its checks or optimizer."""
    _require(name in ORIGINAL and sha256(data).hexdigest() == ORIGINAL[name], 'expected E428 '+name)
    edits = {
        'ordered_learner.py': (
            ("and not getattr(args, 'queued_ppo', False)",
             """and type(getattr(args, 'queued_ppo', False)) is bool
                 and args.resident and not args.pack_readout and not args.reference
                 and args.repair_mismatches and getattr(args, 'persistent_audit', False)
                 and getattr(args, 'overlap_credit', False) and not hasattr(args, 'conversion_rounds')
                 and not hasattr(args, 'runner_critic') and not hasattr(args, 'block_sample')"""),),
        'learning.py': (
            ('        norms = []', '        norms, norm_groups = [], []'),
            ('                norms.clear()',
             """                norm_groups.append(len(norms))
                norms.clear()"""),
            ("        raise RuntimeError('Incomplete or nonfinite queued PPO epoch')",
             """        raise RuntimeError('Incomplete or nonfinite queued PPO epoch')
    if queued:
        if hasattr(resident.cache, '_submitted'):
            raise RuntimeError('Stale PPO submission')
        resident.cache._submitted = dict(gathers=resident.next, norm_groups=norm_groups)""")),
        'native.py': (
            ('    tensors = [p.detach() for p in model.parameters()]',
             """    tensors = [p.detach() for p in model.parameters()]
    parameters = len(tensors)"""),
            ("        raise RuntimeError('Nonfinite queued PPO model or optimizer state')",
             """        raise RuntimeError('Nonfinite queued PPO model or optimizer state')
    if not 0 < parameters < len(tensors):
        raise RuntimeError('Missing PPO model or optimizer state')
    return dict(model_tensors=parameters, optimizer_tensors=len(tensors)-parameters)"""),
            ('        ordered = Ordered(args, resident, teacher_free)',
             """        ordered = Ordered(args, resident, teacher_free)
        submission = dict(queued=queued, passes=[])"""),
            ('                    check_queued_state(model, opt)',
             """                    state_counts = check_queued_state(model, opt)
                    completed = resident._submitted
                    del resident._submitted
                    if completed['gathers'] != sum(completed['norm_groups']) or (
                            completed['gathers'] != ordered.record['passes'][pass_index]['forward']):
                        raise RuntimeError('Incomplete queued PPO submission')
                    submission['passes'].append(dict(completed, **state_counts))"""),
            ('dict(ordered_ppo=coverage, total_s=total,',
             'dict(ordered_submit=submission, ordered_ppo=coverage, total_s=total,')),
    }
    text = data.decode()
    for before, after in edits[name]:
        _require(text.count(before) == 1, 'missing insertion in '+name)
        text = text.replace(before, after)
    compile(text, name, 'exec')
    return text.encode()


def verify(log, enabled):
    """Verify the recorded check boundaries against actual ordered forward/backward counts."""
    import ordered_learner
    coverage = ordered_learner.verify(log)
    proof = log[-1].get('ordered_submit')
    _require(type(enabled) is bool and type(proof) is dict and proof.keys() == {'queued', 'passes'}
             and not any('ordered_submit' in entry for entry in log[:-1])
             and proof['queued'] is enabled and type(proof['passes']) is list
             and len(proof['passes']) == (2 if enabled else 0), 'wrong arm or pass count')
    if enabled:
        for checks, observed in zip(proof['passes'], coverage['passes'], strict=True):
            _require(type(checks) is dict
                     and checks.keys() == {'gathers', 'norm_groups', 'model_tensors', 'optimizer_tensors'}
                     and all(type(checks[k]) is int and checks[k] > 0
                             for k in ('gathers', 'model_tensors', 'optimizer_tensors'))
                     and type(checks['norm_groups']) is list
                     and all(type(n) is int for n in checks['norm_groups']), 'missing state checks')
            batches = observed['forward']
            # E428 Scratch has 104 parameter tensors. The four unused belief
            # tensors have no AdamW state. Every other parameter has a step
            # counter and two moments in both fused and ordinary AdamW.
            _require(checks['model_tensors'] == 104 and checks['optimizer_tensors'] == 300,
                     'incomplete model or AdamW checks')
            _require(checks['gathers'] == batches and len(checks['norm_groups']) == (batches+127)//128
                     and all(n == min(128, batches-i*128) for i, n in enumerate(checks['norm_groups'])),
                     'incomplete norm checks')
    return proof
