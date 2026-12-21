"""E1010. Build the sealed replay worker without importing torch on the operator."""
from hashlib import sha256
import re


def _hash(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def _check(ok, message):
    if not ok:
        raise ValueError(message)


NATIVE_SHA256 = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
ARENA_SHA256 = 'f074ad15e6cab1585301b8f424f8412d2fe3bc076454efc6d681746f1c3792ed'


def enable_order(native_bytes, arena_bytes):
    """Pure source transform for sealed packages. Fail closed on recorder drift."""
    original = b'record_order=paired_actor is not None,'
    _check(sha256(native_bytes).hexdigest() == NATIVE_SHA256
           and sha256(arena_bytes).hexdigest() == ARENA_SHA256
           and native_bytes.count(original) == 2, 'Expected sealed E900/E991 worker')
    return native_bytes.replace(original, b'record_order=True,')


def source(native, arena, arms=None):
    """Return source bytes for an isolated fork. Bind both arms before deployment."""
    raw = enable_order(native, arena)
    if arms is None:
        binding = 'warm_rate.history_arms'
    else:
        _check(type(arms) is dict and len(arms) >= 2
               and all(type(k) is tuple and len(k) == 2 and type(k[0]) is int and k[0] >= 0
                       and k[1] in ('lane0', 'lane1') for k in arms)
               and all(type(v) is tuple and len(v) == 2 and _hash(v[0]) and type(v[1]) is float
                       and 0 <= v[1] <= .3 for v in arms.values()), 'Invalid replay assignment')
        for seed in {k[0] for k in arms}:
            pair = [v for k, v in arms.items() if k[0] == seed]
            _check(len(pair) == 2 and pair[0][0] == pair[1][0]
                   and min(v[1] for v in pair) == 0. and max(v[1] for v in pair) > 0.,
                   'Expected a shared parent and paired coefficients')
        binding = repr(dict(sorted(arms.items())))

    def change(before, after):
        nonlocal raw
        _check(raw.count(before.encode()) == 1, 'Changed E991 delivery boundary')
        raw = raw.replace(before.encode(), after.encode())
    change('    del parent_state', '    from anchor_cycle import Cycle\n'
           f'    history = Cycle.load(args, model, parent_state, {binding}, games=2 if args.device == "cpu" else 432)\n'
           '    del parent_state')
    change('        del prepared, trajectories',
           '        history.admit(i, sequences, trajectories, sim, results, checked)\n'
           '        del prepared, trajectories')
    change('                    metrics = ordered.run(',
           '                    with history.epoch(pass_index, model, opt):\n'
           '                        metrics = ordered.run(')
    change('            save(args.output /', '            extra["history"] = history.finish(i)\n'
           '            save(args.output /')
    change('dict(warm_rate=warm, shared=shared,', 'dict(warm_rate=warm, shared=shared, history=history.last,')
    compile(raw, '<history-worker>', 'exec')
    return raw
