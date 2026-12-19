"""E310. Keep E288 learner settings while comparing two independent TS referees."""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import prefill_bench

MODES = {'no-prefill': 'audit.ts', 'referee': 'audit_fast.ts'}


def run(mode, args):
    import native_audit
    original = native_audit._schedule
    selected = HERE.parent / 'rust' / MODES[mode]
    signature = sha256(selected.read_bytes()).hexdigest()

    def schedule(file, runtime, workers):
        raw, n, width, cmd = original(file, runtime, workers)
        if cmd[-2] != selected.with_name('audit.ts') or cmd[-1] != file:
            raise ValueError('Unexpected independent replay command')
        # Log once per opened verifier, before any results arrive.
        print(json.dumps(dict(referee=selected.name, script_sha256=signature)), flush=True)
        return raw, n, width, [*cmd[:-2], selected, file]

    with patch.object(native_audit, '_schedule', schedule):
        return prefill_bench.run('no-prefill', args)


def evidence(rows, mode, rounds, cuda):
    proof = prefill_bench.evidence(rows, 'no-prefill', rounds, cuda)
    markers = [r for r in rows if 'referee' in r]
    if (not markers or mode not in MODES or any(
            set(r) != {'referee', 'script_sha256'} or r['referee'] != MODES[mode]
            or r['script_sha256'] != markers[0]['script_sha256'] for r in markers)):
        raise ValueError('Missing or mixed referee evidence')
    return dict(proof, mode=mode, referee_sha256=markers[0]['script_sha256'], referee_calls=len(markers))


def compare(first, second):
    if ({first['mode'], second['mode']} != set(MODES)
            or first['referee_sha256'] == second['referee_sha256']
            or first['referee_calls'] != second['referee_calls']):
        raise ValueError('Changed independent verifier coverage')
    # Both arms use no-prefill. Reuse the existing dispatch, traffic, credit
    # and graph checks directly, with the actual comparison modes.
    from actor_meter import COUNTS

    def signature(run):
        actor = run['actor']
        return (actor['mode'], actor['dispatch'], run['graph_activity'], run['reused_rounds'],
                {k: tuple(v[name] for name in COUNTS) for k, v in actor['bands'].items()})
    if signature(first) != signature(second):
        raise ValueError('Changed actor or credit during verifier comparison')


if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    import native
    run(sys.argv[1], native.arguments(sys.argv[2:]))
