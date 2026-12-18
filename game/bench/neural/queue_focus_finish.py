"""E285. Continue the E243 Focus A job at update 13 without losing existing panels.

The E205 simulator rejected an action selected from its own menu. Opt
into its audited TS replay for rule rejections. Preserve the native
program, independent verifier, weights and existing terminal comparisons.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

ROOT = Path('.neural/focus-a')
FAILED = '2e726e615854d0649fc6656e8c9c2e2b4ac28ce95802a5c8c1ac066470a61023'
SCHEDULE = 'adbc45d666c2837bd1acbd6b410b975e6166772be9c7623a1153f310ff30c288'


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def validate_panel(args, folder, candidate, profile):
    plan = json.loads((folder/'plan.json').read_bytes())
    common = ['--pool', 'dev', '--checkpoint', str(candidate), '--games', '144', '--deals', 'focus-a-dev',
              '--workers', '12', '--parallel', '144', '--baseline', 'hard', '--runtime', 'bun',
              '--groups', '1', '--control-cache', str(args.control_cache), '--temperature', '0.6',
              '--max-steps', '6000', '--sample', '--manual', '--binary', '--profile', '--headless',
              '--deterministic']
    expected = dict(checkpoint=digest(candidate), past=digest(args.past), common=common)
    if profile:
        common.append('--compact')
        expected['profiles'] = {'net': profile}
    opponents = plan.pop('opponents')
    if (plan != expected or len(opponents) != 4 or set(opponents) != {'medium', 'guarded', 'past', 'hard'}
            or args.games != 144 or args.deals != 'focus-a-dev'):
        raise ValueError('Changed pre-interruption panel')
    return expected['checkpoint']


def main(argv):
    import queue_focus
    sys.path.insert(0, str(Path(argv[0]).resolve().parent))
    import native_trial as trial
    import profile_trial as panels
    evidence = Path('.failed-focus-a-e285')
    if (Path(argv[1]) != ROOT or digest(evidence/'0013.json') != SCHEDULE
            or digest(evidence/'0013.failed.json') != FAILED
            or not (ROOT/'focused/0012.ready.json').is_file() or (ROOT/'focused/0013.ready.json').exists()):
        raise ValueError('Expected Focus A at its second interruption')
    evaluate = trial.evaluate_candidate
    info = dict(replay_rejections=True, arm='focused', start=13, failed=FAILED, schedule=SCHEDULE,
                wrapper=digest(Path(__file__)), panels={})

    def restore(args, name, candidate, arm):
        if name == 'focused-after':
            return evaluate(args, name, candidate, arm)
        if name not in ('full', 'direct', 'control-after') or name in info['panels']:
            raise ValueError('Unexpected earlier panel')
        folder = ROOT/name
        checkpoint = validate_panel(args, folder, candidate, panels.ARMS[arm])
        paths = [folder/(r+'.jsonl') for r in panels.FINAL]
        rows = panels.read_rows(paths)
        checked = panels.checked(rows, args.games, arm, checkpoint)
        info['panels'][name] = {p.name: digest(p) for p in [folder/'plan.json', *paths]}
        print('Rechecked completed panel', name, flush=True)
        if len(info['panels']) == 3:
            with (ROOT/'rejections.json').open('x') as out:
                json.dump(info, out)
        return checked

    with patch.object(trial, 'evaluate_candidate', restore), patch.dict(os.environ, TRACE7_REPLAY_REJECTIONS='1'):
        queue_focus.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
