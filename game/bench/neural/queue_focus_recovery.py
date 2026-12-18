"""Explicit E282 recovery for E243 Focus A. Run instead of queue_focus.py.

The original shadow simulator aborted on an empty menu in focused/0011.
Use the existing TypeScript retry path for every deal in that one rollout
and submit them all to the normal independent audit before credit. All
other rounds use the original simulator. Keep the evidence with the job.
"""
import hashlib
import json
from pathlib import Path
import sys
from unittest.mock import patch


ROOT = Path('.neural/focus-a')
WORK = ROOT/'focused/0011.json'
SCHEDULE = '6af7a8f59cd4b7f72eaa519f9d909038231f0d9817499e50c8c602ba997d3550'
FAILED = '1de9ee16661dcf153d50971576ba15ebea61985323785ab1027f3f57d19a078c'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def retry_all(play, args, kwargs, original, path):
    """Keep original indices, actor state, per-seat RNG, and independent verification."""
    if (not original.shadow or original.reference or original.retry is not None
            or original.audit is None or not original.defer_hashes
            or original.spec != json.loads(original.workload.read_bytes())
            or 'ordinals' in original.spec or not kwargs.get('sample') or not kwargs.get('record')):
        raise ValueError('Expected an audited primary rollout')
    ids = list(range(original.spec['games']))
    if [j['index'] for j in args[1]] != ids or len(original.spec['pairs']) != len(ids):
        raise ValueError('Changed primary game order')
    manifest = dict(original.spec, ordinals=ids)
    with path.open('x') as f:
        json.dump(manifest, f)
    retry = type(original)(path, original.exe, True, retry=ids, audit=original.audit, defer_hashes=True)
    results, trajectories = play(*args, **dict(kwargs, simulator=retry))
    if (any(r['winner'] not in ('corp', 'runner') for r in results)
            or len(results) != len(ids) or len(trajectories) != 2*len(ids)
            or len(retry.trace) != len(ids) or len(retry.digests) != len(ids)
            or json.loads(path.read_bytes()) != manifest):
        raise ValueError('Incomplete round recovery')
    original.trace, original.digests = retry.trace, retry.digests
    return results, trajectories


def reroute(play):
    def checked(*args, **kwargs):
        sim = kwargs.get('simulator')
        if getattr(sim, 'workload', None) != WORK:
            return play(*args, **kwargs)
        if digest(WORK) != SCHEDULE or sim.spec['games'] != 432 or sim.spec['seed'] != 'focus-a/11/0':
            raise ValueError('Expected the exact failed schedule')
        info = dict(arm='focused', iteration=11, games=432, simulator='policy.ts', audit='audit.ts',
                    schedule=SCHEDULE, failed=FAILED, recovery=digest(Path(__file__)))
        print('Full TS recovery', json.dumps(info), file=sys.stderr, flush=True)
        with (ROOT/'recovery.json').open('x') as f:
            json.dump(info, f)
        return retry_all(play, args, kwargs, sim, ROOT/'recovery-order.json')
    return checked


def main(argv):
    import queue_focus
    script = Path(argv[2] if argv[0] == '--arm' else argv[0])
    sys.path.insert(0, str(script.resolve().parent))
    if (not (ROOT/'focused/0010.ready.json').is_file()
            or digest(Path('.failed-focus-a/0011.failed.json')) != FAILED):
        raise ValueError('Missing failed prefix or last good update')
    # The pinned harness re-enters itself for each arm in a new process.
    # Keep its worker, checkpoint and optimizer checks in both invocations.
    if argv[0] == '--arm':
        import arena
        with patch.object(arena, 'play', reroute(arena.play)):
            queue_focus.main(argv)
    else:
        if Path(argv[1]) != ROOT or '--decision-critic-order' not in argv:
            raise ValueError('Expected Focus A')
        with patch.object(queue_focus, '__file__', __file__):
            queue_focus.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
